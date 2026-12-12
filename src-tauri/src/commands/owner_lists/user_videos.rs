use std::sync::Arc;

use reqwest::header;
use tauri::State;

use crate::api::auth::SessionStore;
use crate::api::channel::{channel_videos_url, parse_channel_videos_html};
use crate::api::nvapi;
use crate::error::{ApiError, AppError, Result};

use crate::commands::nv_http::{build_nv_client, nv_get_json};
use crate::commands::validate_owner_id;

use super::{
    build_user_video_item, owner_ids, validate_sort_param, UserVideoItem, UserVideosResponse,
};

const CHANNEL_BASE: &str = "https://ch.nicovideo.jp";

#[tauri::command]
pub async fn fetch_user_videos(
    owner_kind: String,
    owner_id: String,
    page: u32,
    page_size: u32,
    sort_key: String,
    sort_order: String,
    store: State<'_, Arc<SessionStore>>,
) -> Result<UserVideosResponse> {
    validate_owner_id(&owner_id)?;
    validate_sort_param(&sort_key)?;
    validate_sort_param(&sort_order)?;
    let client = build_nv_client()?;

    if owner_kind == "channel" {
        return fetch_channel_videos(
            &client,
            &owner_id,
            page,
            &sort_key,
            &sort_order,
            store.cookie_header(),
        )
        .await;
    }

    let url = format!(
        "https://nvapi.nicovideo.jp/v3/users/{}/videos?page={}&pageSize={}&sortKey={}&sortOrder={}&sensitiveContents=mask",
        owner_id, page, page_size, sort_key, sort_order
    );

    let (json, body) = nv_get_json(
        &client,
        &url,
        store.cookie_header(),
        "ユーザー動画 API エラー",
    )
    .await?;

    let preview: String = body.chars().take(500).collect();
    tracing::info!(%url, body = %preview, "user videos API response");

    let total_count = json["data"]["totalCount"]
        .as_i64()
        .or_else(|| json["meta"]["totalCount"].as_i64())
        .unwrap_or(0);

    let items_val = json["data"]["items"]
        .as_array()
        .or_else(|| json["data"]["videosList"]["items"].as_array())
        .or_else(|| json["data"]["videos"].as_array())
        .or_else(|| json["data"]["videoList"]["items"].as_array())
        .cloned()
        .unwrap_or_default();

    let mut items = Vec::with_capacity(items_val.len());
    for raw_item in items_val {
        let v = if raw_item["essential"].is_object() {
            &raw_item["essential"]
        } else {
            &raw_item
        };
        let id = v["id"]
            .as_str()
            .or_else(|| v["contentId"].as_str())
            .unwrap_or("")
            .to_string();
        if id.is_empty() {
            continue;
        }
        let (uid, cid) = owner_ids(v);
        items.push(build_user_video_item(v, id, uid, cid));
    }

    Ok(UserVideosResponse {
        debug_raw: Some(body.chars().take(2000).collect()),
        ..UserVideosResponse::new(total_count, items)
    })
}

async fn fetch_channel_videos(
    client: &reqwest::Client,
    channel_id: &str,
    page: u32,
    sort_key: &str,
    sort_order: &str,
    cookie: Option<String>,
) -> Result<UserVideosResponse> {
    let url = channel_videos_url(CHANNEL_BASE, channel_id, page, sort_key, sort_order);
    let req = client
        .get(&url)
        .header(header::ACCEPT, "text/html,application/xhtml+xml")
        .header(header::ACCEPT_LANGUAGE, "ja,en-US;q=0.9,en;q=0.8");
    let resp = nvapi::with_cookie(req, cookie)
        .send()
        .await
        .map_err(ApiError::from)?;
    let status = resp.status();
    let body = resp.text().await.map_err(ApiError::from)?;
    if !status.is_success() {
        return Err(AppError::Other(format!(
            "チャンネル動画一覧の取得に失敗しました ({status}): {url}"
        )));
    }

    let parsed = parse_channel_videos_html(&body);
    if parsed.items.is_empty() && parsed.total_count > 0 && page <= 1 {
        tracing::warn!(%url, total = parsed.total_count, "channel page listed no videos; the layout may have changed");
    }
    let numeric_id = channel_id.trim_start_matches("ch").parse::<i64>().ok();
    let items = parsed
        .items
        .into_iter()
        .map(|v| UserVideoItem {
            content_id: v.content_id,
            title: v.title,
            thumbnail_url: v.thumbnail_url,
            length_seconds: v.length_seconds,
            view_counter: v.view_counter,
            comment_counter: v.comment_counter,
            mylist_counter: v.mylist_counter,
            start_time: v.start_time,
            user_id: None,
            channel_id: numeric_id,
        })
        .collect();
    Ok(UserVideosResponse {
        owner_name: parsed.channel_name,
        ..UserVideosResponse::new(parsed.total_count, items)
    })
}
