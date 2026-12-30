use std::path::Path;
use std::sync::Arc;

use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use tauri::State;

use crate::downloader::ffmpeg::{self, MuxOutcome};
use crate::error::{AppError, Result};
use crate::library::db::LibraryHandle;
use crate::library::videos;
use crate::local_server::LocalServer;

use super::watch::validate_domand_url;
use super::{app_data_dir, validate_video_id, video_dir};

const KEPT_VIDEO_FILES: [&str; 6] = [
    "video.mp4",
    "audio.mp4",
    "thumbnail.jpg",
    "description.txt",
    ".src-video.mp4",
    ".src-audio.mp4",
];

#[tauri::command]
pub async fn cleanup_storage(app: tauri::AppHandle) -> Result<u64> {
    let videos_root = app_data_dir(&app)?.join("videos");
    if !videos_root.exists() {
        return Ok(0);
    }
    remove_unneeded_files(&videos_root).await
}

async fn remove_unneeded_files(videos_root: &Path) -> Result<u64> {
    let mut total_bytes: u64 = 0;
    let mut entries = tokio::fs::read_dir(videos_root)
        .await
        .map_err(|e| AppError::Other(format!("read videos dir: {e}")))?;
    while let Ok(Some(dir)) = entries.next_entry().await {
        let path = dir.path();
        if !path.is_dir() {
            continue;
        }
        let mut sub = match tokio::fs::read_dir(&path).await {
            Ok(s) => s,
            Err(_) => continue,
        };
        while let Ok(Some(file)) = sub.next_entry().await {
            let fp = file.path();
            let Some(name) = fp.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            if KEPT_VIDEO_FILES.contains(&name) {
                continue;
            }
            let size = file.metadata().await.map(|m| m.len()).unwrap_or(0);
            if let Err(e) = tokio::fs::remove_file(&fp).await {
                tracing::debug!(error = %e, file = %fp.display(), "cleanup remove failed");
            } else {
                total_bytes += size;
            }
        }
    }
    Ok(total_bytes)
}

#[tauri::command]
pub async fn delete_library_video(
    video_id: String,
    library: State<'_, Arc<LibraryHandle>>,
    app: tauri::AppHandle,
) -> Result<()> {
    validate_video_id(&video_id)?;
    let app_data_dir = app_data_dir(&app)?;

    {
        let conn = library.lock().await;
        videos::delete_video(&conn, &video_id)
            .map_err(|e| AppError::Other(format!("delete videos: {e}")))?;
    }

    let dir = video_dir(&app_data_dir, &video_id);
    if dir.exists() {
        if let Err(e) = tokio::fs::remove_dir_all(&dir).await {
            tracing::warn!(error = %e, dir = %dir.display(), "failed to remove video dir");
        }
    }
    Ok(())
}

fn build_local_media_url(video_id: &str, file: &str, server: &LocalServer) -> Result<String> {
    validate_video_id(video_id)?;
    Ok(format!("{}{video_id}/{file}", server.base_url()))
}

#[tauri::command]
pub fn local_video_url(video_id: String, server: State<'_, LocalServer>) -> Result<String> {
    build_local_media_url(&video_id, "video.mp4", &server)
}

#[tauri::command]
pub fn local_audio_url(video_id: String, server: State<'_, LocalServer>) -> Result<String> {
    build_local_media_url(&video_id, "audio.mp4", &server)
}

#[tauri::command]
pub async fn remux_local_video(video_id: String, app: tauri::AppHandle) -> Result<String> {
    validate_video_id(&video_id)?;
    let dir = video_dir(&app_data_dir(&app)?, &video_id);
    remux_in_dir(Some(&app), &video_id, &dir).await
}

