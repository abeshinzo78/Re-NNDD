use std::sync::Arc;

use reqwest::header;
use serde::Serialize;
use serde_json::Value;
use tauri::State;

use crate::api::auth::SessionStore;
use crate::api::nvapi::{self, FRONTEND_ID, FRONTEND_VERSION, NICOVIDEO_ORIGIN, NICOVIDEO_REFERER};
use crate::api::thumbinfo::{self, ACCEPT as THUMBINFO_ACCEPT};
use crate::api::thumbnail::{ThumbResolution, ThumbnailResolver};
use crate::api::video::NiconicoWatchClient;
use crate::error::{ApiError, AppError, Result};

use super::nv_http::build_nv_client;
use super::validate_video_id;

#[derive(Debug, Clone, Serialize)]
pub struct RelatedVideoItem {
    #[serde(rename = "contentId")]
    pub content_id: Option<String>,
    pub title: Option<String>,
    #[serde(rename = "viewCounter")]
    pub view_counter: Option<i64>,
    #[serde(rename = "commentCounter")]
    pub comment_counter: Option<i64>,
    #[serde(rename = "mylistCounter")]
    pub mylist_counter: Option<i64>,
    #[serde(rename = "lengthSeconds")]
    pub length_seconds: Option<i64>,
    #[serde(rename = "thumbnailUrl")]
    pub thumbnail_url: Option<String>,
    #[serde(rename = "startTime")]
    pub start_time: Option<String>,
    #[serde(rename = "userId")]
    pub user_id: Option<i64>,
    #[serde(rename = "channelId")]
    pub channel_id: Option<i64>,
}

#[tauri::command]
pub async fn fetch_related_videos(
    video_id: String,
    limit: Option<i32>,
    store: State<'_, Arc<SessionStore>>,
) -> Result<Vec<RelatedVideoItem>> {
    validate_video_id(&video_id)?;
    let limit = limit.unwrap_or(12).min(50);
    let client = build_nv_client()?;
    let cookie = store.cookie_header();
    let has_cookie = cookie.is_some();

    let url = format!(
        "https://nvapi.nicovideo.jp/v1/recommend?recipeId=video_watch_recommendation&videoId={video_id}&site=nicovideo&frontendId=6&frontendVersion=0&limit={limit}"
    );

    let req = client
        .get(&url)
        .header("X-Frontend-Id", FRONTEND_ID)
        .header("X-Frontend-Version", FRONTEND_VERSION)
        .header("X-Niconico-Language", "ja-jp")
        .header("X-Request-With", NICOVIDEO_ORIGIN)
        .header(header::REFERER, NICOVIDEO_REFERER)
        .header(header::ACCEPT, "application/json;charset=utf-8");
    let req = nvapi::with_cookie(req, cookie);

    tracing::debug!(%url, %has_cookie, "fetch_related_videos request");

    let resp = req.send().await.map_err(ApiError::from)?;
    let status = resp.status();
    let body = resp.text().await.map_err(ApiError::from)?;

    if !status.is_success() {
        let preview: String = body.chars().take(300).collect();
        tracing::warn!(%url, %status, body = %preview, "fetch_related_videos");
        return Err(AppError::Other(format!(
            "fetch_related_videos ({status}): {preview}"
        )));
    }

    let json: Value = serde_json::from_str(&body).map_err(ApiError::from)?;

    Ok(parse_related_videos(&json))
}

fn parse_related_videos(json: &Value) -> Vec<RelatedVideoItem> {
    let Some(items) = json.pointer("/data/items").and_then(Value::as_array) else {
        return Vec::new();
    };
    items
        .iter()
        .filter(|item| item.get("contentType").and_then(Value::as_str) == Some("video"))
        .filter_map(|item| item.get("content").map(related_video_item))
        .collect()
}

