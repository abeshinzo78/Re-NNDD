use std::sync::Arc;

use reqwest::header;
use serde::Serialize;
use serde_json::Value;
use tauri::State;

use crate::api::auth::SessionStore;
use crate::api::nvapi;
use crate::api::video::server_response_value;
use crate::commands::nv_http::{build_nv_client, nv_fetch_paged_list, nv_get_json};
use crate::commands::validate_owner_id;
use crate::downloader::cookie_file::CookieFile;
use crate::downloader::tasks::DownloadTasks;
use crate::downloader::tools;
use crate::error::{ApiError, AppError, Result};
use crate::util::json::json_value_as_id_string;

use super::{build_user_video_item, owner_ids, UserVideoItem, UserVideosResponse};

struct SeriesDetail {
    title: Option<String>,
    description: Option<String>,
    thumbnail_url: Option<String>,
}

impl SeriesDetail {
    fn from_nvapi(json: &Value) -> Self {
        let detail = &json["data"]["detail"];
        Self {
            title: detail["title"].as_str().map(String::from),
            description: detail["description"].as_str().map(String::from),
            thumbnail_url: detail["thumbnailUrl"]
                .as_str()
                .or_else(|| detail["thumbnail"]["url"].as_str())
                .map(String::from),
        }
    }

    fn empty() -> Self {
        Self {
            title: None,
            description: None,
            thumbnail_url: None,
        }
    }

    fn response(self, total_count: i64, items: Vec<UserVideoItem>) -> UserVideosResponse {
        UserVideosResponse {
            series_title: self.title,
            series_description: self.description,
            series_thumbnail_url: self.thumbnail_url,
            ..UserVideosResponse::new(total_count, items)
        }
    }
}

#[tauri::command]
pub async fn fetch_series_videos(
    series_id: String,
    page: u32,
    page_size: u32,
    store: State<'_, Arc<SessionStore>>,
    tasks: State<'_, DownloadTasks>,
    app: tauri::AppHandle,
) -> Result<UserVideosResponse> {
    validate_owner_id(&series_id)?;
    let client = build_nv_client()?;
    let cookie = store.cookie_header();

    let start_page = page.max(1);
    let batch = page_size.clamp(1, 100);
    let first =
        fetch_series_page_nvapi(&client, &series_id, start_page, batch, cookie.clone()).await;

    let detail = match &first {
        Ok((json, _, _)) => SeriesDetail::from_nvapi(json),
        Err(_) => SeriesDetail::empty(),
    };

    if let Ok((_, total_count, mut items)) = first {
        if !items.is_empty() {
            const MAX_PAGES: u32 = 50;
            let mut next = start_page + 1;
            while (items.len() as i64) < total_count && next < start_page + MAX_PAGES {
                match fetch_series_page_nvapi(&client, &series_id, next, batch, cookie.clone())
                    .await
                {
                    Ok((_, _, more)) if !more.is_empty() => {
                        items.extend(more);
                        next += 1;
                    }
                    _ => break,
                }
            }
            return Ok(detail.response(total_count, items));
        }
    }

    match fetch_series_videos_via_ytdlp(&series_id, cookie, Some(&app), &tasks).await {
        Ok(items) if !items.is_empty() => {
            let total_count = items.len() as i64;
            return Ok(detail.response(total_count, items));
        }
        Ok(_) => {
            tracing::info!(
                "yt-dlp returned empty list for series {}, trying HTML scrape",
                series_id
            );
        }
        Err(e) => {
            tracing::warn!(error = %e, "yt-dlp failed for series {}, trying HTML scrape", series_id);
        }
    }

    let html_url = format!("https://www.nicovideo.jp/series/{series_id}");
    let html_req = client
        .get(&html_url)
        .header(header::ACCEPT, "text/html,application/xhtml+xml");
    let html_resp = nvapi::with_cookie(html_req, store.cookie_header())
        .send()
        .await
        .map_err(ApiError::from)?;
    let html_status = html_resp.status();
    let html_body = html_resp.text().await.map_err(ApiError::from)?;

    if !html_status.is_success() {
        let preview: String = html_body.chars().take(200).collect();
        return Err(AppError::Other(format!(
            "シリーズページ取得エラー ({html_status}): {preview}"
        )));
    }

    let items = extract_series_videos_from_html(&html_body);
    let total_count = items.len() as i64;

    Ok(detail.response(total_count, items))
}

