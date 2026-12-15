use std::sync::Arc;

use rusqlite::{params, Connection};
use serde::Serialize;
use tauri::State;

use crate::api::auth::SessionStore;
use crate::api::comment::{Comment, ThreadsClient};
use crate::api::video::NiconicoWatchClient;
use crate::downloader::job::comment_record;
use crate::error::{AppError, Result};
use crate::library::db::LibraryHandle;
use crate::library::snapshots::{self, CommentSnapshotRow};
use crate::library::videos::{self, CommentRecord};

use super::video_info::VideoTagInfo;
use super::{app_data_dir, existing_path, validate_video_id, video_dir};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalPlaybackPayload {
    pub video_id: String,
    pub title: String,
    pub description: Option<String>,
    pub duration_sec: i64,
    pub uploader_id: Option<String>,
    pub uploader_name: Option<String>,
    pub uploader_type: Option<String>,
    pub view_count: Option<i64>,
    pub comment_count: Option<i64>,
    pub mylist_count: Option<i64>,
    pub posted_at: Option<i64>,
    pub thumbnail_url: Option<String>,
    pub tags: Vec<VideoTagInfo>,
    pub local_video_path: String,
    pub local_audio_path: Option<String>,
    pub local_thumbnail_path: Option<String>,
    pub comments: Vec<Comment>,
    pub is_short: bool,
}

const SNAPSHOT_COMMENTS_SQL: &str =
    "SELECT id, no, vpos_ms, content, mail, user_hash, is_owner, posted_at \
     FROM comments WHERE snapshot_id = ?1 ORDER BY vpos_ms ASC";

fn stored_comment_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Comment> {
    let mail: Option<String> = row.get(4)?;
    let mail_str = mail.unwrap_or_default();
    let commands: Vec<String> = mail_str.split_whitespace().map(|s| s.to_string()).collect();
    let is_owner = row.get::<_, i64>(6)? != 0;
    let fork = if is_owner { "owner" } else { "main" };
    Ok(Comment {
        id: row.get::<_, i64>(0)?.to_string(),
        no: row.get(1)?,
        vpos_ms: row.get(2)?,
        content: row.get(3)?,
        mail: mail_str,
        commands,
        user_id: row.get(5)?,
        posted_at: row.get::<_, Option<i64>>(7)?.map(|t| t.to_string()),
        fork: fork.to_string(),
        is_owner,
        nicoru_count: None,
        score: None,
    })
}

const VIDEO_TAGS_SQL: &str = "SELECT name, MAX(is_locked) FROM tags WHERE video_id = ?1 \
     GROUP BY name ORDER BY name";

fn video_tags(conn: &Connection, video_id: &str) -> Result<Vec<VideoTagInfo>> {
    let mut stmt = conn
        .prepare(VIDEO_TAGS_SQL)
        .map_err(|e| AppError::Other(format!("prepare tags: {e}")))?;
    let rows = stmt
        .query_map(params![video_id], |row| {
            Ok(VideoTagInfo {
                name: row.get::<_, String>(0)?,
                is_locked: row.get::<_, i64>(1)? != 0,
            })
        })
        .map_err(|e| AppError::Other(format!("query tags: {e}")))?;
    Ok(rows.filter_map(|r| r.ok()).collect())
}

fn snapshot_comments(
    conn: &Connection,
    snapshot_id: i64,
    prepare_error_label: &str,
) -> Result<Vec<Comment>> {
    let mut stmt = conn
        .prepare(SNAPSHOT_COMMENTS_SQL)
        .map_err(|e| AppError::Other(format!("{prepare_error_label}: {e}")))?;
    let rows = stmt
        .query_map(params![snapshot_id], stored_comment_from_row)
        .map_err(|e| AppError::Other(format!("query comments: {e}")))?;
    Ok(rows.filter_map(|r| r.ok()).collect())
}

