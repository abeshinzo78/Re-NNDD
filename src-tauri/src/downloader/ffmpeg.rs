use std::path::Path;
use std::sync::Arc;

use tauri::Manager;

use crate::api::auth::SessionStore;
use crate::api::nvapi::{self, BROWSER_UA, DOMAND_FETCH_HEADERS, NICOVIDEO_REFERER};
use crate::downloader::tools;
use crate::error::ApiError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MuxOutcome {
    Success,
    FfmpegNotFound,
    FfmpegFailed { stderr: String },
}

fn domand_cookie(session: &SessionStore) -> Option<String> {
    session.domand_bid().map(|bid| format!("domand_bid={bid}"))
}

fn domand_headers(cookie_header: Option<&str>) -> String {
    let mut headers: String = DOMAND_FETCH_HEADERS
        .iter()
        .map(|(name, value)| format!("{name}: {value}\r\n"))
        .collect();
    if let Some(cookie) = cookie_header {
        headers.push_str("Cookie: ");
        headers.push_str(cookie);
        headers.push_str("\r\n");
    }
    headers
}

fn apply_domand_http_options(cmd: &mut tokio::process::Command, cookie_header: Option<&str>) {
    cmd.arg("-user_agent")
        .arg(BROWSER_UA)
        .arg("-referer")
        .arg(NICOVIDEO_REFERER)
        .arg("-headers")
        .arg(domand_headers(cookie_header));
}

pub async fn remux(
    app: Option<&tauri::AppHandle>,
    video: &Path,
    audio: Option<&Path>,
    output: &Path,
) -> Result<MuxOutcome, ApiError> {
    let ff = tools::ffmpeg(app);
    if !ff.is_found() {
        return Ok(MuxOutcome::FfmpegNotFound);
    }
    if output.exists() {
        let _ = tokio::fs::remove_file(output).await;
    }

    let mut cmd = tools::tokio_command(&ff.command);
    cmd.arg("-hide_banner")
        .arg("-loglevel")
        .arg("error")
        .arg("-y")
        .arg("-i")
        .arg(video);
    if let Some(a) = audio {
        cmd.arg("-i").arg(a);
    }
    cmd.arg("-c").arg("copy").arg("-movflags").arg("+faststart");
    if audio.is_some() {
        cmd.arg("-map").arg("0:v:0").arg("-map").arg("1:a:0");
    }
    cmd.arg(output);

    let result = cmd
        .output()
        .await
        .map_err(|e| ApiError::Downloader(format!("failed to spawn ffmpeg: {e}")))?;

    if result.status.success() {
        Ok(MuxOutcome::Success)
    } else {
        let stderr = String::from_utf8_lossy(&result.stderr).into_owned();
        Ok(MuxOutcome::FfmpegFailed { stderr })
    }
}

pub async fn extract_frame(
    app: Option<&tauri::AppHandle>,
    video: &Path,
    seek_sec: f64,
) -> Option<Vec<u8>> {
    let ff = tools::ffmpeg(app);
    if !ff.is_found() {
        return None;
    }

    let mut cmd = tools::tokio_command(&ff.command);
    cmd.arg("-hide_banner")
        .arg("-loglevel")
        .arg("error")
        .arg("-y")
        .arg("-ss")
        .arg(format!("{seek_sec:.3}"))
        .arg("-i")
        .arg(video)
        .arg("-vframes")
        .arg("1")
        .arg("-q:v")
        .arg("2")
        .arg("-f")
        .arg("image2pipe")
        .arg("-vcodec")
        .arg("png")
        .arg("-")
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());

    let result = match cmd.output().await {
        Ok(result) => result,
        Err(error) => {
            tracing::warn!(seek_sec, %error, "failed to spawn ffmpeg for local frame extraction");
            return None;
        }
    };
    if !result.status.success() {
        let stderr = String::from_utf8_lossy(&result.stderr);
        tracing::warn!(
            seek_sec,
            stderr = %stderr,
            "ffmpeg local frame extraction failed"
        );
        return None;
    }
    if result.stdout.is_empty() {
        tracing::warn!(
            seek_sec,
            "ffmpeg local frame extraction returned empty stdout"
        );
        return None;
    }
    Some(result.stdout)
}

pub async fn extract_frame_from_url(
    app: Option<&tauri::AppHandle>,
    url: &str,
    seek_sec: f64,
) -> Option<Vec<u8>> {
    let ff = tools::ffmpeg(app);
    if !ff.is_found() {
        return None;
    }
    let cookie_header = app.and_then(|app| domand_cookie(&app.state::<Arc<SessionStore>>()));
    let log_url = nvapi::without_url_queries(url);

    let mut cmd = tools::tokio_command(&ff.command);
    cmd.arg("-hide_banner")
        .arg("-loglevel")
        .arg("error")
        .arg("-y")
        .arg("-ss")
        .arg(format!("{seek_sec:.3}"));
    apply_domand_http_options(&mut cmd, cookie_header.as_deref());
    cmd.arg("-i")
        .arg(url)
        .arg("-vframes")
        .arg("1")
        .arg("-vcodec")
        .arg("png")
        .arg("-f")
        .arg("image2pipe")
        .arg("-")
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());

    let result = match tokio::time::timeout(std::time::Duration::from_secs(30), cmd.output()).await
    {
        Ok(Ok(result)) => result,
        Ok(Err(error)) => {
            tracing::warn!(
                url = %log_url,
                seek_sec,
                %error,
                "failed to spawn ffmpeg for remote frame extraction"
            );
            return None;
        }
        Err(_) => {
            tracing::warn!(url = %log_url, seek_sec, "ffmpeg remote frame extraction timed out");
            return None;
        }
    };

    if !result.status.success() {
        let stderr = String::from_utf8_lossy(&result.stderr);
        tracing::warn!(
            url = %log_url,
            seek_sec,
            stderr = %nvapi::without_url_queries(&stderr),
            "ffmpeg remote frame extraction failed"
        );
        return None;
    }
    if result.stdout.is_empty() {
        tracing::warn!(
            url = %log_url,
            seek_sec,
            "ffmpeg remote frame extraction returned empty stdout"
        );
        return None;
    }
    Some(result.stdout)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProbeInfo {
    pub width: u32,
    pub height: u32,
    pub duration_sec: f64,
}

