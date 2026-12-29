use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::{json, Value};
use tauri::AppHandle;

use crate::library::db::LibraryHandle;
use crate::library::query::{self as lib_query, LibraryQuery, LibraryVideoRow, QueryResult};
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

    fn invalid(action: &str, message: impl Into<String>) -> Self {
        Self::InvalidPayload {
            action: action.into(),
            message: message.into(),
        }
    }

    fn upstream(error: impl std::fmt::Display) -> Self {
        Self::Upstream(error.to_string())
    }
}

fn parse_payload<T: DeserializeOwned>(action: &str, payload: Value) -> Result<T, DispatchError> {
    serde_json::from_value(payload).map_err(|e| DispatchError::invalid(action, e.to_string()))
}

fn parse_optional_payload<T: DeserializeOwned + Default>(
    action: &str,
    payload: Value,
) -> Result<T, DispatchError> {
    if payload.is_null() {
        Ok(T::default())
    } else {
        parse_payload(action, payload)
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

const NET_FETCH: &str = "net.fetch";
const NET_FETCH_TIMEOUT: Duration = Duration::from_secs(30);
const NET_FETCH_CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const NET_FETCH_MAX_BODY_BYTES: usize = 10 * 1024 * 1024;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NetFetchReq {
    url: String,
    #[serde(default)]
    method: Option<String>,
    #[serde(default)]
    headers: Option<HashMap<String, String>>,
    #[serde(default)]
    body: Option<String>,
}

async fn handle_net_fetch(payload: Value) -> Result<Value, DispatchError> {
    let req: NetFetchReq = parse_payload(NET_FETCH, payload)?;
    let parsed = url::Url::parse(&req.url)
        .map_err(|e| DispatchError::invalid(NET_FETCH, format!("url parse: {e}")))?;
    if parsed.scheme() != "https" {
        return Err(DispatchError::invalid(
            NET_FETCH,
            "url must use https scheme",
        ));
    }
    let host = parsed
        .host_str()
        .ok_or_else(|| DispatchError::invalid(NET_FETCH, "url has no host"))?;
    if let Some(reason) = host_is_disallowed(host) {
        return Err(DispatchError::invalid(
            NET_FETCH,
            format!("host blocked by SSRF guard ({reason})"),
        ));
    }
    let port = parsed.port_or_known_default().unwrap_or(443);
    let resolved = resolve_public_addrs(host, port).await?;
    let method = parse_method(req.method.as_deref())?;

    let client = reqwest::Client::builder()
        .user_agent("Re-NNDD-plugin/0.1")
        .timeout(NET_FETCH_TIMEOUT)
        .connect_timeout(NET_FETCH_CONNECT_TIMEOUT)
        .redirect(reqwest::redirect::Policy::none())
        .resolve_to_addrs(host, &resolved)
        .build()
        .map_err(|e| DispatchError::Upstream(format!("reqwest build: {e}")))?;
    let mut builder = client.request(method, parsed.as_str());
    for (k, v) in req.headers.into_iter().flatten() {
        if !is_safe_request_header(&k) {
            return Err(DispatchError::invalid(
                NET_FETCH,
                format!("disallowed header: {k}"),
            ));
        }
        builder = builder.header(k, v);
    }
    if let Some(body) = req.body {
        builder = builder.body(body);
    }
    let resp = builder
        .send()
        .await
        .map_err(|e| DispatchError::Upstream(format!("request: {e}")))?;
    let status = resp.status().as_u16();
    let headers: serde_json::Map<String, Value> = resp
        .headers()
        .iter()
        .filter_map(|(k, v)| {
            let value = v.to_str().ok()?;
            Some((k.as_str().to_string(), Value::String(value.to_string())))
        })
        .collect();
    let body = read_limited_body(resp).await?;
    Ok(json!({
        "status": status,
        "headers": Value::Object(headers),
        "bodyBase64": BASE64.encode(&body)
    }))
}

async fn resolve_public_addrs(host: &str, port: u16) -> Result<Vec<SocketAddr>, DispatchError> {
    let lookup_target = format!("{host}:{port}");
    let resolved: Vec<SocketAddr> = tokio::net::lookup_host(&lookup_target)
        .await
        .map_err(|e| DispatchError::Upstream(format!("dns resolve {host}: {e}")))?
        .collect();
    if resolved.is_empty() {
        return Err(DispatchError::Upstream(format!(
            "dns: no addresses for {host}"
        )));
    }
    if let Some(addr) = resolved.iter().find(|addr| ip_is_private(addr.ip())) {
        return Err(DispatchError::invalid(
            NET_FETCH,
            format!(
                "host {host} resolves to private/loopback IP {} (SSRF guard)",
                addr.ip()
            ),
        ));
    }
    Ok(resolved)
}

fn parse_method(method: Option<&str>) -> Result<reqwest::Method, DispatchError> {
    let method = method.unwrap_or("GET").to_uppercase();
    Ok(match method.as_str() {
        "GET" => reqwest::Method::GET,
        "POST" => reqwest::Method::POST,
        "PUT" => reqwest::Method::PUT,
        "PATCH" => reqwest::Method::PATCH,
        "DELETE" => reqwest::Method::DELETE,
        "HEAD" => reqwest::Method::HEAD,
        other => {
            return Err(DispatchError::invalid(
                NET_FETCH,
                format!("unsupported method: {other}"),
            ))
        }
    })
}

async fn read_limited_body(mut resp: reqwest::Response) -> Result<Vec<u8>, DispatchError> {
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
            Ok(None) => return Ok(acc),
            Err(e) => return Err(DispatchError::Upstream(format!("read body: {e}"))),
        }
    }
}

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
        IpAddr::V4(v4) => ipv4_is_private(v4),
        IpAddr::V6(v6) => ipv6_is_private(v6) || embedded_ipv4(v6).is_some_and(ipv4_is_private),
    }
}

