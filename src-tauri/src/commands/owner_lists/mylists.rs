use std::sync::Arc;

use serde::Serialize;
use serde_json::Value;
use tauri::State;

use crate::api::account::{self, AccountState};
use crate::api::auth::SessionStore;
use crate::api::video::normalize_owner_id;
use crate::commands::nv_http::{build_nv_client, nv_fetch_paged_list, nv_get_json, nv_get_raw};
use crate::commands::validate_owner_id;
use crate::error::{ApiError, AppError, Result};
use crate::util::json::{json_value_as_i64, json_value_as_id_string};

use super::{build_user_video_item, is_channel_owner, UserVideoItem, UserVideosResponse};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserMylistSummary {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub thumbnail_url: Option<String>,
    pub items_count: Option<i64>,
    pub is_public: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserMylistsResponse {
    pub items: Vec<UserMylistSummary>,
    pub total_count: i64,
}

const MYLISTS_ERROR_LABEL: &str = "マイリスト一覧 API エラー";
const MYLIST_VIDEOS_ERROR_LABEL: &str = "マイリスト動画 API エラー";

#[tauri::command]
pub async fn fetch_user_mylists(
    owner_id: String,
    store: State<'_, Arc<SessionStore>>,
) -> Result<UserMylistsResponse> {
    validate_owner_id(&owner_id)?;

    let client = build_nv_client()?;
    let is_own_page = store.is_set()
        && matches!(
            account::fetch_account_state(&store).await,
            AccountState::Valid { account } if account.id == owner_id
        );
    let (items_val, total_count) = if is_own_page {
        fetch_own_mylists(&client, &store).await?
    } else {
        let url =
            format!("https://nvapi.nicovideo.jp/v1/users/{owner_id}/mylists?page=1&pageSize=50");
        nv_fetch_paged_list(
            &client,
            &url,
            store.cookie_header(),
            MYLISTS_ERROR_LABEL,
            "mylists",
        )
        .await?
    };

    let items = items_val.iter().filter_map(mylist_summary).collect();
    Ok(UserMylistsResponse { items, total_count })
}

async fn fetch_own_mylists(
    client: &reqwest::Client,
    store: &SessionStore,
) -> Result<(Vec<Value>, i64)> {
    const MAX_PAGES: u32 = 20;
    let mut all = Vec::new();
    let mut total = 0;
    for page in 1..=MAX_PAGES {
        let url = format!("https://nvapi.nicovideo.jp/v1/users/me/mylists?page={page}&pageSize=50");
        let (json, _) =
            nv_get_json(client, &url, store.cookie_header(), MYLISTS_ERROR_LABEL).await?;
        total = json["data"]["totalCount"].as_i64().unwrap_or(total);
        let batch = json["data"]["mylists"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let done = batch.is_empty() || !json["data"]["hasNext"].as_bool().unwrap_or(false);
        all.extend(batch);
        if done {
            break;
        }
    }
    Ok((all, total))
}

fn mylist_summary(node: &Value) -> Option<UserMylistSummary> {
    let id = json_value_as_id_string(&node["id"]).unwrap_or_default();
    if id.is_empty() {
        return None;
    }
    Some(UserMylistSummary {
        id,
        name: node["name"].as_str().unwrap_or("(無題)").to_string(),
        description: node["description"].as_str().map(String::from),
        thumbnail_url: node["thumbnailUrl"]
            .as_str()
            .or_else(|| node["thumbnail"]["url"].as_str())
            .map(String::from),
        items_count: node["itemsCount"]
            .as_i64()
            .or_else(|| node["totalItemCount"].as_i64()),
        is_public: node["isPublic"].as_bool().unwrap_or(true),
    })
}

#[tauri::command]
pub async fn fetch_mylist_videos(
    mylist_id: String,
    page: u32,
    page_size: u32,
    store: State<'_, Arc<SessionStore>>,
) -> Result<UserVideosResponse> {
    validate_owner_id(&mylist_id)?;
    let page = page.max(1);
    let page_size = page_size.clamp(1, 100);
    let client = build_nv_client()?;
    let url = format!(
        "https://nvapi.nicovideo.jp/v2/mylists/{mylist_id}?pageSize={page_size}&page={page}"
    );
    let cookie = store.cookie_header();
    let (status, body) = nv_get_raw(&client, &url, cookie.clone()).await?;
    let (json, body) = if status == reqwest::StatusCode::FORBIDDEN && store.is_set() {
        tracing::info!(%mylist_id, "public mylist route refused; trying the owner route");
        let me_url = format!(
            "https://nvapi.nicovideo.jp/v1/users/me/mylists/{mylist_id}?pageSize={page_size}&page={page}"
        );
        nv_get_json(&client, &me_url, cookie, MYLIST_VIDEOS_ERROR_LABEL).await?
    } else if !status.is_success() {
        let preview: String = body.chars().take(200).collect();
        tracing::warn!(%url, %status, body = %preview, "{MYLIST_VIDEOS_ERROR_LABEL}");
        let hint = if status == reqwest::StatusCode::FORBIDDEN {
            " (非公開のマイリストの可能性があります)"
        } else {
            ""
        };
        return Err(AppError::Other(format!(
            "{MYLIST_VIDEOS_ERROR_LABEL} ({status}){hint}: {preview}"
        )));
    } else {
        let json: Value = serde_json::from_str(&body).map_err(ApiError::from)?;
        (json, body)
    };

    let preview: String = body.chars().take(500).collect();
    tracing::info!(%url, body = %preview, "mylist videos API response");

    let mylist = &json["data"]["mylist"];
    let total_count = mylist["totalItemCount"]
        .as_i64()
        .or_else(|| json["data"]["totalCount"].as_i64())
        .unwrap_or(0);

    let items = mylist["items"]
        .as_array()
        .map(|raw_items| raw_items.iter().filter_map(mylist_video_item).collect())
        .unwrap_or_default();

    Ok(UserVideosResponse::new(total_count, items))
}

fn mylist_video_item(raw_item: &Value) -> Option<UserVideoItem> {
    let v = &raw_item["video"];
    let id = json_value_as_id_string(&v["id"])
        .or_else(|| v["contentId"].as_str().map(String::from))
        .unwrap_or_default();
    if id.is_empty() {
        return None;
    }
    let owner_id = v["owner"]["id"]
        .as_str()
        .map(|s| normalize_owner_id("channel", s))
        .and_then(|s| s.parse::<i64>().ok())
        .or_else(|| json_value_as_i64(&v["owner"]["id"]));
    let (uid, cid) = if is_channel_owner(v) {
        (None, owner_id)
    } else {
        (owner_id.or_else(|| json_value_as_i64(&v["userId"])), None)
    };
    Some(build_user_video_item(v, id, uid, cid))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn mylist_video_items_split_user_and_channel_owners() {
        let user =
            json!({ "video": { "id": "sm1", "owner": { "ownerType": "user", "id": "12" } } });
        let item = mylist_video_item(&user).unwrap();
        assert_eq!((item.user_id, item.channel_id), (Some(12), None));

        let channel =
            json!({ "video": { "id": "so1", "owner": { "ownerType": "channel", "id": "ch34" } } });
        let item = mylist_video_item(&channel).unwrap();
        assert_eq!((item.user_id, item.channel_id), (None, Some(34)));

        let fallback = json!({ "video": { "contentId": "sm2", "userId": 56 } });
        let item = mylist_video_item(&fallback).unwrap();
        assert_eq!(item.content_id, "sm2");
        assert_eq!((item.user_id, item.channel_id), (Some(56), None));

        assert!(mylist_video_item(&json!({ "video": {} })).is_none());
    }

    #[test]
    fn mylist_summary_defaults() {
        let node = json!({ "id": 7, "totalItemCount": 3, "thumbnail": { "url": "https://t" } });
        let summary = mylist_summary(&node).unwrap();
        assert_eq!(summary.id, "7");
        assert_eq!(summary.name, "(無題)");
        assert_eq!(summary.items_count, Some(3));
        assert_eq!(summary.thumbnail_url.as_deref(), Some("https://t"));
        assert!(summary.is_public);
        assert!(mylist_summary(&json!({ "name": "x" })).is_none());
    }
}
