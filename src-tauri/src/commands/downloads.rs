use std::sync::Arc;

use tauri::State;
use tokio::sync::watch;

use crate::api::auth::SessionStore;
use crate::downloader::job::run_one_download;
use crate::downloader::tasks::DownloadTasks;
use crate::error::{ApiError, AppError, Result};
use crate::library::db::LibraryHandle;
use crate::library::queue::{self, DownloadQueueItem};

use super::{app_data_dir, validate_video_id, video_dir};

#[tauri::command]
pub async fn enqueue_download(
    video_id: String,
    scheduled_at: Option<i64>,
    library: State<'_, Arc<LibraryHandle>>,
) -> Result<DownloadQueueItem> {
    validate_video_id(&video_id)?;
    let conn = library.lock().await;
    let item = queue::enqueue(&conn, &video_id, scheduled_at).map_err(AppError::from)?;
    Ok(item)
}

#[tauri::command]
pub async fn list_downloads(
    library: State<'_, Arc<LibraryHandle>>,
) -> Result<Vec<DownloadQueueItem>> {
    let conn = library.lock().await;
    let items = queue::list_all(&conn).map_err(AppError::from)?;
    Ok(items)
}

#[tauri::command]
pub async fn cancel_download(
    id: i64,
    library: State<'_, Arc<LibraryHandle>>,
    tasks: State<'_, DownloadTasks>,
) -> Result<bool> {
    tasks.cancel(id);
    let conn = library.lock().await;
    let removed = queue::cancel(&conn, id).map_err(AppError::from)?;
    Ok(removed > 0)
}

#[tauri::command]
pub async fn clear_finished_downloads(library: State<'_, Arc<LibraryHandle>>) -> Result<usize> {
    let conn = library.lock().await;
    let removed = queue::clear_finished(&conn).map_err(AppError::from)?;
    Ok(removed)
}

#[tauri::command]
pub async fn start_download(
    id: i64,
    session: State<'_, Arc<SessionStore>>,
    library: State<'_, Arc<LibraryHandle>>,
    tasks: State<'_, DownloadTasks>,
    app: tauri::AppHandle,
) -> Result<()> {
    let (video_id, previous_status) = {
        let conn = library.lock().await;
        let item = queue::get_by_id(&conn, id)
            .map_err(AppError::from)?
            .ok_or_else(|| AppError::Other(format!("queue id {id} not found")))?;
        if item.status == "downloading" {
            return Err(AppError::Other("既に DL 中です".into()));
        }
        validate_video_id(&item.video_id)?;
        queue::mark_status(&conn, id, "downloading").map_err(AppError::from)?;
        let _ = queue::update_progress(&conn, id, 0.0);
        (item.video_id, item.status)
    };

    let (cancel_tx, cancel_rx) = watch::channel(false);
    if !tasks.insert(id, cancel_tx) {
        let conn = library.lock().await;
        if let Err(e) = queue::mark_status(&conn, id, &previous_status) {
            tracing::error!(error = %e, queue_id = id, "failed to roll back queue status");
        }
        return Err(AppError::Other(
            "yt-dlp の更新中はダウンロードを開始できません。完了を待ってからやり直してください。"
                .into(),
        ));
    }

    crate::plugins::emit_event(
        &app,
        "download:start",
        serde_json::json!({ "id": id, "videoId": video_id }),
    );

    let session = Arc::clone(&session);
    let library = Arc::clone(&library);
    let tasks = tasks.inner().clone();
    let app_data_dir = app_data_dir(&app)?;
    let app_for_task = app.clone();

    tokio::spawn(async move {
        let result = run_one_download(
            &app_for_task,
            &session,
            &video_id,
            &app_data_dir,
            &library,
            id,
            cancel_rx,
        )
        .await;
        let conn = library.lock().await;
        match result {
            Ok(()) => {
                let mark_ok = match queue::mark_status(&conn, id, "done") {
                    Ok(_) => true,
                    Err(e) => {
                        tracing::error!(error = %e, queue_id = id, "failed to mark done");
                        false
                    }
                };
                drop(conn);
                if mark_ok {
                    crate::plugins::emit_event(
                        &app_for_task,
                        "download:complete",
                        serde_json::json!({ "id": id, "videoId": video_id }),
                    );
                }
            }
            Err(e) => {
                let msg = e.to_string();
                if matches!(e, ApiError::DownloadCanceled) {
                    let _ = tokio::fs::remove_dir_all(video_dir(&app_data_dir, &video_id)).await;
                }
                tracing::warn!(error = %msg, queue_id = id, video = %video_id, "download failed");
                if let Err(e2) = queue::mark_error(&conn, id, &msg) {
                    tracing::error!(error = %e2, queue_id = id, "failed to mark error");
                }
                drop(conn);
                crate::plugins::emit_event(
                    &app_for_task,
                    "download:error",
                    serde_json::json!({ "id": id, "videoId": video_id, "message": msg }),
                );
            }
        }
        tasks.remove(id);
    });

    Ok(())
}
