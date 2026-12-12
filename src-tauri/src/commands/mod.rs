pub mod app;
pub mod burnin;
pub mod downloads;
pub mod library;
pub mod local_media;
pub mod local_playback;
pub mod owner_lists;
pub mod ranking;
pub mod search;
pub mod session;
pub mod settings;
pub mod video_info;
pub mod watch;

mod nv_http;

use std::path::{Path, PathBuf};

use tauri::Manager;

use crate::error::{AppError, Result};

fn validate_video_id(video_id: &str) -> Result<()> {
    if video_id.is_empty() || video_id.len() > 64 {
        return Err(AppError::Other(format!("invalid video_id: {video_id:?}")));
    }
    if !video_id
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err(AppError::Other(format!("invalid video_id: {video_id:?}")));
    }
    Ok(())
}

fn validate_owner_id(owner_id: &str) -> Result<()> {
    if owner_id.is_empty()
        || owner_id.len() > 64
        || !owner_id.chars().all(|c| c.is_ascii_alphanumeric())
    {
        return Err(AppError::Other(format!("invalid owner_id: {owner_id:?}")));
    }
    Ok(())
}

pub(crate) fn app_data_dir(app: &tauri::AppHandle) -> Result<PathBuf> {
    app.path()
        .app_data_dir()
        .map_err(|e| AppError::Other(format!("app_data_dir: {e}")))
}

fn video_dir(app_data_dir: &Path, video_id: &str) -> PathBuf {
    app_data_dir.join("videos").join(video_id)
}

fn existing_path(path: PathBuf) -> Option<PathBuf> {
    path.exists().then_some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_video_id_accepts_niconico_ids() {
        assert!(validate_video_id("sm12345").is_ok());
        assert!(validate_video_id("nm67890").is_ok());
        assert!(validate_video_id("so11111").is_ok());
        assert!(validate_video_id("watch_id-1_2-3").is_ok());
    }

    #[test]
    fn validate_video_id_rejects_path_traversal() {
        assert!(validate_video_id("..").is_err());
        assert!(validate_video_id("../etc").is_err());
        assert!(validate_video_id("../../foo").is_err());
        assert!(validate_video_id("a/b").is_err());
        assert!(validate_video_id("a\\b").is_err());
        assert!(validate_video_id("").is_err());
        assert!(validate_video_id(".").is_err());
        assert!(validate_video_id("foo bar").is_err());
        assert!(validate_video_id("foo\0bar").is_err());
    }

    #[test]
    fn validate_video_id_rejects_overlong() {
        let long = "a".repeat(65);
        assert!(validate_video_id(&long).is_err());
    }

    #[test]
    fn validate_owner_id_accepts_only_short_alphanumerics() {
        assert!(validate_owner_id("12345").is_ok());
        assert!(validate_owner_id("ch2650183").is_ok());
        assert!(validate_owner_id("").is_err());
        assert!(validate_owner_id("a-b").is_err());
        assert!(validate_owner_id("../1").is_err());
        assert!(validate_owner_id(&"1".repeat(65)).is_err());
    }

    #[test]
    fn video_dir_lives_under_videos() {
        assert_eq!(
            video_dir(Path::new("/data"), "sm9"),
            Path::new("/data").join("videos").join("sm9")
        );
    }
}
