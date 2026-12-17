use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;

use tokio::io::{AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin};
use tokio::sync::{Mutex as AsyncMutex, Notify};

use crate::downloader::tools;
use crate::error::ApiError;

pub const FLAG_FRAME: u8 = 0;
pub const FLAG_EMPTY: u8 = 1;
pub const FLAG_SET_EMPTY: u8 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedOutcome {
    Accepted,
    SinkClosed,
}

impl FeedOutcome {
    pub fn accepted(self) -> bool {
        matches!(self, FeedOutcome::Accepted)
    }
}

fn is_sink_closed(e: &std::io::Error) -> bool {
    use std::io::ErrorKind::{BrokenPipe, ConnectionAborted, ConnectionReset, WriteZero};
    matches!(
        e.kind(),
        BrokenPipe | WriteZero | ConnectionReset | ConnectionAborted
    )
}

pub struct BurnInSession {
    stdin: Option<ChildStdin>,
    child: Child,
    stderr: Arc<AsyncMutex<String>>,
    empty_png: Option<Vec<u8>>,
    input_closed: bool,
    completed: bool,
    cancel: Arc<Notify>,
    pub output_path: PathBuf,
    pub width: u32,
    pub height: u32,
    pub fed: u64,
}

impl BurnInSession {
    pub fn set_empty(&mut self, png: Vec<u8>) {
        self.empty_png = Some(png);
    }

    pub async fn write_frame(&mut self, png: &[u8]) -> Result<FeedOutcome, ApiError> {
        if self.input_closed {
            return Ok(FeedOutcome::SinkClosed);
        }
        let Some(stdin) = self.stdin.as_mut() else {
            self.input_closed = true;
            return Ok(FeedOutcome::SinkClosed);
        };
        match stdin.write_all(png).await {
            Ok(()) => {
                self.fed += 1;
                Ok(FeedOutcome::Accepted)
            }
            Err(e) if is_sink_closed(&e) => {
                self.input_closed = true;
                self.stdin.take();
                Ok(FeedOutcome::SinkClosed)
            }
            Err(e) => Err(ApiError::Downloader(format!("write frame to ffmpeg: {e}"))),
        }
    }

    pub async fn write_empty(&mut self) -> Result<FeedOutcome, ApiError> {
        if self.input_closed {
            return Ok(FeedOutcome::SinkClosed);
        }
        let png = self
            .empty_png
            .clone()
            .ok_or_else(|| ApiError::Downloader("empty frame not initialized".into()))?;
        self.write_frame(&png).await
    }

    pub async fn finish(&mut self) -> Result<(), ApiError> {
        self.stdin.take();
        let cancel = self.cancel.clone();
        let canceled = {
            let notified = cancel.notified();
            tokio::pin!(notified);
            tokio::select! {
                res = self.child.wait() => {
                    let status = res
                        .map_err(|e| ApiError::Downloader(format!("wait ffmpeg: {e}")))?;
                    if status.success() {
                        self.completed = true;
                        return Ok(());
                    }
                    let stderr = self.stderr.lock().await.clone();
                    return Err(ApiError::Downloader(format!(
                        "ffmpeg failed:\n{}",
                        stderr.lines().take(30).collect::<Vec<_>>().join("\n")
                    )));
                }
                _ = &mut notified => true,
            }
        };
        if canceled {
            let _ = self.child.start_kill();
            let _ = self.child.wait().await;
            return Err(ApiError::Downloader("burn-in canceled".into()));
        }
        Ok(())
    }

    pub async fn kill(&mut self) {
        self.input_closed = true;
        self.stdin.take();
        let _ = self.child.kill().await;
    }

    pub async fn discard_if_incomplete(&mut self) {
        if self.completed {
            return;
        }
        self.kill().await;
        let _ = tokio::fs::remove_file(&self.output_path).await;
    }
}

struct SessionEntry {
    session: Arc<AsyncMutex<BurnInSession>>,
    cancel: Arc<Notify>,
}

#[derive(Clone, Default)]
pub struct BurnInSessions {
    inner: Arc<std::sync::Mutex<HashMap<String, SessionEntry>>>,
}

impl BurnInSessions {
    pub fn insert(&self, id: String, session: BurnInSession) {
        let cancel = session.cancel.clone();
        if let Ok(mut map) = self.inner.lock() {
            map.insert(
                id,
                SessionEntry {
                    session: Arc::new(AsyncMutex::new(session)),
                    cancel,
                },
            );
        }
    }

