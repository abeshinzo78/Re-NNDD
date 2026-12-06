use std::sync::Arc;
use std::time::Duration;

use reqwest::header;
use serde_json::Value;

use crate::api::auth::SessionStore;
use crate::api::thumbinfo::{
    parse_thumbinfo_outcome, ThumbinfoOutcome, ACCEPT as THUMBINFO_ACCEPT,
};
use crate::api::video::{random_action_track_id, BROWSER_UA, FRONTEND_ID, FRONTEND_VERSION};
use crate::error::ApiError;

const THUMBINFO_BASE: &str = "https://ext.nicovideo.jp";
const NVAPI_BASE: &str = "https://nvapi.nicovideo.jp";
const WATCH_BASE: &str = "https://www.nicovideo.jp";
const CDN_BASE: &str = "https://nicovideo.cdn.nimg.jp";
const NICOVIDEO_ORIGIN: &str = "https://www.nicovideo.jp";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ThumbResolution {
    Found(String),
    NotFound,
    Unresolved,
}

struct WatchThumbs {
    primary: Vec<String>,
    alt_host: Vec<String>,
}

pub struct ThumbnailResolver {
    http: reqwest::Client,
    thumbinfo_base: String,
    nvapi_base: String,
    watch_base: String,
    cdn_base: String,
    session: Arc<SessionStore>,
}

impl ThumbnailResolver {
    pub fn new(session: Arc<SessionStore>) -> Result<Self, ApiError> {
        Self::with_bases(THUMBINFO_BASE, NVAPI_BASE, WATCH_BASE, CDN_BASE, session)
    }