#[tauri::command]
pub async fn prepare_local_playback(
    video_id: String,
    snapshot_id: Option<i64>,
    library: State<'_, Arc<LibraryHandle>>,
    app: tauri::AppHandle,
) -> Result<Option<LocalPlaybackPayload>> {
    validate_video_id(&video_id)?;
    let app_data_dir = app_data_dir(&app)?;

    let conn = library.lock().await;

    let Some(row) = videos::get_local_playback_row(&conn, &video_id)
        .ok()
        .flatten()
    else {
        return Ok(None);
    };
    let Some(video_rel_path) = row.video_path else {
        return Ok(None);
    };

    let abs_video = app_data_dir.join(&video_rel_path);
    if !abs_video.exists() {
        return Ok(None);
    }
    let dir = video_dir(&app_data_dir, &row.id);
    let existing_file =
        |name: &str| existing_path(dir.join(name)).map(|p| p.to_string_lossy().into_owned());
    let local_audio_path = existing_file("audio.mp4");
    let local_thumbnail_path = existing_file("thumbnail.jpg");

    let tags = video_tags(&conn, &video_id)?;

    let snap_id = snapshot_id.or_else(|| snapshots::latest_snapshot_id(&conn, &video_id));
    let comments = match snap_id {
        Some(sid) => snapshot_comments(&conn, sid, "prepare comments")?,
        None => Vec::new(),
    };

    Ok(Some(LocalPlaybackPayload {
        video_id: row.id,
        title: row.title,
        description: row.description,
        duration_sec: row.duration_sec,
        uploader_id: row.uploader_id,
        uploader_name: row.uploader_name,
        uploader_type: row.uploader_type,
        view_count: row.view_count,
        comment_count: row.comment_count,
        mylist_count: row.mylist_count,
        posted_at: row.posted_at,
        thumbnail_url: row.thumbnail_url,
        tags,
        local_video_path: abs_video.to_string_lossy().into_owned(),
        local_audio_path,
        local_thumbnail_path,
        comments,
        is_short: row.is_short,
    }))
}

#[tauri::command]
pub async fn list_comment_snapshots(
    video_id: String,
    library: State<'_, Arc<LibraryHandle>>,
) -> Result<Vec<CommentSnapshotRow>> {
    validate_video_id(&video_id)?;
    let conn = library.lock().await;
    snapshots::list_snapshots(&conn, &video_id).map_err(AppError::from)
}

#[tauri::command]
pub async fn load_snapshot_comments(
    snapshot_id: i64,
    library: State<'_, Arc<LibraryHandle>>,
) -> Result<Vec<Comment>> {
    let conn = library.lock().await;
    snapshot_comments(&conn, snapshot_id, "prepare")
}

#[tauri::command]
pub async fn delete_comment_snapshot(
    snapshot_id: i64,
    library: State<'_, Arc<LibraryHandle>>,
) -> Result<bool> {
    let conn = library.lock().await;
    snapshots::delete_snapshot(&conn, snapshot_id).map_err(AppError::from)
}

#[tauri::command]
pub async fn update_snapshot_note(
    snapshot_id: i64,
    note: Option<String>,
    library: State<'_, Arc<LibraryHandle>>,
) -> Result<bool> {
    let conn = library.lock().await;
    snapshots::update_snapshot_note(&conn, snapshot_id, note.as_deref()).map_err(AppError::from)
}