    pub fn get(&self, id: &str) -> Option<Arc<AsyncMutex<BurnInSession>>> {
        Some(self.inner.lock().ok()?.get(id)?.session.clone())
    }

    pub fn cancel_handle(&self, id: &str) -> Option<Arc<Notify>> {
        Some(self.inner.lock().ok()?.get(id)?.cancel.clone())
    }

    pub fn remove(&self, id: &str) -> Option<Arc<AsyncMutex<BurnInSession>>> {
        Some(self.inner.lock().ok()?.remove(id)?.session)
    }
}

/// FPS の既定値と許容範囲。29.97 / 59.94 のような非整数も受け付ける。
pub const DEFAULT_FPS: f64 = 30.0;
const MIN_FPS: f64 = 1.0;
const MAX_FPS: f64 = 120.0;

pub fn sanitize_fps(fps: Option<f64>) -> f64 {
    match fps {
        Some(f) if f.is_finite() && f > 0.0 => f.clamp(MIN_FPS, MAX_FPS),
        _ => DEFAULT_FPS,
    }
}

/// ffmpeg に渡す FPS の文字列 (30.0 は "30"、29.97 は "29.97")。
pub fn format_fps(fps: f64) -> String {
    let rounded = (fps * 1000.0).round() / 1000.0;
    if rounded.fract() == 0.0 {
        format!("{}", rounded as u64)
    } else {
        format!("{rounded}")
    }
}

/// 整数境界付近の丸め誤差だけ吸収して切り上げる (フロントエンドの frame-timing と同じ)。
fn ceil_with_roundoff(value: f64, scale: f64) -> f64 {
    let nearest = value.round();
    let tolerance = 4.0 * f64::EPSILON * scale.abs().max(1.0);
    if (value - nearest).abs() <= tolerance {
        nearest
    } else {
        value.ceil()
    }
}

