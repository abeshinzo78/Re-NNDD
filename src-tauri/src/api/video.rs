use async_trait::async_trait;
use rand::Rng;
use regex::Regex;
use reqwest::header;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::HashSet, sync::OnceLock, time::Duration};

use crate::api::auth::SessionStore;
use crate::api::storyboard::{Storyboard, StoryboardAccess};
use crate::error::ApiError;

const WATCH_URL_BASE: &str = "https://www.nicovideo.jp/watch/";
const NVAPI_BASE: &str = "https://nvapi.nicovideo.jp";
const NICOVIDEO_ORIGIN: &str = "https://www.nicovideo.jp";
pub(crate) const FRONTEND_ID: &str = "6";
pub(crate) const FRONTEND_VERSION: &str = "0";
pub(crate) const BROWSER_UA: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 \
    (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const PREISSUED_MIN_REMAINING_SECS: i64 = 120;

fn meta_regex() -> &'static Regex {
    #[allow(clippy::expect_used)]
    fn build() -> Regex {
        Regex::new(r#"<meta name="server-response" content="([^"]*)""#)
            .expect("static regex compiles")
    }
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(build)
}

pub fn html_unescape(s: &str) -> String {
    let intermediate = s
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&#39;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&");
    fn numref_regex() -> &'static Regex {
        #[allow(clippy::expect_used)]
        fn build() -> Regex {
            Regex::new(r"&#(x?[0-9a-fA-F]+);").expect("static regex compiles")
        }
        static RE: OnceLock<Regex> = OnceLock::new();
        RE.get_or_init(build)
    }
    let re = numref_regex();
    let mut result = String::with_capacity(intermediate.len());
    let mut last = 0;
    for cap in re.captures_iter(&intermediate) {
        let Some(m) = cap.get(0) else { continue };
        let Some(num_match) = cap.get(1) else {
            continue;
        };
        let num_str = num_match.as_str();
        let code_point = if let Some(hex) = num_str
            .strip_prefix('x')
            .or_else(|| num_str.strip_prefix('X'))
        {
            u32::from_str_radix(hex, 16).ok()
        } else {
            num_str.parse::<u32>().ok()
        };
        result.push_str(&intermediate[last..m.start()]);
        if let Some(cp) = code_point {
            if let Some(ch) = char::from_u32(cp) {
                result.push(ch);
            } else {
                result.push_str(m.as_str());
            }
        } else {
            result.push_str(m.as_str());
        }
        last = m.end();
    }
    result.push_str(&intermediate[last..]);
    result
}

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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WatchPageData {
    pub video: WatchVideoMeta,
    pub owner: Option<WatchOwner>,
    pub domand: Option<DomandSetup>,
    pub nv_comment: Option<NvCommentSetup>,
    pub watch_track_id: Option<String>,
    pub series: Option<SeriesInfo>,
    #[serde(default)]
    pub is_guest: bool,
    #[serde(default)]
    pub preissued_hls: Option<HlsAccessRights>,
    #[serde(default)]
    pub lazy_key: Option<String>,
    #[serde(default)]
    pub genre: Option<WatchGenre>,
    #[serde(default)]
    pub ok_reason: Option<String>,
    #[serde(default)]
    pub viewer: Option<WatchViewer>,
    #[serde(default)]
    pub access: WatchAccess,
    #[serde(default)]
    pub is_storyboard_available: bool,
    #[serde(default)]
    pub initial_playback: Option<InitialPlayback>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InitialPlayback {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position_sec: Option<f64>,
}

impl InitialPlayback {
    pub fn resume_position(&self) -> Option<f64> {
        if self.kind != "resume" {
            return None;
        }
        self.position_sec.filter(|s| *s > 0.0)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SeriesInfo {
    pub id: i64,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thumbnail_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub items_count: Option<i64>,
    #[serde(default)]
    pub is_listed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prev_video: Option<SeriesVideoRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_video: Option<SeriesVideoRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_video: Option<SeriesVideoRef>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SeriesVideoRef {
    pub id: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thumbnail_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchVideoMeta {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    pub duration: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thumbnail_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub registered_at: Option<String>,
    #[serde(default)]
    pub is_deleted: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view_count: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comment_count: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mylist_count: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub like_count: Option<i64>,
    #[serde(default)]
    pub tags: Vec<VideoTag>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_type: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoTag {
    pub name: String,
    #[serde(default)]
    pub is_locked: bool,
    #[serde(default)]
    pub is_category: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchOwner {
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nickname: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchGenre {
    pub key: String,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchViewer {
    #[serde(default)]
    pub is_premium: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchAccess {
    #[serde(default)]
    pub is_authentication_required: bool,
    #[serde(default)]
    pub is_ppv: bool,
    #[serde(default)]
    pub is_admission: bool,
    #[serde(default)]
    pub is_premium_only: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DomandSetup {
    pub access_right_key: String,
    pub videos: Vec<MediaTrack>,
    pub audios: Vec<MediaTrack>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaTrack {
    pub id: String,
    #[serde(default)]
    pub is_available: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bit_rate: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quality_level: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NvCommentSetup {
    pub server: String,
    pub thread_key: String,
    pub params: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HlsAccessRights {
    pub content_url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub create_time: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expire_time: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct WatchLazyData {
    pub owner: Option<WatchOwner>,
    pub series: Option<SeriesInfo>,
}

impl WatchLazyData {
    pub fn apply_to(self, page: &mut WatchPageData) {
        if self.owner.is_some() {
            page.owner = self.owner;
        }
        if self.series.is_some() {
            page.series = self.series;
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QualityCandidate {
    pub video_track: String,
    pub audio_track: String,
    pub label: Option<String>,
}

#[async_trait]
pub trait WatchApi: Send + Sync {
    async fn fetch_watch_page(&self, video_id: &str) -> Result<WatchPageData, ApiError>;
    async fn fetch_hls(
        &self,
        video_id: &str,
        access_right_key: &str,
        video_track: &str,
        audio_track: &str,
    ) -> Result<HlsAccessRights, ApiError>;
    async fn fetch_hls_outputs(
        &self,
        video_id: &str,
        access_right_key: &str,
        action_track_id: Option<&str>,
        outputs: &[(String, String)],
    ) -> Result<HlsAccessRights, ApiError>;
}

pub struct NiconicoWatchClient {
    http: reqwest::Client,
    watch_base: String,
    hls_base: String,
    nvapi_base: String,
    session: std::sync::Arc<SessionStore>,
}

enum LazyFailure {
    KeyExpired,
    Other(ApiError),
}

impl NiconicoWatchClient {
    pub fn new(session: std::sync::Arc<SessionStore>) -> Result<Self, ApiError> {
        Self::with_endpoints(WATCH_URL_BASE, NVAPI_BASE, session)
    }

    pub fn with_bases(
        watch_base: &str,
        hls_base: &str,
        session: std::sync::Arc<SessionStore>,
    ) -> Result<Self, ApiError> {
        let trimmed = hls_base.trim_end_matches('/');
        let nvapi_base = trimmed.strip_suffix("/v1/watch").unwrap_or(trimmed);
        Self::build(watch_base, hls_base, nvapi_base, session)
    }

    pub fn with_endpoints(
        watch_base: &str,
        nvapi_base: &str,
        session: std::sync::Arc<SessionStore>,
    ) -> Result<Self, ApiError> {
        let nvapi_base = nvapi_base.trim_end_matches('/');
        let hls_base = format!("{nvapi_base}/v1/watch/");
        Self::build(watch_base, &hls_base, nvapi_base, session)
    }

    fn build(
        watch_base: &str,
        hls_base: &str,
        nvapi_base: &str,
        session: std::sync::Arc<SessionStore>,
    ) -> Result<Self, ApiError> {
        let http = reqwest::Client::builder()
            .user_agent(BROWSER_UA)
            .gzip(true)
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(REQUEST_TIMEOUT)
            .build()?;
        Ok(Self {
            http,
            watch_base: watch_base.to_string(),
            hls_base: hls_base.to_string(),
            nvapi_base: nvapi_base.trim_end_matches('/').to_string(),
            session,
        })
    }

    fn v4_post(&self, url: &str) -> reqwest::RequestBuilder {
        self.http
            .post(url)
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::ACCEPT, "application/json")
            .header(header::REFERER, format!("{NICOVIDEO_ORIGIN}/"))
            .header("X-Frontend-Id", FRONTEND_ID)
            .header("X-Frontend-Version", FRONTEND_VERSION)
            .header("X-Request-With", NICOVIDEO_ORIGIN)
            .header("X-Niconico-Language", "ja-jp")
    }

    pub async fn fetch_watch_data(&self, video_id: &str) -> Result<WatchPageData, ApiError> {
        ensure_valid_video_id(video_id)?;
        match self.fetch_watch_v4(video_id).await {
            Ok(data) => Ok(data),
            Err(refused @ ApiError::WatchRefused { .. }) => Err(refused),
            Err(primary) => {
                tracing::warn!(
                    video_id,
                    error = %primary,
                    "watch v4 API failed; falling back to the watch page"
                );
                match self.fetch_watch_page(video_id).await {
                    Ok(data) => Ok(data),
                    Err(refused @ ApiError::WatchRefused { .. }) => Err(refused),
                    Err(fallback) => {
                        tracing::warn!(video_id, error = %fallback, "watch page fallback failed too");
                        Err(primary)
                    }
                }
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
        let mut request = self.v4_post(&url);
        if let Some(cookie) = session_cookie {
            request = request.header(header::COOKIE, cookie);
        }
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
        let (Some(key), Some(track)) = (page.lazy_key.as_deref(), page.watch_track_id.as_deref())
        else {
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
                let (Some(key), Some(track)) =
                    (fresh.lazy_key.as_deref(), fresh.watch_track_id.as_deref())
                else {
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
        let mut request = self.v4_post(&url);
        if !guest {
            if let Some(cookie) = self.session.session_cookie() {
                request = request.header(header::COOKIE, cookie);
            }
        }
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
            if nvapi_error_code(&bytes).as_deref() == Some("KEY_EXPIRED") {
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
        let mut request = self.v4_post(&url);
        if !as_guest {
            if let Some(cookie) = self.session.session_cookie() {
                request = request.header(header::COOKIE, cookie);
            }
        }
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

        let action_track_id = action_track_id
            .filter(|id| !id.trim().is_empty())
            .map(str::to_string)
            .unwrap_or_else(random_action_track_id);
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

        let mut request = self
            .http
            .post(&url)
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::ACCEPT, "application/json;charset=utf-8")
            .header("X-Access-Right-Key", access_right_key)
            .header("X-Frontend-Id", FRONTEND_ID)
            .header("X-Frontend-Version", FRONTEND_VERSION)
            .header("X-Request-With", "nicovideo")
            .header("X-Niconico-Language", "ja-jp");
        let mut cookie_parts = Vec::with_capacity(2);
        if with_session {
            if let Some(cookie) = self.session.session_cookie() {
                cookie_parts.push(cookie);
            }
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
        let action_track_id = action_track_id
            .filter(|id| !id.trim().is_empty())
            .map(str::to_string)
            .unwrap_or_else(random_action_track_id);
        let url = format!(
            "{}{video_id}/access-rights/storyboard?actionTrackId={}",
            self.hls_base,
            urlencoding_simple(&action_track_id)
        );
        let mut request = self
            .http
            .post(&url)
            .header(header::ACCEPT, "application/json;charset=utf-8")
            .header("X-Access-Right-Key", access_right_key)
            .header("X-Frontend-Id", FRONTEND_ID)
            .header("X-Frontend-Version", FRONTEND_VERSION)
            .header("X-Request-With", "nicovideo")
            .header("X-Niconico-Language", "ja-jp");
        if let Some(cookie) = self.session.session_cookie() {
            request = request.header(header::COOKIE, cookie);
        }
        let response = request.send().await?;
        let status = response.status();
        let bytes = response.bytes().await?;
        if !status.is_success() {
            let detail = nvapi_error_code(&bytes)
                .unwrap_or_else(|| String::from_utf8_lossy(&bytes).chars().take(200).collect());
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
            .header(header::REFERER, format!("{NICOVIDEO_ORIGIN}/"))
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
        let mut request = self
            .http
            .get(&url)
            .header(header::ACCEPT, "text/html,application/xhtml+xml");
        if let Some(cookie) = self.session.cookie_header() {
            request = request.header(header::COOKIE, cookie);
        }

        let response = request.send().await?;
        let status = response.status();
        let body = response.text().await?;

        if !status.is_success() {
            return Err(ApiError::ServerError {
                status: status.as_u16(),
                message: format!("watch page returned {status}"),
            });
        }

        parse_watch_html(&body)
    }

    async fn fetch_hls(
        &self,
        video_id: &str,
        access_right_key: &str,
        video_track: &str,
        audio_track: &str,
    ) -> Result<HlsAccessRights, ApiError> {
        self.fetch_hls_outputs(
            video_id,
            access_right_key,
            None,
            &[(video_track.to_string(), audio_track.to_string())],
        )
        .await
    }

    async fn fetch_hls_outputs(
        &self,
        video_id: &str,
        access_right_key: &str,
        action_track_id: Option<&str>,
        outputs: &[(String, String)],
    ) -> Result<HlsAccessRights, ApiError> {
        self.request_access_rights(
            video_id,
            access_right_key,
            action_track_id,
            outputs,
            self.session.is_set(),
        )
        .await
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
    match time::OffsetDateTime::parse(raw, &time::format_description::well_known::Rfc3339) {
        Ok(at) => at.unix_timestamp() - time::OffsetDateTime::now_utc().unix_timestamp() < secs,
        Err(_) => false,
    }
}

fn nvapi_error_code(body: &[u8]) -> Option<String> {
    let value: Value = serde_json::from_slice(body).ok()?;
    value
        .pointer("/meta/errorCode")
        .and_then(Value::as_str)
        .map(String::from)
}

fn watch_http_error(label: &str, status: u16, body: &[u8]) -> ApiError {
    let parsed: Option<Value> = serde_json::from_slice(body).ok();
    let error_code = parsed
        .as_ref()
        .and_then(|v| v.pointer("/meta/errorCode"))
        .and_then(Value::as_str)
        .map(String::from);
    let reason_code = parsed
        .as_ref()
        .and_then(|v| v.pointer("/data/reasonCode"))
        .and_then(Value::as_str)
        .map(String::from);
    let definitive = matches!(status, 403 | 404 | 410)
        || error_code.as_deref() == Some("MAINTENANCE")
        || reason_code.is_some();
    if definitive {
        return ApiError::WatchRefused {
            status,
            message: watch_refusal_message(status, error_code.as_deref(), reason_code.as_deref()),
            error_code,
            reason_code,
        };
    }
    let detail: String = String::from_utf8_lossy(body).chars().take(300).collect();
    ApiError::ServerError {
        status,
        message: format!("{label} returned {status}: {detail}"),
    }
}

pub fn watch_refusal_message(
    status: u16,
    error_code: Option<&str>,
    reason_code: Option<&str>,
) -> String {
    let base = match reason_code {
        Some("ADMINISTRATOR_DELETE_VIDEO") => "この動画は運営によって削除されています",
        Some("RIGHT_HOLDER_DELETE_VIDEO") => "この動画は権利者の申し立てにより削除されています",
        Some("CONTRACT_DELETE_VIDEO") => "この動画は契約の都合により削除されています",
        Some("DELETED_VIDEO") | Some("OWNER_DELETE_VIDEO") => {
            "この動画は投稿者によって削除されています"
        }
        Some("PRIVATE_VIDEO") | Some("HIDDEN_VIDEO") => "この動画は非公開です",
        Some("DOMESTIC_VIDEO") => "この動画は日本国内からのみ視聴できます",
        Some("NOT_FOUND") => "動画が見つかりません（削除されたか、ID が間違っています）",
        _ => match (status, error_code) {
            (_, Some("MAINTENANCE")) => {
                "ニコニコ動画はメンテナンス中です。しばらくしてから再度お試しください"
            }
            (404, _) | (_, Some("NOT_FOUND")) => {
                "動画が見つかりません（削除されたか、ID が間違っています）"
            }
            (401, _) => "この動画の視聴にはログインが必要です",
            _ => "この動画は視聴できません（削除・非公開・視聴制限など）",
        },
    };
    let codes: Vec<&str> = [error_code, reason_code].into_iter().flatten().collect();
    if codes.is_empty() {
        format!("{base} (HTTP {status})")
    } else {
        format!("{base} (HTTP {status} {})", codes.join(" / "))
    }
}

pub fn playback_unavailable_message(page: &WatchPageData) -> String {
    let premium_viewer = page.viewer.as_ref().is_some_and(|v| v.is_premium);
    if page.video.is_deleted {
        return "この動画は削除されています".into();
    }
    if page.access.is_admission {
        return "チャンネル会員限定の動画です（チャンネルへの入会が必要です）".into();
    }
    if page.access.is_ppv {
        return "有料 (レンタル・購入) の動画です".into();
    }
    if page.access.is_premium_only && !premium_viewer {
        return "プレミアム会員限定の動画です".into();
    }
    if page.is_guest && page.access.is_authentication_required {
        return "この動画の視聴にはログインが必要です".into();
    }
    match page.ok_reason.as_deref() {
        Some("PAYMENT_PREVIEW_SUPPORTED") => {
            "有料動画のため、プレビュー以外は再生できません".into()
        }
        _ => {
            "この動画は再生情報が取得できません（削除済み・プレミアム限定・要ログインなど）".into()
        }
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

fn is_valid_video_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

pub(crate) fn ensure_valid_video_id(video_id: &str) -> Result<(), ApiError> {
    if is_valid_video_id(video_id) {
        Ok(())
    } else {
        Err(ApiError::InvalidQuery(format!(
            "invalid video id {video_id:?}"
        )))
    }
}

pub fn parse_watch_html(html: &str) -> Result<WatchPageData, ApiError> {
    let captures = meta_regex().captures(html).ok_or_else(|| {
        ApiError::ResponseShape("watch page missing <meta name=\"server-response\">".into())
    })?;
    let raw = captures
        .get(1)
        .ok_or_else(|| ApiError::ResponseShape("server-response capture group missing".into()))?
        .as_str();
    let decoded = html_unescape(raw);
    let value: Value = serde_json::from_str(&decoded)
        .map_err(|e| ApiError::ResponseShape(format!("server-response JSON parse failed: {e}")))?;
    if let Some(v4) = value.pointer("/data/response/$watchV4/data") {
        return project_watch_v4(v4);
    }
    project_watch_data(&value)
}

pub fn parse_watch_v4_response(bytes: &[u8]) -> Result<WatchPageData, ApiError> {
    let root: Value = serde_json::from_slice(bytes)
        .map_err(|e| ApiError::ResponseShape(format!("watch v4 JSON parse failed: {e}")))?;
    let data = root
        .get("data")
        .filter(|d| d.is_object())
        .ok_or_else(|| ApiError::ResponseShape("watch v4 response has no data".into()))?;
    project_watch_v4(data)
}

pub fn parse_watch_lazy_response(bytes: &[u8]) -> Result<WatchLazyData, ApiError> {
    let root: Value = serde_json::from_slice(bytes)
        .map_err(|e| ApiError::ResponseShape(format!("watch lazy JSON parse failed: {e}")))?;
    let data = root
        .get("data")
        .filter(|d| d.is_object())
        .ok_or_else(|| ApiError::ResponseShape("watch lazy response has no data".into()))?;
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

fn non_empty_str(value: Option<&Value>) -> Option<String> {
    value
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
}

fn bool_at(value: &Value, pointer: &str) -> bool {
    value
        .pointer(pointer)
        .and_then(Value::as_bool)
        .unwrap_or(false)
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
        id: video_node
            .get("id")
            .and_then(Value::as_str)
            .ok_or_else(|| ApiError::ResponseShape("video.id missing".into()))?
            .to_string(),
        title: video_node
            .get("title")
            .and_then(Value::as_str)
            .ok_or_else(|| ApiError::ResponseShape("video.title missing".into()))?
            .to_string(),
        description: video_node
            .get("description")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        duration: video_node
            .get("duration")
            .and_then(Value::as_i64)
            .ok_or_else(|| ApiError::ResponseShape("video.duration missing".into()))?,
        thumbnail_url,
        registered_at: non_empty_str(video_node.get("registeredAt")),
        is_deleted: bool_at(video_node, "/permission/isDeleted"),
        view_count: video_node.pointer("/count/view").and_then(Value::as_i64),
        comment_count: video_node.pointer("/count/comment").and_then(Value::as_i64),
        mylist_count: video_node.pointer("/count/mylist").and_then(Value::as_i64),
        like_count: video_node.pointer("/count/like").and_then(Value::as_i64),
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

    let viewer = data
        .get("viewer")
        .filter(|v| v.is_object())
        .map(|v| WatchViewer {
            is_premium: v.get("isPremium").and_then(Value::as_bool).unwrap_or(false),
        });

    Ok(WatchPageData {
        video,
        owner: data
            .pointer("/metadata/jsonLd/owner")
            .and_then(parse_json_ld_owner),
        domand,
        nv_comment: data
            .pointer("/comment/nvComment")
            .and_then(parse_nv_comment),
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
        id: video_node
            .get("id")
            .and_then(Value::as_str)
            .ok_or_else(|| ApiError::ResponseShape("video.id missing".into()))?
            .to_string(),
        title: video_node
            .get("title")
            .and_then(Value::as_str)
            .ok_or_else(|| ApiError::ResponseShape("video.title missing".into()))?
            .to_string(),
        description: video_node
            .get("description")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        duration: video_node
            .get("duration")
            .and_then(Value::as_i64)
            .ok_or_else(|| ApiError::ResponseShape("video.duration missing".into()))?,
        thumbnail_url: video_node
            .pointer("/thumbnail/url")
            .and_then(Value::as_str)
            .map(|s| s.to_string())
            .or_else(|| {
                video_node
                    .pointer("/thumbnail/largeUrl")
                    .and_then(Value::as_str)
                    .map(|s| s.to_string())
            }),
        registered_at: video_node
            .get("registeredAt")
            .and_then(Value::as_str)
            .map(|s| s.to_string()),
        is_deleted: video_node
            .get("isDeleted")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        view_count: video_node.pointer("/count/view").and_then(Value::as_i64),
        comment_count: video_node.pointer("/count/comment").and_then(Value::as_i64),
        mylist_count: video_node.pointer("/count/mylist").and_then(Value::as_i64),
        like_count: video_node.pointer("/count/like").and_then(Value::as_i64),
        tags: parse_tags(response.pointer("/tag/items")),
        content_type: video_node
            .get("contentType")
            .and_then(Value::as_str)
            .map(|s| s.to_string()),
    };

    let owner = response
        .get("owner")
        .and_then(parse_owner)
        .or_else(|| response.get("channel").and_then(parse_v3_channel_owner));
    let domand = response.pointer("/media/domand").and_then(parse_domand);
    let nv_comment = response
        .pointer("/comment/nvComment")
        .and_then(parse_nv_comment);
    let watch_track_id = response
        .pointer("/client/watchTrackId")
        .and_then(Value::as_str)
        .map(String::from);

    let series = response.get("series").and_then(|s| {
        Some(SeriesInfo {
            id: s.get("id")?.as_i64()?,
            title: s.get("title")?.as_str()?.to_string(),
            description: s
                .get("description")
                .and_then(Value::as_str)
                .map(String::from),
            thumbnail_url: s
                .pointer("/thumbnail/url")
                .and_then(Value::as_str)
                .map(String::from)
                .or_else(|| {
                    s.get("thumbnailUrl")
                        .and_then(Value::as_str)
                        .map(String::from)
                }),
            items_count: s.get("itemsCount").and_then(Value::as_i64),
            is_listed: s.get("isListed").and_then(Value::as_bool).unwrap_or(true),
            prev_video: None,
            next_video: None,
            first_video: None,
        })
    });

    let viewer = response
        .get("viewer")
        .filter(|v| v.is_object())
        .map(|v| WatchViewer {
            is_premium: v.get("isPremium").and_then(Value::as_bool).unwrap_or(false),
        });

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

pub fn json_value_as_id_string(v: &Value) -> Option<String> {
    v.as_i64()
        .map(|n| n.to_string())
        .or_else(|| v.as_str().map(String::from))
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
        id: node.get("id").and_then(|v| {
            v.as_i64()
                .or_else(|| v.as_str().and_then(|s| s.parse::<i64>().ok()))
        })?,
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

fn parse_nv_comment(node: &Value) -> Option<NvCommentSetup> {
    Some(NvCommentSetup {
        server: node.get("server")?.as_str()?.to_string(),
        thread_key: node.get("threadKey")?.as_str()?.to_string(),
        params: node.get("params").cloned().unwrap_or(Value::Null),
    })
}

#[derive(Debug, Clone, Default)]
struct AuthorizedQualities {
    videos: HashSet<String>,
    audios: HashSet<String>,
}

fn authorized_qualities(access_right_key: &str) -> Option<AuthorizedQualities> {
    let payload = access_right_key.split('.').nth(1)?;
    let bytes = base64url_decode(payload)?;
    let value: Value = serde_json::from_slice(&bytes).ok()?;

    Some(AuthorizedQualities {
        videos: string_set(value.get("v")),
        audios: string_set(value.get("a")),
    })
}

fn string_set(value: Option<&Value>) -> HashSet<String> {
    value
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(String::from)
                .collect()
        })
        .unwrap_or_default()
}

fn base64url_decode(input: &str) -> Option<Vec<u8>> {
    let mut buffer = 0u32;
    let mut bits = 0u8;
    let mut out = Vec::with_capacity(input.len() * 3 / 4);

    for byte in input.bytes() {
        if byte == b'=' {
            break;
        }
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'-' => 62,
            b'_' => 63,
            _ => return None,
        } as u32;

        buffer = (buffer << 6) | value;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
            buffer &= (1 << bits) - 1;
        }
    }

    Some(out)
}

fn is_authorized_track(track: &MediaTrack, allowed: &HashSet<String>) -> bool {
    allowed.is_empty() || allowed.contains(&track.id)
}

pub fn quality_candidates(domand: &DomandSetup) -> Vec<QualityCandidate> {
    let authorized = authorized_qualities(&domand.access_right_key).unwrap_or_default();

    let mut videos: Vec<&MediaTrack> = domand
        .videos
        .iter()
        .filter(|v| v.is_available && is_authorized_track(v, &authorized.videos))
        .collect();
    videos.sort_by(|a, b| {
        b.quality_level
            .unwrap_or(0)
            .cmp(&a.quality_level.unwrap_or(0))
            .then_with(|| b.bit_rate.unwrap_or(0).cmp(&a.bit_rate.unwrap_or(0)))
    });

    let mut audios: Vec<&MediaTrack> = domand
        .audios
        .iter()
        .filter(|a| a.is_available && is_authorized_track(a, &authorized.audios))
        .collect();
    audios.sort_by(|a, b| {
        b.quality_level
            .unwrap_or(0)
            .cmp(&a.quality_level.unwrap_or(0))
            .then_with(|| b.bit_rate.unwrap_or(0).cmp(&a.bit_rate.unwrap_or(0)))
    });

    let mut candidates = Vec::new();
    for video in videos {
        for audio in &audios {
            candidates.push(QualityCandidate {
                video_track: video.id.clone(),
                audio_track: audio.id.clone(),
                label: video.label.clone(),
            });
        }
    }
    candidates
}

pub fn pick_best_quality(domand: &DomandSetup) -> Option<(String, String, Option<String>)> {
    quality_candidates(domand)
        .into_iter()
        .next()
        .map(|candidate| {
            (
                candidate.video_track,
                candidate.audio_track,
                candidate.label,
            )
        })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn expires_within_reads_rfc3339() {
        assert!(expires_within(Some("2000-01-01T00:00:00Z"), 60));
        assert!(!expires_within(Some("2999-01-01T00:00:00+09:00"), 60));
        assert!(!expires_within(Some("not a date"), 60));
        assert!(!expires_within(None, 60));
    }

    const V4_PAGE_SM9: &str =
        include_str!("../../tests/fixtures/niconico/watch_page_v4_guest_sm9.html");
    const V4_API_SERIES: &str =
        include_str!("../../tests/fixtures/niconico/watch_v4_guest_sm41984256.json");
    const V4_API_CHANNEL: &str =
        include_str!("../../tests/fixtures/niconico/watch_v4_guest_so46975082.json");
    const LAZY_USER_SERIES: &str =
        include_str!("../../tests/fixtures/niconico/watch_lazy_user_series_sm41984256.json");
    const LAZY_CHANNEL: &str =
        include_str!("../../tests/fixtures/niconico/watch_lazy_channel_so46975082.json");
    const V4_DELETED: &str =
        include_str!("../../tests/fixtures/niconico/watch_v4_error_deleted_sm1.json");
    const V4_NOT_FOUND: &str =
        include_str!("../../tests/fixtures/niconico/watch_v4_error_not_found.json");

    fn build_fixture() -> String {
        let json = serde_json::json!({
            "data": {
                "response": {
                    "video": {
                        "id": "sm9",
                        "title": "テスト",
                        "description": "説明",
                        "duration": 320,
                        "isDeleted": false,
                        "contentType": "video",
                        "registeredAt": "2007-03-06T00:33:00+09:00",
                        "count": {"view": 100, "comment": 50, "mylist": 5},
                        "thumbnail": {"url": "https://example.test/thumb.jpg"}
                    },
                    "owner": {
                        "ownerType": "user",
                        "id": 12345,
                        "nickname": "投稿者",
                        "iconUrl": "https://example.test/icon.jpg"
                    },
                    "series": {
                        "id": 999,
                        "title": "テストシリーズ",
                        "description": "シリーズの説明文",
                        "thumbnailUrl": "https://example.test/series_thumb.jpg",
                        "itemsCount": 5,
                        "isListed": true
                    },
                    "client": {
                        "watchTrackId": "fixtureTrack_1234567890"
                    },
                    "tag": {
                        "items": [
                            {"name": "VOCALOID", "isLocked": true, "isCategory": false},
                            {"name": "初音ミク", "isLocked": false, "isCategory": false}
                        ]
                    },
                    "media": {
                        "domand": {
                            "accessRightKey": "eyJhbGciOiJIUzI1NiJ9.eyJ2IjpbInZpZGVvLWgyNjQtNzIwcCJdLCJhIjpbImF1ZGlvLWFhYy0xMjhrYnBzIl19.sig",
                            "videos": [
                                {"id": "video-h264-360p", "isAvailable": true, "label": "360p",
                                 "bitRate": 600000, "width": 640, "height": 360, "qualityLevel": 1},
                                {"id": "video-h264-720p", "isAvailable": true, "label": "720p",
                                 "bitRate": 2000000, "width": 1280, "height": 720, "qualityLevel": 3}
                            ],
                            "audios": [
                                {"id": "audio-aac-128kbps", "isAvailable": true,
                                 "bitRate": 128000, "qualityLevel": 1}
                            ]
                        }
                    },
                    "comment": {
                        "nvComment": {
                            "server": "https://public.nvcomment.nicovideo.jp",
                            "threadKey": "tk-abcdef",
                            "params": {"language": "ja-jp", "targets": []}
                        }
                    }
                }
            }
        });
        let escaped = serde_json::to_string(&json)
            .unwrap()
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;");
        format!(
            "<!DOCTYPE html><html><head>\n<meta name=\"server-response\" content=\"{escaped}\">\n</head></html>"
        )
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
    fn pick_best_quality_picks_highest() {
        let html = build_fixture();
        let data = parse_watch_html(&html).unwrap();
        let domand = data.domand.unwrap();
        let (vid, aud, label) = pick_best_quality(&domand).unwrap();
        assert_eq!(vid, "video-h264-720p");
        assert_eq!(aud, "audio-aac-128kbps");
        assert_eq!(label.as_deref(), Some("720p"));
    }

    #[test]
    fn pick_best_quality_respects_access_right_key() {
        let html = build_fixture().replace(
            "eyJ2IjpbInZpZGVvLWgyNjQtNzIwcCJdLCJhIjpbImF1ZGlvLWFhYy0xMjhrYnBzIl19",
            "eyJ2IjpbInZpZGVvLWgyNjQtMzYwcCJdLCJhIjpbImF1ZGlvLWFhYy0xMjhrYnBzIl19",
        );
        let data = parse_watch_html(&html).unwrap();
        let domand = data.domand.unwrap();
        let (vid, aud, label) = pick_best_quality(&domand).unwrap();
        assert_eq!(vid, "video-h264-360p");
        assert_eq!(aud, "audio-aac-128kbps");
        assert_eq!(label.as_deref(), Some("360p"));
    }

    #[test]
    fn rejects_html_without_meta() {
        let err = parse_watch_html("<html></html>").unwrap_err();
        assert!(matches!(err, ApiError::ResponseShape(_)));
    }

    #[test]
    fn rejects_invalid_video_id() {
        assert!(!is_valid_video_id(""));
        assert!(!is_valid_video_id("../etc/passwd"));
        assert!(is_valid_video_id("sm9"));
        assert!(is_valid_video_id("so12345"));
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
        let best = pick_best_quality(&domand).expect("a playable pair");
        assert_eq!(best.0, "video-h264-360p");

        let nv = data.nv_comment.expect("nvComment");
        assert_eq!(nv.server, "https://public.nvcomment.nicovideo.jp");
        assert_eq!(nv.params["targets"].as_array().map(Vec::len), Some(3));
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
    fn maps_refusals_to_readable_messages() {
        let deleted = watch_http_error("watch v4", 403, V4_DELETED.as_bytes());
        match deleted {
            ApiError::WatchRefused {
                status,
                reason_code,
                message,
                ..
            } => {
                assert_eq!(status, 403);
                assert_eq!(reason_code.as_deref(), Some("ADMINISTRATOR_DELETE_VIDEO"));
                assert!(message.contains("運営"), "{message}");
            }
            other => panic!("expected WatchRefused, got {other:?}"),
        }
        let missing = watch_http_error("watch v4", 404, V4_NOT_FOUND.as_bytes());
        assert!(
            matches!(&missing, ApiError::WatchRefused { message, .. } if message.contains("見つかりません")),
            "{missing:?}"
        );
        let bad = watch_http_error(
            "watch v4",
            400,
            br#"{"meta":{"status":400,"errorCode":"INVALID_PARAMETER"}}"#,
        );
        assert!(matches!(bad, ApiError::ServerError { status: 400, .. }));
        let maintenance = watch_http_error(
            "watch v4",
            503,
            br#"{"meta":{"status":503,"errorCode":"MAINTENANCE"}}"#,
        );
        assert!(
            matches!(&maintenance, ApiError::WatchRefused { message, .. } if message.contains("メンテナンス")),
            "{maintenance:?}"
        );
    }

    #[test]
    fn explains_why_media_is_missing() {
        let mut data = parse_watch_v4_response(V4_API_SERIES.as_bytes()).unwrap();
        data.domand = None;
        data.access.is_admission = true;
        assert!(playback_unavailable_message(&data).contains("チャンネル会員限定"));
        data.access.is_admission = false;
        data.access.is_premium_only = true;
        assert!(playback_unavailable_message(&data).contains("プレミアム"));
        data.viewer = Some(WatchViewer { is_premium: true });
        data.access.is_premium_only = true;
        assert!(!playback_unavailable_message(&data).contains("プレミアム会員限定"));
    }

    #[test]
    fn normalizes_owner_ids() {
        assert_eq!(normalize_owner_id("channel", "ch2650183"), "2650183");
        assert_eq!(normalize_owner_id("channel", "2650183"), "2650183");
        assert_eq!(normalize_owner_id("channel", "chiifuyo"), "chiifuyo");
        assert_eq!(normalize_owner_id("user", "ch123"), "ch123");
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
    async fn falls_back_to_the_watch_page_when_v4_is_rejected() {
        let mut server = mockito::Server::new_async().await;
        let v4 = server
            .mock("POST", "/v4/watch/sm9")
            .with_status(400)
            .with_body(r#"{"meta":{"status":400,"errorCode":"INVALID_PARAMETER"}}"#)
            .create_async()
            .await;
        let page = server
            .mock("GET", "/watch/sm9")
            .with_status(200)
            .with_body(V4_PAGE_SM9)
            .create_async()
            .await;

        let client = client_for(&server, Arc::new(SessionStore::empty()));
        let data = client.fetch_watch_data("sm9").await.expect("fallback");
        v4.assert_async().await;
        page.assert_async().await;
        assert_eq!(data.video.id, "sm9");
    }

    #[tokio::test]
    async fn refusals_do_not_fall_back() {
        let mut server = mockito::Server::new_async().await;
        let _v4 = server
            .mock("POST", "/v4/watch/sm1")
            .with_status(403)
            .with_body(V4_DELETED)
            .create_async()
            .await;
        let page = server
            .mock("GET", "/watch/sm1")
            .expect(0)
            .create_async()
            .await;

        let client = client_for(&server, Arc::new(SessionStore::empty()));
        let err = client.fetch_watch_data("sm1").await.unwrap_err();
        page.assert_async().await;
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
