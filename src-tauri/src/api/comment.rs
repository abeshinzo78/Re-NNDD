use std::time::Duration;

use async_trait::async_trait;
use reqwest::header;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::api::auth::SessionStore;
use crate::api::nvapi::{self, FRONTEND_ID, FRONTEND_VERSION};
use crate::api::video::NvCommentSetup;
use crate::error::ApiError;
use crate::util::json::json_value_as_id_string;

const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

const INTERACTIVE_RETRY_DELAYS: [Duration; 2] = [Duration::from_secs(2), Duration::from_secs(5)];

const PATIENT_RETRY_DELAYS: [Duration; 4] = [
    Duration::from_secs(5),
    Duration::from_secs(20),
    Duration::from_secs(60),
    Duration::from_secs(90),
];

fn is_transient(error: &ApiError) -> bool {
    match error {
        ApiError::RateLimited => true,
        ApiError::ServerError { status, .. } => matches!(status, 408 | 500..=599),
        ApiError::Transport(e) => e.is_timeout() || e.is_connect(),
        _ => false,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Comment {
    pub id: String,
    pub no: i64,
    pub vpos_ms: i64,
    pub content: String,
    pub mail: String,
    pub commands: Vec<String>,
    pub user_id: Option<String>,
    pub posted_at: Option<String>,
    pub fork: String,
    pub is_owner: bool,
    pub nicoru_count: Option<i64>,
    pub score: Option<i64>,
}

#[async_trait]
pub trait CommentApi: Send + Sync {
    async fn fetch_comments(&self, setup: &NvCommentSetup) -> Result<Vec<Comment>, ApiError>;
}

fn ensure_niconico_server(server: &str) -> Result<(), ApiError> {
    let url = url::Url::parse(server)?;
    let host = url.host_str().unwrap_or("");
    if url.scheme() == "https" && (host == "nicovideo.jp" || host.ends_with(".nicovideo.jp")) {
        Ok(())
    } else {
        Err(ApiError::InvalidQuery(format!(
            "comment server must be https on nicovideo.jp: {server:?}"
        )))
    }
}

fn is_thread_key_error(error: &ApiError) -> bool {
    match error {
        ApiError::ServerError { status, message } => {
            matches!(status, 400 | 401 | 403) && message.contains("_TOKEN")
        }
        _ => false,
    }
}

pub struct ThreadsClient {
    http: reqwest::Client,
    session: std::sync::Arc<SessionStore>,
    nvapi_base: String,
}

impl ThreadsClient {
    pub fn new(session: std::sync::Arc<SessionStore>) -> Result<Self, ApiError> {
        let http = nvapi::build_http_with_timeouts(nvapi::CONNECT_TIMEOUT, REQUEST_TIMEOUT)?;
        Ok(Self {
            http,
            session,
            nvapi_base: nvapi::NVAPI_BASE.to_string(),
        })
    }

    #[cfg(test)]
    fn with_nvapi_base(mut self, base: String) -> Self {
        self.nvapi_base = base;
        self
    }

    async fn refresh_thread_key(&self, setup: &NvCommentSetup) -> Option<String> {
        let video_id = setup.video_id.as_deref().filter(|id| !id.is_empty())?;
        let base = format!(
            "{}/v1/comment/keys/thread",
            self.nvapi_base.trim_end_matches('/')
        );
        let url = url::Url::parse_with_params(&base, &[("videoId", video_id)]).ok()?;
        let request =
            nvapi::with_frontend_headers(self.http.get(url)).header("X-Niconico-Language", "ja-jp");
        let request = nvapi::with_cookie(request, self.session.cookie_header());
        let result = async {
            let response = request.send().await.ok()?;
            if !response.status().is_success() {
                return None;
            }
            let body: Value = response.json().await.ok()?;
            if body.pointer("/meta/status").and_then(Value::as_u64) != Some(200) {
                return None;
            }
            body.pointer("/data/threadKey")
                .and_then(Value::as_str)
                .filter(|k| !k.is_empty())
                .map(String::from)
        }
        .await;
        if result.is_none() {
            tracing::warn!(video_id, "failed to refresh the comment threadKey");
        }
        result
    }

    pub async fn fetch_comments_patiently(
        &self,
        setup: &NvCommentSetup,
    ) -> Result<Vec<Comment>, ApiError> {
        ensure_niconico_server(&setup.server)?;
        self.fetch_with_retries(setup, &PATIENT_RETRY_DELAYS).await
    }

    async fn fetch_with_retries(
        &self,
        setup: &NvCommentSetup,
        delays: &[Duration],
    ) -> Result<Vec<Comment>, ApiError> {
        let mut attempt = 0usize;
        let mut thread_key = setup.thread_key.clone();
        let mut refreshed_after_token_error = false;
        loop {
            match self.fetch_once(setup, &thread_key).await {
                Err(e) if is_thread_key_error(&e) && !refreshed_after_token_error => {
                    refreshed_after_token_error = true;
                    let Some(fresh) = self.refresh_thread_key(setup).await else {
                        return Err(e);
                    };
                    tracing::info!(error = %e, "comment threadKey rejected; retrying with a fresh key");
                    thread_key = fresh;
                }
                Err(e) if is_transient(&e) && attempt < delays.len() => {
                    let wait = delays[attempt];
                    attempt += 1;
                    tracing::warn!(
                        error = %e,
                        attempt,
                        wait_secs = wait.as_secs(),
                        "nvcomment threads failed transiently; retrying"
                    );
                    tokio::time::sleep(wait).await;
                    if let Some(fresh) = self.refresh_thread_key(setup).await {
                        thread_key = fresh;
                    }
                }
                other => return other,
            }
        }
    }

    async fn fetch_once(
        &self,
        setup: &NvCommentSetup,
        thread_key: &str,
    ) -> Result<Vec<Comment>, ApiError> {
        let url = format!("{}/v1/threads", setup.server.trim_end_matches('/'));

        let body = serde_json::json!({
            "params": setup.params,
            "threadKey": thread_key,
            "additionals": {},
        });

        let request = self
            .http
            .post(&url)
            .header(header::CONTENT_TYPE, "application/json")
            .header("x-frontend-id", FRONTEND_ID)
            .header("x-frontend-version", FRONTEND_VERSION);
        let request = nvapi::with_cookie(request, self.session.cookie_header());

        let response = request.json(&body).send().await?;
        let status = response.status();
        let bytes = response.bytes().await?;

        if status == reqwest::StatusCode::TOO_MANY_REQUESTS {
            return Err(ApiError::RateLimited);
        }
        if !status.is_success() {
            let detail = String::from_utf8_lossy(&bytes).into_owned();
            return Err(ApiError::ServerError {
                status: status.as_u16(),
                message: format!("threads API {status}: {detail}"),
            });
        }

        let envelope: Value = serde_json::from_slice(&bytes)
            .map_err(|e| ApiError::ResponseShape(format!("failed to parse threads body: {e}")))?;
        let meta_status = envelope
            .pointer("/meta/status")
            .and_then(Value::as_u64)
            .unwrap_or(0);
        if meta_status == 429 {
            return Err(ApiError::RateLimited);
        }
        if meta_status != 200 {
            return Err(ApiError::ResponseShape(format!(
                "unexpected meta.status from threads API: {meta_status}"
            )));
        }
        Ok(parse_threads(&envelope))
    }
}

#[async_trait]
impl CommentApi for ThreadsClient {
    async fn fetch_comments(&self, setup: &NvCommentSetup) -> Result<Vec<Comment>, ApiError> {
        ensure_niconico_server(&setup.server)?;
        self.fetch_with_retries(setup, &INTERACTIVE_RETRY_DELAYS)
            .await
    }
}

pub fn parse_threads(envelope: &Value) -> Vec<Comment> {
    let Some(threads) = envelope.pointer("/data/threads").and_then(Value::as_array) else {
        return Vec::new();
    };

    let mut out = Vec::new();
    for thread in threads {
        let fork = thread
            .get("fork")
            .and_then(Value::as_str)
            .unwrap_or("main")
            .to_string();
        let is_owner = fork == "owner";

        let Some(comments) = thread.get("comments").and_then(Value::as_array) else {
            continue;
        };
        for c in comments {
            let Some(parsed) = parse_comment(c, &fork, is_owner) else {
                continue;
            };
            out.push(parsed);
        }
    }
    out
}

fn parse_comment(c: &Value, fork: &str, is_owner: bool) -> Option<Comment> {
    let body = c.get("body").and_then(Value::as_str)?.to_string();
    let no = c.get("no").and_then(Value::as_i64).unwrap_or(0);
    let vpos_ms = c.get("vposMs").and_then(Value::as_i64).unwrap_or(0);
    let id = c
        .get("id")
        .and_then(Value::as_str)
        .map(String::from)
        .unwrap_or_else(|| format!("{fork}-{no}"));

    let commands: Vec<String> = c
        .get("commands")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(String::from)
                .collect()
        })
        .unwrap_or_default();
    let mail = commands.join(" ");

    let user_id = c.get("userId").and_then(json_value_as_id_string);

    Some(Comment {
        id,
        no,
        vpos_ms,
        content: body,
        mail,
        commands,
        user_id,
        posted_at: c.get("postedAt").and_then(Value::as_str).map(String::from),
        fork: fork.to_string(),
        is_owner,
        nicoru_count: c.get("nicoruCount").and_then(Value::as_i64),
        score: c.get("score").and_then(Value::as_i64),
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_owner_and_main_threads() {
        let envelope = json!({
            "meta": {"status": 200},
            "data": {
                "threads": [
                    {
                        "id": "owner",
                        "fork": "owner",
                        "comments": [
                            {"id": "o1", "no": 1, "vposMs": 100, "body": "投稿者コメ",
                             "commands": ["white", "small"], "userId": "owner-1",
                             "postedAt": "2024-01-01T00:00:00+09:00"}
                        ]
                    },
                    {
                        "id": "main",
                        "fork": "main",
                        "comments": [
                            {"id": "m1", "no": 1, "vposMs": 1500, "body": "wwwwwww",
                             "commands": [], "userId": "user-1"},
                            {"id": "m2", "no": 2, "vposMs": 3000, "body": "弾幕薄いよ",
                             "commands": ["red", "big"], "userId": "user-2"}
                        ]
                    }
                ]
            }
        });

        let comments = parse_threads(&envelope);
        assert_eq!(comments.len(), 3);

        let owner = &comments[0];
        assert!(owner.is_owner);
        assert_eq!(owner.fork, "owner");
        assert_eq!(owner.mail, "white small");

        let danmaku = &comments[2];
        assert!(!danmaku.is_owner);
        assert_eq!(danmaku.commands, vec!["red", "big"]);
        assert_eq!(danmaku.mail, "red big");
        assert_eq!(danmaku.vpos_ms, 3000);
    }

    #[test]
    fn empty_threads_yields_empty_vec() {
        let envelope = json!({"meta": {"status": 200}, "data": {"threads": []}});
        assert_eq!(parse_threads(&envelope).len(), 0);
    }

    #[test]
    fn missing_data_yields_empty_vec() {
        let envelope = json!({"meta": {"status": 200}});
        assert_eq!(parse_threads(&envelope).len(), 0);
    }

    fn setup_for(server: &mockito::Server) -> NvCommentSetup {
        NvCommentSetup {
            server: server.url(),
            thread_key: "tk".into(),
            params: json!({"targets": [{"id": "1", "fork": "main"}], "language": "ja-jp"}),
            video_id: Some("sm9".into()),
        }
    }

    fn client_for(server: &mockito::Server) -> ThreadsClient {
        ThreadsClient::new(std::sync::Arc::new(SessionStore::empty()))
            .unwrap()
            .with_nvapi_base(server.url())
    }

    #[test]
    fn comment_servers_must_be_https_on_niconico() {
        assert!(ensure_niconico_server("https://public.nvcomment.nicovideo.jp").is_ok());
        assert!(ensure_niconico_server("https://nvcomment.nicovideo.jp/").is_ok());
        for bad in [
            "http://public.nvcomment.nicovideo.jp",
            "https://example.com",
            "https://evilnicovideo.jp",
            "https://nicovideo.jp.example.com",
            "https://public.nvcomment.nicovideo.jp@example.com",
            "https://127.0.0.1:8080",
            "not a url",
            "",
        ] {
            assert!(ensure_niconico_server(bad).is_err(), "{bad}");
        }
    }

    #[tokio::test]
    async fn the_session_is_never_sent_to_another_host() {
        let mut server = mockito::Server::new_async().await;
        let threads = server
            .mock("POST", "/v1/threads")
            .expect(0)
            .create_async()
            .await;
        let client = client_for(&server);
        let setup = setup_for(&server);
        assert!(client.fetch_comments(&setup).await.is_err());
        assert!(client.fetch_comments_patiently(&setup).await.is_err());
        threads.assert_async().await;
    }

    const INVALID_TOKEN: &str = r#"{"meta":{"status":400,"errorCode":"INVALID_TOKEN"}}"#;
    const FRESH_KEY: &str = r#"{"meta":{"status":200},"data":{"threadKey":"fresh"}}"#;

    #[tokio::test]
    async fn refreshes_a_rejected_thread_key_and_retries_once() {
        let mut server = mockito::Server::new_async().await;
        let rejected = server
            .mock("POST", "/v1/threads")
            .match_body(mockito::Matcher::PartialJson(json!({"threadKey": "tk"})))
            .with_status(400)
            .with_body(INVALID_TOKEN)
            .expect(1)
            .create_async()
            .await;
        let keys = server
            .mock("GET", "/v1/comment/keys/thread")
            .match_query(mockito::Matcher::UrlEncoded("videoId".into(), "sm9".into()))
            .match_header("x-frontend-id", "6")
            .with_status(200)
            .with_body(FRESH_KEY)
            .expect(1)
            .create_async()
            .await;
        let ok = server
            .mock("POST", "/v1/threads")
            .match_body(mockito::Matcher::PartialJson(json!({"threadKey": "fresh"})))
            .with_status(200)
            .with_body(ONE_COMMENT)
            .expect(1)
            .create_async()
            .await;
        let comments = client_for(&server)
            .fetch_with_retries(&setup_for(&server), &[])
            .await
            .expect("retry with the fresh key succeeds");
        rejected.assert_async().await;
        keys.assert_async().await;
        ok.assert_async().await;
        assert_eq!(comments.len(), 1);
    }

    #[tokio::test]
    async fn gives_up_on_a_token_error_without_a_video_id() {
        let mut server = mockito::Server::new_async().await;
        let rejected = server
            .mock("POST", "/v1/threads")
            .with_status(400)
            .with_body(INVALID_TOKEN)
            .expect(1)
            .create_async()
            .await;
        let keys = server
            .mock("GET", "/v1/comment/keys/thread")
            .match_query(mockito::Matcher::Any)
            .expect(0)
            .create_async()
            .await;
        let mut setup = setup_for(&server);
        setup.video_id = None;
        let err = client_for(&server)
            .fetch_with_retries(&setup, &[Duration::from_millis(10)])
            .await
            .unwrap_err();
        rejected.assert_async().await;
        keys.assert_async().await;
        assert!(
            matches!(err, ApiError::ServerError { status: 400, .. }),
            "{err:?}"
        );
    }

    #[tokio::test]
    async fn does_not_loop_when_the_fresh_key_is_rejected_too() {
        let mut server = mockito::Server::new_async().await;
        let rejected = server
            .mock("POST", "/v1/threads")
            .with_status(400)
            .with_body(INVALID_TOKEN)
            .expect(2)
            .create_async()
            .await;
        let keys = server
            .mock("GET", "/v1/comment/keys/thread")
            .match_query(mockito::Matcher::Any)
            .with_status(200)
            .with_body(FRESH_KEY)
            .expect(1)
            .create_async()
            .await;
        let err = client_for(&server)
            .fetch_with_retries(&setup_for(&server), &[Duration::from_millis(10)])
            .await
            .unwrap_err();
        rejected.assert_async().await;
        keys.assert_async().await;
        assert!(
            matches!(err, ApiError::ServerError { status: 400, .. }),
            "{err:?}"
        );
    }

    #[tokio::test]
    async fn refreshes_the_key_before_retrying_after_a_wait() {
        let mut server = mockito::Server::new_async().await;
        let limited = server
            .mock("POST", "/v1/threads")
            .match_body(mockito::Matcher::PartialJson(json!({"threadKey": "tk"})))
            .with_status(429)
            .expect(1)
            .create_async()
            .await;
        let keys = server
            .mock("GET", "/v1/comment/keys/thread")
            .match_query(mockito::Matcher::Any)
            .with_status(200)
            .with_body(FRESH_KEY)
            .expect(1)
            .create_async()
            .await;
        let ok = server
            .mock("POST", "/v1/threads")
            .match_body(mockito::Matcher::PartialJson(json!({"threadKey": "fresh"})))
            .with_status(200)
            .with_body(ONE_COMMENT)
            .expect(1)
            .create_async()
            .await;
        let comments = client_for(&server)
            .fetch_with_retries(&setup_for(&server), &[Duration::from_millis(10)])
            .await
            .expect("second attempt with the refreshed key succeeds");
        limited.assert_async().await;
        keys.assert_async().await;
        ok.assert_async().await;
        assert_eq!(comments.len(), 1);
    }

    #[test]
    fn setup_without_video_id_still_deserializes() {
        let setup: NvCommentSetup = serde_json::from_value(json!({
            "server": "https://example.invalid",
            "threadKey": "tk",
            "params": {"targets": []}
        }))
        .unwrap();
        assert_eq!(setup.video_id, None);
        let back = serde_json::to_value(&setup).unwrap();
        assert!(back.get("videoId").is_none());
    }

    const ONE_COMMENT: &str = r#"{"meta":{"status":200},"data":{"threads":[{"id":"1","fork":"main","comments":[{"id":"c1","no":1,"vposMs":0,"body":"x","commands":[],"userId":"u"}]}]}}"#;

    #[tokio::test]
    async fn waits_out_a_rate_limit_and_retries() {
        let mut server = mockito::Server::new_async().await;
        let limited = server
            .mock("POST", "/v1/threads")
            .with_status(429)
            .with_body(r#"{"meta":{"status":429,"errorCode":"TOO_MANY_REQUESTS"}}"#)
            .expect(1)
            .create_async()
            .await;
        let ok = server
            .mock("POST", "/v1/threads")
            .with_status(200)
            .with_body(ONE_COMMENT)
            .expect(1)
            .create_async()
            .await;
        let comments = client_for(&server)
            .fetch_with_retries(&setup_for(&server), &[Duration::from_millis(10)])
            .await
            .expect("second attempt succeeds");
        limited.assert_async().await;
        ok.assert_async().await;
        assert_eq!(comments.len(), 1);
    }

    #[tokio::test]
    async fn gives_up_after_the_retry_budget() {
        let mut server = mockito::Server::new_async().await;
        let limited = server
            .mock("POST", "/v1/threads")
            .with_status(429)
            .expect(2)
            .create_async()
            .await;
        let err = client_for(&server)
            .fetch_with_retries(&setup_for(&server), &[Duration::from_millis(10)])
            .await
            .unwrap_err();
        limited.assert_async().await;
        assert!(matches!(err, ApiError::RateLimited), "{err:?}");
    }

    #[tokio::test]
    async fn does_not_retry_client_errors() {
        let mut server = mockito::Server::new_async().await;
        let bad = server
            .mock("POST", "/v1/threads")
            .with_status(400)
            .with_body(r#"{"meta":{"status":400,"errorCode":"INVALID_PARAMETER"}}"#)
            .expect(1)
            .create_async()
            .await;
        let keys = server
            .mock("GET", "/v1/comment/keys/thread")
            .match_query(mockito::Matcher::Any)
            .expect(0)
            .create_async()
            .await;
        let err = client_for(&server)
            .fetch_with_retries(&setup_for(&server), &[Duration::from_millis(10)])
            .await
            .unwrap_err();
        bad.assert_async().await;
        keys.assert_async().await;
        assert!(
            matches!(err, ApiError::ServerError { status: 400, .. }),
            "{err:?}"
        );
    }
}
