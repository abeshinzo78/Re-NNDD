use reqwest::header;
use serde::Serialize;
use serde_json::Value;

use crate::api::nvapi;
use crate::error::{ApiError, AppError, Result};
use crate::util::json::json_value_as_id_string;

use super::nv_http::{build_nv_client, nv_get_json};

#[tauri::command]
pub async fn fetch_ranking_html(url: String) -> Result<String> {
    validate_ranking_url(&url)?;

    let client = nvapi::build_plain_http()?;

    let resp = client
        .get(&url)
        .header(header::ACCEPT, "text/html,application/xhtml+xml")
        .header(header::ACCEPT_LANGUAGE, "ja,en-US;q=0.9,en;q=0.8")
        .send()
        .await
        .map_err(ApiError::from)?;

    let status = resp.status();
    if !status.is_success() {
        return Err(AppError::Other(format!(
            "ランキングページ取得エラー ({status}): {url}"
        )));
    }

    let html = resp.text().await.map_err(ApiError::from)?;

    tracing::debug!(%url, size = html.len(), "ranking HTML fetched");
    Ok(html)
}

fn validate_ranking_url(url: &str) -> Result<()> {
    let parsed = url::Url::parse(url).map_err(|e| AppError::Other(format!("invalid url: {e}")))?;
    if parsed.scheme() != "https" {
        return Err(AppError::Other(format!(
            "ランキング取得は https のみ許可: {url}"
        )));
    }
    let host = parsed.host_str().unwrap_or("");
    if host != "www.nicovideo.jp" {
        return Err(AppError::Other(format!(
            "ランキング取得は nicovideo.jp のみ許可: {host}"
        )));
    }
    let path = parsed.path();
    if !path.starts_with("/ranking/") {
        return Err(AppError::Other(format!(
            "ランキング以外のパスは許可されません: {path}"
        )));
    }
    Ok(())
}

const SHORT_SEARCH_URL: &str = "https://nvapi.nicovideo.jp/v2/search/video";

const SHORT_SEARCH_WILDCARD: &str = "の";