pub async fn probe_video(app: Option<&tauri::AppHandle>, video: &Path) -> Option<ProbeInfo> {
    let ff = tools::ffmpeg(app);
    if !ff.is_found() {
        return None;
    }
    let mut cmd = tools::tokio_command(&ff.command);
    cmd.arg("-hide_banner").arg("-i").arg(video);
    let result = cmd.output().await.ok()?;
    let stderr = String::from_utf8_lossy(&result.stderr);
    parse_probe(&stderr)
}

fn parse_probe(stderr: &str) -> Option<ProbeInfo> {
    let mut dims: Option<(u32, u32)> = None;
    let mut duration: Option<f64> = None;

    for line in stderr.lines() {
        let t = line.trim();
        if duration.is_none() {
            if let Some(idx) = t.find("Duration:") {
                let rest = &t[idx + "Duration:".len()..];
                let token = rest.trim_start().split(',').next().unwrap_or("").trim();
                duration = parse_timecode(token);
            }
        }
        if dims.is_none() && t.contains("Video:") {
            dims = find_dimensions(t);
        }
    }

    let (width, height) = dims?;
    Some(ProbeInfo {
        width,
        height,
        duration_sec: duration.unwrap_or(0.0),
    })
}

fn parse_timecode(s: &str) -> Option<f64> {
    let mut parts = s.split(':');
    let h: f64 = parts.next()?.trim().parse().ok()?;
    let m: f64 = parts.next()?.trim().parse().ok()?;
    let sec: f64 = parts.next()?.trim().parse().ok()?;
    Some(h * 3600.0 + m * 60.0 + sec)
}

fn find_dimensions(line: &str) -> Option<(u32, u32)> {
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'x' && i > 0 {
            let mut l = i;
            while l > 0 && bytes[l - 1].is_ascii_digit() {
                l -= 1;
            }
            let mut r = i + 1;
            while r < bytes.len() && bytes[r].is_ascii_digit() {
                r += 1;
            }
            if l < i && r > i + 1 {
                let w: u32 = line[l..i].parse().ok()?;
                let h: u32 = line[i + 1..r].parse().ok()?;
                if w >= 16 && h >= 16 {
                    return Some((w, h));
                }
            }
        }
        i += 1;
    }
    None
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn domand_headers_mimic_the_browser_player() {
        let expected = "Accept: */*\r\n\
             Accept-Language: ja,en-US;q=0.9,en;q=0.8\r\n\
             sec-fetch-mode: cors\r\n\
             sec-fetch-site: same-site\r\n\
             sec-fetch-dest: empty\r\n\
             sec-ch-ua: \"Chromium\";v=\"130\", \"Not?A_Brand\";v=\"99\"\r\n\
             sec-ch-ua-mobile: ?0\r\n\
             sec-ch-ua-platform: \"Linux\"\r\n";
        assert_eq!(domand_headers(None), expected);
        assert_eq!(
            domand_headers(Some("domand_bid=b")),
            format!("{expected}Cookie: domand_bid=b\r\n")
        );
    }

    #[test]
    fn ffmpeg_arguments_never_carry_the_login_session() {
        let session = SessionStore::empty();
        session.set("user_session_1_x".into());
        assert_eq!(domand_cookie(&session), None);
        session.set_domand_bid("bid".into());
        assert_eq!(domand_cookie(&session).as_deref(), Some("domand_bid=bid"));
    }

    #[test]
    fn parse_probe_extracts_dims_and_duration() {
        let stderr = "\
Input #0, mov,mp4,m4a,3gp,3g2,mj2, from 'video.mp4':
  Duration: 00:03:21.50, start: 0.000000, bitrate: 1234 kb/s
    Stream #0:0(und): Video: h264 (High), yuv420p(tv), 1280x720 [SAR 1:1 DAR 16:9], 1000 kb/s, 30 fps
    Stream #0:1(und): Audio: aac (LC), 48000 Hz, stereo, fltp, 128 kb/s
";
        let info = parse_probe(stderr).unwrap();
        assert_eq!(info.width, 1280);
        assert_eq!(info.height, 720);
        assert!((info.duration_sec - 201.5).abs() < 0.01);
    }

    #[test]
    fn parse_probe_handles_portrait() {
        let stderr = "    Stream #0:0: Video: h264, yuv420p, 720x1280, 30 fps";
        let info = parse_probe(stderr).unwrap();
        assert_eq!(info.width, 720);
        assert_eq!(info.height, 1280);
    }

    #[test]
    fn parse_probe_none_without_video() {
        let stderr = "  Duration: 00:01:00.00\n    Stream #0:0: Audio: aac";
        assert!(parse_probe(stderr).is_none());
    }

    #[test]
    fn timecode_parses() {
        assert!((parse_timecode("00:03:21.50").unwrap() - 201.5).abs() < 0.001);
        assert!(parse_timecode("N/A").is_none());
    }

    #[test]
    fn dimensions_ignores_aspect_ratio() {
        let line = "Video: h264, yuv420p, 1920x1080 [SAR 1:1 DAR 16x9], 30 fps";
        assert_eq!(find_dimensions(line), Some((1920, 1080)));
    }
}