async fn fetch_series_page_nvapi(
    client: &reqwest::Client,
    series_id: &str,
    page: u32,
    page_size: u32,
    cookie: Option<String>,
) -> Result<(Value, i64, Vec<UserVideoItem>)> {
    let url = format!(
        "https://nvapi.nicovideo.jp/v2/series/{series_id}?page={page}&pageSize={page_size}"
    );
    let (json, _body) = nv_get_json(client, &url, cookie, "シリーズ API エラー").await?;
    let total_count = json["data"]["totalCount"].as_i64().unwrap_or(0);
    let items = extract_series_items_from_nvapi(&json);
    Ok((json, total_count, items))
}

fn extract_series_items_from_nvapi(meta_json: &Value) -> Vec<UserVideoItem> {
    let Some(items_val) = meta_json["data"]["items"].as_array() else {
        return Vec::new();
    };
    let mut items = Vec::with_capacity(items_val.len());
    for raw_item in items_val {
        let v = if raw_item["video"].is_object() {
            &raw_item["video"]
        } else {
            raw_item
        };
        let id = item_content_id(v);
        if id.is_empty() {
            continue;
        }
        let (uid, cid) = owner_ids(v);
        items.push(build_user_video_item(v, id, uid, cid));
    }
    items
}

fn item_content_id(v: &Value) -> String {
    json_value_as_id_string(&v["id"])
        .or_else(|| v["contentId"].as_str().map(String::from))
        .unwrap_or_default()
}

fn extract_series_videos_from_html(html: &str) -> Vec<UserVideoItem> {
    let Some(root) = server_response_value(html) else {
        return Vec::new();
    };

    let items_val = root
        .pointer("/data/response/series/items")
        .and_then(|v| v.as_array())
        .or_else(|| {
            root.pointer("/data/response/items")
                .and_then(|v| v.as_array())
        })
        .or_else(|| {
            root.pointer("/data/response/videos")
                .and_then(|v| v.as_array())
        })
        .cloned()
        .unwrap_or_default();

    let mut items = Vec::with_capacity(items_val.len());
    for raw_item in items_val {
        let v = if raw_item["essential"].is_object() {
            &raw_item["essential"]
        } else if raw_item["video"].is_object() {
            &raw_item["video"]
        } else {
            &raw_item
        };

        let id = item_content_id(v);
        if id.is_empty() {
            continue;
        }
        let uid = v["owner"]["id"].as_i64().or_else(|| v["userId"].as_i64());
        items.push(build_user_video_item(v, id, uid, None));
    }

    items
}

fn pick_ytdlp_thumbnail(value: &Value) -> Option<String> {
    if let Some(s) = value.as_str() {
        return Some(s.to_string());
    }
    let arr = value.as_array()?;
    let candidates: Vec<&str> = arr.iter().filter_map(|t| t.as_str()).collect();
    candidates
        .iter()
        .rev()
        .find(|s| !s.contains("?key="))
        .or_else(|| candidates.last())
        .map(|s| s.to_string())
}

async fn fetch_series_videos_via_ytdlp(
    series_id: &str,
    cookie_header: Option<String>,
    app: Option<&tauri::AppHandle>,
    tasks: &DownloadTasks,
) -> Result<Vec<UserVideoItem>> {
    let Some(_use_guard) = tasks.try_use_ytdlp() else {
        return Err(AppError::Other(
            "yt-dlp の更新中のため、シリーズ一覧の yt-dlp 取得をスキップしました。".into(),
        ));
    };
    let yt = tools::ytdlp(app);
    if !yt.is_found() {
        return Err(AppError::Other(
            "yt-dlp が見つかりません。インストールしてください。".into(),
        ));
    }

    let url = format!("https://www.nicovideo.jp/series/{series_id}");

    let cookies_file = cookie_header.as_deref().and_then(|cookie| {
        CookieFile::create(app, cookie)
            .inspect_err(|e| tracing::warn!(error = %e, "failed to write yt-dlp cookies file"))
            .ok()
    });

    let mut cmd = tools::tokio_command(&yt.command);
    cmd.arg("--dump-json")
        .arg("--flat-playlist")
        .arg("--no-warnings")
        .arg("--no-colors");

    if let Some(file) = &cookies_file {
        cmd.arg("--cookies").arg(file.path());
    }

    cmd.arg(&url)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());

    let output = cmd
        .output()
        .await
        .map_err(|e| AppError::Other(format!("yt-dlp 実行失敗: {e}")))?;

    drop(cookies_file);

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let preview: String = stderr.chars().take(300).collect();
        return Err(AppError::Other(format!(
            "シリーズ動画の取得に失敗しました (yt-dlp exit {:?}): {preview}",
            output.status.code()
        )));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    Ok(parse_ytdlp_flat_playlist(&stdout))
}