#[tauri::command]
pub async fn refetch_video_comments(
    video_id: String,
    library: State<'_, Arc<LibraryHandle>>,
    store: State<'_, Arc<SessionStore>>,
) -> Result<i64> {
    validate_video_id(&video_id)?;

    {
        let conn = library.lock().await;
        if !videos::is_downloaded(&conn, &video_id) {
            return Err(AppError::Other("動画がダウンロードされていません".into()));
        }
    }

    let session = Arc::clone(&store);
    let watch = NiconicoWatchClient::new(Arc::clone(&session)).map_err(AppError::from)?;
    let page = watch
        .fetch_watch_data(&video_id)
        .await
        .map_err(AppError::from)?;
    let Some(nv_comment) = page.nv_comment.as_ref() else {
        return Err(AppError::Other(
            "視聴データにコメントの取得情報が含まれていませんでした".into(),
        ));
    };
    let cclient = ThreadsClient::new(Arc::clone(&session)).map_err(AppError::from)?;
    let comments_dto = cclient
        .fetch_comments_patiently(nv_comment)
        .await
        .map_err(AppError::from)?;

    let comment_records: Vec<CommentRecord> = comments_dto.iter().map(comment_record).collect();

    let mut conn = library.lock().await;
    let snapshot_id = snapshots::take_snapshot(&mut conn, &video_id, &comment_records, None)
        .map_err(AppError::from)?;

    tracing::info!(
        video_id = %video_id,
        snapshot_id = snapshot_id,
        comments = comment_records.len(),
        "refetched video comments"
    );
    Ok(snapshot_id)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::library::schema::run_migrations;
    use crate::library::videos::{ingest_downloaded, IngestPayload, VideoRecord};

    fn library_with_comments() -> (Connection, i64) {
        let mut conn = Connection::open_in_memory().unwrap();
        run_migrations(&mut conn).unwrap();
        let video = VideoRecord {
            id: "sm9".into(),
            title: "t".into(),
            duration_sec: 10,
            video_path: Some("videos/sm9/video.mp4".into()),
            ..Default::default()
        };
        let comments = vec![
            CommentRecord {
                no: 2,
                vpos_ms: 2000,
                content: "late".into(),
                mail: Some("big  red".into()),
                user_hash: Some("u2".into()),
                is_owner: true,
                posted_at: Some(20),
            },
            CommentRecord {
                no: 1,
                vpos_ms: 1000,
                content: "early".into(),
                mail: None,
                user_hash: None,
                is_owner: false,
                posted_at: None,
            },
        ];
        let snapshot_id = ingest_downloaded(
            &mut conn,
            &IngestPayload {
                video: &video,
                tags: &[],
                comments: &comments,
            },
        )
        .unwrap();
        (conn, snapshot_id)
    }

    #[test]
    fn stored_comments_are_ordered_and_mapped_for_the_player() {
        let (conn, snapshot_id) = library_with_comments();
        let comments = snapshot_comments(&conn, snapshot_id, "prepare").unwrap();
        assert_eq!(comments.len(), 2);

        let early = &comments[0];
        assert_eq!(early.content, "early");
        assert_eq!(early.mail, "");
        assert!(early.commands.is_empty());
        assert_eq!(early.fork, "main");
        assert_eq!(early.posted_at, None);

        let late = &comments[1];
        assert_eq!(late.mail, "big  red");
        assert_eq!(late.commands, vec!["big", "red"]);
        assert_eq!(late.fork, "owner");
        assert!(late.is_owner);
        assert_eq!(late.user_id.as_deref(), Some("u2"));
        assert_eq!(late.posted_at.as_deref(), Some("20"));
        assert_eq!(late.nicoru_count, None);

        assert!(snapshot_comments(&conn, 9999, "prepare")
            .unwrap()
            .is_empty());
    }

    #[test]
    fn stored_comment_json_matches_the_player_dto() {
        let (conn, snapshot_id) = library_with_comments();
        let comments = snapshot_comments(&conn, snapshot_id, "prepare").unwrap();
        assert_eq!(
            serde_json::to_value(&comments[1]).unwrap(),
            serde_json::json!({
                "id": "1",
                "no": 2,
                "vposMs": 2000,
                "content": "late",
                "mail": "big  red",
                "commands": ["big", "red"],
                "userId": "u2",
                "postedAt": "20",
                "fork": "owner",
                "isOwner": true,
                "nicoruCount": null,
                "score": null
            })
        );
    }
}
