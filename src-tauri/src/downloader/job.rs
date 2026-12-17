use std::path::Path;
use std::sync::Arc;

use serde_json::Value;
use tokio::sync::watch;

use crate::api::auth::SessionStore;
use crate::api::comment::{Comment, ThreadsClient};
use crate::api::video::{normalize_owner_id, NiconicoWatchClient, WatchPageData};
use crate::downloader::ytdlp;
use crate::error::ApiError;
use crate::library::db::LibraryHandle;
use crate::library::queue;
use crate::library::videos::{self, CommentRecord, IngestPayload, TagRecord, VideoRecord};
use crate::util::time::rfc3339_to_unix;

const LEGACY_SIDECARS: [&str; 5] = [
    "video.info.json",
    "meta.json",
    "audio.mp4",
    "video.track.mp4",
    "audio.track.mp4",
];

pub(crate) async fn run_one_download(
    app: &tauri::AppHandle,
    session: &Arc<SessionStore>,
    video_id: &str,
    app_data_dir: &Path,
    library: &Arc<LibraryHandle>,
    queue_id: i64,
    cancel: watch::Receiver<bool>,
) -> Result<(), ApiError> {
    let video_dir = app_data_dir.join("videos").join(video_id);
    tokio::fs::create_dir_all(&video_dir).await?;
    let url = format!("https://www.nicovideo.jp/watch/{video_id}");
    let cookie = session.cookie_header();

    let library_for_progress = Arc::clone(library);
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<f64>();
    let progress_handle = tokio::spawn(async move {
        while let Some(pct) = rx.recv().await {
            let conn = library_for_progress.lock().await;
            let _ = queue::update_progress(&conn, queue_id, pct);
        }
    });
    let result = ytdlp::download_with_cancel(
        Some(app),
        &url,
        &video_dir,
        cookie,
        move |p| {
            let _ = tx.send(p);
        },
        cancel,
    )
    .await?;
    let _ = progress_handle.await;

    ensure_still_queued(library, queue_id).await?;

    let final_video_path = video_dir.join("video.mp4");
    if let Some(yt_thumb) = result.thumbnail_path.as_deref() {
        let _ = tokio::fs::rename(yt_thumb, video_dir.join("thumbnail.jpg")).await;
    }
    if let Some(yt_desc) = result.description_path.as_deref() {
        let _ = tokio::fs::rename(yt_desc, video_dir.join("description.txt")).await;
    }
    if !final_video_path.exists() {
        return Err(ApiError::Downloader(format!(
            "yt-dlp 完了後に {} が見つかりません",
            final_video_path.display()
        )));
    }
    let _ = tokio::fs::remove_file(&result.info_path).await;
    cleanup_legacy_sidecars(&video_dir).await;

    let page = fetch_watch_page(session, video_id).await?;
    let comments = fetch_comments(session, video_id, page.as_ref()).await?;

    let info = &result.info_json;
    let resolution = resolution_of(info);
    let video_record = match page.as_ref() {
        Some(p) => video_record_from_watch(p, video_id, resolution),
        None => video_record_from_ytdlp(info, video_id, resolution),
    };
    let tag_records = match page.as_ref() {
        Some(p) => p
            .video
            .tags
            .iter()
            .map(|t| TagRecord {
                name: t.name.clone(),
                is_locked: t.is_locked,
            })
            .collect(),
        None => ytdlp_tag_records(info),
    };
    let comment_records: Option<Vec<CommentRecord>> =
        comments.map(|comments| comments.iter().map(comment_record).collect());

    {
        let mut guard = library.lock().await;
        ensure_queued(&guard, queue_id)?;
        match comment_records.as_deref() {
            Some(comments) => videos::ingest_downloaded(
                &mut guard,
                &IngestPayload {
                    video: &video_record,
                    tags: &tag_records,
                    comments,
                },
            ),
            None => {
                videos::ingest_downloaded_without_comments(&mut guard, &video_record, &tag_records)
            }
        }
        .map_err(|e| ApiError::Downloader(format!("library ingest failed: {e}")))?;
    }

    tracing::info!(
        video_id = %video_id,
        comments = ?comment_records.as_ref().map(Vec::len),
        "yt-dlp download finished"
    );
    Ok(())
}

async fn ensure_still_queued(library: &LibraryHandle, queue_id: i64) -> Result<(), ApiError> {
    let conn = library.lock().await;
    ensure_queued(&conn, queue_id)
}

fn ensure_queued(conn: &rusqlite::Connection, queue_id: i64) -> Result<(), ApiError> {
    if queue::get_by_id(conn, queue_id)
        .map_err(|e| ApiError::Downloader(format!("queue lookup failed: {e}")))?
        .is_none()
    {
        return Err(ApiError::DownloadCanceled);
    }
    Ok(())
}

