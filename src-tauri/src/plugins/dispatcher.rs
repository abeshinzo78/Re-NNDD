use std::net::IpAddr;
use std::sync::Arc;
use std::time::Duration;

use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use serde::Deserialize;
use serde_json::{json, Value};
use tauri::AppHandle;

use crate::library::db::LibraryHandle;
use crate::library::query::{self as lib_query, LibraryQuery};
use crate::library::settings as lib_settings;
use crate::plugins::runtime::PluginRuntime;

#[derive(Debug, thiserror::Error)]
pub enum DispatchError {
    #[error("unknown plugin: {0}")]
    UnknownPlugin(String),
    #[error("plugin disabled: {0}")]
    Disabled(String),
    #[error("unknown action: {0}")]
    UnknownAction(String),
    #[error("permission denied: action {action} requires {permission}")]
    PermissionDenied { action: String, permission: String },
    #[error("invalid payload for {action}: {message}")]
    InvalidPayload { action: String, message: String },
    #[error("upstream error: {0}")]
    Upstream(String),
}

impl DispatchError {
    pub fn into_string(self) -> String {
        self.to_string()
    }
}

fn required_permission(action: &str) -> Option<&'static str> {
    match action {
        "net.fetch" => Some("net.fetch"),
        "library.list" => Some("library.read"),
        "library.get" => Some("library.read"),
        "library.search" => Some("library.read"),
        "library.stats" => Some("library.read"),
        "settings.get" => Some("settings.read"),
        "settings.set" => Some("settings.write"),
        "notify.toast" => Some("notify"),
        "player.command" => Some("player.control"),
        _ => None,
    }
}

