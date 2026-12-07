use crate::error::ApiError;

#[derive(Debug, Clone, Copy)]
pub struct BoxRef<'a> {
    pub box_type: [u8; 4],
    pub payload: &'a [u8],
}

impl<'a> BoxRef<'a> {
    pub fn type_str(&self) -> String {
        String::from_utf8_lossy(&self.box_type).into_owned()
    }
}

pub fn iter_boxes(bytes: &[u8]) -> Result<Vec<BoxRef<'_>>, ApiError> {
    let mut out = Vec::new();
    let mut offset = 0;
    while offset < bytes.len() {
        let (header_len, total_len, box_type) = read_box_header(&bytes[offset..])?;
        let payload_start = offset + header_len;
        let end = offset + total_len;
        if end > bytes.len() {
            return Err(ApiError::ResponseShape(format!(
                "mp4 box {:?} extends past EOF (offset={offset}, total_len={total_len}, file_len={})",
                String::from_utf8_lossy(&box_type),
                bytes.len()
            )));
        }
        out.push(BoxRef {
            box_type,
            payload: &bytes[payload_start..end],
        });
        offset = end;
    }
    Ok(out)
}

pub fn iter_children(payload: &[u8]) -> Result<Vec<BoxRef<'_>>, ApiError> {
    iter_boxes(payload)
}

pub fn read_box_header(bytes: &[u8]) -> Result<(usize, usize, [u8; 4]), ApiError> {
    if bytes.len() < 8 {
        return Err(ApiError::ResponseShape("mp4 box header < 8 bytes".into()));
    }
    let size = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    let mut box_type = [0u8; 4];
    box_type.copy_from_slice(&bytes[4..8]);
    if size == 1 {
        if bytes.len() < 16 {
            return Err(ApiError::ResponseShape(
                "mp4 largesize box header < 16 bytes".into(),
            ));
        }
        let large = u64::from_be_bytes([
            bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15],
        ]);
        if large < 16 {
            return Err(ApiError::ResponseShape(format!(
                "mp4 largesize {large} < 16"
            )));
        }
        Ok((16, large as usize, box_type))
    } else if size == 0 {
        Err(ApiError::ResponseShape(
            "mp4 box with size=0 (EOF-extending) is not supported".into(),
        ))
    } else {
        if size < 8 {
            return Err(ApiError::ResponseShape(format!("mp4 box size {size} < 8")));
        }
        Ok((8, size as usize, box_type))
    }
}

pub fn write_box(out: &mut Vec<u8>, box_type: &[u8; 4], payload: &[u8]) {
    let total = (payload.len() + 8) as u32;
    out.extend_from_slice(&total.to_be_bytes());
    out.extend_from_slice(box_type);
    out.extend_from_slice(payload);
}

pub fn write_container_payload(children: &[(&[u8; 4], &[u8])]) -> Vec<u8> {
    let total: usize = children.iter().map(|(_, p)| p.len() + 8).sum();
    let mut out = Vec::with_capacity(total);
    for (t, p) in children {
        write_box(&mut out, t, p);
    }
    out
}

pub fn find_child<'a>(payload: &'a [u8], box_type: &[u8; 4]) -> Option<BoxRef<'a>> {
    iter_children(payload)
        .ok()?
        .into_iter()
        .find(|b| &b.box_type == box_type)
}

pub fn find_children<'a>(payload: &'a [u8], box_type: &[u8; 4]) -> Vec<BoxRef<'a>> {
    iter_children(payload)
        .unwrap_or_default()
        .into_iter()
        .filter(|b| &b.box_type == box_type)
        .collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn build_box(box_type: &[u8; 4], payload: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        write_box(&mut out, box_type, payload);
        out
    }

    #[test]
    fn write_then_iter_round_trip() {
        let a = build_box(b"ftyp", b"isom");
        let b = build_box(b"mdat", &[0u8; 100]);
        let mut combined = Vec::new();
        combined.extend_from_slice(&a);
        combined.extend_from_slice(&b);

        let boxes = iter_boxes(&combined).unwrap();
        assert_eq!(boxes.len(), 2);
        assert_eq!(&boxes[0].box_type, b"ftyp");
        assert_eq!(boxes[0].payload, b"isom");
        assert_eq!(&boxes[1].box_type, b"mdat");
        assert_eq!(boxes[1].payload.len(), 100);
    }

    #[test]
    fn container_children_round_trip() {
        let inner_a = b"AAAA";
        let inner_b = b"BBBBBB";
        let payload = write_container_payload(&[(b"trak", inner_a), (b"mvex", inner_b)]);
        let outer = build_box(b"moov", &payload);

        let top = iter_boxes(&outer).unwrap();
        assert_eq!(top.len(), 1);
        assert_eq!(&top[0].box_type, b"moov");

        let children = iter_children(top[0].payload).unwrap();
        assert_eq!(children.len(), 2);
        assert_eq!(&children[0].box_type, b"trak");
        assert_eq!(children[0].payload, inner_a);
        assert_eq!(&children[1].box_type, b"mvex");
        assert_eq!(children[1].payload, inner_b);

        let trak = find_child(top[0].payload, b"trak").unwrap();
        assert_eq!(trak.payload, inner_a);
        assert!(find_child(top[0].payload, b"NONE").is_none());
    }

    #[test]
    fn rejects_short_header() {
        let bytes = vec![0, 0, 0, 8];
        assert!(read_box_header(&bytes).is_err());
    }

    #[test]
    fn rejects_size_zero() {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&0u32.to_be_bytes());
        bytes.extend_from_slice(b"mdat");
        assert!(read_box_header(&bytes).is_err());
    }

    #[test]
    fn handles_largesize_box() {
        let payload = b"abcd";
        let total = 16u64 + payload.len() as u64;
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&1u32.to_be_bytes());
        bytes.extend_from_slice(b"mdat");
        bytes.extend_from_slice(&total.to_be_bytes());
        bytes.extend_from_slice(payload);

        let (header_len, total_len, t) = read_box_header(&bytes).unwrap();
        assert_eq!(header_len, 16);
        assert_eq!(total_len, total as usize);
        assert_eq!(&t, b"mdat");
    }

    #[test]
    fn detects_box_extending_past_eof() {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&100u32.to_be_bytes());
        bytes.extend_from_slice(b"mdat");
        bytes.extend_from_slice(&[0u8; 8]);
        assert!(iter_boxes(&bytes).is_err());
    }
}
