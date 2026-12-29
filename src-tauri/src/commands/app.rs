use std::sync::Arc;

use serde::Serialize;
use tauri::State;

use crate::downloader::tools;
use crate::error::Result;
use crate::library::db::LibraryHandle;
use crate::library::query;
use crate::local_server::LocalServer;

#[tauri::command]
pub fn get_app_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[tauri::command]
pub fn web_log(level: String, message: String) {
    match level.as_str() {
        "error" => tracing::error!(target: "web", "{message}"),
        "warn" => tracing::warn!(target: "web", "{message}"),
        "info" => tracing::info!(target: "web", "{message}"),
        "debug" | "log" => tracing::debug!(target: "web", "{message}"),
        _ => tracing::info!(target: "web", "{message}"),
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub version: String,
    pub identifier: String,
    pub data_dir: String,
    pub videos_dir: String,
    pub db_path: String,
    pub local_server_port: u16,
    pub local_server_url: String,
    pub ytdlp_available: bool,
    pub ytdlp_version: Option<String>,
    pub ytdlp_source: String,
    pub ytdlp_path: String,
    pub ffmpeg_available: bool,
    pub ffmpeg_version: Option<String>,
    pub ffmpeg_source: String,
    pub ffmpeg_path: String,
    pub library_video_count: i64,
    pub library_videos_size_bytes: u64,
}

#[tauri::command]
pub async fn get_app_info(
    library: State<'_, Arc<LibraryHandle>>,
    server: State<'_, LocalServer>,
    app: tauri::AppHandle,
) -> Result<AppInfo> {
    let app_data_dir = super::app_data_dir(&app)?;
    let videos_dir = app_data_dir.join("videos");
    let db_path = app_data_dir.join("library.db");

    let yt = tools::ytdlp(Some(&app));
    let ff = tools::ffmpeg(Some(&app));
    let (ytdlp_available, ytdlp_version) = check_tool_version(&yt.command, "--version").await;
    let (ffmpeg_available, ffmpeg_version) = check_tool_version(&ff.command, "-version").await;

    let count = {
        let conn = library.lock().await;
        query::count_downloaded_videos(&conn)
    };
    let size = dir_size(&videos_dir).await;

    Ok(AppInfo {
        version: env!("CARGO_PKG_VERSION").to_string(),
        identifier: app.config().identifier.clone(),
        data_dir: app_data_dir.to_string_lossy().into_owned(),
        videos_dir: videos_dir.to_string_lossy().into_owned(),
        db_path: db_path.to_string_lossy().into_owned(),
        local_server_port: server.port,
        local_server_url: server.base_url(),
        ytdlp_available,
        ytdlp_version,
        ytdlp_source: yt.source.as_str().to_string(),
        ytdlp_path: yt.command,
        ffmpeg_available,
        ffmpeg_version,
        ffmpeg_source: ff.source.as_str().to_string(),
        ffmpeg_path: ff.command,
        library_video_count: count,
        library_videos_size_bytes: size,
    })
}

async fn check_tool_version(cmd: &str, version_arg: &str) -> (bool, Option<String>) {
    match tools::tokio_command(cmd).arg(version_arg).output().await {
        Ok(out) if out.status.success() => {
            let s = String::from_utf8_lossy(&out.stdout);
            let first_line = s.lines().next().unwrap_or("").trim().to_string();
            (true, Some(first_line).filter(|line| !line.is_empty()))
        }
        _ => (false, None),
    }
}

async fn dir_size(path: &std::path::Path) -> u64 {
    let path = path.to_path_buf();
    tokio::task::spawn_blocking(move || sync_dir_size(&path))
        .await
        .unwrap_or(0)
}

fn sync_dir_size(path: &std::path::Path) -> u64 {
    let mut total: u64 = 0;
    let entries = match std::fs::read_dir(path) {
        Ok(e) => e,
        Err(_) => return 0,
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if let Ok(meta) = entry.metadata() {
            if meta.is_dir() {
                total = total.saturating_add(sync_dir_size(&p));
            } else {
                total = total.saturating_add(meta.len());
            }
        }
    }
    total
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn sync_dir_size_sums_nested_files() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.bin"), [0u8; 10]).unwrap();
        std::fs::create_dir(dir.path().join("sub")).unwrap();
        std::fs::write(dir.path().join("sub").join("b.bin"), [0u8; 5]).unwrap();
        assert_eq!(sync_dir_size(dir.path()), 15);
        assert_eq!(sync_dir_size(&dir.path().join("missing")), 0);
    }
}
