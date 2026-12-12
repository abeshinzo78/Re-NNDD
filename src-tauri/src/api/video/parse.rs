use serde_json::Value;

use crate::error::ApiError;
use crate::util::html::{decode_html_entities, html_unescape};
use crate::util::json::{bool_at, json_value_as_i64, json_value_as_id_string, non_empty_str};
use crate::util::static_regex;

use super::{
    DomandSetup, HlsAccessRights, InitialPlayback, MediaTrack, NvCommentSetup, SeriesInfo,
    SeriesVideoRef, VideoTag, WatchAccess, WatchGenre, WatchLazyData, WatchOwner, WatchPageData,
    WatchVideoMeta, WatchViewer,
};

static_regex!(
    meta_regex,
    r#"<meta name="server-response" content="([^"]*)""#
);

pub fn server_response_meta(html: &str) -> Option<&str> {
    meta_regex()
        .captures(html)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str())
}

static_regex!(
    meta_name_first_regex,
    r#"(?i)<meta\s+name=["']server-response["']\s+content=(?:"([^"]*)"|'([^']*)')"#
);
static_regex!(
    meta_content_first_regex,
    r#"(?i)<meta\s+content=(?:"([^"]*)"|'([^']*)')\s+name=["']server-response["']"#
);

fn server_response_candidates(html: &str) -> Vec<String> {
    let mut candidates: Vec<String> = Vec::new();
    let mut push = |json: String| {
        if !json.is_empty() && !candidates.contains(&json) {
            candidates.push(json);
        }
    };
    for re in [meta_name_first_regex(), meta_content_first_regex()] {
        if let Some(raw) = re
            .captures(html)
            .and_then(|c| c.get(1).or_else(|| c.get(2)))
        {
            push(decode_html_entities(raw.as_str()));
        }
    }
    if let Some(raw) = server_response_meta(html) {
        push(html_unescape(raw));
    }
    candidates
}

pub fn server_response_value(html: &str) -> Option<Value> {
    server_response_candidates(html)
        .iter()
        .find_map(|json| serde_json::from_str(json).ok())
}

pub fn parse_watch_html(html: &str) -> Result<WatchPageData, ApiError> {
    let mut last_error =
        ApiError::ResponseShape("watch page missing <meta name=\"server-response\">".into());
    for json in server_response_candidates(html) {
        let parsed = serde_json::from_str::<Value>(&json)
            .map_err(|e| ApiError::ResponseShape(format!("server-response JSON parse failed: {e}")))
            .and_then(|value| project_server_response(&value));
        match parsed {
            Ok(data) => return Ok(data),
            Err(e) => last_error = e,
        }
    }
    Err(last_error)
}

fn project_server_response(value: &Value) -> Result<WatchPageData, ApiError> {
    if let Some(v4) = value.pointer("/data/response/$watchV4/data") {
        return project_watch_v4(v4);
    }
    project_watch_data(value)
}

fn parse_json_body(bytes: &[u8], label: &str) -> Result<Value, ApiError> {
    serde_json::from_slice(bytes)
        .map_err(|e| ApiError::ResponseShape(format!("{label} JSON parse failed: {e}")))
}

fn data_object<'a>(root: &'a Value, label: &str) -> Result<&'a Value, ApiError> {
    root.get("data")
        .filter(|d| d.is_object())
        .ok_or_else(|| ApiError::ResponseShape(format!("{label} response has no data")))
}

pub fn parse_watch_v4_response(bytes: &[u8]) -> Result<WatchPageData, ApiError> {
    let root = parse_json_body(bytes, "watch v4")?;
    project_watch_v4(data_object(&root, "watch v4")?)
}

pub fn parse_watch_lazy_response(bytes: &[u8]) -> Result<WatchLazyData, ApiError> {
    let root = parse_json_body(bytes, "watch lazy")?;
    let data = data_object(&root, "watch lazy")?;
    Ok(WatchLazyData {
        owner: data.get("owner").and_then(parse_lazy_owner),
        series: data.get("series").and_then(parse_lazy_series),
    })
}

pub fn normalize_owner_id(kind: &str, raw: &str) -> String {
    let raw = raw.trim();
    if kind == "channel" {
        if let Some(rest) = raw.strip_prefix("ch") {
            if !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()) {
                return rest.to_string();
            }
        }
    }
    raw.to_string()
}

