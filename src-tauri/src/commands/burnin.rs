use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tauri::State;

use crate::downloader::burnin::{self, BurnInSessions};
use crate::downloader::ffmpeg;
use crate::error::{AppError, Result};
use crate::library::db::LibraryHandle;
use crate::library::videos;
use crate::util::time::now_unix_secs;

use super::{app_data_dir, existing_path, validate_video_id, video_dir};

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BurnInStartOptions {
    pub width: Option<u32>,
    pub fps: Option<f64>,
    pub opacity: Option<f64>,
    pub output_dir: Option<String>,
    pub start_sec: Option<f64>,
    pub end_sec: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BurnInStart {
    pub session_id: String,
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub duration_sec: f64,
    pub total_frames: u64,
    pub start_sec: f64,
    pub end_sec: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BurnInFinish {
    pub output_path: String,
    pub width: u32,
    pub height: u32,
}

fn parse_resolution(s: &str) -> Option<(u32, u32)> {
    let (w, h) = s.split_once('x')?;
    Some((w.trim().parse().ok()?, h.trim().parse().ok()?))
}

fn to_even(n: u32) -> u32 {
    n & !1
}

static BURNIN_SEQ: AtomicU64 = AtomicU64::new(0);

#[tauri::command]
pub async fn burnin_start(
    video_id: String,
    options: Option<BurnInStartOptions>,
    library: State<'_, Arc<LibraryHandle>>,
    sessions: State<'_, BurnInSessions>,
    app: tauri::AppHandle,
) -> Result<BurnInStart> {
    validate_video_id(&video_id)?;
    let options = options.unwrap_or_default();

    let app_data_dir = app_data_dir(&app)?;

    let (video_rel_path, resolution, duration_sec) = {
        let conn = library.lock().await;
        let media = videos::get_stored_media(&conn, &video_id)
            .map_err(|e| AppError::Other(format!("query video: {e}")))?;
        let Some(videos::StoredMedia {
            video_path: Some(video_rel_path),
            resolution,
            duration_sec,
        }) = media
        else {
            return Err(AppError::Other("動画がダウンロードされていません".into()));
        };
        (video_rel_path, resolution, duration_sec)
    };

    let abs_video = app_data_dir.join(&video_rel_path);
    if !abs_video.exists() {
        return Err(AppError::Other(format!(
            "動画ファイルが見つかりません: {}",
            abs_video.display()
        )));
    }
    let audio = existing_path(video_dir(&app_data_dir, &video_id).join("audio.mp4"));

    let stored_dims = resolution.as_deref().and_then(parse_resolution);
    let mut src_w = stored_dims.map(|d| d.0);
    let mut src_h = stored_dims.map(|d| d.1);
    let mut duration = 0.0;
    if let Some(info) = ffmpeg::probe_video(Some(&app), &abs_video).await {
        src_w.get_or_insert(info.width);
        src_h.get_or_insert(info.height);
        duration = info.duration_sec;
    }
    if duration <= 0.0 && duration_sec > 0 {
        duration = duration_sec as f64;
    }
    let (Some(src_w), Some(_src_h)) = (src_w, src_h) else {
        return Err(AppError::Other("動画の解像度を判定できませんでした".into()));
    };
    if duration <= 0.0 {
        return Err(AppError::Other("動画の長さを判定できませんでした".into()));
    }

    let out_w = to_even(options.width.unwrap_or(src_w).clamp(64, 3840));
    let out_h = to_even((f64::from(out_w) * 9.0 / 16.0).round() as u32).max(2);
    let fps = burnin::sanitize_fps(options.fps);
    let opacity = options.opacity.unwrap_or(1.0).clamp(0.0, 1.0);
    let clip = burnin::clip_range(options.start_sec, options.end_sec, duration)
        .map_err(AppError::Other)?;
    let total_frames = burnin::frame_count(clip.start, clip.end, fps);

    let exports_dir = match options
        .output_dir
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(dir) => PathBuf::from(dir),
        None => app_data_dir.join("exports"),
    };
    tokio::fs::create_dir_all(&exports_dir)
        .await
        .map_err(|e| AppError::Other(format!("create exports dir: {e}")))?;
    let stamp = now_unix_secs();
    let seq = BURNIN_SEQ.fetch_add(1, Ordering::Relaxed);
    let output_path = exports_dir.join(format!("{video_id}_{stamp}_{seq}.mp4"));

    let session = burnin::spawn_session(
        Some(&app),
        &abs_video,
        audio.as_deref(),
        &output_path,
        out_w,
        out_h,
        fps,
        opacity,
        clip.trim(duration),
    )
    .await
    .map_err(AppError::from)?;

    let session_id = format!("burnin-{stamp}-{seq}");
    sessions.insert(session_id.clone(), session);

    tracing::info!(
        video_id = %video_id,
        session_id = %session_id,
        out_w,
        out_h,
        fps,
        total_frames,
        "comment burn-in session started"
    );

    Ok(BurnInStart {
        session_id,
        width: out_w,
        height: out_h,
        fps,
        duration_sec: duration,
        total_frames,
        start_sec: clip.start,
        end_sec: clip.end,
    })
}

#[tauri::command]
pub async fn burnin_feed(
    request: tauri::ipc::Request<'_>,
    sessions: State<'_, BurnInSessions>,
) -> Result<bool> {
    let body: &[u8] = match request.body() {
        tauri::ipc::InvokeBody::Raw(bytes) => bytes.as_slice(),
        _ => return Err(AppError::Other("burnin_feed: raw body required".into())),
    };
    let (flag, sid, payload) = burnin::parse_feed_frame(body)
        .ok_or_else(|| AppError::Other("burnin_feed: malformed frame".into()))?;
    let session = sessions
        .get(&sid)
        .ok_or_else(|| AppError::Other("burnin_feed: unknown session".into()))?;
    let mut s = session.lock().await;
    let outcome = match flag {
        burnin::FLAG_SET_EMPTY => {
            s.set_empty(payload.to_vec());
            burnin::FeedOutcome::Accepted
        }
        burnin::FLAG_EMPTY => s.write_empty().await.map_err(AppError::from)?,
        burnin::FLAG_FRAME => s.write_frame(payload).await.map_err(AppError::from)?,
        _ => return Err(AppError::Other("burnin_feed: bad flag".into())),
    };
    Ok(outcome.accepted())
}

#[tauri::command]
pub async fn burnin_finish(
    session_id: String,
    sessions: State<'_, BurnInSessions>,
) -> Result<BurnInFinish> {
    let Some(session) = sessions.get(&session_id) else {
        return Err(AppError::Other("burnin_finish: unknown session".into()));
    };
    let outcome = {
        let mut s = session.lock().await;
        match s.finish().await {
            Ok(()) => Ok((
                s.output_path.to_string_lossy().into_owned(),
                s.width,
                s.height,
            )),
            Err(e) => {
                s.discard_if_incomplete().await;
                Err(e)
            }
        }
    };
    sessions.remove(&session_id);
    let (out, width, height) = outcome.map_err(AppError::from)?;
    tracing::info!(session_id = %session_id, output = %out, "comment burn-in finished");
    Ok(BurnInFinish {
        output_path: out,
        width,
        height,
    })
}

#[tauri::command]
pub async fn burnin_cancel(session_id: String, sessions: State<'_, BurnInSessions>) -> Result<()> {
    if let Some(cancel) = sessions.cancel_handle(&session_id) {
        cancel.notify_one();
    }
    if let Some(session) = sessions.remove(&session_id) {
        let mut s = session.lock().await;
        s.discard_if_incomplete().await;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_stored_resolutions() {
        assert_eq!(parse_resolution("1920x1080"), Some((1920, 1080)));
        assert_eq!(parse_resolution(" 640 x 360 "), Some((640, 360)));
        assert_eq!(parse_resolution("1920"), None);
        assert_eq!(parse_resolution("ax1"), None);
    }

    #[test]
    fn to_even_rounds_down() {
        assert_eq!(to_even(641), 640);
        assert_eq!(to_even(640), 640);
        assert_eq!(to_even(1), 0);
    }
}