#[derive(Debug, Clone, Serialize)]
pub struct ShortRankingCount {
    pub view: i64,
    pub comment: i64,
    pub mylist: i64,
    pub like: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShortRankingThumbnail {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub middle_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub large_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub listing_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub n_hd_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub short_url: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShortRankingOwner {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owner_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon_url: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShortRankingItem {
    pub id: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub registered_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub short_description: Option<String>,
    pub count: ShortRankingCount,
    pub thumbnail: ShortRankingThumbnail,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owner: Option<ShortRankingOwner>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShortRankingResponse {
    pub items: Vec<ShortRankingItem>,
    pub total_count: i64,
    pub has_next: bool,
}

fn validate_short_sort(sort_key: &str) -> Result<&'static str> {
    match sort_key {
        "hot" => Ok("none"),
        "viewCount" | "registeredAt" | "commentCount" | "mylistCount" | "likeCount" => Ok("desc"),
        other => Err(AppError::Other(format!(
            "invalid sort_key for shorts: {other}"
        ))),
    }
}

const SHORT_GENRES: &[&str] = &[
    "anime",
    "game",
    "music_sound",
    "entertainment",
    "dance",
    "commentary_lecture",
    "cooking",
    "nature",
    "vehicle",
    "radio",
    "sports",
    "animal",
    "other",
];

fn validate_short_genre(genre: &str) -> Result<()> {
    if SHORT_GENRES.contains(&genre) {
        Ok(())
    } else {
        Err(AppError::Other(format!(
            "invalid genre for shorts: {genre}"
        )))
    }
}

#[tauri::command]
pub async fn search_short_ranking(
    sort_key: Option<String>,
    genre: Option<String>,
    page: Option<u32>,
    page_size: Option<u32>,
) -> Result<ShortRankingResponse> {
    let sort_key = sort_key.as_deref().unwrap_or("hot");
    let sort_order = validate_short_sort(sort_key)?;
    if let Some(g) = genre.as_deref() {
        validate_short_genre(g)?;
    }
    let page = page.unwrap_or(1).max(1);
    let page_size = page_size.unwrap_or(50).clamp(1, 100);

    let mut url = url::Url::parse(SHORT_SEARCH_URL).map_err(|e| AppError::Other(e.to_string()))?;
    {
        let mut q = url.query_pairs_mut();
        q.append_pair("selectContentType", "short");
        q.append_pair("sortKey", sort_key);
        q.append_pair("sortOrder", sort_order);
        q.append_pair("keyword", SHORT_SEARCH_WILDCARD);
        if let Some(g) = genre.as_deref() {
            q.append_pair("genres", g);
        }
        q.append_pair("pageSize", &page_size.to_string());
        q.append_pair("page", &page.to_string());
    }

    let client = build_nv_client()?;
    let (json, _body) =
        nv_get_json(&client, url.as_str(), None, "short ranking fetch failed").await?;

    let data = &json["data"];
    let total_count = data["totalCount"].as_i64().unwrap_or(0);
    let has_next = data["hasNext"].as_bool().unwrap_or(false);
    let items: Vec<ShortRankingItem> = data["items"]
        .as_array()
        .map(|raw_items| {
            raw_items
                .iter()
                .filter_map(parse_short_ranking_item)
                .collect()
        })
        .unwrap_or_default();

    tracing::debug!(
        ?sort_key,
        ?genre,
        page,
        page_size,
        total_count,
        items = items.len(),
        "short ranking fetched"
    );

    Ok(ShortRankingResponse {
        items,
        total_count,
        has_next,
    })
}

fn str_at(v: &Value, pointer: &str) -> Option<String> {
    v.pointer(pointer).and_then(Value::as_str).map(String::from)
}

fn count_at(v: &Value, pointer: &str) -> i64 {
    v.pointer(pointer).and_then(Value::as_i64).unwrap_or(0)
}

fn parse_short_ranking_item(v: &Value) -> Option<ShortRankingItem> {
    let id = v.get("id")?.as_str()?.to_string();
    if id.is_empty() {
        return None;
    }

    let owner = v
        .get("owner")
        .filter(|o| !o.is_null())
        .map(|o| ShortRankingOwner {
            owner_type: str_at(o, "/ownerType"),
            id: o.get("id").and_then(json_value_as_id_string),
            name: str_at(o, "/name"),
            icon_url: str_at(o, "/iconUrl"),
        });

    Some(ShortRankingItem {
        id,
        title: str_at(v, "/title").unwrap_or_else(|| "(無題)".to_string()),
        content_type: str_at(v, "/contentType"),
        registered_at: str_at(v, "/registeredAt"),
        duration: v.get("duration").and_then(Value::as_i64),
        short_description: str_at(v, "/shortDescription"),
        count: ShortRankingCount {
            view: count_at(v, "/count/view"),
            comment: count_at(v, "/count/comment"),
            mylist: count_at(v, "/count/mylist"),
            like: count_at(v, "/count/like"),
        },
        thumbnail: ShortRankingThumbnail {
            url: str_at(v, "/thumbnail/url"),
            middle_url: str_at(v, "/thumbnail/middleUrl"),
            large_url: str_at(v, "/thumbnail/largeUrl"),
            listing_url: str_at(v, "/thumbnail/listingUrl"),
            n_hd_url: str_at(v, "/thumbnail/nHdUrl"),
            short_url: str_at(v, "/thumbnail/shortUrl"),
        },
        owner,
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn ranking_urls_are_limited_to_the_ranking_pages() {
        assert!(validate_ranking_url("https://www.nicovideo.jp/ranking/genre/all").is_ok());
        assert!(validate_ranking_url("https://www.nicovideo.jp/watch/sm9").is_err());
        assert!(validate_ranking_url("http://www.nicovideo.jp/ranking/genre/all").is_err());
        assert!(validate_ranking_url("https://evil.example/ranking/x").is_err());
        assert!(validate_ranking_url("not a url").is_err());
    }

    #[test]
    fn validate_short_sort_maps_known_keys() {
        assert_eq!(validate_short_sort("hot").unwrap(), "none");
        assert_eq!(validate_short_sort("viewCount").unwrap(), "desc");
        assert_eq!(validate_short_sort("registeredAt").unwrap(), "desc");
        assert_eq!(validate_short_sort("commentCount").unwrap(), "desc");
        assert_eq!(validate_short_sort("mylistCount").unwrap(), "desc");
        assert_eq!(validate_short_sort("likeCount").unwrap(), "desc");
    }

    #[test]
    fn validate_short_sort_rejects_unknown() {
        assert!(validate_short_sort("popularity").is_err());
        assert!(validate_short_sort("").is_err());
        assert!(validate_short_sort("HOT").is_err());
    }

    #[test]
    fn validate_short_genre_accepts_supported() {
        for g in SHORT_GENRES {
            assert!(validate_short_genre(g).is_ok(), "genre `{g}` should be ok");
        }
    }

    #[test]
    fn validate_short_genre_rejects_unsupported() {
        for bad in &["vocaloid", "voicesynth", "sing", "play", "travel", "music"] {
            assert!(
                validate_short_genre(bad).is_err(),
                "genre `{bad}` should be rejected"
            );
        }
        assert!(validate_short_genre("").is_err());
        assert!(validate_short_genre("all").is_err());
    }

    #[test]
    fn parse_short_ranking_item_handles_minimal_object() {
        let v = serde_json::json!({
            "id": "ss12345",
            "title": "テスト",
        });
        let item = parse_short_ranking_item(&v).expect("should parse");
        assert_eq!(item.id, "ss12345");
        assert_eq!(item.title, "テスト");
        assert_eq!(item.count.view, 0);
        assert!(item.owner.is_none());
    }

    #[test]
    fn parse_short_ranking_item_handles_full_object() {
        let v = serde_json::json!({
            "id": "ss46342592",
            "contentType": "short",
            "title": "サンプル",
            "registeredAt": "2026-05-22T21:00:00+09:00",
            "duration": 17,
            "shortDescription": "desc",
            "count": {"view": 100, "comment": 5, "mylist": 2, "like": 7},
            "thumbnail": {
                "url": "https://example.test/thumb.jpg",
                "listingUrl": "https://example.test/thumb_l.jpg"
            },
            "owner": {
                "ownerType": "user",
                "id": "12345",
                "name": "投稿者",
                "iconUrl": "https://example.test/icon.jpg"
            }
        });
        let item = parse_short_ranking_item(&v).expect("should parse");
        assert_eq!(item.id, "ss46342592");
        assert_eq!(item.content_type.as_deref(), Some("short"));
        assert_eq!(item.duration, Some(17));
        assert_eq!(item.count.view, 100);
        assert_eq!(item.count.like, 7);
        assert_eq!(
            item.thumbnail.url.as_deref(),
            Some("https://example.test/thumb.jpg")
        );
        let owner = item.owner.expect("owner present");
        assert_eq!(owner.id.as_deref(), Some("12345"));
        assert_eq!(owner.name.as_deref(), Some("投稿者"));
    }

    #[test]
    fn parse_short_ranking_item_handles_numeric_owner_id() {
        let v = serde_json::json!({
            "id": "ss1",
            "title": "x",
            "owner": {"id": 42, "name": "ｎ"}
        });
        let item = parse_short_ranking_item(&v).expect("should parse");
        assert_eq!(
            item.owner.as_ref().and_then(|o| o.id.as_deref()),
            Some("42")
        );
    }

    #[test]
    fn parse_short_ranking_item_rejects_missing_id() {
        let v = serde_json::json!({"title": "no id"});
        assert!(parse_short_ranking_item(&v).is_none());
    }
}
