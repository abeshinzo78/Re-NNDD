use crate::util::html::html_unescape;
use crate::util::static_regex;

pub const ACCEPT: &str = "application/xml, text/xml, */*;q=0.8";

pub fn parse_thumbnail_url_from_xml(xml: &str) -> Option<String> {
    let start_tag = "<thumbnail_url>";
    let end_tag = "</thumbnail_url>";
    let start = xml.find(start_tag)? + start_tag.len();
    let end = xml[start..].find(end_tag)? + start;
    let url = xml[start..end].trim();
    if url.is_empty() {
        None
    } else {
        Some(url.to_string())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ThumbinfoOutcome {
    Found(String),
    NotFound,
    Unknown,
}

pub fn parse_thumbinfo_outcome(xml: &str) -> ThumbinfoOutcome {
    let status = status_regex()
        .captures(xml)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().to_string());
    match status.as_deref() {
        Some("ok") => match parse_thumbnail_url_from_xml(xml) {
            Some(url) => ThumbinfoOutcome::Found(url),
            None => ThumbinfoOutcome::Unknown,
        },
        Some("fail") => match error_code_regex()
            .captures(xml)
            .and_then(|c| c.get(1))
            .map(|m| m.as_str())
        {
            Some("DELETED" | "NOT_FOUND") => ThumbinfoOutcome::NotFound,
            _ => ThumbinfoOutcome::Unknown,
        },
        _ => ThumbinfoOutcome::Unknown,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThumbTag {
    pub name: String,
    pub is_locked: bool,
}

static_regex!(
    status_regex,
    r#"<nicovideo_thumb_response[^>]*\bstatus="([a-z]+)""#
);
static_regex!(error_code_regex, r"<error>\s*<code>\s*([A-Z_]+)\s*</code>");
static_regex!(tags_block_regex, r#"(?s)<tags\b([^>]*)>(.*?)</tags>"#);
static_regex!(tag_regex, r#"(?s)<tag\b([^>]*)>(.*?)</tag>"#);
static_regex!(genre_regex, r"<genre>([^<]*)</genre>");

pub fn parse_thumbinfo_genre(xml: &str) -> Option<String> {
    let raw = genre_regex().captures(xml)?.get(1)?.as_str();
    let genre = html_unescape(raw).trim().to_string();
    (!genre.is_empty() && genre != "未設定").then_some(genre)
}

pub fn parse_thumbinfo_tags(xml: &str) -> Option<Vec<ThumbTag>> {
    let status = status_regex().captures(xml)?.get(1)?.as_str();
    if status != "ok" {
        return None;
    }
    let blocks: Vec<(&str, &str)> = tags_block_regex()
        .captures_iter(xml)
        .filter_map(|c| Some((c.get(1)?.as_str(), c.get(2)?.as_str())))
        .collect();
    let body = blocks
        .iter()
        .find(|(attrs, _)| attrs.contains(r#"domain="jp""#))
        .or_else(|| blocks.first())
        .map(|(_, body)| *body)
        .unwrap_or("");
    Some(
        tag_regex()
            .captures_iter(body)
            .filter_map(|c| {
                let attrs = c.get(1)?.as_str();
                let name = html_unescape(c.get(2)?.as_str()).trim().to_string();
                if name.is_empty() {
                    return None;
                }
                Some(ThumbTag {
                    name,
                    is_locked: attrs.contains(r#"lock="1""#),
                })
            })
            .collect(),
    )
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn outcome_found_for_ok_with_url() {
        let xml = r#"<nicovideo_thumb_response status="ok"><thumb>
            <thumbnail_url>https://nicovideo.cdn.nimg.jp/thumbnails/6857306/6857306</thumbnail_url>
            </thumb></nicovideo_thumb_response>"#;
        assert_eq!(
            parse_thumbinfo_outcome(xml),
            ThumbinfoOutcome::Found(
                "https://nicovideo.cdn.nimg.jp/thumbnails/6857306/6857306".to_string()
            )
        );
        let hashed = "<thumbnail_url>https://nicovideo.cdn.nimg.jp/thumbnails/46425662/46425662.53524752</thumbnail_url>";
        assert_eq!(
            parse_thumbnail_url_from_xml(hashed).as_deref(),
            Some("https://nicovideo.cdn.nimg.jp/thumbnails/46425662/46425662.53524752")
        );
    }

    #[test]
    fn outcome_not_found_for_fail() {
        let deleted = r#"<nicovideo_thumb_response status="fail"><error>
            <code>DELETED</code></error></nicovideo_thumb_response>"#;
        assert_eq!(parse_thumbinfo_outcome(deleted), ThumbinfoOutcome::NotFound);
        let not_found = r#"<nicovideo_thumb_response status="fail"><error>
            <code>NOT_FOUND</code></error></nicovideo_thumb_response>"#;
        assert_eq!(
            parse_thumbinfo_outcome(not_found),
            ThumbinfoOutcome::NotFound
        );
    }

    #[test]
    fn outcome_not_found_for_real_fail_responses() {
        let deleted = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<nicovideo_thumb_response status=\"fail\"><error><code>DELETED</code><description>deleted</description></error></nicovideo_thumb_response>";
        assert_eq!(parse_thumbinfo_outcome(deleted), ThumbinfoOutcome::NotFound);
        let not_found = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<nicovideo_thumb_response status=\"fail\"><error><code>NOT_FOUND</code><description>not found or invalid</description></error></nicovideo_thumb_response>";
        assert_eq!(
            parse_thumbinfo_outcome(not_found),
            ThumbinfoOutcome::NotFound
        );
    }

    #[test]
    fn outcome_unknown_for_other_fail_codes() {
        let busy = r#"<nicovideo_thumb_response status="fail"><error><code>MAINTENANCE</code></error></nicovideo_thumb_response>"#;
        assert_eq!(parse_thumbinfo_outcome(busy), ThumbinfoOutcome::Unknown);
        let no_code = r#"<nicovideo_thumb_response status="fail"></nicovideo_thumb_response>"#;
        assert_eq!(parse_thumbinfo_outcome(no_code), ThumbinfoOutcome::Unknown);
    }

    #[test]
    fn outcome_unknown_for_garbage_and_empty_url() {
        assert_eq!(parse_thumbinfo_outcome(""), ThumbinfoOutcome::Unknown);
        assert_eq!(
            parse_thumbinfo_outcome("<html></html>"),
            ThumbinfoOutcome::Unknown
        );
        assert_eq!(
            parse_thumbinfo_outcome(
                "<nicovideo_thumb_response status=\"ok\"><thumb></thumb></nicovideo_thumb_response>"
            ),
            ThumbinfoOutcome::Unknown
        );
        assert_eq!(
            parse_thumbnail_url_from_xml("<thumbnail_url></thumbnail_url>"),
            None
        );
        assert_eq!(parse_thumbnail_url_from_xml(""), None);
    }

    #[test]
    fn reads_tags_with_lock_state() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<nicovideo_thumb_response status="ok"><thumb><video_id>sm9</video_id>
<tags domain="jp"><tag lock="1">陰陽師</tag><tag lock="1">公式</tag><tag>3月6日投稿動画</tag><tag>R&amp;B</tag></tags>
</thumb></nicovideo_thumb_response>"#;
        let tags = parse_thumbinfo_tags(xml).unwrap();
        assert_eq!(tags.len(), 4);
        assert_eq!(
            tags[0],
            ThumbTag {
                name: "陰陽師".into(),
                is_locked: true
            }
        );
        assert!(!tags[2].is_locked);
        assert_eq!(tags[3].name, "R&B");
    }

    #[test]
    fn failure_responses_yield_none() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<nicovideo_thumb_response status="fail"><error><code>NOT_FOUND</code></error></nicovideo_thumb_response>"#;
        assert_eq!(parse_thumbinfo_tags(xml), None);
        assert_eq!(parse_thumbinfo_tags("<html></html>"), None);
    }

    #[test]
    fn reads_the_genre_and_treats_unset_as_none() {
        let with = |genre: &str| {
            format!(
                r#"<nicovideo_thumb_response status="ok"><thumb><genre>{genre}</genre></thumb></nicovideo_thumb_response>"#
            )
        };
        assert_eq!(
            parse_thumbinfo_genre(&with("ゲーム")).as_deref(),
            Some("ゲーム")
        );
        assert_eq!(
            parse_thumbinfo_genre(&with("音楽・サウンド")).as_deref(),
            Some("音楽・サウンド")
        );
        assert_eq!(parse_thumbinfo_genre(&with("未設定")), None);
        assert_eq!(parse_thumbinfo_genre(&with(" ")), None);
        assert_eq!(
            parse_thumbinfo_genre("<nicovideo_thumb_response status=\"ok\"/>"),
            None
        );
    }

    #[test]
    fn ok_without_tags_is_an_empty_list() {
        let xml =
            r#"<nicovideo_thumb_response status="ok"><thumb></thumb></nicovideo_thumb_response>"#;
        assert_eq!(parse_thumbinfo_tags(xml), Some(Vec::new()));
    }
}
