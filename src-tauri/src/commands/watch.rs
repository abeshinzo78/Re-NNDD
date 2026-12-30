use std::sync::Arc;

use reqwest::header;
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::api::auth::SessionStore;
use crate::api::comment::{Comment, CommentApi, ThreadsClient};
use crate::api::contents_tree::{ContentsTree, ContentsTreeClient};
use crate::api::ng::{ViewerNgClient, ViewerNgList};
use crate::api::nvapi::{self, DOMAND_FETCH_HEADERS, NICOVIDEO_REFERER};
use crate::api::storyboard::Storyboard;
use crate::api::video::{
    playback_unavailable_message, quality_candidates, InitialPlayback, NiconicoWatchClient,
    NvCommentSetup, SeriesInfo, WatchGenre, WatchOwner, WatchPageData, WatchVideoMeta,
};
use crate::api::watch_history::WatchHistoryClient;
use crate::error::{ApiError, AppError, Result};

use super::validate_video_id;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PickedQuality {
    pub video_track: String,
    pub audio_track: String,
    pub label: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackPayload {
    pub video: WatchVideoMeta,
    pub owner: Option<WatchOwner>,
    pub series: Option<SeriesInfo>,
    pub hls_url: String,
    pub picked_quality: PickedQuality,
    pub all_qualities: Vec<PickedQuality>,
    pub nv_comment: Option<NvCommentSetup>,
    pub access_right_key: String,
    pub video_id: String,
    pub is_short: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action_track_id: Option<String>,
    #[serde(default)]
    pub is_guest: bool,
    #[serde(default)]
    pub session_expired: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub genre: Option<WatchGenre>,
    #[serde(default)]
    pub storyboard_available: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub initial_playback_sec: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ok_reason: Option<String>,
}

type HlsOutputs = Vec<(String, String)>;

const NO_QUALITY_MESSAGE: &str = "利用可能な画質/音質トラックが見つかりません";

fn playback_qualities(page: &WatchPageData) -> Result<(HlsOutputs, Vec<PickedQuality>)> {
    let domand = page
        .domand
        .as_ref()
        .ok_or_else(|| AppError::Other(playback_unavailable_message(page)))?;
    let candidates = quality_candidates(domand);
    if candidates.is_empty() {
        return Err(AppError::Other(NO_QUALITY_MESSAGE.into()));
    }
    let outputs = candidates
        .iter()
        .map(|candidate| (candidate.video_track.clone(), candidate.audio_track.clone()))
        .collect();
    let qualities = candidates
        .into_iter()
        .map(|c| PickedQuality {
            video_track: c.video_track,
            audio_track: c.audio_track,
            label: c.label,
        })
        .collect();
    Ok((outputs, qualities))
}

fn watch_client(store: &Arc<SessionStore>) -> Result<NiconicoWatchClient> {
    NiconicoWatchClient::new(Arc::clone(store)).map_err(AppError::from)
}

#[tauri::command]
pub async fn prepare_playback(
    video_id: String,
    store: State<'_, Arc<SessionStore>>,
) -> Result<PlaybackPayload> {
    let session = Arc::clone(&store);
    let watch = watch_client(&session)?;

    let mut page = watch
        .fetch_watch_data(&video_id)
        .await
        .map_err(AppError::from)?;
    let (outputs, all_qualities) = playback_qualities(&page)?;
    let picked = all_qualities
        .first()
        .cloned()
        .ok_or_else(|| AppError::Other(NO_QUALITY_MESSAGE.into()))?;

    let (hls, lazy) = tokio::join!(watch.resolve_hls(&page, &outputs), async {
        if page.lazy_key.is_some() {
            Some(watch.fetch_watch_lazy(&page).await)
        } else {
            None
        }
    });
    let hls = hls.map_err(AppError::from)?;
    match lazy {
        Some(Ok(lazy)) => lazy.apply_to(&mut page),
        Some(Err(e)) => tracing::warn!(
            video_id = %video_id,
            error = %e,
            "watch lazy failed; owner/series fall back to the embedded data"
        ),
        None => {}
    }

    let is_short = page.video.content_type.as_deref() == Some("short");
    let session_expired = page.is_guest && session.is_set();
    let access_right_key = page
        .domand
        .as_ref()
        .map(|d| d.access_right_key.clone())
        .unwrap_or_default();
    let storyboard_available = page.is_storyboard_available && !page.is_guest;
    let initial_playback_sec = page
        .initial_playback
        .as_ref()
        .and_then(InitialPlayback::resume_position);

    Ok(PlaybackPayload {
        video: page.video,
        owner: page.owner,
        series: page.series,
        hls_url: hls.content_url,
        picked_quality: picked,
        all_qualities,
        nv_comment: page.nv_comment,
        access_right_key,
        video_id,
        is_short,
        action_track_id: page.watch_track_id,
        is_guest: page.is_guest,
        session_expired,
        genre: page.genre,
        storyboard_available,
        initial_playback_sec,
        ok_reason: page.ok_reason,
    })
}

#[tauri::command]
pub async fn record_watch_view(
    video_id: String,
    action_track_id: String,
    is_guest: Option<bool>,
    store: State<'_, Arc<SessionStore>>,
) -> Result<()> {
    validate_video_id(&video_id)?;
    let watch = watch_client(&store)?;
    let as_guest = is_guest.unwrap_or_else(|| !store.is_set());
    watch
        .record_view(&video_id, &action_track_id, as_guest)
        .await
        .map_err(AppError::from)?;
    tracing::debug!(%video_id, as_guest, "recorded a view on niconico");
    Ok(())
}

#[tauri::command]
pub async fn save_niconico_playback_position(
    video_id: String,
    seconds: f64,
    store: State<'_, Arc<SessionStore>>,
) -> Result<()> {
    validate_video_id(&video_id)?;
    if !store.is_set() {
        return Err(AppError::Other(
            "ログインしていないため再生位置をニコニコに保存できません".into(),
        ));
    }
    let client = WatchHistoryClient::new(Arc::clone(&store)).map_err(AppError::from)?;
    client
        .save_playback_position(&video_id, seconds)
        .await
        .map_err(AppError::from)?;
    tracing::debug!(%video_id, seconds, "saved the playback position on niconico");
    Ok(())
}

#[tauri::command]
pub async fn fetch_storyboard(
    video_id: String,
    access_right_key: Option<String>,
    action_track_id: Option<String>,
    store: State<'_, Arc<SessionStore>>,
) -> Result<Option<Storyboard>> {
    validate_video_id(&video_id)?;
    let watch = watch_client(&store)?;
    watch
        .fetch_storyboard(
            &video_id,
            access_right_key.as_deref(),
            action_track_id.as_deref(),
        )
        .await
        .map_err(AppError::from)
}

#[tauri::command]
pub async fn fetch_niconico_ng_settings(
    store: State<'_, Arc<SessionStore>>,
) -> Result<ViewerNgList> {
    if !store.is_set() {
        return Err(AppError::Other(
            "ニコニコにログインしていないため NG 設定を取得できません".into(),
        ));
    }
    let client = ViewerNgClient::new(Arc::clone(&store)).map_err(AppError::from)?;
    client.fetch().await.map_err(AppError::from)
}

#[tauri::command]
pub async fn fetch_contents_tree(
    video_id: String,
    store: State<'_, Arc<SessionStore>>,
) -> Result<ContentsTree> {
    validate_video_id(&video_id)?;
    let client = ContentsTreeClient::new(store.session_cookie()).map_err(AppError::from)?;
    client.fetch(&video_id).await.map_err(AppError::from)
}

#[tauri::command]
pub async fn fetch_video_comments(
    nv_comment: NvCommentSetup,
    store: State<'_, Arc<SessionStore>>,
) -> Result<Vec<Comment>> {
    let client = ThreadsClient::new(Arc::clone(&store)).map_err(AppError::from)?;
    let comments = client
        .fetch_comments(&nv_comment)
        .await
        .map_err(AppError::from)?;
    Ok(comments)
}

#[tauri::command]
pub async fn issue_hls_url(
    video_id: String,
    store: State<'_, Arc<SessionStore>>,
) -> Result<String> {
    let watch = watch_client(&store)?;
    let page = watch
        .fetch_watch_data(&video_id)
        .await
        .map_err(AppError::from)?;
    let (outputs, _) = playback_qualities(&page)?;
    let hls = watch
        .resolve_hls(&page, &outputs)
        .await
        .map_err(AppError::from)?;
    Ok(hls.content_url)
}

#[tauri::command]
pub async fn fetch_hls_resource(
    url: String,
    range_start: Option<u64>,
    range_end: Option<u64>,
    store: State<'_, Arc<SessionStore>>,
) -> Result<tauri::ipc::Response> {
    validate_domand_url(&url)?;
    let log_url = nvapi::without_url_queries(&url);

    let client = nvapi::build_plain_http()?;
    let mut request = client.get(&url).header(header::REFERER, NICOVIDEO_REFERER);
    for (name, value) in DOMAND_FETCH_HEADERS {
        request = request.header(*name, *value);
    }
    let mut request = nvapi::with_cookie(request, store.cookie_header());
    let effective_range = byte_range_header(range_start, range_end);
    if let Some(range) = effective_range.as_ref() {
        request = request.header(header::RANGE, range);
    }

    tracing::debug!(
        url = %log_url,
        range_start,
        range_end,
        ?effective_range,
        "fetch_hls_resource"
    );
    let response = request.send().await.map_err(ApiError::from)?;
    let status = response.status();
    let response_headers = response.headers().clone();
    let header_str = |name: &str| {
        response_headers
            .get(name)
            .and_then(|value| value.to_str().ok())
    };
    let content_type = header_str(header::CONTENT_TYPE.as_str()).map(String::from);
    let content_length =
        header_str(header::CONTENT_LENGTH.as_str()).and_then(|s| s.parse::<u64>().ok());
    let content_encoding = header_str(header::CONTENT_ENCODING.as_str()).map(String::from);
    let bytes = response.bytes().await.map_err(ApiError::from)?;
    if let Some(expected) = content_length {
        if (bytes.len() as u64) < expected {
            tracing::warn!(
                url = %log_url,
                got = bytes.len(),
                expected,
                ?content_encoding,
                "response body truncated vs Content-Length"
            );
        }
    }

    let kind = hls_resource_kind(&url, bytes.len());
    let head_hex = (kind != AES_KEY_KIND).then(|| hex_head(&bytes));
    tracing::debug!(
        url = %log_url,
        %status,
        size = bytes.len(),
        head_hex,
        %kind,
        ?content_type,
        "HLS resource fetched"
    );

    if !status.is_success() {
        let preview = nvapi::body_preview(&bytes, 400);
        let cf_id = header_str("x-amz-cf-id").unwrap_or("");
        let cf_pop = header_str("x-amz-cf-pop").unwrap_or("");
        let server = header_str(header::SERVER.as_str()).unwrap_or("");
        tracing::warn!(
            url = %log_url,
            %status,
            cf_id,
            cf_pop,
            server,
            body = %preview,
            "HLS resource fetch failed"
        );
        return Err(AppError::Other(format!(
            "HLS resource fetch failed ({status}): {log_url}"
        )));
    }

    Ok(tauri::ipc::Response::new(bytes.to_vec()))
}

fn byte_range_header(range_start: Option<u64>, range_end: Option<u64>) -> Option<String> {
    match (range_start, range_end) {
        (Some(start), Some(end)) if end > start => Some(format!("bytes={start}-{}", end - 1)),
        (Some(start), None) => Some(format!("bytes={start}-")),
        _ => None,
    }
}

const AES_KEY_KIND: &str = "aes-key";

fn hex_head(bytes: &[u8]) -> String {
    bytes.iter().take(16).map(|b| format!("{b:02x}")).collect()
}

fn hls_resource_kind(url: &str, size: usize) -> &'static str {
    if size == 16 {
        AES_KEY_KIND
    } else if url.contains("/init") || url.contains("init.cmfv") {
        "init-segment"
    } else if url.contains(".cmfv") || url.contains("/seg") {
        "media-segment"
    } else if url.contains(".m3u8") {
        "playlist"
    } else {
        "other"
    }
}

