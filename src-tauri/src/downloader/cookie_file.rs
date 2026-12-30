use std::io::{self, Write};
use std::path::Path;

use tauri::Manager;
use tempfile::TempPath;

const TMP_DIR: &str = "tmp";
const PREFIX: &str = "cookies-";
const LEGACY_VIDEO_FILE: &str = ".cookies.txt";
const LEGACY_SERIES_DIR: &str = "nndd-series";
const LEGACY_SERIES_FILE: &str = "cookies.txt";

pub struct CookieFile {
    path: TempPath,
}

impl CookieFile {
    pub fn create(app: Option<&tauri::AppHandle>, cookie_header: &str) -> io::Result<Self> {
        let dir = app
            .and_then(|app| app.path().app_data_dir().ok())
            .map_or_else(std::env::temp_dir, |dir| dir.join(TMP_DIR));
        Self::create_in(&dir, cookie_header)
    }

    fn create_in(dir: &Path, cookie_header: &str) -> io::Result<Self> {
        std::fs::create_dir_all(dir)?;
        let mut file = tempfile::Builder::new()
            .prefix(PREFIX)
            .suffix(".txt")
            .tempfile_in(dir)?;
        file.write_all(build_netscape_cookies(cookie_header).as_bytes())?;
        Ok(Self {
            path: file.into_temp_path(),
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

pub fn purge_leftovers(app_data_dir: &Path) {
    let Ok(entries) = std::fs::read_dir(app_data_dir.join(TMP_DIR)) else {
        return;
    };
    for entry in entries.flatten() {
        if entry.file_name().to_string_lossy().starts_with(PREFIX) {
            remove_leftover(&entry.path());
        }
    }
}

pub fn purge_legacy_leftovers(app_data_dir: &Path, temp_dir: &Path) {
    let series_dir = temp_dir.join(LEGACY_SERIES_DIR);
    if std::fs::symlink_metadata(&series_dir).is_ok_and(|meta| meta.is_dir()) {
        remove_leftover(&series_dir.join(LEGACY_SERIES_FILE));
        let _ = std::fs::remove_dir(&series_dir);
    }

    let Ok(entries) = std::fs::read_dir(app_data_dir.join("videos")) else {
        return;
    };
    for entry in entries.flatten() {
        let dir = entry.path();
        if dir.is_dir() {
            remove_leftover(&dir.join(LEGACY_VIDEO_FILE));
        }
    }
}

fn remove_leftover(path: &Path) {
    match std::fs::remove_file(path) {
        Ok(()) => tracing::info!(path = %path.display(), "removed a leftover cookies file"),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => {
            tracing::warn!(path = %path.display(), error = %e, "could not remove a leftover cookies file");
        }
    }
}

fn build_netscape_cookies(cookie_header: &str) -> String {
    let mut out = String::from("# Netscape HTTP Cookie File\n");
    let exp = "2147483647";
    for kv in cookie_header.split(';') {
        let kv = kv.trim();
        let Some((k, v)) = kv.split_once('=') else {
            continue;
        };
        let k = k.trim();
        let v = v.trim();
        if k.is_empty() {
            continue;
        }
        out.push_str(&format!(".nicovideo.jp\tTRUE\t/\tTRUE\t{exp}\t{k}\t{v}\n"));
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn builds_netscape_cookies_from_header() {
        let s = build_netscape_cookies("user_session=abc; nicosid=xyz");
        assert!(s.starts_with("# Netscape HTTP Cookie File\n"));
        assert!(s.contains(".nicovideo.jp\tTRUE\t/\tTRUE\t2147483647\tuser_session\tabc\n"));
        assert!(s.contains(".nicovideo.jp\tTRUE\t/\tTRUE\t2147483647\tnicosid\txyz\n"));
    }

    #[test]
    fn netscape_cookies_skips_invalid_pairs() {
        let s = build_netscape_cookies("=novalue; user_session=abc; broken");
        assert_eq!(s.matches("\tuser_session\tabc\n").count(), 1);
        assert!(!s.contains("\tnovalue\t"));
        assert!(!s.contains("\tbroken\t"));
    }

    #[test]
    fn each_cookie_file_is_unique_and_removed_on_drop() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join(TMP_DIR);
        let first = CookieFile::create_in(&dir, "user_session=a").unwrap();
        let second = CookieFile::create_in(&dir, "user_session=b").unwrap();
        assert_ne!(first.path(), second.path());
        assert!(std::fs::read_to_string(first.path())
            .unwrap()
            .contains("\tuser_session\ta\n"));

        std::fs::write(first.path(), "rewritten by yt-dlp").unwrap();
        let (first_path, second_path) = (first.path().to_owned(), second.path().to_owned());
        drop(first);
        assert!(!first_path.exists());
        assert!(second_path.exists());
        drop(second);
        assert!(!second_path.exists());
    }

    #[cfg(unix)]
    #[test]
    fn cookie_file_is_readable_only_by_the_owner() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let file = CookieFile::create_in(dir.path(), "user_session=a").unwrap();
        let mode = std::fs::metadata(file.path()).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[test]
    fn purge_removes_only_leftover_cookie_files() {
        let data = tempfile::tempdir().unwrap();
        let tmp = data.path().join(TMP_DIR);
        std::fs::create_dir_all(&tmp).unwrap();
        std::fs::write(tmp.join("cookies-abc.txt"), "x").unwrap();
        std::fs::write(tmp.join("other.txt"), "x").unwrap();
        purge_leftovers(data.path());
        assert!(!tmp.join("cookies-abc.txt").exists());
        assert!(tmp.join("other.txt").exists());

        purge_leftovers(&data.path().join("missing"));
    }

    #[test]
    fn legacy_purge_keeps_the_downloaded_media() {
        let data = tempfile::tempdir().unwrap();
        let temp = tempfile::tempdir().unwrap();
        let video = data.path().join("videos").join("sm9");
        std::fs::create_dir_all(&video).unwrap();
        std::fs::write(video.join(LEGACY_VIDEO_FILE), "x").unwrap();
        std::fs::write(video.join("video.mp4"), "x").unwrap();
        std::fs::write(data.path().join("videos").join("stray.txt"), "x").unwrap();
        let series = temp.path().join(LEGACY_SERIES_DIR);
        std::fs::create_dir_all(&series).unwrap();
        std::fs::write(series.join(LEGACY_SERIES_FILE), "x").unwrap();

        purge_legacy_leftovers(data.path(), temp.path());
        assert!(!video.join(LEGACY_VIDEO_FILE).exists());
        assert!(video.join("video.mp4").exists());
        assert!(data.path().join("videos").join("stray.txt").exists());
        assert!(!series.exists());

        purge_legacy_leftovers(&data.path().join("missing"), &temp.path().join("missing"));
    }
}
