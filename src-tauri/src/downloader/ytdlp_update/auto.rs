use std::sync::Arc;
use std::time::Duration;

use crate::downloader::tasks::DownloadTasks;
use crate::library::db::LibraryHandle;
use crate::library::settings;
use crate::util::time::now_unix_secs;

use super::check::check_update_inner;
use super::install::install_update_inner;
use super::{
    UpdateChannel, YtdlpUpdateState, AUTO_CHECK_INTERVAL_SECS, KEY_AUTO_CHECK, KEY_AUTO_INSTALL,
    KEY_CHANNEL, KEY_LAST_CHECKED_AT,
};

pub fn spawn_auto_check(
    app: tauri::AppHandle,
    library: Arc<LibraryHandle>,
    state: Arc<YtdlpUpdateState>,
    tasks: DownloadTasks,
) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(5)).await;

        let (auto_check, auto_install, channel, last_checked) = {
            let conn = library.lock().await;
            let read = |key: &str| settings::get(&conn, key).ok().flatten();
            (
                read(KEY_AUTO_CHECK).is_none_or(|v| v != "false"),
                read(KEY_AUTO_INSTALL).is_some_and(|v| v == "true"),
                read(KEY_CHANNEL)
                    .map(|s| UpdateChannel::parse(&s))
                    .unwrap_or_default(),
                read(KEY_LAST_CHECKED_AT).and_then(|v| v.parse::<i64>().ok()),
            )
        };
        if !auto_check {
            tracing::debug!("yt-dlp の自動アップデートチェックは無効");
            return;
        }
        if let Some(last) = last_checked {
            let elapsed = now_unix_secs() - last;
            if (0..AUTO_CHECK_INTERVAL_SECS).contains(&elapsed) {
                tracing::debug!(elapsed, "yt-dlp の自動チェックはまだ間隔内");
                return;
            }
        }

        match check_update_inner(channel, &library, &app).await {
            Ok(check) => {
                if !check.update_available {
                    tracing::info!(
                        current = ?check.current_version,
                        latest = ?check.latest_version,
                        "yt-dlp は最新"
                    );
                    return;
                }
                tracing::info!(
                    current = ?check.current_version,
                    latest = ?check.latest_version,
                    auto_install,
                    "yt-dlp の新しい版がある"
                );
                if auto_install {
                    match install_update_inner(channel, &library, &state, &tasks, &app).await {
                        Ok(r) => tracing::info!(version = %r.version, "yt-dlp を自動更新した"),
                        Err(e) => tracing::warn!(error = %e, "yt-dlp の自動更新に失敗"),
                    }
                }
            }
            Err(e) => tracing::warn!(error = %e, "yt-dlp の自動チェックに失敗"),
        }
    });
}