fn related_video_item(content: &Value) -> RelatedVideoItem {
    let str_at = |pointer: &str| {
        content
            .pointer(pointer)
            .and_then(Value::as_str)
            .map(String::from)
    };
    let i64_at = |pointer: &str| content.pointer(pointer).and_then(Value::as_i64);
    RelatedVideoItem {
        content_id: str_at("/id"),
        title: str_at("/title"),
        view_counter: i64_at("/count/view"),
        comment_counter: i64_at("/count/comment"),
        mylist_counter: i64_at("/count/mylist"),
        length_seconds: i64_at("/duration"),
        thumbnail_url: content
            .get("thumbnail")
            .and_then(|t| {
                t.get("url")
                    .or_else(|| t.get("listingUrl"))
                    .or_else(|| t.get("middleUrl"))
            })
            .and_then(Value::as_str)
            .map(String::from),
        start_time: str_at("/registeredAt"),
        user_id: content
            .pointer("/owner/id")
            .and_then(Value::as_str)
            .and_then(|raw| raw.parse::<i64>().ok()),
        channel_id: i64_at("/channelId").or_else(|| i64_at("/owner/channelId")),
    }
}

#[tauri::command]
pub async fn resolve_thumbnail_url(
    video_id: String,
    store: State<'_, Arc<SessionStore>>,
) -> Result<Option<String>> {
    validate_video_id(&video_id)?;
    let resolver = ThumbnailResolver::new(Arc::clone(&store)).map_err(AppError::from)?;
    Ok(match resolver.resolve(&video_id).await {
        ThumbResolution::Found(url) => Some(url),
        ThumbResolution::NotFound | ThumbResolution::Unresolved => None,
    })
}

const WATCH_PAGE_BASE: &str = "https://www.nicovideo.jp/watch/";

#[tauri::command]
pub async fn fetch_watch_html(
    video_id: String,
    store: State<'_, Arc<SessionStore>>,
) -> Result<String> {
    validate_video_id(&video_id)?;
    let client = build_nv_client()?;
    fetch_watch_html_from(&client, WATCH_PAGE_BASE, &video_id, store.cookie_header()).await
}

