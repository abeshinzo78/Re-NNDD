use std::sync::Arc;

use tauri::State;

use crate::downloader::tasks::DownloadTasks;
use crate::downloader::tools;
use crate::error::{AppError, Result};
use crate::library::db::LibraryHandle;
use crate::library::settings;

use super::check::{check_update_inner, resolve_channel};
use super::install::install_update_inner;
use super::{
    UpdateProgress, YtdlpInstallResult, YtdlpUpdateCheck, YtdlpUpdateState, KEY_INSTALLED_VERSION,
};

#[tauri::command]
pub async fn ytdlp_check_update(
    channel: Option<String>,
    library: State<'_, Arc<LibraryHandle>>,
    app: tauri::AppHandle,
) -> Result<YtdlpUpdateCheck> {
    let channel = resolve_channel(channel, &library).await;
    check_update_inner(channel, &library, &app).await
}

#[tauri::command]
pub async fn ytdlp_install_update(
    channel: Option<String>,
    library: State<'_, Arc<LibraryHandle>>,
    state: State<'_, Arc<YtdlpUpdateState>>,
    tasks: State<'_, DownloadTasks>,
    app: tauri::AppHandle,
) -> Result<YtdlpInstallResult> {
    let channel = resolve_channel(channel, &library).await;
    let state = Arc::clone(&state);
    install_update_inner(channel, &library, &state, &tasks, &app).await
}

#[tauri::command]
pub async fn ytdlp_update_status(
    state: State<'_, Arc<YtdlpUpdateState>>,
) -> Result<UpdateProgress> {
    Ok(state.snapshot())
}

#[tauri::command]
pub async fn ytdlp_remove_managed(
    library: State<'_, Arc<LibraryHandle>>,
    tasks: State<'_, DownloadTasks>,
    app: tauri::AppHandle,
) -> Result<bool> {
    let Some(_swap) = tasks.try_begin_binary_swap() else {
        return Err(AppError::Other(
            "yt-dlp を差し替えられません。実行中のダウンロード、または更新の\
             完了を待ってからやり直してください。"
                .into(),
        ));
    };
    let Some(path) = tools::managed_path(Some(&app), "yt-dlp") else {
        return Ok(false);
    };
    let existed = path.is_file();
    if existed {
        tokio::fs::remove_file(&path)
            .await
            .map_err(|e| AppError::Other(format!("{} を削除できません: {e}", path.display())))?;
    }
    {
        let conn = library.lock().await;
        let _ = settings::delete(&conn, KEY_INSTALLED_VERSION);
    }
    tools::invalidate();
    tracing::info!(path = %path.display(), existed, "管理下の yt-dlp を削除した");
    Ok(existed)
}