    pub fn with_bases(
        thumbinfo_base: &str,
        nvapi_base: &str,
        watch_base: &str,
        cdn_base: &str,
        session: Arc<SessionStore>,
    ) -> Result<Self, ApiError> {
        let http = reqwest::Client::builder()
            .user_agent(BROWSER_UA)
            .gzip(true)
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(30))
            .build()?;
        Ok(Self {
            http,
            thumbinfo_base: thumbinfo_base.trim_end_matches('/').to_string(),
            nvapi_base: nvapi_base.trim_end_matches('/').to_string(),
            watch_base: watch_base.trim_end_matches('/').to_string(),
            cdn_base: cdn_base.trim_end_matches('/').to_string(),
            session,
        })
    }

    pub async fn resolve(&self, video_id: &str) -> ThumbResolution {
        let mut tried: Vec<String> = Vec::new();
        let mut alt_host: Vec<String> = Vec::new();

        match self.thumbinfo_candidate(video_id).await {
            ThumbinfoOutcome::Found(url) => {
                if self.verify(&url, &mut tried).await {
                    return ThumbResolution::Found(url);
                }
            }
            ThumbinfoOutcome::NotFound => return ThumbResolution::NotFound,
            ThumbinfoOutcome::Unknown => {}
        }

        if self.session.is_set() {
            if let Some(thumbs) = self.watch_v4_thumbs(video_id).await {
                if let Some(url) = self.first_verified(&thumbs.primary, &mut tried).await {
                    return ThumbResolution::Found(url);
                }
                alt_host.extend(thumbs.alt_host);
            }
        }

        if let Some(thumbs) = self.watch_v3_guest_thumbs(video_id).await {
            if let Some(url) = self.first_verified(&thumbs.primary, &mut tried).await {
                return ThumbResolution::Found(url);
            }
            alt_host.extend(thumbs.alt_host);
        }

        if let Some(url) = self.first_verified(&alt_host, &mut tried).await {
            return ThumbResolution::Found(url);
        }

        if let Some(num) = cdn_thumbnail_number(video_id) {
            let url = format!("{}/thumbnails/{num}/{num}", self.cdn_base);
            if self.verify(&url, &mut tried).await {
                return ThumbResolution::Found(url);
            }
        }

        ThumbResolution::Unresolved
    }

    async fn thumbinfo_candidate(&self, video_id: &str) -> ThumbinfoOutcome {
        let url = format!("{}/api/getthumbinfo/{video_id}", self.thumbinfo_base);
        let mut req = self.http.get(&url).header(header::ACCEPT, THUMBINFO_ACCEPT);
        if let Some(cookie) = self.session.cookie_header() {
            req = req.header(header::COOKIE, cookie);
        }
        let resp = match req.send().await {
            Ok(r) => r,
            Err(_) => return ThumbinfoOutcome::Unknown,
        };
        if !resp.status().is_success() {
            return ThumbinfoOutcome::Unknown;
        }
        match resp.text().await {
            Ok(body) => parse_thumbinfo_outcome(&body),
            Err(_) => ThumbinfoOutcome::Unknown,
        }
    }

    async fn watch_v4_thumbs(&self, video_id: &str) -> Option<WatchThumbs> {
        let url = format!("{}/v4/watch/{video_id}", self.nvapi_base);
        let body = serde_json::json!({ "actionTrackId": random_action_track_id() });
        let mut req = self
            .http
            .post(&url)
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::ACCEPT, "application/json")
            .header(header::REFERER, format!("{NICOVIDEO_ORIGIN}/"))
            .header("X-Frontend-Id", FRONTEND_ID)
            .header("X-Frontend-Version", FRONTEND_VERSION)
            .header("X-Request-With", NICOVIDEO_ORIGIN)
            .header("X-Niconico-Language", "ja-jp");
        if let Some(cookie) = self.session.session_cookie() {
            req = req.header(header::COOKIE, cookie);
        }
        let resp = req.json(&body).send().await.ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let root: Value = resp.json().await.ok()?;
        let thumb = root.pointer("/data/video/thumbnail")?;
        Some(WatchThumbs {
            primary: pick(thumb, &["normal", "large", "middle", "short"]),
            alt_host: pick(thumb, &["player", "ogp"]),
        })
    }

    async fn watch_v3_guest_thumbs(&self, video_id: &str) -> Option<WatchThumbs> {
        let url = format!(
            "{}/api/watch/v3_guest/{video_id}?actionTrackId={}",
            self.watch_base,
            random_action_track_id()
        );
        let resp = self
            .http
            .get(&url)
            .header(header::ACCEPT, "application/json, */*;q=0.8")
            .header(header::REFERER, format!("{NICOVIDEO_ORIGIN}/"))
            .header("X-Frontend-Id", FRONTEND_ID)
            .header("X-Frontend-Version", FRONTEND_VERSION)
            .header("X-Request-With", NICOVIDEO_ORIGIN)
            .header("X-Niconico-Language", "ja-jp")
            .send()
            .await
            .ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let root: Value = resp.json().await.ok()?;
        let thumb = root
            .pointer("/data/video/thumbnail")
            .or_else(|| root.pointer("/data/response/video/thumbnail"))?;
        Some(WatchThumbs {
            primary: pick(thumb, &["url", "largeUrl", "middleUrl", "short"]),
            alt_host: pick(thumb, &["player", "ogp"]),
        })
    }

    async fn first_verified(
        &self,
        candidates: &[String],
        tried: &mut Vec<String>,
    ) -> Option<String> {
        for url in candidates {
            if self.verify(url, tried).await {
                return Some(url.clone());
            }
        }
        None
    }

    async fn verify(&self, url: &str, tried: &mut Vec<String>) -> bool {
        if tried.iter().any(|u| u == url) {
            return false;
        }
        tried.push(url.to_string());
        let resp = match self
            .http
            .get(url)
            .header(header::RANGE, "bytes=0-0")
            .header(header::ACCEPT, "image/*,*/*;q=0.8")
            .send()
            .await
        {
            Ok(r) => r,
            Err(_) => return false,
        };
        if !resp.status().is_success() {
            return false;
        }
        match resp
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
        {
            Some(ct) => ct.starts_with("image/"),
            None => true,
        }
    }
}

fn pick(thumb: &Value, keys: &[&str]) -> Vec<String> {
    keys.iter()
        .filter_map(|k| {
            thumb
                .get(*k)
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(String::from)
        })
        .collect()
}

