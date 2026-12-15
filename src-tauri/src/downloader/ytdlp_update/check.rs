use serde::Serialize;

use crate::downloader::tools;
use crate::error::Result;
use crate::library::db::LibraryHandle;
use crate::library::settings;
use crate::util::time::now_unix_secs;

use super::{
    probe_version, UpdateChannel, UpdateClient, KEY_CHANNEL, KEY_LAST_CHECKED_AT, KEY_LATEST_KNOWN,
};

fn fallback_resolved(app: &tauri::AppHandle) -> tools::Resolved {
    tools::resolve_skipping_managed(Some(app), "yt-dlp")
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct YtdlpUpdateCheck {
    pub channel: String,
    pub current_path: String,
    pub current_version: Option<String>,
    pub current_source: String,
    pub latest_version: Option<String>,
    pub release_url: Option<String>,
    pub update_available: bool,
    pub managed_installed: bool,
    pub managed_path: Option<String>,
    pub fallback_is_newer: bool,
    pub fallback_version: Option<String>,
    pub last_checked_at: Option<i64>,
    pub via: Option<String>,
    pub error: Option<String>,
}

pub(super) async fn resolve_channel(
    explicit: Option<String>,
    library: &LibraryHandle,
) -> UpdateChannel {
    if let Some(s) = explicit {
        return UpdateChannel::parse(&s);
    }
    let conn = library.lock().await;
    settings::get(&conn, KEY_CHANNEL)
        .ok()
        .flatten()
        .map(|s| UpdateChannel::parse(&s))
        .unwrap_or_default()
}

pub(super) async fn check_update_inner(
    channel: UpdateChannel,
    library: &LibraryHandle,
    app: &tauri::AppHandle,
) -> Result<YtdlpUpdateCheck> {
    let current = tools::ytdlp(Some(app));
    let current_version = if !current.is_found() {
        None
    } else {
        probe_version(&current.command).await
    };

    let managed = tools::managed_path(Some(app), "yt-dlp");
    let managed_installed = managed.as_ref().is_some_and(|p| p.is_file());

    let fallback = fallback_resolved(app);
    let fallback_version = if managed_installed && fallback.is_found() {
        probe_version(&fallback.command).await
    } else {
        None
    };
    let fallback_is_newer = match (&fallback_version, &current_version) {
        (Some(f), Some(c)) => f > c,
        _ => false,
    };

    let (latest, release_url, via, error) = match UpdateClient::new() {
        Ok(client) => match client.latest_release(channel).await {
            Ok(info) => (
                Some(info.version),
                Some(info.release_url),
                Some(info.via.to_string()),
                None,
            ),
            Err(e) => (None, None, None, Some(e.to_string())),
        },
        Err(e) => (None, None, None, Some(e.to_string())),
    };

    let update_available = match (&latest, &current_version) {
        (Some(l), Some(c)) => l > c,
        (Some(_), None) => true,
        (None, _) => false,
    };

    let checked_at = now_unix_secs();
    if let Some(l) = latest.as_ref() {
        let conn = library.lock().await;
        let _ = settings::set(&conn, KEY_LAST_CHECKED_AT, &checked_at.to_string());
        let _ = settings::set(&conn, KEY_LATEST_KNOWN, l.as_str());
    }

    Ok(YtdlpUpdateCheck {
        channel: channel.as_str().to_string(),
        current_path: current.command,
        current_version: current_version.map(|v| v.to_string()),
        current_source: current.source.as_str().to_string(),
        latest_version: latest.map(|v| v.to_string()),
        release_url,
        update_available,
        managed_installed,
        managed_path: managed.map(|p| p.to_string_lossy().into_owned()),
        fallback_is_newer,
        fallback_version: fallback_version.map(|v| v.to_string()),
        last_checked_at: Some(checked_at),
        via,
        error,
    })
}