fn parse_ytdlp_flat_playlist(stdout: &str) -> Vec<UserVideoItem> {
    let mut items = Vec::new();
    for line in stdout.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let json: Value = match serde_json::from_str(line) {
            Ok(v) => v,
            Err(_) => continue,
        };
        let id = json["id"].as_str().unwrap_or("").to_string();
        if id.is_empty() {
            continue;
        }
        let title = json["title"].as_str().unwrap_or("(無題)").to_string();
        let thumbnail_url = pick_ytdlp_thumbnail(&json["thumbnail"])
            .or_else(|| json["thumbnail_url"].as_str().map(String::from));
        let duration = json["duration"]
            .as_i64()
            .or_else(|| json["duration_string"].as_i64());

        items.push(UserVideoItem {
            content_id: id,
            title,
            thumbnail_url,
            length_seconds: duration,
            view_counter: None,
            comment_counter: None,
            mylist_counter: None,
            start_time: None,
            user_id: None,
            channel_id: None,
        });
    }
    items
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserSeriesSummary {
    pub id: String,
    pub title: String,
    pub description: Option<String>,
    pub thumbnail_url: Option<String>,
    pub items_count: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserSeriesListResponse {
    pub items: Vec<UserSeriesSummary>,
    pub total_count: i64,
}

#[tauri::command]
pub async fn fetch_user_series_list(
    owner_id: String,
    store: State<'_, Arc<SessionStore>>,
) -> Result<UserSeriesListResponse> {
    validate_owner_id(&owner_id)?;

    let client = build_nv_client()?;
    let url = format!("https://nvapi.nicovideo.jp/v1/users/{owner_id}/series?page=1&pageSize=50");
    let (items_val, total_count) = nv_fetch_paged_list(
        &client,
        &url,
        store.cookie_header(),
        "シリーズ一覧 API エラー",
        "series",
    )
    .await?;

    let items = items_val.iter().filter_map(series_summary).collect();
    Ok(UserSeriesListResponse { items, total_count })
}

fn series_summary(node: &Value) -> Option<UserSeriesSummary> {
    let id = json_value_as_id_string(&node["id"]).unwrap_or_default();
    if id.is_empty() {
        return None;
    }
    Some(UserSeriesSummary {
        id,
        title: node["title"].as_str().unwrap_or("(無題)").to_string(),
        description: node["description"]
            .as_str()
            .or_else(|| node["decoratedDescriptionHtml"].as_str())
            .map(String::from),
        thumbnail_url: node["thumbnailUrl"]
            .as_str()
            .or_else(|| node["thumbnail"]["url"].as_str())
            .map(String::from),
        items_count: node["itemsCount"]
            .as_i64()
            .or_else(|| node["videoCount"].as_i64()),
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn extract_series_items_from_nvapi_builds_full_items() {
        let json = serde_json::json!({
            "data": {
                "totalCount": 1,
                "items": [{
                    "meta": { "id": "sm44595342", "order": 1 },
                    "video": {
                        "id": "sm44595342",
                        "title": "パタポンごっこヒメミコ",
                        "registeredAt": "2025-01-31T00:00:00+09:00",
                        "count": { "view": 1002, "comment": 32, "mylist": 8, "like": 128 },
                        "duration": 47,
                        "thumbnail": { "url": "https://nicovideo.cdn.nimg.jp/thumbnails/44595342/44595342.27040807" },
                        "owner": { "ownerType": "user", "type": "user", "id": "34013689" }
                    }
                }]
            }
        });
        let items = extract_series_items_from_nvapi(&json);
        assert_eq!(items.len(), 1);
        let it = &items[0];
        assert_eq!(it.content_id, "sm44595342");
        assert_eq!(it.title, "パタポンごっこヒメミコ");
        assert_eq!(
            it.thumbnail_url.as_deref(),
            Some("https://nicovideo.cdn.nimg.jp/thumbnails/44595342/44595342.27040807")
        );
        assert_eq!(it.length_seconds, Some(47));
        assert_eq!(it.view_counter, Some(1002));
        assert_eq!(it.comment_counter, Some(32));
        assert_eq!(it.mylist_counter, Some(8));
        assert_eq!(it.start_time.as_deref(), Some("2025-01-31T00:00:00+09:00"));
        assert_eq!(it.user_id, Some(34013689));
        assert_eq!(it.channel_id, None);
    }

    #[test]
    fn extract_series_items_from_nvapi_handles_missing_items() {
        assert!(extract_series_items_from_nvapi(&Value::Null).is_empty());
        let no_items = serde_json::json!({ "data": { "detail": { "title": "x" } } });
        assert!(extract_series_items_from_nvapi(&no_items).is_empty());
    }

    #[test]
    fn extracts_series_videos_from_the_server_response_meta() {
        let payload = serde_json::json!({
            "data": { "response": { "series": { "items": [
                { "video": { "id": "sm1", "title": "a & b", "owner": { "id": 5 } } },
                { "essential": { "contentId": "sm2", "userId": 6 } },
                { "video": { "title": "no id" } }
            ] } } }
        })
        .to_string();
        let escaped = payload.replace('&', "&amp;").replace('"', "&quot;");
        let html = format!("<meta name=\"server-response\" content=\"{escaped}\">");
        let items = extract_series_videos_from_html(&html);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].content_id, "sm1");
        assert_eq!(items[0].title, "a & b");
        assert_eq!(items[0].user_id, Some(5));
        assert_eq!(items[1].content_id, "sm2");
        assert_eq!(items[1].user_id, Some(6));
        assert!(extract_series_videos_from_html("<html></html>").is_empty());
    }

    #[test]
    fn series_titles_cannot_change_the_parsed_items() {
        let title = "a&#34;,&#34;id&#34;:&#34;sm666";
        let payload = serde_json::json!({
            "data": { "response": { "items": [{ "title": title, "id": "sm1" }] } }
        })
        .to_string();
        let escaped = payload.replace('&', "&amp;").replace('"', "&quot;");
        let html = format!("<meta name=\"server-response\" content=\"{escaped}\">");
        let items = extract_series_videos_from_html(&html);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].content_id, "sm1");
        assert_eq!(items[0].title, title);
    }

    #[test]
    fn pick_ytdlp_thumbnail_handles_string_and_array() {
        let s = serde_json::json!("https://nicovideo.cdn.nimg.jp/thumbnails/9/9");
        assert_eq!(
            pick_ytdlp_thumbnail(&s).as_deref(),
            Some("https://nicovideo.cdn.nimg.jp/thumbnails/9/9")
        );
        let arr = serde_json::json!([
            "https://img.cdn.nimg.jp/s/nicovideo/thumbnails/9/9.original/r640x360l?key=deadbeef",
            "https://nicovideo.cdn.nimg.jp/thumbnails/9/9.L",
            "https://nicovideo.cdn.nimg.jp/thumbnails/9/9.M",
            "https://nicovideo.cdn.nimg.jp/thumbnails/9/9"
        ]);
        assert_eq!(
            pick_ytdlp_thumbnail(&arr).as_deref(),
            Some("https://nicovideo.cdn.nimg.jp/thumbnails/9/9")
        );
        let only_signed = serde_json::json!(["https://x/a?key=1", "https://x/b?key=2"]);
        assert_eq!(
            pick_ytdlp_thumbnail(&only_signed).as_deref(),
            Some("https://x/b?key=2")
        );
        assert_eq!(pick_ytdlp_thumbnail(&serde_json::json!([])), None);
        assert_eq!(pick_ytdlp_thumbnail(&Value::Null), None);
    }

    #[test]
    fn parses_ytdlp_flat_playlist_lines() {
        let stdout = concat!(
            "{\"id\":\"sm1\",\"title\":\"a\",\"thumbnail\":\"https://t/1\",\"duration\":10}\n",
            "\n",
            "not json\n",
            "{\"title\":\"no id\"}\n",
            "{\"id\":\"sm2\",\"thumbnail_url\":\"https://t/2\"}\n"
        );
        let items = parse_ytdlp_flat_playlist(stdout);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].content_id, "sm1");
        assert_eq!(items[0].thumbnail_url.as_deref(), Some("https://t/1"));
        assert_eq!(items[0].length_seconds, Some(10));
        assert_eq!(items[1].title, "(無題)");
        assert_eq!(items[1].thumbnail_url.as_deref(), Some("https://t/2"));
    }

    #[test]
    fn series_summary_skips_nodes_without_an_id() {
        let node = serde_json::json!({
            "id": 12,
            "title": "s",
            "decoratedDescriptionHtml": "<b>d</b>",
            "thumbnail": { "url": "https://t/1" },
            "videoCount": 3
        });
        let summary = series_summary(&node).unwrap();
        assert_eq!(summary.id, "12");
        assert_eq!(summary.description.as_deref(), Some("<b>d</b>"));
        assert_eq!(summary.thumbnail_url.as_deref(), Some("https://t/1"));
        assert_eq!(summary.items_count, Some(3));
        assert!(series_summary(&serde_json::json!({ "title": "x" })).is_none());
    }
}
