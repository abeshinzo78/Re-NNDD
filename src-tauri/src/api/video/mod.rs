mod client;
#[cfg(test)]
mod fixtures;
mod messages;
mod model;
mod parse;
mod quality;

use crate::error::ApiError;

pub(crate) use client::random_action_track_id;
pub use client::{NiconicoWatchClient, WatchApi};
pub use messages::{playback_unavailable_message, watch_refusal_message};
pub use model::{
    DomandSetup, HlsAccessRights, InitialPlayback, MediaTrack, NvCommentSetup, QualityCandidate,
    SeriesInfo, SeriesVideoRef, VideoTag, WatchAccess, WatchGenre, WatchLazyData, WatchOwner,
    WatchPageData, WatchVideoMeta, WatchViewer,
};
pub use parse::{
    normalize_owner_id, parse_watch_html, parse_watch_lazy_response, parse_watch_v4_response,
    server_response_meta, server_response_value,
};
pub use quality::quality_candidates;

fn is_valid_video_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

pub(crate) fn ensure_valid_video_id(video_id: &str) -> Result<(), ApiError> {
    if is_valid_video_id(video_id) {
        Ok(())
    } else {
        Err(ApiError::InvalidQuery(format!(
            "invalid video id {video_id:?}"
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_video_id() {
        assert!(!is_valid_video_id(""));
        assert!(!is_valid_video_id("../etc/passwd"));
        assert!(is_valid_video_id("sm9"));
        assert!(is_valid_video_id("so12345"));
    }
}