fn cdn_thumbnail_number(video_id: &str) -> Option<&str> {
    let num = video_id
        .strip_prefix("sm")
        .or_else(|| video_id.strip_prefix("nm"))?;
    if !num.is_empty() && num.chars().all(|c| c.is_ascii_digit()) {
        Some(num)
    } else {
        None
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn guest_session() -> Arc<SessionStore> {
        Arc::new(SessionStore::empty())
    }

    fn logged_in_session() -> Arc<SessionStore> {
        let store = SessionStore::empty();
        store.set("testsessiontoken123".to_string());
        Arc::new(store)
    }

    fn resolver(server: &mockito::Server, session: Arc<SessionStore>) -> ThumbnailResolver {
        let base = server.url();
        ThumbnailResolver::with_bases(&base, &base, &base, &base, session).unwrap()
    }

    async fn image_mock(server: &mut mockito::Server, path: &str, status: usize) -> mockito::Mock {
        let mut mock = server
            .mock("GET", path)
            .with_header("content-type", "image/jpeg");
        mock = match status {
            200 => mock.with_status(200).with_body("x"),
            206 => mock.with_status(206).with_body("x"),
            _ => mock.with_status(status),
        };
        mock.create_async().await
    }

    fn thumbinfo_ok(url: &str) -> String {
        format!(
            "<nicovideo_thumb_response status=\"ok\"><thumb><thumbnail_url>{url}</thumbnail_url></thumb></nicovideo_thumb_response>"
        )
    }

    #[tokio::test]
    async fn thumbinfo_hit_returns_verified_url() {
        let mut server = mockito::Server::new_async().await;
        let img = format!("{}/img/a.jpg", server.url());
        let _m = server
            .mock("GET", "/api/getthumbinfo/sm9")
            .with_status(200)
            .with_body(thumbinfo_ok(&img))
            .create_async()
            .await;
        let _i = image_mock(&mut server, "/img/a.jpg", 206).await;
        let r = resolver(&server, guest_session());
        assert_eq!(r.resolve("sm9").await, ThumbResolution::Found(img));
    }

    #[tokio::test]
    async fn thumbinfo_fail_is_not_found_and_short_circuits() {
        let mut server = mockito::Server::new_async().await;
        let _m = server
            .mock("GET", "/api/getthumbinfo/sm10000")
            .with_status(200)
            .with_body("<nicovideo_thumb_response status=\"fail\"><error><code>DELETED</code></error></nicovideo_thumb_response>")
            .create_async()
            .await;
        let guest = server
            .mock("GET", "/api/watch/v3_guest/sm10000")
            .match_query(mockito::Matcher::Any)
            .with_status(200)
            .expect(0)
            .create_async()
            .await;
        let r = resolver(&server, guest_session());
        assert_eq!(r.resolve("sm10000").await, ThumbResolution::NotFound);
        guest.assert_async().await;
    }

    #[tokio::test]
    async fn thumbinfo_outage_falls_to_logged_in_v4() {
        let mut server = mockito::Server::new_async().await;
        let img = format!("{}/img/v4.jpg", server.url());
        let _m = server
            .mock("GET", "/api/getthumbinfo/sm9")
            .with_status(500)
            .create_async()
            .await;
        let _v4 = server
            .mock("POST", "/v4/watch/sm9")
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(format!(
                "{{\"meta\":{{\"status\":200}},\"data\":{{\"video\":{{\"thumbnail\":{{\"normal\":\"{img}\"}}}}}}}}"
            ))
            .create_async()
            .await;
        let guest = server
            .mock("GET", "/api/watch/v3_guest/sm9")
            .match_query(mockito::Matcher::Any)
            .with_status(500)
            .expect(0)
            .create_async()
            .await;
        let _i = image_mock(&mut server, "/img/v4.jpg", 206).await;
        let r = resolver(&server, logged_in_session());
        assert_eq!(r.resolve("sm9").await, ThumbResolution::Found(img));
        guest.assert_async().await;
    }

    #[tokio::test]
    async fn guest_falls_to_v3_guest() {
        let mut server = mockito::Server::new_async().await;
        let img = format!("{}/img/v3.jpg", server.url());
        let _m = server
            .mock("GET", "/api/getthumbinfo/sm9")
            .with_status(500)
            .create_async()
            .await;
        let _g = server
            .mock("GET", "/api/watch/v3_guest/sm9")
            .match_query(mockito::Matcher::Any)
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(format!(
                "{{\"meta\":{{\"status\":200}},\"data\":{{\"video\":{{\"thumbnail\":{{\"url\":\"{img}\"}}}}}}}}"
            ))
            .create_async()
            .await;
        let _i = image_mock(&mut server, "/img/v3.jpg", 206).await;
        let r = resolver(&server, guest_session());
        assert_eq!(r.resolve("sm9").await, ThumbResolution::Found(img));
    }

    #[tokio::test]
    async fn restricted_refusal_falls_through_to_bare_construction() {
        let mut server = mockito::Server::new_async().await;
        let _m = server
            .mock("GET", "/api/getthumbinfo/sm9")
            .with_status(500)
            .create_async()
            .await;
        let _g = server
            .mock("GET", "/api/watch/v3_guest/sm9")
            .match_query(mockito::Matcher::Any)
            .with_status(400)
            .with_header("content-type", "application/json")
            .with_body("{\"meta\":{\"status\":400,\"errorCode\":\"FORBIDDEN\"},\"data\":{\"reasonCode\":\"HARMFUL_VIDEO\"}}")
            .create_async()
            .await;
        let _i = image_mock(&mut server, "/thumbnails/9/9", 206).await;
        let r = resolver(&server, guest_session());
        let expected = format!("{}/thumbnails/9/9", server.url());
        assert_eq!(r.resolve("sm9").await, ThumbResolution::Found(expected));
    }

    #[tokio::test]
    async fn restricted_new_video_is_unresolved_not_not_found() {
        let mut server = mockito::Server::new_async().await;
        let _m = server
            .mock("GET", "/api/getthumbinfo/sm47123830")
            .with_status(500)
            .create_async()
            .await;
        let _g = server
            .mock("GET", "/api/watch/v3_guest/sm47123830")
            .match_query(mockito::Matcher::Any)
            .with_status(400)
            .with_header("content-type", "application/json")
            .with_body("{\"meta\":{\"status\":400,\"errorCode\":\"FORBIDDEN\"},\"data\":{\"reasonCode\":\"HARMFUL_VIDEO\"}}")
            .create_async()
            .await;
        let _i = image_mock(&mut server, "/thumbnails/47123830/47123830", 404).await;
        let r = resolver(&server, guest_session());
        assert_eq!(r.resolve("sm47123830").await, ThumbResolution::Unresolved);
    }

    #[tokio::test]
    async fn alt_host_used_when_primary_dead() {
        let mut server = mockito::Server::new_async().await;
        let dead = format!("{}/img/dead.jpg", server.url());
        let ogp = format!("{}/img/ogp.jpg", server.url());
        let _m = server
            .mock("GET", "/api/getthumbinfo/sm9")
            .with_status(500)
            .create_async()
            .await;
        let _g = server
            .mock("GET", "/api/watch/v3_guest/sm9")
            .match_query(mockito::Matcher::Any)
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(format!(
                "{{\"meta\":{{\"status\":200}},\"data\":{{\"video\":{{\"thumbnail\":{{\"url\":\"{dead}\",\"ogp\":\"{ogp}\"}}}}}}}}"
            ))
            .create_async()
            .await;
        let _d = image_mock(&mut server, "/img/dead.jpg", 404).await;
        let _o = image_mock(&mut server, "/img/ogp.jpg", 206).await;
        let r = resolver(&server, guest_session());
        assert_eq!(r.resolve("sm9").await, ThumbResolution::Found(ogp));
    }

    #[tokio::test]
    async fn so_video_uses_api_url_not_construction() {
        let mut server = mockito::Server::new_async().await;
        let api_img = format!("{}/thumbnails/32537080/32537080", server.url());
        let _m = server
            .mock("GET", "/api/getthumbinfo/so30413239")
            .with_status(500)
            .create_async()
            .await;
        let _g = server
            .mock("GET", "/api/watch/v3_guest/so30413239")
            .match_query(mockito::Matcher::Any)
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(format!(
                "{{\"meta\":{{\"status\":200}},\"data\":{{\"video\":{{\"thumbnail\":{{\"url\":\"{api_img}\"}}}}}}}}"
            ))
            .create_async()
            .await;
        let _i = image_mock(&mut server, "/thumbnails/32537080/32537080", 206).await;
        let bare = server
            .mock("GET", "/thumbnails/30413239/30413239")
            .with_status(404)
            .expect(0)
            .create_async()
            .await;
        let r = resolver(&server, guest_session());
        assert_eq!(
            r.resolve("so30413239").await,
            ThumbResolution::Found(api_img)
        );
        bare.assert_async().await;
    }

    #[tokio::test]
    async fn versioned_url_from_v3_guest() {
        let mut server = mockito::Server::new_async().await;
        let img = format!("{}/thumbnails/47123830/47123830.1543489", server.url());
        let _m = server
            .mock("GET", "/api/getthumbinfo/sm47123830")
            .with_status(500)
            .create_async()
            .await;
        let _g = server
            .mock("GET", "/api/watch/v3_guest/sm47123830")
            .match_query(mockito::Matcher::Any)
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(format!(
                "{{\"meta\":{{\"status\":200}},\"data\":{{\"video\":{{\"thumbnail\":{{\"url\":\"{img}\"}}}}}}}}"
            ))
            .create_async()
            .await;
        let _i = image_mock(&mut server, "/thumbnails/47123830/47123830.1543489", 206).await;
        let r = resolver(&server, guest_session());
        assert_eq!(r.resolve("sm47123830").await, ThumbResolution::Found(img));
    }

    #[tokio::test]
    async fn non_image_verification_is_rejected() {
        let mut server = mockito::Server::new_async().await;
        let bad = format!("{}/img/fake.jpg", server.url());
        let good = format!("{}/img/good.jpg", server.url());
        let _m = server
            .mock("GET", "/api/getthumbinfo/sm9")
            .with_status(200)
            .with_body(thumbinfo_ok(&bad))
            .create_async()
            .await;
        let _b = server
            .mock("GET", "/img/fake.jpg")
            .with_status(200)
            .with_header("content-type", "text/html")
            .with_body("<html></html>")
            .create_async()
            .await;
        let _g = server
            .mock("GET", "/api/watch/v3_guest/sm9")
            .match_query(mockito::Matcher::Any)
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(format!(
                "{{\"meta\":{{\"status\":200}},\"data\":{{\"video\":{{\"thumbnail\":{{\"url\":\"{good}\"}}}}}}}}"
            ))
            .create_async()
            .await;
        let _i = image_mock(&mut server, "/img/good.jpg", 206).await;
        let r = resolver(&server, guest_session());
        assert_eq!(r.resolve("sm9").await, ThumbResolution::Found(good));
    }

    #[tokio::test]
    async fn all_routes_fail_is_unresolved() {
        let mut server = mockito::Server::new_async().await;
        let _m = server
            .mock("GET", "/api/getthumbinfo/sm9")
            .with_status(200)
            .with_body("<html>maintenance</html>")
            .create_async()
            .await;
        let _g = server
            .mock("GET", "/api/watch/v3_guest/sm9")
            .match_query(mockito::Matcher::Any)
            .with_status(404)
            .create_async()
            .await;
        let _i = image_mock(&mut server, "/thumbnails/9/9", 404).await;
        let r = resolver(&server, guest_session());
        assert_eq!(r.resolve("sm9").await, ThumbResolution::Unresolved);
    }

    #[test]
    fn cdn_number_only_for_sm_and_nm() {
        assert_eq!(cdn_thumbnail_number("sm9"), Some("9"));
        assert_eq!(cdn_thumbnail_number("nm123"), Some("123"));
        assert_eq!(cdn_thumbnail_number("so30413239"), None);
        assert_eq!(cdn_thumbnail_number("1340000000"), None);
        assert_eq!(cdn_thumbnail_number("sm"), None);
        assert_eq!(cdn_thumbnail_number("sm12a"), None);
        assert_eq!(cdn_thumbnail_number(""), None);
    }

    #[tokio::test]
    async fn so_video_is_not_guessed_from_its_number() {
        let mut server = mockito::Server::new_async().await;
        let _m = server
            .mock("GET", "/api/getthumbinfo/so30413239")
            .with_status(500)
            .create_async()
            .await;
        let _g = server
            .mock("GET", "/api/watch/v3_guest/so30413239")
            .match_query(mockito::Matcher::Any)
            .with_status(503)
            .create_async()
            .await;
        let bare = server
            .mock("GET", "/thumbnails/30413239/30413239")
            .with_status(206)
            .with_header("content-type", "image/jpeg")
            .with_body("x")
            .expect(0)
            .create_async()
            .await;
        let r = resolver(&server, guest_session());
        assert_eq!(r.resolve("so30413239").await, ThumbResolution::Unresolved);
        bare.assert_async().await;
    }

    #[tokio::test]
    async fn player_is_tried_before_ogp() {
        let mut server = mockito::Server::new_async().await;
        let dead = format!("{}/img/dead.jpg", server.url());
        let player = format!("{}/img/player.jpg", server.url());
        let ogp = format!("{}/img/ogp.jpg", server.url());
        let _m = server
            .mock("GET", "/api/getthumbinfo/sm9")
            .with_status(500)
            .create_async()
            .await;
        let _g = server
            .mock("GET", "/api/watch/v3_guest/sm9")
            .match_query(mockito::Matcher::Any)
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(format!(
                "{{\"meta\":{{\"status\":200}},\"data\":{{\"video\":{{\"thumbnail\":{{\"url\":\"{dead}\",\"ogp\":\"{ogp}\",\"player\":\"{player}\"}}}}}}}}"
            ))
            .create_async()
            .await;
        let _d = image_mock(&mut server, "/img/dead.jpg", 404).await;
        let _p = image_mock(&mut server, "/img/player.jpg", 206).await;
        let ogp_mock = server
            .mock("GET", "/img/ogp.jpg")
            .with_status(200)
            .with_header("content-type", "image/jpeg")
            .with_body("x")
            .expect(0)
            .create_async()
            .await;
        let r = resolver(&server, guest_session());
        assert_eq!(r.resolve("sm9").await, ThumbResolution::Found(player));
        ogp_mock.assert_async().await;
    }
}