pub async fn dispatch(
    app: &AppHandle,
    runtime: &Arc<PluginRuntime>,
    library: &Arc<LibraryHandle>,
    plugin_id: &str,
    action: &str,
    payload: Value,
) -> Result<Value, DispatchError> {
    let entry = runtime
        .get(plugin_id)
        .ok_or_else(|| DispatchError::UnknownPlugin(plugin_id.to_string()))?;
    if !entry.enabled {
        return Err(DispatchError::Disabled(plugin_id.to_string()));
    }
    let perm = required_permission(action)
        .ok_or_else(|| DispatchError::UnknownAction(action.to_string()))?;
    if !entry.manifest.permissions.iter().any(|p| p == perm) {
        return Err(DispatchError::PermissionDenied {
            action: action.to_string(),
            permission: perm.to_string(),
        });
    }
    match action {
        "net.fetch" => handle_net_fetch(payload).await,
        "library.list" => handle_library_list(library, payload).await,
        "library.get" => handle_library_get(library, payload).await,
        "library.search" => handle_library_search(library, payload).await,
        "library.stats" => handle_library_stats(library).await,
        "settings.get" => handle_settings_get(library, plugin_id, payload).await,
        "settings.set" => handle_settings_set(library, plugin_id, payload).await,
        "notify.toast" => handle_notify_toast(app, plugin_id, payload),
        "player.command" => handle_player_command(app, plugin_id, payload),
        _ => Err(DispatchError::UnknownAction(action.to_string())),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NetFetchReq {
    url: String,
    #[serde(default)]
    method: Option<String>,
    #[serde(default)]
    headers: Option<std::collections::HashMap<String, String>>,
    #[serde(default)]
    body: Option<String>,
}

async fn handle_net_fetch(payload: Value) -> Result<Value, DispatchError> {
    let req: NetFetchReq =
        serde_json::from_value(payload).map_err(|e| DispatchError::InvalidPayload {
            action: "net.fetch".into(),
            message: e.to_string(),
        })?;
    let parsed = url::Url::parse(&req.url).map_err(|e| DispatchError::InvalidPayload {
        action: "net.fetch".into(),
        message: format!("url parse: {e}"),
    })?;
    if parsed.scheme() != "https" {
        return Err(DispatchError::InvalidPayload {
            action: "net.fetch".into(),
            message: "url must use https scheme".into(),
        });
    }
    let host = parsed
        .host_str()
        .ok_or_else(|| DispatchError::InvalidPayload {
            action: "net.fetch".into(),
            message: "url has no host".into(),
        })?;
    if let Some(reason) = host_is_disallowed(host) {
        return Err(DispatchError::InvalidPayload {
            action: "net.fetch".into(),
            message: format!("host blocked by SSRF guard ({reason})"),
        });
    }
    let port = parsed.port_or_known_default().unwrap_or(443);
    let lookup_target = format!("{host}:{port}");
    let resolved: Vec<std::net::SocketAddr> = tokio::net::lookup_host(&lookup_target)
        .await
        .map_err(|e| DispatchError::Upstream(format!("dns resolve {host}: {e}")))?
        .collect();
    if resolved.is_empty() {
        return Err(DispatchError::Upstream(format!(
            "dns: no addresses for {host}"
        )));
    }
    for addr in &resolved {
        if ip_is_private(addr.ip()) {
            return Err(DispatchError::InvalidPayload {
                action: "net.fetch".into(),
                message: format!(
                    "host {host} resolves to private/loopback IP {} (SSRF guard)",
                    addr.ip()
                ),
            });
        }
    }
    let method = req.method.as_deref().unwrap_or("GET").to_uppercase();
    let method = match method.as_str() {
        "GET" => reqwest::Method::GET,
        "POST" => reqwest::Method::POST,
        "PUT" => reqwest::Method::PUT,
        "PATCH" => reqwest::Method::PATCH,
        "DELETE" => reqwest::Method::DELETE,
        "HEAD" => reqwest::Method::HEAD,
        other => {
            return Err(DispatchError::InvalidPayload {
                action: "net.fetch".into(),
                message: format!("unsupported method: {other}"),
            })
        }
    };
    let mut client_builder = reqwest::Client::builder()
        .user_agent("Re-NNDD-plugin/0.1")
        .timeout(NET_FETCH_TIMEOUT)
        .connect_timeout(NET_FETCH_CONNECT_TIMEOUT)
        .redirect(reqwest::redirect::Policy::none());
    for addr in &resolved {
        client_builder = client_builder.resolve(host, *addr);
    }
    let client = client_builder
        .build()
        .map_err(|e| DispatchError::Upstream(format!("reqwest build: {e}")))?;
    let mut builder = client.request(method, parsed.as_str());
    if let Some(h) = req.headers {
        for (k, v) in h {
            if !is_safe_request_header(&k) {
                return Err(DispatchError::InvalidPayload {
                    action: "net.fetch".into(),
                    message: format!("disallowed header: {k}"),
                });
            }
            builder = builder.header(k, v);
        }
    }
    if let Some(body) = req.body {
        builder = builder.body(body);
    }
    let resp = builder
        .send()
        .await
        .map_err(|e| DispatchError::Upstream(format!("request: {e}")))?;
    let status = resp.status().as_u16();
    let mut headers = serde_json::Map::new();
    for (k, v) in resp.headers().iter() {
        if let Ok(s) = v.to_str() {
            headers.insert(k.as_str().to_string(), Value::String(s.to_string()));
        }
    }
    let mut resp = resp;
    let mut acc: Vec<u8> = Vec::new();
    loop {
        match resp.chunk().await {
            Ok(Some(chunk)) => {
                if acc.len() + chunk.len() > NET_FETCH_MAX_BODY_BYTES {
                    return Err(DispatchError::Upstream(format!(
                        "response body exceeded {} bytes",
                        NET_FETCH_MAX_BODY_BYTES
                    )));
                }
                acc.extend_from_slice(&chunk);
            }
            Ok(None) => break,
            Err(e) => return Err(DispatchError::Upstream(format!("read body: {e}"))),
        }
    }
    let body_b64 = BASE64.encode(&acc);
    Ok(json!({
        "status": status,
        "headers": Value::Object(headers),
        "bodyBase64": body_b64
    }))
}

const NET_FETCH_TIMEOUT: Duration = Duration::from_secs(30);
const NET_FETCH_CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const NET_FETCH_MAX_BODY_BYTES: usize = 10 * 1024 * 1024;

fn host_is_disallowed(host: &str) -> Option<&'static str> {
    let lowered = host.to_ascii_lowercase();
    let blocked_names = ["localhost"];
    if blocked_names.iter().any(|b| &lowered == b) {
        return Some("localhost literal");
    }
    if lowered.ends_with(".localhost") || lowered.ends_with(".local") {
        return Some("local TLD");
    }
    if let Ok(ip) = lowered.parse::<IpAddr>() {
        if ip_is_private(ip) {
            return Some("private/loopback IP");
        }
    }
    None
}

fn ip_is_private(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4.is_broadcast()
                || v4.is_unspecified()
                || v4.is_documentation()
                || v4.octets()[0] == 100 && (v4.octets()[1] & 0xC0) == 0x40
        }
        IpAddr::V6(v6) => {
            v6.is_loopback()
                || v6.is_unspecified()
                || (v6.segments()[0] & 0xfe00) == 0xfc00
                || (v6.segments()[0] & 0xffc0) == 0xfe80
                || v6
                    .to_ipv4_mapped()
                    .map(|v4| ip_is_private(IpAddr::V4(v4)))
                    .unwrap_or(false)
        }
    }
}