async fn fetch_watch_html_from(
    client: &reqwest::Client,
    base: &str,
    video_id: &str,
    cookie: Option<String>,
) -> Result<String> {
    let url = format!("{base}{video_id}");
    let req = client
        .get(&url)
        .header(header::ACCEPT, "text/html,application/xhtml+xml")
        .header(header::ACCEPT_LANGUAGE, "ja,en-US;q=0.9,en;q=0.8");
    let resp = nvapi::with_cookie(req, cookie)
        .send()
        .await
        .map_err(ApiError::from)?;
    let status = resp.status();
    if !status.is_success() {
        return Err(AppError::Other(format!(
            "視聴ページ取得エラー ({status}): {url}"
        )));
    }
    Ok(resp.text().await.map_err(ApiError::from)?)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoTagInfo {
    pub name: String,
    pub is_locked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoInfoSummary {
    pub tags: Vec<VideoTagInfo>,
    pub genre: Option<String>,
}

#[tauri::command]
pub async fn fetch_video_info(
    video_id: String,
    store: State<'_, Arc<SessionStore>>,
) -> Result<VideoInfoSummary> {
    validate_video_id(&video_id)?;
    video_info_summary(&video_id, store.inner()).await
}

#[tauri::command]
pub async fn fetch_video_tags(
    video_id: String,
    store: State<'_, Arc<SessionStore>>,
) -> Result<Vec<VideoTagInfo>> {
    validate_video_id(&video_id)?;
    Ok(video_info_summary(&video_id, store.inner()).await?.tags)
}

fn tag_infos(tags: impl IntoIterator<Item = (String, bool)>) -> Vec<VideoTagInfo> {
    tags.into_iter()
        .map(|(name, is_locked)| VideoTagInfo { name, is_locked })
        .collect()
}

async fn video_info_summary(video_id: &str, store: &Arc<SessionStore>) -> Result<VideoInfoSummary> {
    let client = build_nv_client()?;
    let url = format!("https://ext.nicovideo.jp/api/getthumbinfo/{video_id}");
    let req = client.get(&url).header(header::ACCEPT, THUMBINFO_ACCEPT);
    match nvapi::with_cookie(req, store.cookie_header()).send().await {
        Ok(resp) if resp.status().is_success() => {
            let xml = resp.text().await.map_err(ApiError::from)?;
            if let Some(tags) = thumbinfo::parse_thumbinfo_tags(&xml) {
                return Ok(VideoInfoSummary {
                    tags: tag_infos(tags.into_iter().map(|t| (t.name, t.is_locked))),
                    genre: thumbinfo::parse_thumbinfo_genre(&xml),
                });
            }
            tracing::debug!(%video_id, "getthumbinfo returned no tags; trying watch data");
        }
        Ok(resp) => {
            tracing::debug!(%video_id, status = %resp.status(), "getthumbinfo failed; trying watch data");
        }
        Err(e) => {
            tracing::debug!(%video_id, error = %e, "getthumbinfo failed; trying watch data");
        }
    }

    let watch = NiconicoWatchClient::new(Arc::clone(store)).map_err(AppError::from)?;
    let page = watch
        .fetch_watch_data(video_id)
        .await
        .map_err(AppError::from)?;
    Ok(VideoInfoSummary {
        tags: tag_infos(page.video.tags.into_iter().map(|t| (t.name, t.is_locked))),
        genre: page.genre.map(|g| g.label),
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn fetch_watch_html_returns_the_page_with_the_session() {
        let mut server = mockito::Server::new_async().await;
        let page = server
            .mock("GET", "/watch/sm9")
            .match_header("cookie", "user_session=abc")
            .match_header("accept", "text/html,application/xhtml+xml")
            .with_status(200)
            .with_header("content-type", "text/html; charset=utf-8")
            .with_body("<html>視聴ページ</html>")
            .create_async()
            .await;
        let client = build_nv_client().unwrap();
        let base = format!("{}/watch/", server.url());
        let html = fetch_watch_html_from(&client, &base, "sm9", Some("user_session=abc".into()))
            .await
            .unwrap();
        assert_eq!(html, "<html>視聴ページ</html>");
        page.assert_async().await;
    }

    #[tokio::test]
    async fn fetch_watch_html_reports_the_http_status() {
        let mut server = mockito::Server::new_async().await;
        let _deleted = server
            .mock("GET", "/watch/sm1")
            .with_status(403)
            .with_body("<html>削除</html>")
            .create_async()
            .await;
        let client = build_nv_client().unwrap();
        let base = format!("{}/watch/", server.url());
        let err = fetch_watch_html_from(&client, &base, "sm1", None)
            .await
            .unwrap_err();
        assert!(err.to_string().contains("403"), "{err}");
    }

    #[test]
    fn parse_related_videos_prefers_stable_url_over_signed_listing() {
        let json = serde_json::json!({
            "data": { "items": [{
                "contentType": "video",
                "content": {
                    "id": "sm6913290",
                    "title": "old video",
                    "thumbnail": {
                        "url": "https://nicovideo.cdn.nimg.jp/thumbnails/6913290/6913290",
                        "listingUrl": "https://img.cdn.nimg.jp/s/nicovideo/thumbnails/6913290/6913290.original/r320x180l?key=deadbeef",
                        "middleUrl": serde_json::Value::Null,
                        "largeUrl": serde_json::Value::Null
                    }
                }
            }]}
        });
        let videos = parse_related_videos(&json);
        assert_eq!(videos.len(), 1);
        assert_eq!(
            videos[0].thumbnail_url.as_deref(),
            Some("https://nicovideo.cdn.nimg.jp/thumbnails/6913290/6913290")
        );
    }

    #[test]
    fn parse_related_videos_reads_counts_and_owner() {
        let json = serde_json::json!({
            "data": { "items": [
                { "contentType": "mylist", "content": { "id": "1" } },
                { "contentType": "video" },
                {
                    "contentType": "video",
                    "content": {
                        "id": "sm9",
                        "title": "t",
                        "count": { "view": 1, "comment": 2, "mylist": 3 },
                        "duration": 320,
                        "registeredAt": "2007-03-06T00:33:00+09:00",
                        "owner": { "id": "4", "channelId": 5 }
                    }
                },
                {
                    "contentType": "video",
                    "content": { "id": "so1", "channelId": 6, "owner": { "id": 7 } }
                }
            ]}
        });
        let videos = parse_related_videos(&json);
        assert_eq!(videos.len(), 2);
        let first = &videos[0];
        assert_eq!(first.content_id.as_deref(), Some("sm9"));
        assert_eq!(
            (
                first.view_counter,
                first.comment_counter,
                first.mylist_counter
            ),
            (Some(1), Some(2), Some(3))
        );
        assert_eq!(first.length_seconds, Some(320));
        assert_eq!(first.user_id, Some(4));
        assert_eq!(first.channel_id, Some(5));
        let second = &videos[1];
        assert_eq!(second.user_id, None, "数値の owner.id は読まない");
        assert_eq!(second.channel_id, Some(6));
        assert!(parse_related_videos(&Value::Null).is_empty());
    }
}