async fn fetch_watch_page(
    session: &Arc<SessionStore>,
    video_id: &str,
) -> Result<Option<WatchPageData>, ApiError> {
    let watch = NiconicoWatchClient::new(Arc::clone(session))?;
    Ok(match watch.fetch_watch_data(video_id).await {
        Ok(mut p) => {
            watch.enrich_with_lazy(&mut p).await;
            Some(p)
        }
        Err(e) => {
            tracing::warn!(
                video_id,
                error = %e,
                "watch data unavailable after download; falling back to yt-dlp metadata"
            );
            None
        }
    })
}

async fn fetch_comments(
    session: &Arc<SessionStore>,
    video_id: &str,
    page: Option<&WatchPageData>,
) -> Result<Option<Vec<Comment>>, ApiError> {
    let Some(setup) = page.and_then(|p| p.nv_comment.as_ref()) else {
        return Ok(None);
    };
    let client = ThreadsClient::new(Arc::clone(session))?;
    Ok(match client.fetch_comments_patiently(setup).await {
        Ok(comments) => Some(comments),
        Err(e) => {
            tracing::warn!(video_id, error = %e, "comment fetch failed; keeping the stored comments");
            None
        }
    })
}

fn video_dimensions(info: &Value) -> Option<(i64, i64)> {
    match (info["width"].as_i64(), info["height"].as_i64()) {
        (Some(w), Some(h)) if w > 0 && h > 0 => Some((w, h)),
        _ => None,
    }
}

fn resolution_of(info: &Value) -> Option<String> {
    match video_dimensions(info) {
        Some((w, h)) => Some(format!("{w}x{h}")),
        None => info["resolution"].as_str().map(String::from),
    }
}

fn local_video_path(video_id: &str) -> Option<String> {
    Some(format!("videos/{video_id}/video.mp4"))
}

fn video_record_from_watch(
    p: &WatchPageData,
    video_id: &str,
    resolution: Option<String>,
) -> VideoRecord {
    VideoRecord {
        id: video_id.to_string(),
        title: p.video.title.clone(),
        description: Some(p.video.description.clone()),
        uploader_id: p.owner.as_ref().and_then(|o| o.id.clone()),
        uploader_name: p.owner.as_ref().and_then(|o| o.nickname.clone()),
        uploader_type: p.owner.as_ref().map(|o| o.kind.clone()),
        category: p.genre.as_ref().map(|g| g.label.clone()).or_else(|| {
            p.video
                .tags
                .iter()
                .find(|t| t.is_category)
                .map(|t| t.name.clone())
        }),
        duration_sec: p.video.duration,
        posted_at: p.video.registered_at.as_deref().and_then(rfc3339_to_unix),
        view_count: p.video.view_count,
        comment_count: p.video.comment_count,
        mylist_count: p.video.mylist_count,
        thumbnail_url: p.video.thumbnail_url.clone(),
        video_path: local_video_path(video_id),
        raw_meta_json: serde_json::to_string(&p.video).ok(),
        resolution,
        is_short: p.video.content_type.as_deref() == Some("short") || video_id.starts_with("ss"),
    }
}

fn video_record_from_ytdlp(
    info: &Value,
    video_id: &str,
    resolution: Option<String>,
) -> VideoRecord {
    let is_portrait = video_dimensions(info).is_some_and(|(w, h)| h > w);
    VideoRecord {
        id: video_id.to_string(),
        title: info["title"].as_str().unwrap_or(video_id).to_string(),
        description: info["description"].as_str().map(String::from),
        uploader_id: info["uploader_id"].as_str().map(String::from).or_else(|| {
            info["channel_id"]
                .as_str()
                .map(|id| normalize_owner_id("channel", id))
        }),
        uploader_name: info["uploader"]
            .as_str()
            .map(String::from)
            .or_else(|| info["channel"].as_str().map(String::from)),
        uploader_type: if info["channel_id"].is_string() {
            Some("channel".into())
        } else {
            Some("user".into())
        },
        category: info["categories"]
            .as_array()
            .and_then(|a| a.first())
            .and_then(|v| v.as_str())
            .map(String::from),
        duration_sec: info["duration"].as_f64().map(|d| d as i64).unwrap_or(0),
        posted_at: info["timestamp"]
            .as_i64()
            .or_else(|| info["release_timestamp"].as_i64())
            .or_else(|| info["upload_date"].as_str().and_then(yt_dlp_date_to_unix)),
        view_count: info["view_count"].as_i64(),
        comment_count: info["comment_count"].as_i64(),
        mylist_count: None,
        thumbnail_url: info["thumbnail"].as_str().map(String::from),
        video_path: local_video_path(video_id),
        raw_meta_json: serde_json::to_string(info).ok(),
        resolution,
        is_short: is_portrait || video_id.starts_with("ss"),
    }
}

fn ytdlp_tag_records(info: &Value) -> Vec<TagRecord> {
    info["tags"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str())
                .map(|name| TagRecord {
                    name: name.to_string(),
                    is_locked: false,
                })
                .collect()
        })
        .unwrap_or_default()
}

