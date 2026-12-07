use std::path::Path;

use crate::error::ApiError;

use super::mp4box::{
    find_child, iter_boxes, iter_children, write_box, write_container_payload, BoxRef,
};

const VIDEO_TRACK_ID: u32 = 1;
const AUDIO_TRACK_ID: u32 = 2;

pub fn mux_video_and_audio(
    video_path: &Path,
    audio_path: &Path,
    output_path: &Path,
) -> Result<u64, ApiError> {
    let video_bytes = std::fs::read(video_path)?;
    let audio_bytes = std::fs::read(audio_path)?;
    let combined = mux_bytes(&video_bytes, &audio_bytes)?;
    if let Some(parent) = output_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(output_path, &combined)?;
    Ok(combined.len() as u64)
}

pub fn mux_bytes(video_bytes: &[u8], audio_bytes: &[u8]) -> Result<Vec<u8>, ApiError> {
    let video_top = iter_boxes(video_bytes)?;
    let audio_top = iter_boxes(audio_bytes)?;

    let video_ftyp = find_top(&video_top, b"ftyp")
        .ok_or_else(|| ApiError::ResponseShape("video file missing ftyp".into()))?;
    let video_moov = find_top(&video_top, b"moov")
        .ok_or_else(|| ApiError::ResponseShape("video file missing moov".into()))?;
    let audio_moov = find_top(&audio_top, b"moov")
        .ok_or_else(|| ApiError::ResponseShape("audio file missing moov".into()))?;

    let combined_moov = build_combined_moov(video_moov.payload, audio_moov.payload)?;

    let mut out: Vec<u8> = Vec::with_capacity(video_bytes.len() + audio_bytes.len());
    write_box(&mut out, b"ftyp", video_ftyp.payload);
    write_box(&mut out, b"moov", &combined_moov);

    for b in &video_top {
        match &b.box_type {
            b"ftyp" | b"moov" | b"sidx" => continue,
            b"moof" => {
                let rewritten = rewrite_track_id_in_moof(b.payload, VIDEO_TRACK_ID)?;
                write_box(&mut out, b"moof", &rewritten);
            }
            _ => write_box(&mut out, &b.box_type, b.payload),
        }
    }
    for b in &audio_top {
        match &b.box_type {
            b"ftyp" | b"moov" | b"sidx" => continue,
            b"moof" => {
                let rewritten = rewrite_track_id_in_moof(b.payload, AUDIO_TRACK_ID)?;
                write_box(&mut out, b"moof", &rewritten);
            }
            _ => write_box(&mut out, &b.box_type, b.payload),
        }
    }

    Ok(out)
}