fn is_safe_request_header(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "accept"
            | "accept-language"
            | "accept-encoding"
            | "cache-control"
            | "content-type"
            | "if-match"
            | "if-none-match"
            | "if-modified-since"
            | "if-unmodified-since"
            | "user-agent"
            | "range"
            | "referer"
    )
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct LibraryListReq {
    limit: Option<i64>,
    offset: Option<i64>,
}

async fn handle_library_list(
    library: &Arc<LibraryHandle>,
    payload: Value,
) -> Result<Value, DispatchError> {
    let req: LibraryListReq = if payload.is_null() {
        LibraryListReq::default()
    } else {
        serde_json::from_value(payload).map_err(|e| DispatchError::InvalidPayload {
            action: "library.list".into(),
            message: e.to_string(),
        })?
    };
    let limit = req.limit.unwrap_or(50).clamp(1, 200) as u32;
    let offset = req.offset.unwrap_or(0).clamp(0, u32::MAX as i64) as u32;
    let q = LibraryQuery {
        q: None,
        tags: None,
        tags_any: None,
        uploader_id: None,
        uploader_type: None,
        min_duration: None,
        max_duration: None,
        resolution: None,
        is_short: None,
        sort_by: Some("downloaded_at".into()),
        random_seed: None,
        sort_order: Some("desc".into()),
        offset: Some(offset),
        limit: Some(limit),
    };
    let conn = library.lock().await;
    let res =
        lib_query::query_videos(&conn, &q).map_err(|e| DispatchError::Upstream(e.to_string()))?;
    let items: Vec<Value> = res
        .items
        .into_iter()
        .map(|v| {
            json!({
                "videoId": v.id,
                "title": v.title,
                "durationSec": v.duration_sec,
                "postedAt": v.posted_at,
                "downloadedAt": v.downloaded_at,
                "uploaderId": v.uploader_id,
                "uploaderName": v.uploader_name,
                "thumbnailUrl": v.thumbnail_url,
                "tags": v.tags,
            })
        })
        .collect();
    Ok(json!({
        "items": items,
        "totalCount": res.total_count,
        "offset": res.offset,
        "limit": res.limit,
    }))
}

#[derive(Deserialize)]
struct SettingsGetReq {
    key: String,
}

#[derive(Deserialize)]
struct SettingsSetReq {
    key: String,
    value: String,
}

fn plugin_settings_prefix(plugin_id: &str) -> String {
    format!("plugin:{plugin_id}:")
}