fn required_video_str(video_node: &Value, key: &str) -> Result<String, ApiError> {
    video_node
        .get(key)
        .and_then(Value::as_str)
        .map(String::from)
        .ok_or_else(|| ApiError::ResponseShape(format!("video.{key} missing")))
}

fn required_video_duration(video_node: &Value) -> Result<i64, ApiError> {
    video_node
        .get("duration")
        .and_then(Value::as_i64)
        .ok_or_else(|| ApiError::ResponseShape("video.duration missing".into()))
}

fn video_description(video_node: &Value) -> String {
    video_node
        .get("description")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

fn i64_at(node: &Value, pointer: &str) -> Option<i64> {
    node.pointer(pointer).and_then(Value::as_i64)
}

fn str_value(node: Option<&Value>) -> Option<String> {
    node.and_then(Value::as_str).map(String::from)
}

fn parse_viewer(node: Option<&Value>) -> Option<WatchViewer> {
    node.filter(|v| v.is_object()).map(|v| WatchViewer {
        is_premium: v.get("isPremium").and_then(Value::as_bool).unwrap_or(false),
    })
}

fn project_watch_v4(data: &Value) -> Result<WatchPageData, ApiError> {
    let video_node = data
        .get("video")
        .filter(|v| v.is_object())
        .ok_or_else(|| ApiError::ResponseShape("watch v4 data has no video".into()))?;

    let thumbnail_url = ["normal", "large", "middle", "short", "player", "ogp"]
        .iter()
        .find_map(|key| non_empty_str(video_node.pointer(&format!("/thumbnail/{key}"))));

    let video = WatchVideoMeta {
        id: required_video_str(video_node, "id")?,
        title: required_video_str(video_node, "title")?,
        description: video_description(video_node),
        duration: required_video_duration(video_node)?,
        thumbnail_url,
        registered_at: non_empty_str(video_node.get("registeredAt")),
        is_deleted: bool_at(video_node, "/permission/isDeleted"),
        view_count: i64_at(video_node, "/count/view"),
        comment_count: i64_at(video_node, "/count/comment"),
        mylist_count: i64_at(video_node, "/count/mylist"),
        like_count: i64_at(video_node, "/count/like"),
        tags: parse_tags(data.pointer("/tags/items")),
        content_type: non_empty_str(video_node.get("contentType")),
    };

    let media = data.get("media").filter(|m| m.is_object());
    let domand = media.and_then(|m| {
        let access_right_key = m.get("accessRightKey")?.as_str()?.to_string();
        Some(DomandSetup {
            access_right_key,
            videos: parse_tracks(m.pointer("/contents/videos")),
            audios: parse_tracks(m.pointer("/contents/audios")),
        })
    });
    let preissued_hls = media
        .and_then(|m| m.get("hls"))
        .filter(|h| h.is_object())
        .and_then(|h| {
            Some(HlsAccessRights {
                content_url: non_empty_str(h.get("url"))?,
                create_time: non_empty_str(h.get("createdAt")),
                expire_time: non_empty_str(h.get("expiredAt")),
            })
        });

    let viewer = parse_viewer(data.get("viewer"));
    let video_id = video.id.clone();

    Ok(WatchPageData {
        video,
        owner: data
            .pointer("/metadata/jsonLd/owner")
            .and_then(parse_json_ld_owner),
        domand,
        nv_comment: data
            .pointer("/comment/nvComment")
            .and_then(|node| parse_nv_comment(node, &video_id)),
        watch_track_id: non_empty_str(data.pointer("/client/watchTrackId")),
        series: None,
        is_guest: viewer.is_none(),
        preissued_hls,
        lazy_key: non_empty_str(data.pointer("/lazy/authKey")),
        genre: data.get("genre").and_then(parse_genre),
        ok_reason: non_empty_str(data.get("okReason")),
        viewer,
        access: WatchAccess {
            is_authentication_required: bool_at(video_node, "/permission/isAuthenticationRequired"),
            is_ppv: bool_at(data, "/payment/ppv/isEnabled"),
            is_admission: bool_at(data, "/payment/admission/isEnabled"),
            is_premium_only: bool_at(data, "/payment/premium/isEnabled"),
        },
        is_storyboard_available: media.is_some_and(|m| bool_at(m, "/isStoryboardAvailable")),
        initial_playback: parse_initial_playback(data.pointer("/player/initialPlayback")),
    })
}

fn parse_initial_playback(node: Option<&Value>) -> Option<InitialPlayback> {
    let node = node.filter(|n| n.is_object())?;
    Some(InitialPlayback {
        kind: non_empty_str(node.get("type"))?,
        position_sec: node
            .get("positionSec")
            .and_then(Value::as_f64)
            .filter(|s| s.is_finite() && *s >= 0.0),
    })
}

fn project_watch_data(root: &Value) -> Result<WatchPageData, ApiError> {
    let response = root
        .pointer("/data/response")
        .ok_or_else(|| ApiError::ResponseShape("missing /data/response".into()))?;

    let video_node = response
        .get("video")
        .ok_or_else(|| ApiError::ResponseShape("missing /data/response/video".into()))?;

    let video = WatchVideoMeta {
        id: required_video_str(video_node, "id")?,
        title: required_video_str(video_node, "title")?,
        description: video_description(video_node),
        duration: required_video_duration(video_node)?,
        thumbnail_url: str_value(video_node.pointer("/thumbnail/url"))
            .or_else(|| str_value(video_node.pointer("/thumbnail/largeUrl"))),
        registered_at: str_value(video_node.get("registeredAt")),
        is_deleted: video_node
            .get("isDeleted")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        view_count: i64_at(video_node, "/count/view"),
        comment_count: i64_at(video_node, "/count/comment"),
        mylist_count: i64_at(video_node, "/count/mylist"),
        like_count: i64_at(video_node, "/count/like"),
        tags: parse_tags(response.pointer("/tag/items")),
        content_type: str_value(video_node.get("contentType")),
    };

    let owner = response
        .get("owner")
        .and_then(parse_owner)
        .or_else(|| response.get("channel").and_then(parse_v3_channel_owner));
    let domand = response.pointer("/media/domand").and_then(parse_domand);
    let nv_comment = response
        .pointer("/comment/nvComment")
        .and_then(|node| parse_nv_comment(node, &video.id));
    let watch_track_id = str_value(response.pointer("/client/watchTrackId"));

    let series = response.get("series").and_then(|s| {
        Some(SeriesInfo {
            id: s.get("id")?.as_i64()?,
            title: s.get("title")?.as_str()?.to_string(),
            description: str_value(s.get("description")),
            thumbnail_url: str_value(s.pointer("/thumbnail/url"))
                .or_else(|| str_value(s.get("thumbnailUrl"))),
            items_count: s.get("itemsCount").and_then(Value::as_i64),
            is_listed: s.get("isListed").and_then(Value::as_bool).unwrap_or(true),
            prev_video: None,
            next_video: None,
            first_video: None,
        })
    });

    let viewer = parse_viewer(response.get("viewer"));

    Ok(WatchPageData {
        video,
        owner,
        domand,
        nv_comment,
        watch_track_id,
        series,
        is_guest: viewer.is_none(),
        preissued_hls: None,
        lazy_key: None,
        genre: response.get("genre").and_then(parse_genre),
        ok_reason: non_empty_str(response.get("okReason")),
        viewer,
        access: WatchAccess {
            is_authentication_required: bool_at(video_node, "/isAuthenticationRequired"),
            is_ppv: bool_at(response, "/payment/video/isPpv"),
            is_admission: bool_at(response, "/payment/video/isAdmission"),
            is_premium_only: bool_at(response, "/payment/video/isPremium"),
        },
        is_storyboard_available: bool_at(response, "/media/domand/isStoryboardAvailable"),
        initial_playback: parse_initial_playback(response.pointer("/player/initialPlayback")),
    })
}

fn parse_json_array<T>(
    value: Option<&Value>,
    parse_item: impl FnMut(&Value) -> Option<T>,
) -> Vec<T> {
    let Some(arr) = value.and_then(Value::as_array) else {
        return Vec::new();
    };
    arr.iter().filter_map(parse_item).collect()
}

fn parse_tags(value: Option<&Value>) -> Vec<VideoTag> {
    parse_json_array(value, |node| {
        Some(VideoTag {
            name: node.get("name")?.as_str()?.to_string(),
            is_locked: node
                .get("isLocked")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            is_category: node
                .get("isCategory")
                .and_then(Value::as_bool)
                .unwrap_or(false),
        })
    })
}

fn parse_genre(node: &Value) -> Option<WatchGenre> {
    if !node.is_object() || bool_at(node, "/isNotSet") {
        return None;
    }
    let key = non_empty_str(node.get("key"))?;
    if key == "none" {
        return None;
    }
    Some(WatchGenre {
        label: non_empty_str(node.get("label")).unwrap_or_else(|| key.clone()),
        key,
    })
}

fn parse_owner(node: &Value) -> Option<WatchOwner> {
    if node.is_null() {
        return None;
    }
    let kind = node
        .get("ownerType")
        .and_then(Value::as_str)
        .unwrap_or("user")
        .to_string();
    Some(WatchOwner {
        id: node
            .get("id")
            .and_then(json_value_as_id_string)
            .map(|id| normalize_owner_id(&kind, &id)),
        kind,
        nickname: node
            .get("nickname")
            .and_then(Value::as_str)
            .map(String::from),
        icon_url: node
            .get("iconUrl")
            .and_then(Value::as_str)
            .map(String::from),
    })
}

fn parse_v3_channel_owner(node: &Value) -> Option<WatchOwner> {
    let raw_id = node.get("id").and_then(json_value_as_id_string)?;
    Some(WatchOwner {
        kind: "channel".into(),
        id: Some(normalize_owner_id("channel", &raw_id)),
        nickname: non_empty_str(node.get("name")),
        icon_url: non_empty_str(node.pointer("/thumbnail/url")),
    })
}

fn parse_json_ld_owner(node: &Value) -> Option<WatchOwner> {
    if !node.is_object() {
        return None;
    }
    let kind = non_empty_str(node.get("type")).unwrap_or_else(|| "user".into());
    Some(WatchOwner {
        id: node
            .get("id")
            .and_then(json_value_as_id_string)
            .map(|id| normalize_owner_id(&kind, &id)),
        nickname: non_empty_str(node.get("name")),
        icon_url: non_empty_str(node.get("iconUrl")),
        kind,
    })
}

fn parse_lazy_owner(node: &Value) -> Option<WatchOwner> {
    if !node.is_object() {
        return None;
    }
    let kind = non_empty_str(node.get("type")).unwrap_or_else(|| "user".into());
    let nickname = non_empty_str(node.get("nickname")).or_else(|| non_empty_str(node.get("name")));
    let icon_url = non_empty_str(node.pointer("/icon/url"))
        .or_else(|| non_empty_str(node.pointer("/thumbnail/url")))
        .or_else(|| non_empty_str(node.get("iconUrl")));
    Some(WatchOwner {
        id: node
            .get("id")
            .and_then(json_value_as_id_string)
            .map(|id| normalize_owner_id(&kind, &id)),
        kind,
        nickname,
        icon_url,
    })
}

fn parse_series_video_ref(node: Option<&Value>) -> Option<SeriesVideoRef> {
    let node = node.filter(|n| n.is_object())?;
    Some(SeriesVideoRef {
        id: node.get("id").and_then(json_value_as_id_string)?,
        title: node
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        thumbnail_url: ["url", "listingUrl", "middleUrl"]
            .iter()
            .find_map(|key| non_empty_str(node.pointer(&format!("/thumbnail/{key}")))),
    })
}

fn parse_lazy_series(node: &Value) -> Option<SeriesInfo> {
    if !node.is_object() {
        return None;
    }
    Some(SeriesInfo {
        id: node.get("id").and_then(json_value_as_i64)?,
        title: node.get("title").and_then(Value::as_str)?.to_string(),
        description: non_empty_str(node.get("description")),
        thumbnail_url: non_empty_str(node.get("thumbnailUrl")),
        items_count: node.get("itemsCount").and_then(Value::as_i64),
        is_listed: node
            .get("isListed")
            .and_then(Value::as_bool)
            .unwrap_or(true),
        prev_video: parse_series_video_ref(node.pointer("/video/prev")),
        next_video: parse_series_video_ref(node.pointer("/video/next")),
        first_video: parse_series_video_ref(node.pointer("/video/first")),
    })
}

fn parse_domand(node: &Value) -> Option<DomandSetup> {
    let access_right_key = node.get("accessRightKey")?.as_str()?.to_string();
    let videos = parse_tracks(node.get("videos"));
    let audios = parse_tracks(node.get("audios"));
    Some(DomandSetup {
        access_right_key,
        videos,
        audios,
    })
}

fn parse_tracks(value: Option<&Value>) -> Vec<MediaTrack> {
    parse_json_array(value, |node| {
        Some(MediaTrack {
            id: node.get("id")?.as_str()?.to_string(),
            is_available: node
                .get("isAvailable")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            label: node.get("label").and_then(Value::as_str).map(String::from),
            bit_rate: node.get("bitRate").and_then(Value::as_i64),
            width: node.get("width").and_then(Value::as_i64),
            height: node.get("height").and_then(Value::as_i64),
            quality_level: node.get("qualityLevel").and_then(Value::as_i64),
        })
    })
}

fn parse_nv_comment(node: &Value, video_id: &str) -> Option<NvCommentSetup> {
    Some(NvCommentSetup {
        server: node.get("server")?.as_str()?.to_string(),
        thread_key: node.get("threadKey")?.as_str()?.to_string(),
        params: node.get("params").cloned().unwrap_or(Value::Null),
        video_id: Some(video_id.to_string()).filter(|id| !id.is_empty()),
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;
    use crate::api::video::fixtures::{
        build_fixture, LAZY_CHANNEL, LAZY_USER_SERIES, V4_API_CHANNEL, V4_API_SERIES, V4_PAGE_SM9,
    };
    use crate::api::video::quality_candidates;

    fn embed_server_response(json: &Value, content_first: bool, single_quote: bool) -> String {
        let escaped = json
            .to_string()
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        let (quote, escaped) = if single_quote {
            ('\'', escaped.replace('\'', "&#39;"))
        } else {
            ('"', escaped.replace('"', "&quot;"))
        };
        let meta = if content_first {
            format!(r#"<meta content={quote}{escaped}{quote} name="server-response">"#)
        } else {
            format!(r#"<meta name="server-response" content={quote}{escaped}{quote}>"#)
        };
        format!("<!DOCTYPE html><html><head>{meta}</head><body></body></html>")
    }

    #[test]
    fn watch_html_is_read_regardless_of_attribute_order_and_quotes() {
        let json = server_response_value(V4_PAGE_SM9).expect("fixture has server-response");
        for content_first in [false, true] {
            for single_quote in [false, true] {
                let html = embed_server_response(&json, content_first, single_quote);
                let data = parse_watch_html(&html).expect("parse");
                assert_eq!(data.video.id, "sm9", "{content_first} {single_quote}");
                assert_eq!(data.video.tags.len(), 11);
            }
        }
    }

    #[test]
    fn watch_html_decodes_each_entity_once() {
        let mut json = server_response_value(V4_PAGE_SM9).expect("fixture has server-response");
        json["data"]["response"]["$watchV4"]["data"]["video"]["title"] =
            Value::String("&#65; & <b> 'q' \"dq\"".into());
        let data = parse_watch_html(&embed_server_response(&json, false, false)).expect("parse");
        assert_eq!(data.video.title, "&#65; & <b> 'q' \"dq\"");
    }

    #[test]
    fn watch_html_without_server_response_is_rejected() {
        assert!(server_response_value("<html></html>").is_none());
        let err = parse_watch_html("<html><head></head></html>").unwrap_err();
        assert!(matches!(err, ApiError::ResponseShape(_)), "{err:?}");
    }

    #[test]
    fn parses_watch_html_fixture() {
        let html = build_fixture();
        let data = parse_watch_html(&html).expect("parse");
        assert_eq!(data.video.id, "sm9");
        assert_eq!(data.video.title, "テスト");
        assert_eq!(data.video.duration, 320);
        assert_eq!(data.video.view_count, Some(100));
        assert_eq!(
            data.watch_track_id.as_deref(),
            Some("fixtureTrack_1234567890")
        );

        let domand = data.domand.expect("domand");
        assert!(domand.access_right_key.starts_with("eyJ"));
        assert_eq!(domand.videos.len(), 2);
        assert_eq!(domand.audios.len(), 1);

        let nv = data.nv_comment.expect("nvComment");
        assert_eq!(nv.server, "https://public.nvcomment.nicovideo.jp");
        assert_eq!(nv.thread_key, "tk-abcdef");
        assert_eq!(nv.video_id.as_deref(), Some("sm9"));
    }

    #[test]
    fn parses_video_tags() {
        let html = build_fixture();
        let data = parse_watch_html(&html).expect("parse");
        assert_eq!(data.video.tags.len(), 2);
        assert_eq!(data.video.tags[0].name, "VOCALOID");
        assert!(data.video.tags[0].is_locked);
        assert_eq!(data.video.tags[1].name, "初音ミク");
        assert!(!data.video.tags[1].is_locked);
    }

    #[test]
    fn parses_series_info() {
        let html = build_fixture();
        let data = parse_watch_html(&html).expect("parse");
        let series = data.series.expect("series");
        assert_eq!(series.id, 999);
        assert_eq!(series.title, "テストシリーズ");
        assert_eq!(series.description.as_deref(), Some("シリーズの説明文"));
        assert_eq!(
            series.thumbnail_url.as_deref(),
            Some("https://example.test/series_thumb.jpg")
        );
        assert_eq!(series.items_count, Some(5));
        assert!(series.is_listed);
    }

    #[test]
    fn rejects_html_without_meta() {
        let err = parse_watch_html("<html></html>").unwrap_err();
        assert!(matches!(err, ApiError::ResponseShape(_)));
    }

    #[test]
    fn parses_the_current_watch_page_html() {
        let data = parse_watch_html(V4_PAGE_SM9).expect("parse $watchV4 page");
        assert_eq!(data.video.id, "sm9");
        assert_eq!(data.video.duration, 320);
        assert!(data.video.title.contains("陰陽師"));
        assert_eq!(
            data.video.thumbnail_url.as_deref(),
            Some("https://nicovideo.cdn.nimg.jp/thumbnails/9/9")
        );
        assert_eq!(
            data.video.registered_at.as_deref(),
            Some("2007-03-06T00:33:00+09:00")
        );
        assert!(!data.video.is_deleted);
        assert!(data.video.view_count.unwrap_or(0) > 0);
        assert!(data.video.like_count.is_some());
        assert_eq!(data.video.content_type.as_deref(), Some("long"));
        assert!(!data.video.tags.is_empty());
        assert!(data
            .video
            .tags
            .iter()
            .any(|t| t.name == "陰陽師" && t.is_locked));

        assert!(data.is_guest);
        assert!(data.preissued_hls.is_none());
        assert_eq!(data.lazy_key.as_deref(), Some("redacted-lazy-auth-key"));
        assert_eq!(
            data.watch_track_id.as_deref(),
            Some("Redacted00_1700000000000")
        );
        assert_eq!(data.genre, None, "sm9 はジャンル未設定");
        assert_eq!(data.ok_reason.as_deref(), Some("PURELY"));

        let owner = data.owner.expect("JSON-LD owner");
        assert_eq!(owner.kind, "user");
        assert_eq!(owner.id.as_deref(), Some("4"));
        assert_eq!(owner.nickname.as_deref(), Some("中の"));

        let domand = data.domand.expect("domand");
        assert!(!domand.videos.is_empty());
        assert!(!domand.audios.is_empty());
        let best = quality_candidates(&domand)
            .into_iter()
            .next()
            .expect("a playable pair");
        assert_eq!(best.video_track, "video-h264-360p");

        let nv = data.nv_comment.expect("nvComment");
        assert_eq!(nv.server, "https://public.nvcomment.nicovideo.jp");
        assert_eq!(nv.params["targets"].as_array().map(Vec::len), Some(3));
        assert_eq!(nv.video_id.as_deref(), Some("sm9"));
    }

    #[test]
    fn parses_the_v4_watch_api_response() {
        let data = parse_watch_v4_response(V4_API_SERIES.as_bytes()).expect("parse v4");
        assert_eq!(data.video.id, "sm41984256");
        assert!(data.is_guest);
        let hls = data.preissued_hls.as_ref().expect("v4 pre-issues HLS");
        assert!(hls
            .content_url
            .starts_with("https://delivery.domand.nicovideo.jp/"));
        assert!(hls.expire_time.is_some());
        assert_eq!(
            data.genre,
            Some(WatchGenre {
                key: "game".into(),
                label: "ゲーム".into()
            })
        );
        let domand = data.domand.as_ref().expect("domand");
        let candidates = quality_candidates(domand);
        assert_eq!(candidates[0].video_track, "video-h264-720p");
        assert_eq!(candidates[0].label.as_deref(), Some("720p"));
        assert!(
            data.series.is_none(),
            "v4 本体にシリーズは無い (lazy から取る)"
        );
    }

    #[test]
    fn v4_channel_video_owner_is_normalized() {
        let data = parse_watch_v4_response(V4_API_CHANNEL.as_bytes()).expect("parse v4");
        let owner = data.owner.expect("JSON-LD owner");
        assert_eq!(owner.kind, "channel");
        assert_eq!(owner.id.as_deref(), Some("2650183"), "`ch` は外す");
    }

    #[test]
    fn parses_lazy_owner_and_series() {
        let lazy = parse_watch_lazy_response(LAZY_USER_SERIES.as_bytes()).expect("lazy");
        let owner = lazy.owner.expect("owner");
        assert_eq!(owner.kind, "user");
        assert_eq!(owner.id.as_deref(), Some("108373"));
        assert_eq!(owner.nickname.as_deref(), Some("おやつ"));
        assert!(owner.icon_url.unwrap().starts_with("https://"));

        let series = lazy.series.expect("series");
        assert_eq!(series.id, 425178);
        assert_eq!(series.title, "AI実況シリーズ");
        assert!(series.thumbnail_url.is_some());
        assert!(series.prev_video.is_none(), "最初の動画には前が無い");
        assert_eq!(
            series.first_video.as_ref().map(|v| v.id.as_str()),
            Some("sm41984256")
        );
        let next = series.next_video.expect("next");
        assert!(next.id.starts_with("sm"));
        assert!(!next.title.is_empty());
    }

    #[test]
    fn parses_lazy_channel_owner() {
        let lazy = parse_watch_lazy_response(LAZY_CHANNEL.as_bytes()).expect("lazy");
        let owner = lazy.owner.expect("owner");
        assert_eq!(owner.kind, "channel");
        assert_eq!(owner.id.as_deref(), Some("2650183"));
        assert!(owner.nickname.unwrap().contains("チート付与魔術師"));
        assert!(owner.icon_url.unwrap().contains("ch2650183"));
    }

    #[test]
    fn normalizes_owner_ids() {
        assert_eq!(normalize_owner_id("channel", "ch2650183"), "2650183");
        assert_eq!(normalize_owner_id("channel", "2650183"), "2650183");
        assert_eq!(normalize_owner_id("channel", "chiifuyo"), "chiifuyo");
        assert_eq!(normalize_owner_id("user", "ch123"), "ch123");
    }

    fn v4_logged_in_body(initial_playback: Value) -> String {
        let mut v: Value = serde_json::from_str(V4_API_SERIES).unwrap();
        v["data"]["media"]["isStoryboardAvailable"] = Value::Bool(true);
        v["data"]["viewer"] = serde_json::json!({
            "id": 1, "nickname": "テスト", "isPremium": false, "allowSensitiveContents": false
        });
        v["data"]["player"]["initialPlayback"] = initial_playback;
        v.to_string()
    }

    #[test]
    fn reads_storyboard_availability_and_initial_playback() {
        let body = v4_logged_in_body(serde_json::json!({ "type": "resume", "positionSec": 42.5 }));
        let data = parse_watch_v4_response(body.as_bytes()).unwrap();
        assert!(data.is_storyboard_available);
        assert!(!data.is_guest);
        let ip = data.initial_playback.expect("initialPlayback");
        assert_eq!(ip.kind, "resume");
        assert_eq!(ip.resume_position(), Some(42.5));

        let body = v4_logged_in_body(serde_json::json!({ "type": "resume", "positionSec": null }));
        let data = parse_watch_v4_response(body.as_bytes()).unwrap();
        assert_eq!(
            data.initial_playback
                .as_ref()
                .and_then(InitialPlayback::resume_position),
            None
        );
        let from = InitialPlayback {
            kind: "from".into(),
            position_sec: Some(10.0),
        };
        assert_eq!(from.resume_position(), None);

        let guest = parse_watch_v4_response(V4_API_SERIES.as_bytes()).unwrap();
        assert!(!guest.is_storyboard_available);
        assert_eq!(guest.initial_playback, None);
    }
}