async fn remux_in_dir(
    app: Option<&tauri::AppHandle>,
    video_id: &str,
    dir: &Path,
) -> Result<String> {
    let video_path = dir.join("video.mp4");
    let audio_path = dir.join("audio.mp4");
    if !video_path.exists() {
        return Err(AppError::Other(format!(
            "video.mp4 が見つからない: {}",
            video_path.display()
        )));
    }

    let src_video = dir.join(".src-video.mp4");
    let src_audio = dir.join(".src-audio.mp4");
    tokio::fs::rename(&video_path, &src_video)
        .await
        .map_err(|e| AppError::Other(format!("rename video.mp4: {e}")))?;
    let audio_arg = if audio_path.exists() {
        if let Err(e) = tokio::fs::rename(&audio_path, &src_audio).await {
            let _ = tokio::fs::rename(&src_video, &video_path).await;
            return Err(AppError::Other(format!("rename audio.mp4: {e}")));
        }
        Some(src_audio.as_path())
    } else {
        None
    };

    let restore_sources = || async {
        let _ = tokio::fs::rename(&src_video, &video_path).await;
        if audio_arg.is_some() {
            let _ = tokio::fs::rename(&src_audio, &audio_path).await;
        }
    };

    let outcome = match ffmpeg::remux(app, &src_video, audio_arg, &video_path).await {
        Ok(outcome) => outcome,
        Err(e) => {
            restore_sources().await;
            return Err(AppError::from(e));
        }
    };
    match outcome {
        MuxOutcome::Success => {
            let _ = tokio::fs::remove_file(&src_video).await;
            let _ = tokio::fs::remove_file(&src_audio).await;
            Ok(format!("{} を remux しました", video_id))
        }
        MuxOutcome::FfmpegNotFound => {
            restore_sources().await;
            Err(AppError::Other(
                "ffmpeg が PATH に見つかりません。インストールしてから再実行してください。".into(),
            ))
        }
        MuxOutcome::FfmpegFailed { stderr } => {
            restore_sources().await;
            Err(AppError::Other(format!(
                "ffmpeg 失敗:\n{}",
                stderr.lines().take(20).collect::<Vec<_>>().join("\n")
            )))
        }
    }
}

#[tauri::command]
pub async fn extract_video_frame(
    video_id: String,
    seek_sec: f64,
    app: tauri::AppHandle,
) -> Result<Option<String>> {
    validate_video_id(&video_id)?;
    let video_path = video_dir(&app_data_dir(&app)?, &video_id).join("video.mp4");
    if !video_path.exists() {
        return Ok(None);
    }
    Ok(encode_png(
        ffmpeg::extract_frame(Some(&app), &video_path, seek_sec).await,
    ))
}

#[tauri::command]
pub async fn extract_online_frame(
    hls_url: String,
    seek_sec: f64,
    app: tauri::AppHandle,
) -> Result<Option<String>> {
    validate_domand_url(&hls_url)?;
    Ok(encode_png(
        ffmpeg::extract_frame_from_url(Some(&app), &hls_url, seek_sec).await,
    ))
}

fn encode_png(png: Option<Vec<u8>>) -> Option<String> {
    png.map(|b| BASE64.encode(b))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn cleanup_keeps_the_media_that_playback_and_recovery_use() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("sm9");
        tokio::fs::create_dir_all(&dir).await.unwrap();
        for name in KEPT_VIDEO_FILES {
            tokio::fs::write(dir.join(name), b"keep").await.unwrap();
        }
        for name in ["meta.json", "video.info.json", ".cookies.txt"] {
            tokio::fs::write(dir.join(name), b"0123456789")
                .await
                .unwrap();
        }

        assert_eq!(remove_unneeded_files(root.path()).await.unwrap(), 30);
        for name in KEPT_VIDEO_FILES {
            assert!(dir.join(name).exists(), "{name} を消してはいけない");
        }
        assert!(!dir.join("meta.json").exists());
        assert!(!dir.join("video.info.json").exists());
        assert!(!dir.join(".cookies.txt").exists());
    }

    #[tokio::test]
    async fn remux_puts_the_video_back_when_the_audio_cannot_be_moved() {
        let dir = tempfile::tempdir().unwrap();
        tokio::fs::write(dir.path().join("video.mp4"), b"video")
            .await
            .unwrap();
        tokio::fs::write(dir.path().join("audio.mp4"), b"audio")
            .await
            .unwrap();
        tokio::fs::create_dir_all(dir.path().join(".src-audio.mp4").join("busy"))
            .await
            .unwrap();

        assert!(remux_in_dir(None, "sm9", dir.path()).await.is_err());
        assert_eq!(
            tokio::fs::read(dir.path().join("video.mp4")).await.unwrap(),
            b"video"
        );
        assert_eq!(
            tokio::fs::read(dir.path().join("audio.mp4")).await.unwrap(),
            b"audio"
        );
        assert!(!dir.path().join(".src-video.mp4").exists());
    }
}