async fn handle_settings_get(
    library: &Arc<LibraryHandle>,
    plugin_id: &str,
    payload: Value,
) -> Result<Value, DispatchError> {
    let req: SettingsGetReq =
        serde_json::from_value(payload).map_err(|e| DispatchError::InvalidPayload {
            action: "settings.get".into(),
            message: e.to_string(),
        })?;
    let prefix = plugin_settings_prefix(plugin_id);
    if !req.key.starts_with(&prefix) {
        return Err(DispatchError::PermissionDenied {
            action: "settings.get".into(),
            permission: format!("key must start with {prefix}"),
        });
    }
    let conn = library.lock().await;
    let v =
        lib_settings::get(&conn, &req.key).map_err(|e| DispatchError::Upstream(e.to_string()))?;
    Ok(match v {
        Some(s) => Value::String(s),
        None => Value::Null,
    })
}

async fn handle_settings_set(
    library: &Arc<LibraryHandle>,
    plugin_id: &str,
    payload: Value,
) -> Result<Value, DispatchError> {
    let req: SettingsSetReq =
        serde_json::from_value(payload).map_err(|e| DispatchError::InvalidPayload {
            action: "settings.set".into(),
            message: e.to_string(),
        })?;
    let prefix = plugin_settings_prefix(plugin_id);
    if !req.key.starts_with(&prefix) {
        return Err(DispatchError::PermissionDenied {
            action: "settings.set".into(),
            permission: format!("key must start with {prefix}"),
        });
    }
    let conn = library.lock().await;
    lib_settings::set(&conn, &req.key, &req.value)
        .map_err(|e| DispatchError::Upstream(e.to_string()))?;
    Ok(Value::Null)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LibraryGetReq {
    video_id: String,
}

fn validate_video_id(s: &str) -> Result<(), DispatchError> {
    if s.is_empty() || s.len() > 64 {
        return Err(DispatchError::InvalidPayload {
            action: "library.get".into(),
            message: "videoId must be 1..=64 chars".into(),
        });
    }
    if !s
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-')
    {
        return Err(DispatchError::InvalidPayload {
            action: "library.get".into(),
            message: "videoId contains invalid chars".into(),
        });
    }
    Ok(())
}

async fn handle_library_get(
    library: &Arc<LibraryHandle>,
    payload: Value,
) -> Result<Value, DispatchError> {
    let req: LibraryGetReq =
        serde_json::from_value(payload).map_err(|e| DispatchError::InvalidPayload {
            action: "library.get".into(),
            message: e.to_string(),
        })?;
    validate_video_id(&req.video_id)?;
    let conn = library.lock().await;
    let v = lib_query::get_video_by_id(&conn, &req.video_id)
        .map_err(|e| DispatchError::Upstream(e.to_string()))?;
    Ok(match v {
        Some(v) => json!({
            "videoId": v.id,
            "title": v.title,
            "durationSec": v.duration_sec,
            "postedAt": v.posted_at,
            "downloadedAt": v.downloaded_at,
            "uploaderId": v.uploader_id,
            "uploaderName": v.uploader_name,
            "thumbnailUrl": v.thumbnail_url,
            "tags": v.tags,
        }),
        None => Value::Null,
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LibrarySearchReq {
    #[serde(default)]
    q: Option<String>,
    #[serde(default)]
    tags: Option<Vec<String>>,
    #[serde(default)]
    uploader_id: Option<String>,
    #[serde(default)]
    limit: Option<i64>,
    #[serde(default)]
    offset: Option<i64>,
}

async fn handle_library_search(
    library: &Arc<LibraryHandle>,
    payload: Value,
) -> Result<Value, DispatchError> {
    let req: LibrarySearchReq = if payload.is_null() {
        LibrarySearchReq {
            q: None,
            tags: None,
            uploader_id: None,
            limit: None,
            offset: None,
        }
    } else {
        serde_json::from_value(payload).map_err(|e| DispatchError::InvalidPayload {
            action: "library.search".into(),
            message: e.to_string(),
        })?
    };
    let limit = req.limit.unwrap_or(50).clamp(1, 200) as u32;
    let offset = req.offset.unwrap_or(0).clamp(0, u32::MAX as i64) as u32;
    let q = LibraryQuery {
        q: req.q,
        tags: req.tags,
        tags_any: None,
        uploader_id: req.uploader_id,
        uploader_type: None,
        min_duration: None,
        max_duration: None,
        resolution: None,
        is_short: None,
        sort_by: Some("downloaded_at".into()),
        random_seed: None,
        sort_order: Some("desc".into()),
        offset: Some(offset),
        limit: Some(limit),
    };
    let conn = library.lock().await;
    let res =
        lib_query::query_videos(&conn, &q).map_err(|e| DispatchError::Upstream(e.to_string()))?;
    let items: Vec<Value> = res
        .items
        .into_iter()
        .map(|v| {
            json!({
                "videoId": v.id,
                "title": v.title,
                "durationSec": v.duration_sec,
                "postedAt": v.posted_at,
                "downloadedAt": v.downloaded_at,
                "uploaderId": v.uploader_id,
                "uploaderName": v.uploader_name,
                "thumbnailUrl": v.thumbnail_url,
                "tags": v.tags,
            })
        })
        .collect();
    Ok(json!({
        "items": items,
        "totalCount": res.total_count,
        "offset": res.offset,
        "limit": res.limit,
    }))
}

async fn handle_library_stats(library: &Arc<LibraryHandle>) -> Result<Value, DispatchError> {
    let conn = library.lock().await;
    let stats = lib_query::get_stats(&conn).map_err(|e| DispatchError::Upstream(e.to_string()))?;
    Ok(json!({
        "totalVideos": stats.total_videos,
        "totalDurationSec": stats.total_duration_sec,
        "totalComments": stats.total_comments,
        "uniqueUploaders": stats.unique_uploaders,
        "uniqueTags": stats.unique_tags,
    }))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PlayerCommandReq {
    kind: String,
    #[serde(default)]
    value: Option<f64>,
}

fn validate_player_command(req: &PlayerCommandReq) -> Result<(), DispatchError> {
    let known = matches!(
        req.kind.as_str(),
        "play" | "pause" | "toggle" | "seek" | "setRate" | "setVolume" | "toggleMute"
    );
    if !known {
        return Err(DispatchError::InvalidPayload {
            action: "player.command".into(),
            message: format!("unknown kind: {}", req.kind),
        });
    }
    let needs_value = matches!(req.kind.as_str(), "seek" | "setRate" | "setVolume");
    if needs_value && req.value.is_none() {
        return Err(DispatchError::InvalidPayload {
            action: "player.command".into(),
            message: format!("kind={} requires `value`", req.kind),
        });
    }
    if let Some(v) = req.value {
        if !v.is_finite() {
            return Err(DispatchError::InvalidPayload {
                action: "player.command".into(),
                message: "value must be finite".into(),
            });
        }
    }
    Ok(())
}

fn handle_player_command(
    app: &AppHandle,
    plugin_id: &str,
    payload: Value,
) -> Result<Value, DispatchError> {
    let req: PlayerCommandReq =
        serde_json::from_value(payload).map_err(|e| DispatchError::InvalidPayload {
            action: "player.command".into(),
            message: e.to_string(),
        })?;
    validate_player_command(&req)?;
    crate::plugins::emit_event(
        app,
        "plugin:player:control",
        json!({
            "pluginId": plugin_id,
            "kind": req.kind,
            "value": req.value,
        }),
    );
    Ok(Value::Null)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NotifyToastReq {
    message: String,
    #[serde(default)]
    kind: Option<String>,
}

fn handle_notify_toast(
    app: &AppHandle,
    plugin_id: &str,
    payload: Value,
) -> Result<Value, DispatchError> {
    let req: NotifyToastReq =
        serde_json::from_value(payload).map_err(|e| DispatchError::InvalidPayload {
            action: "notify.toast".into(),
            message: e.to_string(),
        })?;
    let kind = req.kind.unwrap_or_else(|| "info".to_string());
    crate::plugins::emit_event(
        app,
        "notify:toast",
        json!({
            "pluginId": plugin_id,
            "message": req.message,
            "kind": kind,
        }),
    );
    Ok(Value::Null)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn mk_library() -> Arc<LibraryHandle> {
        LibraryHandle::open_memory().unwrap()
    }

    #[test]
    fn unknown_action_returns_none_required_permission() {
        assert!(required_permission("totally.unknown").is_none());
    }

    #[test]
    fn permission_map_is_consistent() {
        let allowed: std::collections::HashSet<&'static str> =
            crate::plugins::manifest::ALLOWED_PERMISSIONS
                .iter()
                .copied()
                .collect();
        for action in &[
            "net.fetch",
            "library.list",
            "library.get",
            "library.search",
            "library.stats",
            "settings.get",
            "settings.set",
            "notify.toast",
            "player.command",
        ] {
            let perm = required_permission(action).unwrap();
            assert!(
                allowed.contains(perm),
                "action {action} requires {perm} which is not in ALLOWED_PERMISSIONS"
            );
        }
    }

    #[tokio::test]
    async fn settings_get_rejects_non_plugin_key() {
        let library = mk_library();
        let err = handle_settings_get(
            &library,
            "com.example.test",
            json!({"key": "playback.autoplay"}),
        )
        .await
        .unwrap_err();
        assert!(matches!(err, DispatchError::PermissionDenied { .. }));
    }

    #[tokio::test]
    async fn settings_set_rejects_non_plugin_key() {
        let library = mk_library();
        let err = handle_settings_set(
            &library,
            "com.example.test",
            json!({"key": "playback.autoplay", "value": "evil"}),
        )
        .await
        .unwrap_err();
        assert!(matches!(err, DispatchError::PermissionDenied { .. }));
    }

    #[tokio::test]
    async fn settings_set_then_get_round_trip() {
        let library = mk_library();
        handle_settings_set(
            &library,
            "com.example.test",
            json!({"key": "plugin:com.example.test:k", "value": "v"}),
        )
        .await
        .unwrap();
        let got = handle_settings_get(
            &library,
            "com.example.test",
            json!({"key": "plugin:com.example.test:k"}),
        )
        .await
        .unwrap();
        assert_eq!(got, Value::String("v".into()));
    }

    #[tokio::test]
    async fn settings_dot_prefix_cross_plugin_access_blocked() {
        let library = mk_library();
        let err = handle_settings_get(&library, "a", json!({"key": "plugin:a.b:secret"}))
            .await
            .unwrap_err();
        assert!(matches!(err, DispatchError::PermissionDenied { .. }));
        let err = handle_settings_set(
            &library,
            "a",
            json!({"key": "plugin:a.b:secret", "value": "x"}),
        )
        .await
        .unwrap_err();
        assert!(matches!(err, DispatchError::PermissionDenied { .. }));
    }

    #[test]
    fn host_blocklist_blocks_loopback_and_private_v4() {
        assert!(host_is_disallowed("127.0.0.1").is_some());
        assert!(host_is_disallowed("10.0.0.1").is_some());
        assert!(host_is_disallowed("172.16.0.1").is_some());
        assert!(host_is_disallowed("172.31.0.1").is_some());
        assert!(host_is_disallowed("192.168.1.1").is_some());
        assert!(host_is_disallowed("169.254.169.254").is_some());
        assert!(host_is_disallowed("0.0.0.0").is_some());
        assert!(host_is_disallowed("100.64.0.1").is_some());
        assert!(host_is_disallowed("localhost").is_some());
        assert!(host_is_disallowed("foo.localhost").is_some());
        assert!(host_is_disallowed("bar.local").is_some());
        assert!(host_is_disallowed("api.example.com").is_none());
        assert!(host_is_disallowed("8.8.8.8").is_none());
    }

    #[test]
    fn host_blocklist_blocks_loopback_and_ula_v6() {
        assert!(host_is_disallowed("::1").is_some());
        assert!(host_is_disallowed("::").is_some());
        assert!(host_is_disallowed("fc00::1").is_some());
        assert!(host_is_disallowed("fd00::1").is_some());
        assert!(host_is_disallowed("fe80::1").is_some());
        assert!(host_is_disallowed("::ffff:127.0.0.1").is_some());
        assert!(host_is_disallowed("2001:4860:4860::8888").is_none());
    }

    #[test]
    fn safe_request_header_allowlist_basics() {
        assert!(is_safe_request_header("Accept"));
        assert!(is_safe_request_header("content-type"));
        assert!(is_safe_request_header("User-Agent"));
        assert!(!is_safe_request_header("Host"));
        assert!(!is_safe_request_header("Authorization"));
        assert!(!is_safe_request_header("Cookie"));
        assert!(!is_safe_request_header("Content-Length"));
        assert!(!is_safe_request_header("X-Forwarded-For"));
    }

    #[tokio::test]
    async fn net_fetch_blocks_private_host() {
        let err = handle_net_fetch(json!({"url": "https://127.0.0.1/"}))
            .await
            .unwrap_err();
        let matched = matches!(
            &err,
            DispatchError::InvalidPayload { message, .. }
                if message.contains("SSRF") || message.contains("blocked")
        );
        assert!(matched, "expected SSRF guard InvalidPayload, got {err:?}");
    }

    #[tokio::test]
    async fn net_fetch_requires_https() {
        let err = handle_net_fetch(json!({"url": "http://example.com"}))
            .await
            .unwrap_err();
        assert!(matches!(err, DispatchError::InvalidPayload { .. }));
    }

    #[tokio::test]
    async fn net_fetch_rejects_unknown_method() {
        let err = handle_net_fetch(json!({"url": "https://example.com", "method": "OPTIONS"}))
            .await
            .unwrap_err();
        assert!(matches!(err, DispatchError::InvalidPayload { .. }));
    }

    #[test]
    fn validate_video_id_charset() {
        assert!(validate_video_id("sm12345").is_ok());
        assert!(validate_video_id("so-1.2_3").is_ok());
        assert!(validate_video_id("").is_err());
        assert!(validate_video_id(&"x".repeat(65)).is_err());
        assert!(validate_video_id("sm 12345").is_err());
        assert!(validate_video_id("../etc/passwd").is_err());
        assert!(validate_video_id("sm12345'OR1=1").is_err());
        assert!(validate_video_id("日本語").is_err());
    }

    #[test]
    fn validate_player_command_rejects_unknown_kind() {
        let req = PlayerCommandReq {
            kind: "evil".into(),
            value: None,
        };
        let err = validate_player_command(&req).unwrap_err();
        assert!(matches!(
            err,
            DispatchError::InvalidPayload { message, .. } if message.contains("unknown kind")
        ));
    }

    #[test]
    fn validate_player_command_known_kinds_pass() {
        for kind in &["play", "pause", "toggle", "toggleMute"] {
            let req = PlayerCommandReq {
                kind: (*kind).into(),
                value: None,
            };
            assert!(
                validate_player_command(&req).is_ok(),
                "kind={kind} should pass"
            );
        }
    }

    #[test]
    fn validate_player_command_requires_value_for_numeric_kinds() {
        for kind in &["seek", "setRate", "setVolume"] {
            let req = PlayerCommandReq {
                kind: (*kind).into(),
                value: None,
            };
            assert!(
                matches!(
                    validate_player_command(&req),
                    Err(DispatchError::InvalidPayload { .. })
                ),
                "kind={kind} without value should be rejected"
            );
            let req2 = PlayerCommandReq {
                kind: (*kind).into(),
                value: Some(1.5),
            };
            assert!(validate_player_command(&req2).is_ok());
        }
    }

    #[test]
    fn validate_player_command_rejects_nan_inf() {
        let req_nan = PlayerCommandReq {
            kind: "seek".into(),
            value: Some(f64::NAN),
        };
        assert!(matches!(
            validate_player_command(&req_nan),
            Err(DispatchError::InvalidPayload { .. })
        ));
        let req_inf = PlayerCommandReq {
            kind: "seek".into(),
            value: Some(f64::INFINITY),
        };
        assert!(matches!(
            validate_player_command(&req_inf),
            Err(DispatchError::InvalidPayload { .. })
        ));
    }

    #[tokio::test]
    async fn library_list_works_on_empty_db() {
        let library = mk_library();
        let v = handle_library_list(&library, Value::Null).await.unwrap();
        let items = v.get("items").unwrap().as_array().unwrap();
        assert!(items.is_empty());
    }
}
