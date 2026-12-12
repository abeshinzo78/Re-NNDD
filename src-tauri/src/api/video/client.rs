use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use rand::Rng;
use reqwest::header;
use serde::Deserialize;
use serde_json::Value;

use crate::api::auth::SessionStore;
use crate::api::nvapi::{self, NICOVIDEO_REFERER, NVAPI_BASE};
use crate::api::storyboard::{Storyboard, StoryboardAccess};
use crate::error::ApiError;

use super::messages::watch_http_error;
use super::{
    ensure_valid_video_id, parse_watch_html, parse_watch_lazy_response, parse_watch_v4_response,
    HlsAccessRights, WatchLazyData, WatchPageData,
};

const WATCH_URL_BASE: &str = "https://www.nicovideo.jp/watch/";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
const PREISSUED_MIN_REMAINING_SECS: i64 = 120;

pub(crate) fn random_action_track_id() -> String {
    const CHARS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
    let mut rng = rand::thread_rng();
    let mut id = String::with_capacity(10);
    for _ in 0..10 {
        let idx = rng.gen_range(0..CHARS.len());
        id.push(CHARS[idx] as char);
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    format!("{id}_{now}")
}

fn action_track_id_or_random(action_track_id: Option<&str>) -> String {
    action_track_id
        .filter(|id| !id.trim().is_empty())
        .map(str::to_string)
        .unwrap_or_else(random_action_track_id)
}

fn lazy_credentials(page: &WatchPageData) -> Option<(&str, &str)> {
    Some((page.lazy_key.as_deref()?, page.watch_track_id.as_deref()?))
}

#[async_trait]
pub trait WatchApi: Send + Sync {
    async fn fetch_watch_page(&self, video_id: &str) -> Result<WatchPageData, ApiError>;
}

pub struct NiconicoWatchClient {
    http: reqwest::Client,
    watch_base: String,
    hls_base: String,
    nvapi_base: String,
    session: Arc<SessionStore>,
}

enum LazyFailure {
    KeyExpired,
    Other(ApiError),
}

impl NiconicoWatchClient {
    pub fn new(session: Arc<SessionStore>) -> Result<Self, ApiError> {
        Self::with_endpoints(WATCH_URL_BASE, NVAPI_BASE, session)
    }

    pub fn with_endpoints(
        watch_base: &str,
        nvapi_base: &str,
        session: Arc<SessionStore>,
    ) -> Result<Self, ApiError> {
        let nvapi_base = nvapi_base.trim_end_matches('/');
        let hls_base = format!("{nvapi_base}/v1/watch/");
        Self::build(watch_base, &hls_base, nvapi_base, session)
    }

    fn build(
        watch_base: &str,
        hls_base: &str,
        nvapi_base: &str,
        session: Arc<SessionStore>,
    ) -> Result<Self, ApiError> {
        let http = nvapi::build_http_with_timeouts(nvapi::CONNECT_TIMEOUT, REQUEST_TIMEOUT)?;
        Ok(Self {
            http,
            watch_base: watch_base.to_string(),
            hls_base: hls_base.to_string(),
            nvapi_base: nvapi_base.trim_end_matches('/').to_string(),
            session,
        })
    }

    fn v4_post(&self, url: &str) -> reqwest::RequestBuilder {
        nvapi::with_watch_api_headers(self.http.post(url))
    }

    fn user_session_cookie(&self, as_guest: bool) -> Option<String> {
        if as_guest {
            None
        } else {
            self.session.session_cookie()
        }
    }

    pub async fn fetch_watch_data(&self, video_id: &str) -> Result<WatchPageData, ApiError> {
        ensure_valid_video_id(video_id)?;
        match self.fetch_watch_page(video_id).await {
            Ok(data) => Ok(data),
            Err(page_error) => {
                tracing::debug!(
                    video_id,
                    error = %page_error,
                    "watch page unavailable; falling back to the watch v4 API"
                );
                self.fetch_watch_v4(video_id).await
            }
        }
    }

    pub async fn fetch_watch_v4(&self, video_id: &str) -> Result<WatchPageData, ApiError> {
        self.fetch_watch_v4_with(video_id, true).await
    }

    async fn fetch_watch_v4_with(
        &self,
        video_id: &str,
        capture_bid: bool,
    ) -> Result<WatchPageData, ApiError> {
        ensure_valid_video_id(video_id)?;
        let action_track_id = random_action_track_id();
        let session_cookie = self.session.session_cookie();
        let mut body = serde_json::json!({ "actionTrackId": action_track_id });
        if session_cookie.is_none() {
            body["asGuest"] = Value::Bool(true);
        }

        let url = format!("{}/v4/watch/{video_id}", self.nvapi_base);
        let request = nvapi::with_cookie(self.v4_post(&url), session_cookie);
        let response = request.json(&body).send().await?;
        let status = response.status();
        let bid = capture_set_cookie(response.headers(), "domand_bid");
        let bytes = response.bytes().await?;
        if !status.is_success() {
            return Err(watch_http_error("watch v4", status.as_u16(), &bytes));
        }

        let mut data = parse_watch_v4_response(&bytes)?;
        if data.watch_track_id.is_none() {
            data.watch_track_id = Some(action_track_id);
        }
        if let Some(bid) = bid.filter(|_| capture_bid) {
            tracing::debug!(bid_len = bid.len(), "captured domand_bid from watch v4");
            self.session.set_domand_bid(bid);
        }
        if data.is_guest && self.session.is_set() {
            tracing::warn!(
                video_id,
                "watch v4 answered as a guest although a user_session is set; the session may have expired"
            );
        }
        Ok(data)
    }

    pub async fn fetch_watch_lazy(&self, page: &WatchPageData) -> Result<WatchLazyData, ApiError> {
        let video_id = page.video.id.as_str();
        ensure_valid_video_id(video_id)?;
        let Some((key, track)) = lazy_credentials(page) else {
            return Err(ApiError::ResponseShape(
                "watch data carries no lazy key".into(),
            ));
        };
        match self.post_lazy(video_id, key, track, page.is_guest).await {
            Ok(lazy) => Ok(lazy),
            Err(LazyFailure::Other(e)) => Err(e),
            Err(LazyFailure::KeyExpired) => {
                tracing::debug!(
                    video_id,
                    "watch lazy key expired; refetching watch data once"
                );
                let fresh = self.fetch_watch_v4(video_id).await?;
                let Some((key, track)) = lazy_credentials(&fresh) else {
                    return Err(ApiError::ResponseShape(
                        "refetched watch data carries no lazy key".into(),
                    ));
                };
                match self.post_lazy(video_id, key, track, fresh.is_guest).await {
                    Ok(lazy) => Ok(lazy),
                    Err(LazyFailure::KeyExpired) => Err(ApiError::ResponseShape(
                        "watch lazy rejected a freshly issued key (KEY_EXPIRED)".into(),
                    )),
                    Err(LazyFailure::Other(e)) => Err(e),
                }
            }
        }
    }

    async fn post_lazy(
        &self,
        video_id: &str,
        key: &str,
        action_track_id: &str,
        guest: bool,
    ) -> Result<WatchLazyData, LazyFailure> {
        let url = format!("{}/v4/watch/lazy/{video_id}", self.nvapi_base);
        let body = serde_json::json!({
            "actionTrackId": action_track_id,
            "keyToken": key,
            "noSideEffect": true,
        });
        let request = nvapi::with_cookie(self.v4_post(&url), self.user_session_cookie(guest));
        let response = request
            .json(&body)
            .send()
            .await
            .map_err(|e| LazyFailure::Other(e.into()))?;
        let status = response.status();
        let bytes = response
            .bytes()
            .await
            .map_err(|e| LazyFailure::Other(e.into()))?;
        if !status.is_success() {
            if nvapi::error_code(&bytes).as_deref() == Some("KEY_EXPIRED") {
                return Err(LazyFailure::KeyExpired);
            }
            return Err(LazyFailure::Other(watch_http_error(
                "watch lazy",
                status.as_u16(),
                &bytes,
            )));
        }
        parse_watch_lazy_response(&bytes).map_err(LazyFailure::Other)
    }

    pub async fn enrich_with_lazy(&self, page: &mut WatchPageData) {
        if page.lazy_key.is_none() {
            return;
        }
        match self.fetch_watch_lazy(page).await {
            Ok(lazy) => lazy.apply_to(page),
            Err(e) => {
                tracing::warn!(
                    video_id = %page.video.id,
                    error = %e,
                    "watch lazy failed; owner/series fall back to the embedded data"
                );
            }
        }
    }

    pub async fn record_view(
        &self,
        video_id: &str,
        action_track_id: &str,
        as_guest: bool,
    ) -> Result<(), ApiError> {
        ensure_valid_video_id(video_id)?;
        if action_track_id.trim().is_empty() {
            return Err(ApiError::InvalidQuery("actionTrackId is empty".into()));
        }
        let url = format!("{}/v4/watch/{video_id}/side-effect", self.nvapi_base);
        let request = nvapi::with_cookie(self.v4_post(&url), self.user_session_cookie(as_guest));
        let body = serde_json::json!({ "actionTrackId": action_track_id });
        let response = request.json(&body).send().await?;
        let status = response.status();
        if !status.is_success() {
            let bytes = response.bytes().await.unwrap_or_default();
            return Err(watch_http_error(
                "watch side-effect",
                status.as_u16(),
                &bytes,
            ));
        }
        Ok(())
    }

    pub async fn resolve_hls(
        &self,
        page: &WatchPageData,
        outputs: &[(String, String)],
    ) -> Result<HlsAccessRights, ApiError> {
        match self.issue_hls(page, outputs).await {
            Err(err) if is_retryable_rights_failure(&err) => {
                tracing::warn!(
                    video_id = %page.video.id,
                    error = %err,
                    "access-rights failed; retrying once with fresh watch data"
                );
                let fresh = self.fetch_watch_data(&page.video.id).await?;
                self.issue_hls(&fresh, outputs).await
            }
            result => result,
        }
    }

    async fn issue_hls(
        &self,
        page: &WatchPageData,
        outputs: &[(String, String)],
    ) -> Result<HlsAccessRights, ApiError> {
        if let Some(pre) = page.preissued_hls.as_ref() {
            if self.session.domand_bid().is_some()
                && !expires_within(pre.expire_time.as_deref(), PREISSUED_MIN_REMAINING_SECS)
            {
                return Ok(pre.clone());
            }
        }
        let domand = page.domand.as_ref().ok_or_else(|| {
            ApiError::ResponseShape("watch data carries no media.accessRightKey".into())
        })?;
        self.request_access_rights(
            &page.video.id,
            &domand.access_right_key,
            page.watch_track_id.as_deref(),
            outputs,
            !page.is_guest,
        )
        .await
    }

    async fn request_access_rights(
        &self,
        video_id: &str,
        access_right_key: &str,
        action_track_id: Option<&str>,
        outputs: &[(String, String)],
        with_session: bool,
    ) -> Result<HlsAccessRights, ApiError> {
        if outputs.is_empty() {
            return Err(ApiError::InvalidQuery(
                "HLS outputs must contain at least one video/audio pair".into(),
            ));
        }

        let action_track_id = action_track_id_or_random(action_track_id);
        let url = format!(
            "{}{video_id}/access-rights/hls?actionTrackId={}",
            self.hls_base,
            urlencoding_simple(&action_track_id)
        );

        let outputs: Vec<[&str; 2]> = outputs
            .iter()
            .map(|(video, audio)| [video.as_str(), audio.as_str()])
            .collect();
        let body = serde_json::json!({
            "outputs": outputs,
        });

        let mut request = nvapi::with_access_rights_headers(
            self.http
                .post(&url)
                .header(header::CONTENT_TYPE, "application/json"),
            access_right_key,
        );
        let mut cookie_parts = Vec::with_capacity(2);
        if let Some(cookie) = self.user_session_cookie(!with_session) {
            cookie_parts.push(cookie);
        }
        if let Some(bid) = self.session.domand_bid() {
            cookie_parts.push(format!("domand_bid={bid}"));
        }
        if !cookie_parts.is_empty() {
            request = request.header(header::COOKIE, cookie_parts.join("; "));
        }

        let response = request.json(&body).send().await?;
        let status = response.status();

        let captured_bid = capture_set_cookie(response.headers(), "domand_bid");

        let bytes = response.bytes().await?;

        if !status.is_success() {
            let detail = String::from_utf8_lossy(&bytes).into_owned();
            return Err(ApiError::ServerError {
                status: status.as_u16(),
                message: format!("HLS access-rights {status}: {detail}"),
            });
        }

        #[derive(Deserialize)]
        struct Wrapper {
            meta: WrapperMeta,
            data: HlsAccessRights,
        }
        #[derive(Deserialize)]
        struct WrapperMeta {
            status: u16,
        }

        let parsed: Wrapper = serde_json::from_slice(&bytes)
            .map_err(|e| ApiError::ResponseShape(format!("failed to parse HLS body: {e}")))?;
        if parsed.meta.status != 201 {
            return Err(ApiError::ResponseShape(format!(
                "unexpected meta.status from HLS API: {}",
                parsed.meta.status
            )));
        }
        if let Some(bid) = captured_bid {
            tracing::debug!(bid_len = bid.len(), "captured domand_bid");
            self.session.set_domand_bid(bid);
        } else if self.session.domand_bid().is_none() {
            tracing::warn!("access-rights/hls succeeded but no domand_bid cookie present");
        }
        Ok(parsed.data)
    }

    pub async fn request_storyboard(
        &self,
        video_id: &str,
        access_right_key: &str,
        action_track_id: Option<&str>,
    ) -> Result<StoryboardAccess, ApiError> {
        ensure_valid_video_id(video_id)?;
        if access_right_key.trim().is_empty() {
            return Err(ApiError::InvalidQuery("accessRightKey is empty".into()));
        }
        let action_track_id = action_track_id_or_random(action_track_id);
        let url = format!(
            "{}{video_id}/access-rights/storyboard?actionTrackId={}",
            self.hls_base,
            urlencoding_simple(&action_track_id)
        );
        let request = nvapi::with_access_rights_headers(self.http.post(&url), access_right_key);
        let response = nvapi::with_cookie(request, self.session.session_cookie())
            .send()
            .await?;
        let status = response.status();
        let bytes = response.bytes().await?;
        if !status.is_success() {
            let detail =
                nvapi::error_code(&bytes).unwrap_or_else(|| nvapi::body_preview(&bytes, 200));
            return Err(ApiError::ServerError {
                status: status.as_u16(),
                message: format!("storyboard access-rights {status}: {detail}"),
            });
        }
        crate::api::storyboard::parse_access_response(&bytes)
    }

    pub async fn fetch_storyboard_manifest(
        &self,
        access: &StoryboardAccess,
    ) -> Result<Storyboard, ApiError> {
        let url = crate::api::storyboard::validate_asset_url(&access.content_url)?;
        let response = self
            .http
            .get(url)
            .header(header::ACCEPT, "application/json")
            .header(header::REFERER, NICOVIDEO_REFERER)
            .send()
            .await?;
        let status = response.status();
        let bytes = response.bytes().await?;
        if !status.is_success() {
            return Err(ApiError::ServerError {
                status: status.as_u16(),
                message: format!("storyboard.json returned {status}"),
            });
        }
        crate::api::storyboard::parse_manifest(
            &bytes,
            &access.content_url,
            access.expire_time.clone(),
        )
    }

    pub async fn fetch_storyboard(
        &self,
        video_id: &str,
        access_right_key: Option<&str>,
        action_track_id: Option<&str>,
    ) -> Result<Option<Storyboard>, ApiError> {
        ensure_valid_video_id(video_id)?;
        if !self.session.is_set() {
            return Ok(None);
        }
        if let Some(key) = access_right_key.filter(|k| !k.trim().is_empty()) {
            match self
                .request_storyboard(video_id, key, action_track_id)
                .await
            {
                Ok(access) => return self.fetch_storyboard_manifest(&access).await.map(Some),
                Err(e) => tracing::debug!(
                    video_id,
                    error = %e,
                    "storyboard with the playback key failed; refetching watch data"
                ),
            }
        }
        let page = self.fetch_watch_v4_with(video_id, false).await?;
        if page.is_guest || !page.is_storyboard_available {
            return Ok(None);
        }
        let Some(domand) = page.domand.as_ref() else {
            return Ok(None);
        };
        let access = self
            .request_storyboard(
                video_id,
                &domand.access_right_key,
                page.watch_track_id.as_deref(),
            )
            .await?;
        self.fetch_storyboard_manifest(&access).await.map(Some)
    }
}

#[async_trait]
impl WatchApi for NiconicoWatchClient {
    async fn fetch_watch_page(&self, video_id: &str) -> Result<WatchPageData, ApiError> {
        ensure_valid_video_id(video_id)?;

        let url = format!("{}{video_id}", self.watch_base);
        let request = self
            .http
            .get(&url)
            .header(header::ACCEPT, "text/html,application/xhtml+xml");
        let response = nvapi::with_cookie(request, self.session.cookie_header())
            .send()
            .await?;
        let status = response.status();
        let body = response.text().await?;

        if !status.is_success() {
            return Err(ApiError::ServerError {
                status: status.as_u16(),
                message: format!("watch page returned {status}"),
            });
        }

        let data = parse_watch_html(&body)?;
        if data.is_guest && self.session.is_set() {
            tracing::warn!(
                video_id,
                "watch page answered as a guest although a user_session is set; the session may have expired"
            );
        }
        Ok(data)
    }
}

fn is_retryable_rights_failure(err: &ApiError) -> bool {
    matches!(
        err,
        ApiError::ServerError { status, .. } if *status == 400 || (500..=599).contains(status)
    )
}

fn capture_set_cookie(headers: &header::HeaderMap, name: &str) -> Option<String> {
    let prefix = format!("{name}=");
    headers
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .filter_map(|raw| raw.strip_prefix(prefix.as_str()))
        .map(|rest| rest.split(';').next().unwrap_or("").to_string())
        .find(|value| !value.is_empty())
}

fn expires_within(expire_time: Option<&str>, secs: i64) -> bool {
    let Some(raw) = expire_time else {
        return false;
    };
    match crate::util::time::parse_rfc3339(raw) {
        Some(at) => at.unix_timestamp() - time::OffsetDateTime::now_utc().unix_timestamp() < secs,
        None => false,
    }
}

fn urlencoding_simple(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        if ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.' | '~') {
            out.push(ch);
        } else {
            for byte in ch.to_string().as_bytes() {
                out.push_str(&format!("%{byte:02X}"));
            }
        }
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;
    use crate::api::video::fixtures::{LAZY_USER_SERIES, V4_API_SERIES, V4_DELETED, V4_PAGE_SM9};

    #[test]
    fn expires_within_reads_rfc3339() {
        assert!(expires_within(Some("2000-01-01T00:00:00Z"), 60));
        assert!(!expires_within(Some("2999-01-01T00:00:00+09:00"), 60));
        assert!(!expires_within(Some("not a date"), 60));
        assert!(!expires_within(None, 60));
    }

    #[test]
    fn expiry_check_handles_missing_and_bad_values() {
        assert!(!expires_within(None, 60));
        assert!(!expires_within(Some("not-a-date"), 60));
        assert!(expires_within(Some("2000-01-01T00:00:00+00:00"), 60));
        assert!(!expires_within(Some("2999-01-01T00:00:00+00:00"), 60));
    }

    fn v4_body_with_hls(expire: &str) -> String {
        let mut v: Value = serde_json::from_str(V4_API_SERIES).unwrap();
        v["data"]["media"]["hls"]["expiredAt"] = Value::String(expire.into());
        v.to_string()
    }

    fn client_for(server: &mockito::Server, session: Arc<SessionStore>) -> NiconicoWatchClient {
        let base = server.url();
        NiconicoWatchClient::with_endpoints(&format!("{base}/watch/"), &base, session).unwrap()
    }

    #[tokio::test]
    async fn v4_guest_request_sends_as_guest_and_captures_domand_bid() {
        let mut server = mockito::Server::new_async().await;
        let mock = server
            .mock("POST", "/v4/watch/sm41984256")
            .match_header("x-frontend-id", "6")
            .match_header("x-request-with", "https://www.nicovideo.jp")
            .match_header("cookie", mockito::Matcher::Missing)
            .match_body(mockito::Matcher::PartialJson(
                serde_json::json!({ "asGuest": true }),
            ))
            .with_status(200)
            .with_header("set-cookie", "domand_bid=guest-bid; Path=/; Secure")
            .with_body(V4_API_SERIES)
            .create_async()
            .await;

        let session = Arc::new(SessionStore::empty());
        let client = client_for(&server, Arc::clone(&session));
        let data = client.fetch_watch_v4("sm41984256").await.expect("v4");
        mock.assert_async().await;
        assert!(data.is_guest);
        assert_eq!(session.domand_bid().as_deref(), Some("guest-bid"));
    }

    #[tokio::test]
    async fn v4_logged_in_request_sends_only_the_session_cookie() {
        let mut server = mockito::Server::new_async().await;
        let mock = server
            .mock("POST", "/v4/watch/sm41984256")
            .match_header("cookie", "user_session=user_session_1_abc")
            .match_body(mockito::Matcher::Regex(
                r#"^\{"actionTrackId":"[A-Za-z0-9]{10}_\d+"\}$"#.into(),
            ))
            .with_status(200)
            .with_body(V4_API_SERIES)
            .create_async()
            .await;

        let session = Arc::new(SessionStore::empty());
        session.set("user_session_1_abc".into());
        session.set_domand_bid("stale".into());
        let client = client_for(&server, Arc::clone(&session));
        client.fetch_watch_v4("sm41984256").await.expect("v4");
        mock.assert_async().await;
    }

    #[tokio::test]
    async fn reads_the_watch_page_before_the_v4_api() {
        let mut server = mockito::Server::new_async().await;
        let page = server
            .mock("GET", "/watch/sm9")
            .match_header("accept", "text/html,application/xhtml+xml")
            .with_status(200)
            .with_body(V4_PAGE_SM9)
            .create_async()
            .await;
        let v4 = server
            .mock("POST", "/v4/watch/sm9")
            .expect(0)
            .create_async()
            .await;

        let client = client_for(&server, Arc::new(SessionStore::empty()));
        let data = client.fetch_watch_data("sm9").await.expect("watch page");
        page.assert_async().await;
        v4.assert_async().await;
        assert_eq!(data.video.id, "sm9");
        assert_eq!(data.video.tags.len(), 11);
    }

    #[tokio::test]
    async fn falls_back_to_v4_when_the_watch_page_fails() {
        for (status, body) in [
            (503, "busy"),
            (200, "<html><body>maintenance</body></html>"),
        ] {
            let mut server = mockito::Server::new_async().await;
            let page = server
                .mock("GET", "/watch/sm41984256")
                .with_status(status)
                .with_body(body)
                .create_async()
                .await;
            let v4 = server
                .mock("POST", "/v4/watch/sm41984256")
                .with_status(200)
                .with_body(V4_API_SERIES)
                .create_async()
                .await;

            let client = client_for(&server, Arc::new(SessionStore::empty()));
            let data = client
                .fetch_watch_data("sm41984256")
                .await
                .expect("v4 fallback");
            page.assert_async().await;
            v4.assert_async().await;
            assert_eq!(data.video.id, "sm41984256");
        }
    }

    #[tokio::test]
    async fn refusals_come_from_the_v4_api_after_the_watch_page_fails() {
        let mut server = mockito::Server::new_async().await;
        let page = server
            .mock("GET", "/watch/sm1")
            .with_status(403)
            .create_async()
            .await;
        let v4 = server
            .mock("POST", "/v4/watch/sm1")
            .with_status(403)
            .with_body(V4_DELETED)
            .create_async()
            .await;

        let client = client_for(&server, Arc::new(SessionStore::empty()));
        let err = client.fetch_watch_data("sm1").await.unwrap_err();
        page.assert_async().await;
        v4.assert_async().await;
        assert!(matches!(err, ApiError::WatchRefused { .. }), "{err:?}");
    }

    #[tokio::test]
    async fn resolve_hls_uses_the_preissued_session_when_the_bid_is_known() {
        let server = mockito::Server::new_async().await;
        let session = Arc::new(SessionStore::empty());
        session.set_domand_bid("bid".into());
        let client = client_for(&server, Arc::clone(&session));
        let data =
            parse_watch_v4_response(v4_body_with_hls("2999-01-01T00:00:00+00:00").as_bytes())
                .unwrap();
        let hls = client.resolve_hls(&data, &[]).await.expect("pre-issued");
        assert_eq!(
            hls.content_url,
            data.preissued_hls.as_ref().unwrap().content_url
        );
    }

    #[tokio::test]
    async fn resolve_hls_issues_rights_without_the_session_for_guest_keys() {
        let mut server = mockito::Server::new_async().await;
        let rights = server
            .mock("POST", "/v1/watch/sm41984256/access-rights/hls")
            .match_query(mockito::Matcher::UrlEncoded(
                "actionTrackId".into(),
                "Redacted00_1700000000000".into(),
            ))
            .match_header("cookie", mockito::Matcher::Missing)
            .with_status(201)
            .with_header("set-cookie", "domand_bid=fresh; Path=/")
            .with_body(r#"{"meta":{"status":201},"data":{"contentUrl":"https://delivery.domand.nicovideo.jp/x/master.m3u8","createTime":"a","expireTime":"b"}}"#)
            .create_async()
            .await;

        let session = Arc::new(SessionStore::empty());
        session.set("user_session_expired".into());
        let client = client_for(&server, Arc::clone(&session));
        let data =
            parse_watch_v4_response(v4_body_with_hls("2000-01-01T00:00:00+00:00").as_bytes())
                .unwrap();
        assert!(data.is_guest);
        let outputs = vec![(
            "video-h264-720p".to_string(),
            "audio-aac-192kbps".to_string(),
        )];
        let hls = client.resolve_hls(&data, &outputs).await.expect("rights");
        rights.assert_async().await;
        assert!(hls.content_url.ends_with("master.m3u8"));
        assert_eq!(session.domand_bid().as_deref(), Some("fresh"));
    }

    const RIGHTS_OK: &str = r#"{"meta":{"status":201},"data":{"contentUrl":"https://delivery.domand.nicovideo.jp/x/master.m3u8","createTime":"a","expireTime":"b"}}"#;

    fn v4_body_with_key(expire: &str, key: &str) -> String {
        let mut v: Value = serde_json::from_str(&v4_body_with_hls(expire)).unwrap();
        v["data"]["media"]["accessRightKey"] = Value::String(key.into());
        v.to_string()
    }

    fn page_with_key(key: &str) -> WatchPageData {
        let mut page =
            parse_watch_v4_response(v4_body_with_hls("2000-01-01T00:00:00+00:00").as_bytes())
                .unwrap();
        page.domand.as_mut().unwrap().access_right_key = key.into();
        page
    }

    fn rights_outputs() -> Vec<(String, String)> {
        vec![(
            "video-h264-720p".to_string(),
            "audio-aac-192kbps".to_string(),
        )]
    }

    #[tokio::test]
    async fn resolve_hls_retries_once_with_fresh_watch_data_after_a_rejected_key() {
        let mut server = mockito::Server::new_async().await;
        let rejected = server
            .mock("POST", "/v1/watch/sm41984256/access-rights/hls")
            .match_query(mockito::Matcher::Any)
            .match_header("x-access-right-key", "expired-key")
            .with_status(400)
            .with_body(r#"{"meta":{"status":400,"errorCode":"INVALID_PARAMETER"}}"#)
            .expect(1)
            .create_async()
            .await;
        let refetch = server
            .mock("POST", "/v4/watch/sm41984256")
            .with_status(200)
            .with_header("set-cookie", "domand_bid=fresh-bid; Path=/")
            .with_body(v4_body_with_key("2000-01-01T00:00:00+00:00", "fresh-key"))
            .expect(1)
            .create_async()
            .await;
        let accepted = server
            .mock("POST", "/v1/watch/sm41984256/access-rights/hls")
            .match_query(mockito::Matcher::Any)
            .match_header("x-access-right-key", "fresh-key")
            .match_header("cookie", "domand_bid=fresh-bid")
            .with_status(201)
            .with_body(RIGHTS_OK)
            .expect(1)
            .create_async()
            .await;

        let session = Arc::new(SessionStore::empty());
        session.set_domand_bid("playing-bid".into());
        let client = client_for(&server, Arc::clone(&session));
        let hls = client
            .resolve_hls(&page_with_key("expired-key"), &rights_outputs())
            .await
            .expect("retry");
        rejected.assert_async().await;
        refetch.assert_async().await;
        accepted.assert_async().await;
        assert!(hls.content_url.ends_with("master.m3u8"));
    }

    #[tokio::test]
    async fn resolve_hls_retry_takes_the_preissued_hls_of_the_refetch() {
        let mut server = mockito::Server::new_async().await;
        let rejected = server
            .mock("POST", "/v1/watch/sm41984256/access-rights/hls")
            .match_query(mockito::Matcher::Any)
            .with_status(400)
            .with_body(r#"{"meta":{"status":400,"errorCode":"INVALID_PARAMETER"}}"#)
            .expect(1)
            .create_async()
            .await;
        let refetch = server
            .mock("POST", "/v4/watch/sm41984256")
            .with_status(200)
            .with_header("set-cookie", "domand_bid=fresh-bid; Path=/")
            .with_body(v4_body_with_hls("2999-01-01T00:00:00+00:00"))
            .expect(1)
            .create_async()
            .await;

        let session = Arc::new(SessionStore::empty());
        let client = client_for(&server, Arc::clone(&session));
        let hls = client
            .resolve_hls(&page_with_key("expired-key"), &rights_outputs())
            .await
            .expect("preissued");
        rejected.assert_async().await;
        refetch.assert_async().await;
        assert!(hls
            .content_url
            .starts_with("https://delivery.domand.nicovideo.jp/hlsbid/"));
    }

    #[tokio::test]
    async fn resolve_hls_gives_up_after_one_retry() {
        let mut server = mockito::Server::new_async().await;
        let failing = server
            .mock("POST", "/v1/watch/sm41984256/access-rights/hls")
            .match_query(mockito::Matcher::Any)
            .with_status(500)
            .with_body(r#"{"meta":{"status":500,"errorCode":"INTERNAL_SERVER_ERROR"}}"#)
            .expect(2)
            .create_async()
            .await;
        let refetch = server
            .mock("POST", "/v4/watch/sm41984256")
            .with_status(200)
            .with_header("set-cookie", "domand_bid=fresh-bid; Path=/")
            .with_body(v4_body_with_key("2000-01-01T00:00:00+00:00", "fresh-key"))
            .expect(1)
            .create_async()
            .await;

        let session = Arc::new(SessionStore::empty());
        let client = client_for(&server, Arc::clone(&session));
        let err = client
            .resolve_hls(&page_with_key("some-key"), &rights_outputs())
            .await
            .unwrap_err();
        failing.assert_async().await;
        refetch.assert_async().await;
        assert!(
            matches!(err, ApiError::ServerError { status: 500, .. }),
            "{err:?}"
        );
    }

    #[tokio::test]
    async fn resolve_hls_does_not_retry_other_client_errors() {
        let mut server = mockito::Server::new_async().await;
        let forbidden = server
            .mock("POST", "/v1/watch/sm41984256/access-rights/hls")
            .match_query(mockito::Matcher::Any)
            .with_status(403)
            .with_body(r#"{"meta":{"status":403,"errorCode":"FORBIDDEN"}}"#)
            .expect(1)
            .create_async()
            .await;
        let refetch = server
            .mock("POST", "/v4/watch/sm41984256")
            .expect(0)
            .create_async()
            .await;

        let session = Arc::new(SessionStore::empty());
        let client = client_for(&server, Arc::clone(&session));
        let err = client
            .resolve_hls(&page_with_key("some-key"), &rights_outputs())
            .await
            .unwrap_err();
        forbidden.assert_async().await;
        refetch.assert_async().await;
        assert!(
            matches!(err, ApiError::ServerError { status: 403, .. }),
            "{err:?}"
        );
    }

    #[tokio::test]
    async fn resolve_hls_success_skips_the_refetch() {
        let mut server = mockito::Server::new_async().await;
        let rights = server
            .mock("POST", "/v1/watch/sm41984256/access-rights/hls")
            .match_query(mockito::Matcher::Any)
            .match_header("cookie", "domand_bid=playing-bid")
            .with_status(201)
            .with_body(RIGHTS_OK)
            .expect(1)
            .create_async()
            .await;
        let refetch = server
            .mock("POST", "/v4/watch/sm41984256")
            .expect(0)
            .create_async()
            .await;

        let session = Arc::new(SessionStore::empty());
        session.set_domand_bid("playing-bid".into());
        let client = client_for(&server, Arc::clone(&session));
        let hls = client
            .resolve_hls(&page_with_key("fresh-key"), &rights_outputs())
            .await
            .expect("rights");
        rights.assert_async().await;
        refetch.assert_async().await;
        assert!(hls.content_url.ends_with("master.m3u8"));
        assert_eq!(session.domand_bid().as_deref(), Some("playing-bid"));
    }

    #[tokio::test]
    async fn lazy_sends_no_side_effect_and_refetches_once_on_key_expiry() {
        let mut server = mockito::Server::new_async().await;
        let expired = server
            .mock("POST", "/v4/watch/lazy/sm41984256")
            .match_body(mockito::Matcher::PartialJson(serde_json::json!({
                "keyToken": "stale-key",
                "noSideEffect": true
            })))
            .with_status(400)
            .with_body(r#"{"meta":{"status":400,"errorCode":"KEY_EXPIRED"}}"#)
            .create_async()
            .await;
        let refetch = server
            .mock("POST", "/v4/watch/sm41984256")
            .with_status(200)
            .with_body(V4_API_SERIES)
            .create_async()
            .await;
        let fresh = server
            .mock("POST", "/v4/watch/lazy/sm41984256")
            .match_body(mockito::Matcher::PartialJson(serde_json::json!({
                "keyToken": "redacted-lazy-auth-key",
                "noSideEffect": true
            })))
            .with_status(200)
            .with_body(LAZY_USER_SERIES)
            .create_async()
            .await;

        let client = client_for(&server, Arc::new(SessionStore::empty()));
        let mut data = parse_watch_v4_response(V4_API_SERIES.as_bytes()).unwrap();
        data.lazy_key = Some("stale-key".into());
        client.enrich_with_lazy(&mut data).await;
        expired.assert_async().await;
        refetch.assert_async().await;
        fresh.assert_async().await;
        assert_eq!(data.series.as_ref().map(|s| s.id), Some(425178));
        assert_eq!(
            data.owner.as_ref().and_then(|o| o.nickname.as_deref()),
            Some("おやつ")
        );
    }

    #[tokio::test]
    async fn record_view_posts_the_action_track_id_with_the_session() {
        let mut server = mockito::Server::new_async().await;
        let mock = server
            .mock("POST", "/v4/watch/sm9/side-effect")
            .match_header("cookie", "user_session=user_session_1_abc")
            .match_body(mockito::Matcher::Json(
                serde_json::json!({ "actionTrackId": "Track00000_1" }),
            ))
            .with_status(200)
            .with_body(r#"{"meta":{"status":200}}"#)
            .create_async()
            .await;
        let session = Arc::new(SessionStore::empty());
        session.set("user_session_1_abc".into());
        let client = client_for(&server, session);
        client
            .record_view("sm9", "Track00000_1", false)
            .await
            .expect("side-effect");
        mock.assert_async().await;
    }

    #[tokio::test]
    async fn requests_storyboard_with_the_playback_key_and_session() {
        let mut server = mockito::Server::new_async().await;
        let content_url = "https://asset.domand.nicovideo.jp/abc/storyboard/1/storyboard/storyboard.json?session=s&Policy=p&Signature=g&Key-Pair-Id=K";
        let mock = server
            .mock("POST", "/v1/watch/sm9/access-rights/storyboard")
            .match_query(mockito::Matcher::UrlEncoded(
                "actionTrackId".into(),
                "Track00000_1".into(),
            ))
            .match_header("x-access-right-key", "key-1")
            .match_header("x-request-with", "nicovideo")
            .match_header("x-frontend-id", "6")
            .match_header("cookie", "user_session=user_session_1_abc")
            .match_body(mockito::Matcher::Exact(String::new()))
            .with_status(201)
            .with_body(format!(
                r#"{{"meta":{{"status":201}},"data":{{"contentUrl":"{content_url}","createTime":"2026-11-12T20:25:36+09:00","expireTime":"2026-11-12T23:25:36+09:00"}}}}"#
            ))
            .create_async()
            .await;
        let session = Arc::new(SessionStore::empty());
        session.set("user_session_1_abc".into());
        session.set_domand_bid("playing-bid".into());
        let client = client_for(&server, session);
        let access = client
            .request_storyboard("sm9", "key-1", Some("Track00000_1"))
            .await
            .expect("storyboard access");
        mock.assert_async().await;
        assert_eq!(access.content_url, content_url);
    }

    #[tokio::test]
    async fn storyboard_needs_a_login_and_keeps_the_playing_bid() {
        let server = mockito::Server::new_async().await;
        let guest = client_for(&server, Arc::new(SessionStore::empty()));
        assert_eq!(
            guest
                .fetch_storyboard("sm9", Some("k"), None)
                .await
                .unwrap(),
            None
        );

        let mut server = mockito::Server::new_async().await;
        let expired = server
            .mock("POST", "/v1/watch/sm41984256/access-rights/storyboard")
            .match_query(mockito::Matcher::Any)
            .with_status(400)
            .with_body(r#"{"meta":{"status":400,"errorCode":"INVALID_PARAMETER"}}"#)
            .create_async()
            .await;
        let refetch = server
            .mock("POST", "/v4/watch/sm41984256")
            .with_status(200)
            .with_header("set-cookie", "domand_bid=other-bid; Path=/")
            .with_body(V4_API_SERIES)
            .create_async()
            .await;
        let session = Arc::new(SessionStore::empty());
        session.set("user_session_1_abc".into());
        session.set_domand_bid("playing-bid".into());
        let client = client_for(&server, Arc::clone(&session));
        let sb = client
            .fetch_storyboard("sm41984256", Some("old-key"), Some("Track00000_1"))
            .await
            .expect("fallback");
        expired.assert_async().await;
        refetch.assert_async().await;
        assert_eq!(sb, None);
        assert_eq!(session.domand_bid().as_deref(), Some("playing-bid"));
    }
}
