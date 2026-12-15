pub mod mylists;
pub mod series;
pub mod user_videos;

use serde::Serialize;
use serde_json::Value;

use crate::error::{AppError, Result};
use crate::util::json::json_value_as_i64;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserVideoItem {
    pub content_id: String,
    pub title: String,
    pub thumbnail_url: Option<String>,
    pub length_seconds: Option<i64>,
    pub view_counter: Option<i64>,
    pub comment_counter: Option<i64>,
    pub mylist_counter: Option<i64>,
    pub start_time: Option<String>,
    pub user_id: Option<i64>,
    pub channel_id: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserVideosResponse {
    pub total_count: i64,
    pub items: Vec<UserVideoItem>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub debug_raw: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub series_title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub series_description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub series_thumbnail_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owner_name: Option<String>,
}

impl UserVideosResponse {
    fn new(total_count: i64, items: Vec<UserVideoItem>) -> Self {
        Self {
            total_count,
            items,
            debug_raw: None,
            series_title: None,
            series_description: None,
            series_thumbnail_url: None,
            owner_name: None,
        }
    }
}

fn build_user_video_item(
    v: &Value,
    content_id: String,
    user_id: Option<i64>,
    channel_id: Option<i64>,
) -> UserVideoItem {
    UserVideoItem {
        content_id,
        title: v["title"].as_str().unwrap_or("(無題)").to_string(),
        thumbnail_url: v["thumbnail"]["url"]
            .as_str()
            .or_else(|| v["thumbnail"]["listingUrl"].as_str())
            .or_else(|| v["thumbnailUrl"].as_str())
            .map(String::from),
        length_seconds: v["duration"]
            .as_i64()
            .or_else(|| v["lengthSeconds"].as_i64()),
        view_counter: v["count"]["view"]
            .as_i64()
            .or_else(|| v["viewCounter"].as_i64()),
        comment_counter: v["count"]["comment"]
            .as_i64()
            .or_else(|| v["commentCounter"].as_i64()),
        mylist_counter: v["count"]["mylist"]
            .as_i64()
            .or_else(|| v["mylistCounter"].as_i64()),
        start_time: v["registeredAt"]
            .as_str()
            .or_else(|| v["startTime"].as_str())
            .map(String::from),
        user_id,
        channel_id,
    }
}

fn is_channel_owner(v: &Value) -> bool {
    v["owner"]["ownerType"].as_str() == Some("channel")
        || v["owner"]["type"].as_str() == Some("channel")
}

fn owner_ids(v: &Value) -> (Option<i64>, Option<i64>) {
    let uid = json_value_as_i64(&v["owner"]["id"]).or_else(|| json_value_as_i64(&v["userId"]));
    let cid = if is_channel_owner(v) {
        json_value_as_i64(&v["owner"]["id"])
    } else {
        None
    };
    (uid, cid)
}

fn validate_sort_param(value: &str) -> Result<()> {
    if value.is_empty() || value.len() > 32 || !value.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err(AppError::Other(format!(
            "invalid sort parameter: {value:?}"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn builds_items_from_either_api_shape() {
        let nvapi = json!({
            "title": "a",
            "thumbnail": { "url": "https://t/1", "listingUrl": "https://t/2" },
            "duration": 10,
            "count": { "view": 1, "comment": 2, "mylist": 3 },
            "registeredAt": "2024-01-01T00:00:00+09:00"
        });
        let item = build_user_video_item(&nvapi, "sm1".into(), Some(1), None);
        assert_eq!(item.title, "a");
        assert_eq!(item.thumbnail_url.as_deref(), Some("https://t/1"));
        assert_eq!(item.length_seconds, Some(10));
        assert_eq!(
            (item.view_counter, item.comment_counter, item.mylist_counter),
            (Some(1), Some(2), Some(3))
        );
        assert_eq!(
            item.start_time.as_deref(),
            Some("2024-01-01T00:00:00+09:00")
        );

        let legacy = json!({
            "thumbnailUrl": "https://t/3",
            "lengthSeconds": 20,
            "viewCounter": 4,
            "commentCounter": 5,
            "mylistCounter": 6,
            "startTime": "2024-01-02"
        });
        let item = build_user_video_item(&legacy, "sm2".into(), None, Some(9));
        assert_eq!(item.title, "(無題)");
        assert_eq!(item.thumbnail_url.as_deref(), Some("https://t/3"));
        assert_eq!(item.length_seconds, Some(20));
        assert_eq!(
            (item.view_counter, item.comment_counter, item.mylist_counter),
            (Some(4), Some(5), Some(6))
        );
        assert_eq!(item.start_time.as_deref(), Some("2024-01-02"));
        assert_eq!((item.user_id, item.channel_id), (None, Some(9)));
    }

    #[test]
    fn owner_ids_reports_channel_owners_in_both_slots() {
        assert_eq!(
            owner_ids(&json!({ "owner": { "ownerType": "user", "id": "12" } })),
            (Some(12), None)
        );
        assert_eq!(
            owner_ids(&json!({ "owner": { "type": "channel", "id": 34 } })),
            (Some(34), Some(34))
        );
        assert_eq!(owner_ids(&json!({ "userId": "56" })), (Some(56), None));
        assert_eq!(owner_ids(&json!({})), (None, None));
    }

    #[test]
    fn sort_params_must_be_short_alphanumerics() {
        assert!(validate_sort_param("registeredAt").is_ok());
        assert!(validate_sort_param("desc").is_ok());
        assert!(validate_sort_param("").is_err());
        assert!(validate_sort_param("a&b=c").is_err());
        assert!(validate_sort_param(&"a".repeat(33)).is_err());
    }
}