pub(crate) fn comment_record(c: &Comment) -> CommentRecord {
    CommentRecord {
        no: c.no,
        vpos_ms: c.vpos_ms,
        content: c.content.clone(),
        mail: Some(c.mail.clone()).filter(|mail| !mail.is_empty()),
        user_hash: c.user_id.clone(),
        is_owner: c.is_owner,
        posted_at: c.posted_at.as_deref().and_then(rfc3339_to_unix),
    }
}

async fn cleanup_legacy_sidecars(video_dir: &Path) {
    for name in LEGACY_SIDECARS {
        let p = video_dir.join(name);
        if p.exists() {
            if let Err(e) = tokio::fs::remove_file(&p).await {
                tracing::debug!(error = %e, file = %p.display(), "legacy sidecar cleanup");
            }
        }
    }
}

fn yt_dlp_date_to_unix(yyyymmdd: &str) -> Option<i64> {
    if yyyymmdd.len() != 8 || !yyyymmdd.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let year: i32 = yyyymmdd.get(0..4)?.parse().ok()?;
    let month: u8 = yyyymmdd.get(4..6)?.parse().ok()?;
    let day: u8 = yyyymmdd.get(6..8)?.parse().ok()?;
    let date =
        time::Date::from_calendar_date(year, time::Month::try_from(month).ok()?, day).ok()?;
    Some(date.midnight().assume_utc().unix_timestamp())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn yt_dlp_date_to_unix_is_midnight_utc() {
        assert_eq!(yt_dlp_date_to_unix("20240102"), Some(1_704_153_600));
        assert_eq!(yt_dlp_date_to_unix("19700101"), Some(0));
        assert_eq!(yt_dlp_date_to_unix("20240229"), Some(1_709_164_800));
        assert_eq!(yt_dlp_date_to_unix("20230229"), None);
        assert_eq!(yt_dlp_date_to_unix("20241301"), None);
        assert_eq!(yt_dlp_date_to_unix("2024-01-02"), None);
        assert_eq!(yt_dlp_date_to_unix(""), None);
    }

    #[test]
    fn resolution_prefers_measured_dimensions() {
        assert_eq!(
            resolution_of(&json!({ "width": 1280, "height": 720, "resolution": "x" })).as_deref(),
            Some("1280x720")
        );
        assert_eq!(
            resolution_of(&json!({ "width": 0, "height": 720, "resolution": "640x360" }))
                .as_deref(),
            Some("640x360")
        );
        assert_eq!(resolution_of(&json!({})), None);
    }

    #[test]
    fn ytdlp_metadata_fallback_builds_a_record() {
        let info = json!({
            "title": "t",
            "description": "d",
            "channel_id": "ch123",
            "channel": "c",
            "categories": ["ゲーム"],
            "duration": 61.9,
            "upload_date": "20240102",
            "view_count": 5,
            "comment_count": 6,
            "thumbnail": "https://t/1",
            "width": 720,
            "height": 1280,
            "tags": ["a", 1, "b"]
        });
        let record = video_record_from_ytdlp(&info, "so1", resolution_of(&info));
        assert_eq!(record.title, "t");
        assert_eq!(record.uploader_id.as_deref(), Some("123"));
        assert_eq!(record.uploader_name.as_deref(), Some("c"));
        assert_eq!(record.uploader_type.as_deref(), Some("channel"));
        assert_eq!(record.category.as_deref(), Some("ゲーム"));
        assert_eq!(record.duration_sec, 61);
        assert_eq!(record.posted_at, Some(1_704_153_600));
        assert_eq!(record.video_path.as_deref(), Some("videos/so1/video.mp4"));
        assert_eq!(record.resolution.as_deref(), Some("720x1280"));
        assert!(record.is_short, "縦長はショート扱い");

        let tags = ytdlp_tag_records(&info);
        assert_eq!(
            tags.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(),
            ["a", "b"]
        );

        let minimal = video_record_from_ytdlp(&json!({}), "sm1", None);
        assert_eq!(minimal.title, "sm1");
        assert_eq!(minimal.uploader_type.as_deref(), Some("user"));
        assert_eq!(minimal.duration_sec, 0);
        assert!(!minimal.is_short);
        assert!(video_record_from_ytdlp(&json!({}), "ss1", None).is_short);
    }

    #[test]
    fn comment_records_drop_empty_mail_and_parse_post_time() {
        let comment = Comment {
            id: "c1".into(),
            no: 3,
            vpos_ms: 1500,
            content: "x".into(),
            mail: String::new(),
            commands: Vec::new(),
            user_id: Some("u".into()),
            posted_at: Some("1970-01-01T09:00:10+09:00".into()),
            fork: "main".into(),
            is_owner: false,
            nicoru_count: None,
            score: None,
        };
        let record = comment_record(&comment);
        assert_eq!(record.mail, None);
        assert_eq!(record.posted_at, Some(10));
        assert_eq!(record.user_hash.as_deref(), Some("u"));

        let with_mail = Comment {
            mail: "big red".into(),
            ..comment
        };
        assert_eq!(comment_record(&with_mail).mail.as_deref(), Some("big red"));
    }
}