fn find_top<'a>(boxes: &'a [BoxRef<'a>], typ: &[u8; 4]) -> Option<BoxRef<'a>> {
    boxes.iter().find(|b| &b.box_type == typ).copied()
}

fn build_combined_moov(video_moov: &[u8], audio_moov: &[u8]) -> Result<Vec<u8>, ApiError> {
    let mvhd = find_child(video_moov, b"mvhd")
        .ok_or_else(|| ApiError::ResponseShape("video moov missing mvhd".into()))?
        .payload
        .to_vec();
    let updated_mvhd = update_mvhd_next_track_id(&mvhd, AUDIO_TRACK_ID + 1)?;

    let video_trak = find_child(video_moov, b"trak")
        .ok_or_else(|| ApiError::ResponseShape("video moov missing trak".into()))?;
    let video_trak_renum = rewrite_track_id_in_trak(video_trak.payload, VIDEO_TRACK_ID)?;

    let audio_trak = find_child(audio_moov, b"trak")
        .ok_or_else(|| ApiError::ResponseShape("audio moov missing trak".into()))?;
    let audio_trak_renum = rewrite_track_id_in_trak(audio_trak.payload, AUDIO_TRACK_ID)?;

    let mvex_payload = {
        let video_mvex = find_child(video_moov, b"mvex");
        let audio_mvex = find_child(audio_moov, b"mvex");
        let mut children: Vec<([u8; 4], Vec<u8>)> = Vec::new();
        if let Some(vmvex) = video_mvex {
            for child in iter_children(vmvex.payload)? {
                if &child.box_type == b"trex" {
                    let renum = rewrite_track_id_in_trex(child.payload, VIDEO_TRACK_ID)?;
                    children.push((*b"trex", renum));
                } else {
                    children.push((child.box_type, child.payload.to_vec()));
                }
            }
        }
        if let Some(amvex) = audio_mvex {
            for child in iter_children(amvex.payload)? {
                if &child.box_type == b"trex" {
                    let renum = rewrite_track_id_in_trex(child.payload, AUDIO_TRACK_ID)?;
                    children.push((*b"trex", renum));
                }
            }
        }
        let refs: Vec<(&[u8; 4], &[u8])> =
            children.iter().map(|(t, p)| (t, p.as_slice())).collect();
        write_container_payload(&refs)
    };

    let moov_children: Vec<(&[u8; 4], &[u8])> = vec![
        (b"mvhd", &updated_mvhd),
        (b"trak", &video_trak_renum),
        (b"trak", &audio_trak_renum),
        (b"mvex", &mvex_payload),
    ];
    Ok(write_container_payload(&moov_children))
}

fn rewrite_child(
    payload: &[u8],
    target: &[u8; 4],
    mut transform: impl FnMut(&[u8]) -> Result<Vec<u8>, ApiError>,
) -> Result<Vec<u8>, ApiError> {
    let mut new_children: Vec<([u8; 4], Vec<u8>)> = Vec::new();
    for child in iter_children(payload)? {
        if &child.box_type == target {
            new_children.push((*target, transform(child.payload)?));
        } else {
            new_children.push((child.box_type, child.payload.to_vec()));
        }
    }
    let refs: Vec<(&[u8; 4], &[u8])> = new_children
        .iter()
        .map(|(t, p)| (t, p.as_slice()))
        .collect();
    Ok(write_container_payload(&refs))
}

fn rewrite_track_id_in_trak(trak_payload: &[u8], new_id: u32) -> Result<Vec<u8>, ApiError> {
    rewrite_child(trak_payload, b"tkhd", |p| rewrite_tkhd_track_id(p, new_id))
}

fn rewrite_tkhd_track_id(tkhd_payload: &[u8], new_id: u32) -> Result<Vec<u8>, ApiError> {
    if tkhd_payload.len() < 24 {
        return Err(ApiError::ResponseShape(format!(
            "tkhd payload too short ({} bytes)",
            tkhd_payload.len()
        )));
    }
    let version = tkhd_payload[0];
    let track_id_offset = match version {
        0 => 4 + 4 + 4,
        1 => 4 + 8 + 8,
        v => {
            return Err(ApiError::ResponseShape(format!(
                "unsupported tkhd version {v}"
            )));
        }
    };
    if tkhd_payload.len() < track_id_offset + 4 {
        return Err(ApiError::ResponseShape(
            "tkhd payload too short for track_ID field".into(),
        ));
    }
    let mut out = tkhd_payload.to_vec();
    out[track_id_offset..track_id_offset + 4].copy_from_slice(&new_id.to_be_bytes());
    Ok(out)
}

fn replace_track_id_after_full_box_header(
    box_label: &str,
    payload: &[u8],
    new_id: u32,
) -> Result<Vec<u8>, ApiError> {
    if payload.len() < 8 {
        return Err(ApiError::ResponseShape(format!(
            "{box_label} payload too short"
        )));
    }
    let mut out = payload.to_vec();
    out[4..8].copy_from_slice(&new_id.to_be_bytes());
    Ok(out)
}

fn rewrite_track_id_in_trex(trex_payload: &[u8], new_id: u32) -> Result<Vec<u8>, ApiError> {
    replace_track_id_after_full_box_header("trex", trex_payload, new_id)
}

fn update_mvhd_next_track_id(mvhd_payload: &[u8], next_id: u32) -> Result<Vec<u8>, ApiError> {
    if mvhd_payload.len() < 4 {
        return Err(ApiError::ResponseShape("mvhd payload too short".into()));
    }
    let mut out = mvhd_payload.to_vec();
    let n = out.len();
    out[n - 4..].copy_from_slice(&next_id.to_be_bytes());
    Ok(out)
}

fn rewrite_track_id_in_moof(moof_payload: &[u8], new_id: u32) -> Result<Vec<u8>, ApiError> {
    rewrite_child(moof_payload, b"traf", |p| {
        rewrite_track_id_in_traf(p, new_id)
    })
}

fn rewrite_track_id_in_traf(traf_payload: &[u8], new_id: u32) -> Result<Vec<u8>, ApiError> {
    rewrite_child(traf_payload, b"tfhd", |p| rewrite_tfhd_track_id(p, new_id))
}

fn rewrite_tfhd_track_id(tfhd_payload: &[u8], new_id: u32) -> Result<Vec<u8>, ApiError> {
    replace_track_id_after_full_box_header("tfhd", tfhd_payload, new_id)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::downloader::mp4box::{find_child as fc, find_children as fcs, iter_boxes as ib};

    fn b(t: &[u8; 4], payload: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        write_box(&mut out, t, payload);
        out
    }

    fn container(t: &[u8; 4], children: Vec<Vec<u8>>) -> Vec<u8> {
        let mut payload = Vec::new();
        for c in children {
            payload.extend_from_slice(&c);
        }
        b(t, &payload)
    }

    fn fake_tkhd(track_id: u32) -> Vec<u8> {
        let mut payload = Vec::new();
        payload.push(0);
        payload.extend_from_slice(&[0, 0, 0]);
        payload.extend_from_slice(&0u32.to_be_bytes());
        payload.extend_from_slice(&0u32.to_be_bytes());
        payload.extend_from_slice(&track_id.to_be_bytes());
        payload.extend_from_slice(&[0u8; 4]);
        payload.extend_from_slice(&100u32.to_be_bytes());
        payload.extend_from_slice(&[0u8; 60]);
        b(b"tkhd", &payload)
    }

    fn fake_mvhd() -> Vec<u8> {
        let mut payload = Vec::new();
        payload.push(0);
        payload.extend_from_slice(&[0, 0, 0]);
        payload.extend_from_slice(&[0u8; 96]);
        payload.extend_from_slice(&999u32.to_be_bytes());
        b(b"mvhd", &payload)
    }

    fn fake_trex(track_id: u32) -> Vec<u8> {
        let mut payload = Vec::new();
        payload.push(0);
        payload.extend_from_slice(&[0, 0, 0]);
        payload.extend_from_slice(&track_id.to_be_bytes());
        payload.extend_from_slice(&1u32.to_be_bytes());
        payload.extend_from_slice(&0u32.to_be_bytes());
        payload.extend_from_slice(&0u32.to_be_bytes());
        payload.extend_from_slice(&0u32.to_be_bytes());
        b(b"trex", &payload)
    }

    fn fake_tfhd(track_id: u32) -> Vec<u8> {
        let mut payload = Vec::new();
        payload.push(0);
        payload.extend_from_slice(&[0, 0, 0]);
        payload.extend_from_slice(&track_id.to_be_bytes());
        b(b"tfhd", &payload)
    }

    fn fake_init(track_id: u32) -> Vec<u8> {
        let ftyp = b(b"ftyp", b"isom");
        let mvhd = fake_mvhd();
        let tkhd = fake_tkhd(track_id);
        let trak_payload = {
            let mut p = Vec::new();
            p.extend_from_slice(&tkhd);
            p
        };
        let trak = b(b"trak", &trak_payload);
        let trex = fake_trex(track_id);
        let mvex = container(b"mvex", vec![trex]);
        let moov = container(b"moov", vec![mvhd, trak, mvex]);
        let mut out = Vec::new();
        out.extend_from_slice(&ftyp);
        out.extend_from_slice(&moov);
        out
    }

    fn fake_segment(track_id: u32, mdat_byte: u8, mdat_len: usize) -> Vec<u8> {
        let tfhd = fake_tfhd(track_id);
        let traf = container(b"traf", vec![tfhd]);
        let moof_payload = {
            let mut p = Vec::new();
            let mut mfhd_payload = Vec::new();
            mfhd_payload.push(0);
            mfhd_payload.extend_from_slice(&[0, 0, 0]);
            mfhd_payload.extend_from_slice(&1u32.to_be_bytes());
            p.extend_from_slice(&b(b"mfhd", &mfhd_payload));
            p.extend_from_slice(&traf);
            p
        };
        let moof = b(b"moof", &moof_payload);
        let mdat = b(b"mdat", &vec![mdat_byte; mdat_len]);
        let mut out = Vec::new();
        out.extend_from_slice(&moof);
        out.extend_from_slice(&mdat);
        out
    }

    #[test]
    fn mux_combines_two_moovs_and_renumbers_audio() {
        let mut video = fake_init(1);
        video.extend_from_slice(&fake_segment(1, 0xAA, 100));
        video.extend_from_slice(&fake_segment(1, 0xAB, 50));

        let mut audio = fake_init(1);
        audio.extend_from_slice(&fake_segment(1, 0x55, 80));

        let combined = mux_bytes(&video, &audio).unwrap();
        let top = ib(&combined).unwrap();

        assert_eq!(&top[0].box_type, b"ftyp");
        assert_eq!(&top[1].box_type, b"moov");

        let moov = top[1];
        let traks = fcs(moov.payload, b"trak");
        assert_eq!(traks.len(), 2);

        let video_trak_tkhd = fc(traks[0].payload, b"tkhd").unwrap();
        assert_eq!(read_tkhd_track_id(video_trak_tkhd.payload), 1);
        let audio_trak_tkhd = fc(traks[1].payload, b"tkhd").unwrap();
        assert_eq!(read_tkhd_track_id(audio_trak_tkhd.payload), 2);

        let mvex = fc(moov.payload, b"mvex").unwrap();
        let trexes = fcs(mvex.payload, b"trex");
        assert_eq!(trexes.len(), 2);
        assert_eq!(read_trex_track_id(trexes[0].payload), 1);
        assert_eq!(read_trex_track_id(trexes[1].payload), 2);

        let mvhd = fc(moov.payload, b"mvhd").unwrap();
        let n = mvhd.payload.len();
        let next = u32::from_be_bytes(mvhd.payload[n - 4..n].try_into().unwrap());
        assert_eq!(next, 3);

        let moofs: Vec<_> = top.iter().filter(|b| &b.box_type == b"moof").collect();
        let mdats: Vec<_> = top.iter().filter(|b| &b.box_type == b"mdat").collect();
        assert_eq!(moofs.len(), 3);
        assert_eq!(mdats.len(), 3);

        let last_moof = moofs.last().unwrap();
        let traf = fc(last_moof.payload, b"traf").unwrap();
        let tfhd = fc(traf.payload, b"tfhd").unwrap();
        let tid = u32::from_be_bytes(tfhd.payload[4..8].try_into().unwrap());
        assert_eq!(tid, 2);

        assert_eq!(mdats[0].payload[0], 0xAA);
        assert_eq!(mdats[1].payload[0], 0xAB);
        assert_eq!(mdats[2].payload[0], 0x55);
    }

    fn read_tkhd_track_id(payload: &[u8]) -> u32 {
        u32::from_be_bytes(payload[12..16].try_into().unwrap())
    }
    fn read_trex_track_id(payload: &[u8]) -> u32 {
        u32::from_be_bytes(payload[4..8].try_into().unwrap())
    }

    #[test]
    fn rejects_video_without_moov() {
        let video = b(b"ftyp", b"isom");
        let audio = fake_init(1);
        assert!(mux_bytes(&video, &audio).is_err());
    }
}
