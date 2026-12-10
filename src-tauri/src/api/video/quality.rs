use std::collections::HashSet;

use serde_json::Value;

use super::{DomandSetup, MediaTrack, QualityCandidate};

#[derive(Debug, Clone, Default)]
struct AuthorizedQualities {
    videos: HashSet<String>,
    audios: HashSet<String>,
}

fn authorized_qualities(access_right_key: &str) -> Option<AuthorizedQualities> {
    let payload = access_right_key.split('.').nth(1)?;
    let bytes = base64url_decode(payload)?;
    let value: Value = serde_json::from_slice(&bytes).ok()?;

    Some(AuthorizedQualities {
        videos: string_set(value.get("v")),
        audios: string_set(value.get("a")),
    })
}

fn string_set(value: Option<&Value>) -> HashSet<String> {
    value
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(String::from)
                .collect()
        })
        .unwrap_or_default()
}

fn base64url_decode(input: &str) -> Option<Vec<u8>> {
    let mut buffer = 0u32;
    let mut bits = 0u8;
    let mut out = Vec::with_capacity(input.len() * 3 / 4);

    for byte in input.bytes() {
        if byte == b'=' {
            break;
        }
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'-' => 62,
            b'_' => 63,
            _ => return None,
        } as u32;

        buffer = (buffer << 6) | value;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
            buffer &= (1 << bits) - 1;
        }
    }

    Some(out)
}

fn is_authorized_track(track: &MediaTrack, allowed: &HashSet<String>) -> bool {
    allowed.is_empty() || allowed.contains(&track.id)
}

pub fn quality_candidates(domand: &DomandSetup) -> Vec<QualityCandidate> {
    let authorized = authorized_qualities(&domand.access_right_key).unwrap_or_default();

    let mut videos: Vec<&MediaTrack> = domand
        .videos
        .iter()
        .filter(|v| v.is_available && is_authorized_track(v, &authorized.videos))
        .collect();
    videos.sort_by(|a, b| {
        b.quality_level
            .unwrap_or(0)
            .cmp(&a.quality_level.unwrap_or(0))
            .then_with(|| b.bit_rate.unwrap_or(0).cmp(&a.bit_rate.unwrap_or(0)))
    });

    let mut audios: Vec<&MediaTrack> = domand
        .audios
        .iter()
        .filter(|a| a.is_available && is_authorized_track(a, &authorized.audios))
        .collect();
    audios.sort_by(|a, b| {
        b.quality_level
            .unwrap_or(0)
            .cmp(&a.quality_level.unwrap_or(0))
            .then_with(|| b.bit_rate.unwrap_or(0).cmp(&a.bit_rate.unwrap_or(0)))
    });

    let mut candidates = Vec::new();
    for video in videos {
        for audio in &audios {
            candidates.push(QualityCandidate {
                video_track: video.id.clone(),
                audio_track: audio.id.clone(),
                label: video.label.clone(),
            });
        }
    }
    candidates
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::api::video::fixtures::build_fixture;
    use crate::api::video::parse_watch_html;

    #[test]
    fn quality_candidates_put_the_highest_first() {
        let html = build_fixture();
        let data = parse_watch_html(&html).unwrap();
        let domand = data.domand.unwrap();
        let best = quality_candidates(&domand).into_iter().next().unwrap();
        assert_eq!(best.video_track, "video-h264-720p");
        assert_eq!(best.audio_track, "audio-aac-128kbps");
        assert_eq!(best.label.as_deref(), Some("720p"));
    }

    #[test]
    fn quality_candidates_respect_the_access_right_key() {
        let html = build_fixture().replace(
            "eyJ2IjpbInZpZGVvLWgyNjQtNzIwcCJdLCJhIjpbImF1ZGlvLWFhYy0xMjhrYnBzIl19",
            "eyJ2IjpbInZpZGVvLWgyNjQtMzYwcCJdLCJhIjpbImF1ZGlvLWFhYy0xMjhrYnBzIl19",
        );
        let data = parse_watch_html(&html).unwrap();
        let domand = data.domand.unwrap();
        let best = quality_candidates(&domand).into_iter().next().unwrap();
        assert_eq!(best.video_track, "video-h264-360p");
        assert_eq!(best.audio_track, "audio-aac-128kbps");
        assert_eq!(best.label.as_deref(), Some("360p"));
    }
}