/// [start, end) に開始時刻が入るフレームの数 (niconicomments-convert の getFrameCount)。
pub fn frame_count(start: f64, end: f64, fps: f64) -> u64 {
    let n = ceil_with_roundoff((end - start) * fps, start.abs().max(end.abs()) * fps);
    if n.is_finite() && n > 0.0 {
        n as u64
    } else {
        0
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClipRange {
    pub start: f64,
    pub end: f64,
}

impl ClipRange {
    /// 入力を切り詰める必要があるとき (start, 長さ) を返す。全編なら None。
    pub fn trim(&self, duration: f64) -> Option<(f64, f64)> {
        if self.start <= 0.0 && self.end >= duration {
            None
        } else {
            Some((self.start, self.end - self.start))
        }
    }
}

/// 切り抜き範囲を検証する。省略時は先頭 / 末尾。
pub fn clip_range(
    start: Option<f64>,
    end: Option<f64>,
    duration: f64,
) -> Result<ClipRange, String> {
    let s = start.unwrap_or(0.0);
    let e = end.unwrap_or(duration);
    if !s.is_finite() || s < 0.0 || s >= duration {
        return Err("開始位置は 0 以上、動画の長さ未満で指定してください".into());
    }
    if !e.is_finite() || e <= s || e > duration + 0.001 {
        return Err("終了位置は開始位置より後、動画の長さ以下で指定してください".into());
    }
    Ok(ClipRange {
        start: s,
        end: e.min(duration),
    })
}

pub fn overlay_filter(width: u32, height: u32, fps: f64, opacity: f64) -> String {
    let op = opacity.clamp(0.0, 1.0);
    let fps = format_fps(fps);
    let base = format!(
        "[0:v]fps=fps={fps},pad=width=max(iw\\,ih*(16/9)):height=ow/(16/9):x=(ow-iw)/2:y=(oh-ih)/2,scale=w={width}:h={height},setsar=1[video];\
         [1:v]format=yuva444p,colorspace=bt709:iall=bt601-6-525:fast=1[baseImage];\
         [1:v]format=rgba,alphaextract[alpha];\
         [baseImage][alpha]alphamerge[image]"
    );
    if op >= 0.999 {
        format!("{base};[video][image]overlay=eof_action=pass[output]")
    } else {
        format!(
            "{base};[image]format=rgba,colorchannelmixer=aa={op:.4}[imageop];[video][imageop]overlay=eof_action=pass[output]"
        )
    }
}

#[allow(clippy::too_many_arguments)]
pub async fn spawn_session(
    app: Option<&tauri::AppHandle>,
    video: &Path,
    audio: Option<&Path>,
    output: &Path,
    width: u32,
    height: u32,
    fps: f64,
    opacity: f64,
    trim: Option<(f64, f64)>,
) -> Result<BurnInSession, ApiError> {
    let ff = tools::ffmpeg(app);
    if !ff.is_found() {
        return Err(ApiError::Downloader(
            "ffmpeg が見つかりません。インストールしてから再実行してください。".into(),
        ));
    }
    if output.exists() {
        let _ = tokio::fs::remove_file(output).await;
    }

    let filter = overlay_filter(width, height, fps, opacity);

    let mut cmd = tools::tokio_command(&ff.command);
    cmd.arg("-hide_banner")
        .arg("-loglevel")
        .arg("error")
        .arg("-nostats")
        .arg("-y")
        .arg("-sws_flags")
        .arg("spline+accurate_rnd+full_chroma_int");
    // 切り抜きは入力側の -ss / -t で行い、映像と (別ファイルの) 音声を同じ範囲に揃える
    let trim_args = |cmd: &mut tokio::process::Command| {
        if let Some((start, len)) = trim {
            cmd.arg("-ss")
                .arg(format!("{start:.3}"))
                .arg("-t")
                .arg(format!("{len:.3}"));
        }
    };
    trim_args(&mut cmd);
    cmd.arg("-i")
        .arg(video)
        .arg("-f")
        .arg("image2pipe")
        .arg("-framerate")
        .arg(format_fps(fps))
        .arg("-i")
        .arg("pipe:0");
    let audio_input = if let Some(a) = audio {
        trim_args(&mut cmd);
        cmd.arg("-i").arg(a);
        Some(2u32)
    } else {
        None
    };
    cmd.arg("-filter_complex")
        .arg(&filter)
        .arg("-map")
        .arg("[output]");
    match audio_input {
        Some(idx) => {
            cmd.arg("-map").arg(format!("{idx}:a:0"));
        }
        None => {
            cmd.arg("-map").arg("0:a:0?");
        }
    }
    cmd.arg("-c:v")
        .arg("libx264")
        .arg("-preset")
        .arg("veryfast")
        .arg("-crf")
        .arg("20")
        .arg("-pix_fmt")
        .arg("yuv420p")
        .arg("-color_range")
        .arg("tv")
        .arg("-colorspace")
        .arg("bt709")
        .arg("-color_primaries")
        .arg("bt709")
        .arg("-color_trc")
        .arg("bt709")
        .arg("-c:a")
        .arg("aac")
        .arg("-b:a")
        .arg("192k")
        .arg("-movflags")
        .arg("+faststart")
        .arg(output);

    cmd.stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());

    let mut child = cmd
        .spawn()
        .map_err(|e| ApiError::Downloader(format!("failed to spawn ffmpeg: {e}")))?;

    let stdin = child.stdin.take();
    let stderr_buf = Arc::new(AsyncMutex::new(String::new()));
    if let Some(stderr) = child.stderr.take() {
        let buf = stderr_buf.clone();
        tokio::spawn(async move {
            let mut reader = BufReader::new(stderr);
            let mut s = String::new();
            let _ = reader.read_to_string(&mut s).await;
            *buf.lock().await = s;
        });
    }

    Ok(BurnInSession {
        stdin,
        child,
        stderr: stderr_buf,
        empty_png: None,
        input_closed: false,
        completed: false,
        cancel: Arc::new(Notify::new()),
        output_path: output.to_path_buf(),
        width,
        height,
        fed: 0,
    })
}

pub fn parse_feed_frame(body: &[u8]) -> Option<(u8, String, &[u8])> {
    if body.len() < 5 {
        return None;
    }
    let flag = body[0];
    let sid_len = u32::from_le_bytes([body[1], body[2], body[3], body[4]]) as usize;
    let sid_start: usize = 5;
    let sid_end = sid_start.checked_add(sid_len)?;
    if body.len() < sid_end {
        return None;
    }
    let sid = std::str::from_utf8(&body[sid_start..sid_end])
        .ok()?
        .to_string();
    let payload = &body[sid_end..];
    Some((flag, sid, payload))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn filter_uses_convert_graph_and_16x9_pad() {
        let f = overlay_filter(1920, 1080, 30.0, 1.0);
        assert!(f.contains("[0:v]fps=fps=30"));
        assert!(f.contains("pad=width=max(iw\\,ih*(16/9))"));
        assert!(f.contains("scale=w=1920:h=1080,setsar=1[video]"));
        assert!(f.contains("colorspace=bt709:iall=bt601-6-525:fast=1"));
        assert!(f.contains("alphamerge[image]"));
        assert!(f.contains("[video][image]overlay=eof_action=pass[output]"));
    }

    #[test]
    fn filter_applies_opacity_when_below_one() {
        let f = overlay_filter(1280, 720, 30.0, 0.5);
        assert!(f.contains("colorchannelmixer=aa=0.5000"));
        assert!(f.contains("[video][imageop]overlay=eof_action=pass[output]"));
    }

    #[test]
    fn filter_keeps_fractional_fps() {
        let f = overlay_filter(1280, 720, 29.97, 1.0);
        assert!(f.contains("[0:v]fps=fps=29.97,"));
    }

    #[test]
    fn fps_is_sanitized_and_formatted() {
        assert_eq!(sanitize_fps(None), 30.0);
        assert_eq!(sanitize_fps(Some(f64::NAN)), 30.0);
        assert_eq!(sanitize_fps(Some(-1.0)), 30.0);
        assert_eq!(sanitize_fps(Some(0.5)), 1.0);
        assert_eq!(sanitize_fps(Some(240.0)), 120.0);
        assert_eq!(sanitize_fps(Some(59.94)), 59.94);
        assert_eq!(format_fps(30.0), "30");
        assert_eq!(format_fps(29.97), "29.97");
        assert_eq!(format_fps(59.94), "59.94");
    }

    #[test]
    fn frame_count_matches_convert_frame_timing() {
        assert_eq!(frame_count(0.0, 10.0, 30.0), 300);
        assert_eq!(frame_count(0.0, 10.2, 30.0), 306);
        assert_eq!(frame_count(2.0, 10.0, 30.0), 240);
        assert_eq!(frame_count(0.0, 5.0, 29.97), 150);
        assert_eq!(frame_count(0.1, 0.3, 30.0), 6);
        assert_eq!(frame_count(5.0, 5.0, 30.0), 0);
    }

    #[test]
    fn clip_range_defaults_and_validates() {
        assert_eq!(
            clip_range(None, None, 60.0).unwrap(),
            ClipRange {
                start: 0.0,
                end: 60.0
            }
        );
        assert_eq!(clip_range(None, None, 60.0).unwrap().trim(60.0), None);
        let c = clip_range(Some(10.0), Some(20.0), 60.0).unwrap();
        assert_eq!(c.trim(60.0), Some((10.0, 10.0)));
        assert!(clip_range(Some(-1.0), None, 60.0).is_err());
        assert!(clip_range(Some(60.0), None, 60.0).is_err());
        assert!(clip_range(Some(10.0), Some(10.0), 60.0).is_err());
        assert!(clip_range(None, Some(61.0), 60.0).is_err());
        assert!(clip_range(Some(f64::NAN), None, 60.0).is_err());
        assert_eq!(clip_range(None, Some(60.0005), 60.0).unwrap().end, 60.0);
    }

    #[test]
    fn feed_frame_roundtrips() {
        let sid = "abc123";
        let png = [0u8, 1, 2, 3, 255];
        let mut body = Vec::new();
        body.push(FLAG_FRAME);
        body.extend_from_slice(&(sid.len() as u32).to_le_bytes());
        body.extend_from_slice(sid.as_bytes());
        body.extend_from_slice(&png);
        let (flag, parsed_sid, payload) = parse_feed_frame(&body).unwrap();
        assert_eq!(flag, FLAG_FRAME);
        assert_eq!(parsed_sid, sid);
        assert_eq!(payload, png);
    }

    #[test]
    fn feed_frame_empty_has_no_payload() {
        let sid = "s";
        let mut body = Vec::new();
        body.push(FLAG_EMPTY);
        body.extend_from_slice(&(sid.len() as u32).to_le_bytes());
        body.extend_from_slice(sid.as_bytes());
        let (flag, parsed_sid, payload) = parse_feed_frame(&body).unwrap();
        assert_eq!(flag, FLAG_EMPTY);
        assert_eq!(parsed_sid, sid);
        assert!(payload.is_empty());
    }

    #[test]
    fn feed_frame_rejects_truncated() {
        assert!(parse_feed_frame(&[]).is_none());
        assert!(parse_feed_frame(&[FLAG_FRAME, 10, 0, 0, 0]).is_none());
    }

    #[test]
    fn sink_closed_detects_broken_pipe_family() {
        use std::io::{Error, ErrorKind};
        assert!(is_sink_closed(&Error::from(ErrorKind::BrokenPipe)));
        assert!(is_sink_closed(&Error::from(ErrorKind::WriteZero)));
        assert!(is_sink_closed(&Error::from(ErrorKind::ConnectionReset)));
        assert!(is_sink_closed(&Error::from(ErrorKind::ConnectionAborted)));
        assert!(!is_sink_closed(&Error::from(ErrorKind::PermissionDenied)));
        assert!(!is_sink_closed(&Error::from(ErrorKind::NotFound)));
        assert!(!is_sink_closed(&Error::from(ErrorKind::Other)));
    }

    #[test]
    fn windows_broken_pipe_errnos_map_to_sink_closed() {
        #[cfg(windows)]
        {
            use std::io::Error;
            assert!(is_sink_closed(&Error::from_raw_os_error(109)));
            assert!(is_sink_closed(&Error::from_raw_os_error(232)));
        }
        #[cfg(unix)]
        {
            use std::io::Error;
            assert!(is_sink_closed(&Error::from_raw_os_error(32)));
        }
    }

    #[test]
    fn feed_outcome_accepted_flag() {
        assert!(FeedOutcome::Accepted.accepted());
        assert!(!FeedOutcome::SinkClosed.accepted());
    }

    #[cfg(unix)]
    fn session_with_long_child() -> BurnInSession {
        let child = tokio::process::Command::new("sleep")
            .arg("30")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn sleep");
        BurnInSession {
            stdin: None,
            child,
            stderr: Arc::new(AsyncMutex::new(String::new())),
            empty_png: None,
            input_closed: false,
            completed: false,
            cancel: Arc::new(Notify::new()),
            output_path: std::path::PathBuf::from("/tmp/burnin-test-output.mp4"),
            width: 2,
            height: 2,
            fed: 0,
        }
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn cancel_handle_aborts_finish_via_registry() {
        let sessions = BurnInSessions::default();
        sessions.insert("s1".into(), session_with_long_child());
        let session = sessions.get("s1").expect("session present");

        let started = std::time::Instant::now();
        let handle = tokio::spawn(async move {
            let mut s = session.lock().await;
            s.finish().await
        });

        tokio::time::sleep(std::time::Duration::from_millis(150)).await;
        sessions
            .cancel_handle("s1")
            .expect("cancel handle present")
            .notify_one();

        let res = tokio::time::timeout(std::time::Duration::from_secs(5), handle)
            .await
            .expect("finish must return promptly after cancel")
            .expect("join task");
        assert!(res.is_err(), "canceled finish should return Err");
        assert!(
            started.elapsed() < std::time::Duration::from_secs(5),
            "finish should be aborted, not wait for the child to exit"
        );
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn cancel_before_finish_waits_is_not_lost() {
        let mut session = session_with_long_child();
        session.cancel.notify_one();
        let res = tokio::time::timeout(std::time::Duration::from_secs(5), session.finish())
            .await
            .expect("finish must observe the stored cancel permit");
        assert!(res.is_err(), "pre-sent cancel should still abort finish");
        session.kill().await;
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn discard_keeps_completed_output_removes_incomplete() {
        let dir = tempfile::tempdir().expect("tempdir");

        let mut done = session_with_long_child();
        let kept = dir.path().join("kept.mp4");
        std::fs::write(&kept, b"ok").expect("write kept");
        done.output_path = kept.clone();
        done.completed = true;
        done.discard_if_incomplete().await;
        assert!(kept.exists(), "completed output must be kept");
        done.kill().await;

        let mut partial = session_with_long_child();
        let gone = dir.path().join("partial.mp4");
        std::fs::write(&gone, b"partial").expect("write partial");
        partial.output_path = gone.clone();
        partial.completed = false;
        partial.discard_if_incomplete().await;
        assert!(!gone.exists(), "incomplete output must be removed");
    }
}