fn ipv4_is_private(v4: Ipv4Addr) -> bool {
    let [a, b, c, _] = v4.octets();
    v4.is_loopback()
        || v4.is_private()
        || v4.is_link_local()
        || v4.is_broadcast()
        || v4.is_documentation()
        || v4.is_multicast()
        || a == 0
        || (a == 100 && (b & 0xC0) == 0x40)
        || (a, b, c) == (192, 0, 0)
}

fn ipv6_is_private(v6: Ipv6Addr) -> bool {
    const DOCUMENTATION: [u16; 2] = [0x2001, 0xdb8];

    let segments = v6.segments();
    v6.is_loopback()
        || v6.is_unspecified()
        || v6.is_multicast()
        || (segments[0] & 0xfe00) == 0xfc00
        || matches!(segments[0] & 0xffc0, 0xfe80 | 0xfec0)
        || segments.starts_with(&DOCUMENTATION)
}

fn embedded_ipv4(v6: Ipv6Addr) -> Option<Ipv4Addr> {
    let (high, low) = match v6.segments() {
        [0, 0, 0, 0, 0, 0 | 0xffff, high, low]
        | [0, 0, 0, 0, 0xffff, 0, high, low]
        | [0x64, 0xff9b, 0, 0, 0, 0, high, low]
        | [0x2002, high, low, ..] => (high, low),
        _ => return None,
    };
    Some(Ipv4Addr::from((u32::from(high) << 16) | u32::from(low)))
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

fn plugin_video_json(v: LibraryVideoRow) -> Value {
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
}

fn newest_first_query(limit: Option<i64>, offset: Option<i64>) -> LibraryQuery {
    let limit = limit.unwrap_or(50).clamp(1, 200) as u32;
    let offset = offset.unwrap_or(0).clamp(0, u32::MAX as i64) as u32;
    LibraryQuery {
        sort_by: Some("downloaded_at".into()),
        sort_order: Some("desc".into()),
        offset: Some(offset),
        limit: Some(limit),
        ..LibraryQuery::default()
    }
}

async fn query_video_page(
    library: &Arc<LibraryHandle>,
    q: &LibraryQuery,
) -> Result<Value, DispatchError> {
    let conn = library.lock().await;
    let res: QueryResult = lib_query::query_videos(&conn, q).map_err(DispatchError::upstream)?;
    let items: Vec<Value> = res.items.into_iter().map(plugin_video_json).collect();
    Ok(json!({
        "items": items,
        "totalCount": res.total_count,
        "offset": res.offset,
        "limit": res.limit,
    }))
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
    let req: LibraryListReq = parse_optional_payload("library.list", payload)?;
    query_video_page(library, &newest_first_query(req.limit, req.offset)).await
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

fn ensure_own_setting_key(action: &str, plugin_id: &str, key: &str) -> Result<(), DispatchError> {
    let prefix = plugin_settings_prefix(plugin_id);
    if key.starts_with(&prefix) {
        Ok(())
    } else {
        Err(DispatchError::PermissionDenied {
            action: action.into(),
            permission: format!("key must start with {prefix}"),
        })
    }
}

async fn handle_settings_get(
    library: &Arc<LibraryHandle>,
    plugin_id: &str,
    payload: Value,
) -> Result<Value, DispatchError> {
    let req: SettingsGetReq = parse_payload("settings.get", payload)?;
    ensure_own_setting_key("settings.get", plugin_id, &req.key)?;
    let conn = library.lock().await;
    let v = lib_settings::get(&conn, &req.key).map_err(DispatchError::upstream)?;
    Ok(v.map_or(Value::Null, Value::String))
}

async fn handle_settings_set(
    library: &Arc<LibraryHandle>,
    plugin_id: &str,
    payload: Value,
) -> Result<Value, DispatchError> {
    let req: SettingsSetReq = parse_payload("settings.set", payload)?;
    ensure_own_setting_key("settings.set", plugin_id, &req.key)?;
    let conn = library.lock().await;
    lib_settings::set(&conn, &req.key, &req.value).map_err(DispatchError::upstream)?;
    Ok(Value::Null)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LibraryGetReq {
    video_id: String,
}

fn validate_video_id(s: &str) -> Result<(), DispatchError> {
    if s.is_empty() || s.len() > 64 {
        return Err(DispatchError::invalid(
            "library.get",
            "videoId must be 1..=64 chars",
        ));
    }
    if !s
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-')
    {
        return Err(DispatchError::invalid(
            "library.get",
            "videoId contains invalid chars",
        ));
    }
    Ok(())
}

async fn handle_library_get(
    library: &Arc<LibraryHandle>,
    payload: Value,
) -> Result<Value, DispatchError> {
    let req: LibraryGetReq = parse_payload("library.get", payload)?;
    validate_video_id(&req.video_id)?;
    let conn = library.lock().await;
    let v = lib_query::get_video_by_id(&conn, &req.video_id).map_err(DispatchError::upstream)?;
    Ok(v.map_or(Value::Null, plugin_video_json))
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct LibrarySearchReq {
    q: Option<String>,
    tags: Option<Vec<String>>,
    uploader_id: Option<String>,
    limit: Option<i64>,
    offset: Option<i64>,
}

async fn handle_library_search(
    library: &Arc<LibraryHandle>,
    payload: Value,
) -> Result<Value, DispatchError> {
    let req: LibrarySearchReq = parse_optional_payload("library.search", payload)?;
    let q = LibraryQuery {
        q: req.q,
        tags: req.tags,
        uploader_id: req.uploader_id,
        ..newest_first_query(req.limit, req.offset)
    };
    query_video_page(library, &q).await
}

async fn handle_library_stats(library: &Arc<LibraryHandle>) -> Result<Value, DispatchError> {
    let conn = library.lock().await;
    let stats = lib_query::get_stats(&conn).map_err(DispatchError::upstream)?;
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
        return Err(DispatchError::invalid(
            "player.command",
            format!("unknown kind: {}", req.kind),
        ));
    }
    let needs_value = matches!(req.kind.as_str(), "seek" | "setRate" | "setVolume");
    if needs_value && req.value.is_none() {
        return Err(DispatchError::invalid(
            "player.command",
            format!("kind={} requires `value`", req.kind),
        ));
    }
    if req.value.is_some_and(|v| !v.is_finite()) {
        return Err(DispatchError::invalid(
            "player.command",
            "value must be finite",
        ));
    }
    Ok(())
}

fn handle_player_command(
    app: &AppHandle,
    plugin_id: &str,
    payload: Value,
) -> Result<Value, DispatchError> {
    let req: PlayerCommandReq = parse_payload("player.command", payload)?;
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
    let req: NotifyToastReq = parse_payload("notify.toast", payload)?;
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
    fn host_blocklist_covers_other_non_public_ranges() {
        for ip in [
            "0.1.2.3",
            "192.0.0.170",
            "224.0.0.251",
            "ff02::fb",
            "fec0::1",
            "2001:db8::1",
        ] {
            assert!(host_is_disallowed(ip).is_some(), "{ip}");
        }
    }

    #[test]
    fn host_blocklist_follows_the_ipv4_address_inside_ipv6() {
        for ip in [
            "64:ff9b::a9fe:a9fe",
            "64:ff9b::10.0.0.1",
            "2002:7f00:1::",
            "2002:c0a8:101::1",
            "::10.0.0.1",
            "::ffff:0:10.0.0.1",
        ] {
            assert!(host_is_disallowed(ip).is_some(), "{ip}");
        }
        for ip in ["64:ff9b::8.8.8.8", "2002:808:808::1", "::ffff:8.8.8.8"] {
            assert!(host_is_disallowed(ip).is_none(), "{ip}");
        }
    }

    #[test]
    fn host_blocklist_allows_ranges_that_proxies_hand_out_for_public_hosts() {
        assert!(host_is_disallowed("198.18.0.1").is_none());
        assert!(host_is_disallowed("240.0.0.1").is_none());
    }

    #[test]
    fn host_blocklist_allows_prefixes_that_also_route_to_public_hosts() {
        for ip in ["2001:0:4136:e378:8000:63bf:3fff:fdd2", "64:ff9b:1::808:808"] {
            assert!(host_is_disallowed(ip).is_none(), "{ip}");
        }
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
