use std::borrow::Cow;
use std::time::Duration;

use reqwest::{header, StatusCode};
use serde_json::Value;

use crate::error::ApiError;
use crate::util::static_regex;

static_regex!(url_query_regex, r#"(https?://[^\s?'"]+)\?[^\s'"]*"#);

pub const NVAPI_BASE: &str = "https://nvapi.nicovideo.jp";
pub const FRONTEND_ID: &str = "6";
pub const FRONTEND_VERSION: &str = "0";
pub const NICOVIDEO_ORIGIN: &str = "https://www.nicovideo.jp";
pub const NICOVIDEO_REFERER: &str = "https://www.nicovideo.jp/";
pub const BROWSER_UA: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 \
    (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36";

pub const DOMAND_FETCH_HEADERS: &[(&str, &str)] = &[
    ("Accept", "*/*"),
    ("Accept-Language", "ja,en-US;q=0.9,en;q=0.8"),
    ("sec-fetch-mode", "cors"),
    ("sec-fetch-site", "same-site"),
    ("sec-fetch-dest", "empty"),
    (
        "sec-ch-ua",
        "\"Chromium\";v=\"130\", \"Not?A_Brand\";v=\"99\"",
    ),
    ("sec-ch-ua-mobile", "?0"),
    ("sec-ch-ua-platform", "\"Linux\""),
];

pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(20);

pub fn client_builder() -> reqwest::ClientBuilder {
    reqwest::Client::builder().user_agent(BROWSER_UA)
}

pub fn build_plain_http() -> Result<reqwest::Client, ApiError> {
    Ok(client_builder().build()?)
}

pub fn build_http_with_timeouts(
    connect_timeout: Duration,
    request_timeout: Duration,
) -> Result<reqwest::Client, ApiError> {
    Ok(client_builder()
        .gzip(true)
        .connect_timeout(connect_timeout)
        .timeout(request_timeout)
        .build()?)
}

pub fn build_http() -> Result<reqwest::Client, ApiError> {
    build_http_with_timeouts(CONNECT_TIMEOUT, REQUEST_TIMEOUT)
}

pub fn trim_base(base: &str) -> String {
    base.trim_end_matches('/').to_string()
}

pub fn with_frontend_headers(request: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
    request
        .header("X-Frontend-Id", FRONTEND_ID)
        .header("X-Frontend-Version", FRONTEND_VERSION)
        .header(header::REFERER, NICOVIDEO_REFERER)
        .header(header::ACCEPT, "application/json")
}

pub fn with_watch_api_headers(request: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
    request
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::ACCEPT, "application/json")
        .header(header::REFERER, NICOVIDEO_REFERER)
        .header("X-Frontend-Id", FRONTEND_ID)
        .header("X-Frontend-Version", FRONTEND_VERSION)
        .header("X-Request-With", NICOVIDEO_ORIGIN)
        .header("X-Niconico-Language", "ja-jp")
}

pub fn with_access_rights_headers(
    request: reqwest::RequestBuilder,
    access_right_key: &str,
) -> reqwest::RequestBuilder {
    request
        .header(header::ACCEPT, "application/json;charset=utf-8")
        .header("X-Access-Right-Key", access_right_key)
        .header("X-Frontend-Id", FRONTEND_ID)
        .header("X-Frontend-Version", FRONTEND_VERSION)
        .header("X-Request-With", "nicovideo")
        .header("X-Niconico-Language", "ja-jp")
}

pub fn with_cookie(
    request: reqwest::RequestBuilder,
    cookie: Option<impl AsRef<str>>,
) -> reqwest::RequestBuilder {
    match cookie {
        Some(cookie) => request.header(header::COOKIE, cookie.as_ref()),
        None => request,
    }
}

pub fn body_preview(body: &[u8], max_chars: usize) -> String {
    String::from_utf8_lossy(body)
        .chars()
        .take(max_chars)
        .collect()
}

pub fn without_url_queries(text: &str) -> Cow<'_, str> {
    url_query_regex().replace_all(text, "$1")
}

pub fn error_code(body: &[u8]) -> Option<String> {
    let value: Value = serde_json::from_slice(body).ok()?;
    value
        .pointer("/meta/errorCode")
        .and_then(Value::as_str)
        .map(String::from)
}

pub fn status_error(label: &str, status: StatusCode, body: &[u8]) -> ApiError {
    if status == StatusCode::TOO_MANY_REQUESTS {
        return ApiError::RateLimited;
    }
    let detail = error_code(body).unwrap_or_else(|| body_preview(body, 200));
    ApiError::ServerError {
        status: status.as_u16(),
        message: format!("{label} returned {status}: {detail}"),
    }
}

pub fn parse_data(label: &str, body: &[u8]) -> Result<Value, ApiError> {
    let mut root: Value = serde_json::from_slice(body)
        .map_err(|e| ApiError::ResponseShape(format!("{label}: JSON parse failed: {e}")))?;
    match root.get_mut("data").map(Value::take) {
        Some(data @ Value::Object(_)) => Ok(data),
        _ => Err(ApiError::ResponseShape(format!(
            "{label}: response has no data object"
        ))),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn maps_statuses_to_errors() {
        assert!(matches!(
            status_error("x", StatusCode::TOO_MANY_REQUESTS, b""),
            ApiError::RateLimited
        ));
        let err = status_error(
            "users/me",
            StatusCode::UNAUTHORIZED,
            br#"{"meta":{"status":401,"errorCode":"UNAUTHORIZED"}}"#,
        );
        match err {
            ApiError::ServerError { status, message } => {
                assert_eq!(status, 401);
                assert!(message.contains("UNAUTHORIZED"), "{message}");
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn signed_queries_are_dropped_from_log_text() {
        assert_eq!(
            without_url_queries("https://h.example/a/b.m3u8?Policy=p&Signature=s"),
            "https://h.example/a/b.m3u8"
        );
        assert_eq!(
            without_url_queries(
                "[https @ 0x1] error\n'https://h.example/1.key?session=s': 403 why?\nhttps://h.example/2"
            ),
            "[https @ 0x1] error\n'https://h.example/1.key': 403 why?\nhttps://h.example/2"
        );
        assert_eq!(without_url_queries("plain"), "plain");
    }

    #[test]
    fn extracts_the_data_object() {
        let data = parse_data("x", br#"{"meta":{"status":200},"data":{"a":1}}"#).unwrap();
        assert_eq!(data["a"], 1);
        assert!(parse_data("x", br#"{"meta":{"status":200}}"#).is_err());
        assert!(parse_data("x", br#"{"data":[]}"#).is_err());
        assert!(parse_data("x", b"not json").is_err());
    }
}