pub(super) fn validate_domand_url(raw: &str) -> Result<()> {
    let url = url::Url::parse(raw).map_err(ApiError::from)?;
    if url.scheme() != "https" {
        return Err(AppError::Other("HLS URL must use https".into()));
    }
    let Some(host) = url.host_str() else {
        return Err(AppError::Other("HLS URL is missing a host".into()));
    };
    if matches!(
        host,
        "delivery.domand.nicovideo.jp" | "asset.domand.nicovideo.jp"
    ) {
        Ok(())
    } else {
        tracing::warn!(%host, "HLS URL rejected: host not in allowlist");
        Err(AppError::Other(format!("HLS host is not allowed: {host}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn byte_range_header_is_inclusive_and_open_ended() {
        assert_eq!(
            byte_range_header(Some(0), Some(100)).as_deref(),
            Some("bytes=0-99")
        );
        assert_eq!(
            byte_range_header(Some(5), None).as_deref(),
            Some("bytes=5-")
        );
        assert_eq!(byte_range_header(Some(5), Some(5)), None);
        assert_eq!(byte_range_header(None, Some(5)), None);
        assert_eq!(byte_range_header(None, None), None);
    }

    #[test]
    fn domand_urls_must_be_https_on_known_hosts() {
        assert!(validate_domand_url("https://delivery.domand.nicovideo.jp/x/master.m3u8").is_ok());
        assert!(validate_domand_url("https://asset.domand.nicovideo.jp/x/key").is_ok());
        assert!(validate_domand_url("http://delivery.domand.nicovideo.jp/x").is_err());
        assert!(validate_domand_url("https://example.com/x").is_err());
        assert!(validate_domand_url("not a url").is_err());
        assert!(validate_domand_url("file:///etc/passwd").is_err());
        assert!(validate_domand_url("concat:https://delivery.domand.nicovideo.jp/x").is_err());
        assert!(validate_domand_url("https://delivery.domand.nicovideo.jp@example.com/x").is_err());
    }

    #[test]
    fn classifies_hls_resources_for_logging() {
        assert_eq!(
            hls_resource_kind("https://h/a/init.cmfv", 100),
            "init-segment"
        );
        assert_eq!(
            hls_resource_kind("https://h/a/1.cmfv", 100),
            "media-segment"
        );
        assert_eq!(
            hls_resource_kind("https://h/a/master.m3u8", 100),
            "playlist"
        );
        assert_eq!(hls_resource_kind("https://h/a/master.m3u8", 16), "aes-key");
        assert_eq!(hls_resource_kind("https://h/a/other", 100), "other");
    }
}
