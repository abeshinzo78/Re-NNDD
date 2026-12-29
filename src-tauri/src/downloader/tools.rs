use std::path::PathBuf;

use parking_lot::RwLock;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BinarySource {
    Managed,
    Bundled,
    Sidecar,
    SystemPath,
    NotFound,
}

impl BinarySource {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Managed => "managed",
            Self::Bundled => "bundled",
            Self::Sidecar => "sidecar",
            Self::SystemPath => "system_path",
            Self::NotFound => "not_found",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Resolved {
    pub command: String,
    pub source: BinarySource,
}

impl Resolved {
    pub fn not_found(name: &str) -> Self {
        Self {
            command: name.to_string(),
            source: BinarySource::NotFound,
        }
    }

    pub fn is_found(&self) -> bool {
        self.source != BinarySource::NotFound
    }
}

pub fn managed_dir(app: Option<&tauri::AppHandle>) -> Option<PathBuf> {
    use tauri::Manager;
    let app = app?;
    app.path().app_data_dir().ok().map(|d| d.join("bin"))
}

pub fn managed_path(app: Option<&tauri::AppHandle>, name: &str) -> Option<PathBuf> {
    Some(managed_dir(app)?.join(exe_file_name(name)))
}

pub fn exe_file_name(name: &str) -> String {
    if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    }
}

pub fn resolve(app: Option<&tauri::AppHandle>, name: &str) -> Resolved {
    if let Some(cand) = managed_path(app, name) {
        if cand.is_file() {
            return Resolved {
                command: cand.to_string_lossy().into_owned(),
                source: BinarySource::Managed,
            };
        }
    }
    resolve_skipping_managed(app, name)
}

pub fn resolve_skipping_managed(app: Option<&tauri::AppHandle>, name: &str) -> Resolved {
    let exe_name = exe_file_name(name);

    if let Some(app) = app {
        use tauri::Manager;
        if let Ok(resource_dir) = app.path().resource_dir() {
            let candidate = resource_dir.join(&exe_name);
            if candidate.is_file() {
                return Resolved {
                    command: candidate.to_string_lossy().into_owned(),
                    source: BinarySource::Bundled,
                };
            }
        }
    }

    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let cand = dir.join(&exe_name);
            if cand.is_file() {
                return Resolved {
                    command: cand.to_string_lossy().into_owned(),
                    source: BinarySource::Sidecar,
                };
            }
            let cand2 = dir.join("binaries").join(&exe_name);
            if cand2.is_file() {
                return Resolved {
                    command: cand2.to_string_lossy().into_owned(),
                    source: BinarySource::Sidecar,
                };
            }
            if let Some(workspace) = dir.parent().and_then(|p| p.parent()) {
                if let Some(cand3) = find_with_triple_suffix(&workspace.join("binaries"), name) {
                    return Resolved {
                        command: cand3.to_string_lossy().into_owned(),
                        source: BinarySource::Sidecar,
                    };
                }
                if let Some(cand4) =
                    find_with_triple_suffix(&workspace.join("src-tauri").join("binaries"), name)
                {
                    return Resolved {
                        command: cand4.to_string_lossy().into_owned(),
                        source: BinarySource::Sidecar,
                    };
                }
            }
        }
    }

    if let Some(found) = which_in_path(name) {
        return Resolved {
            command: found.to_string_lossy().into_owned(),
            source: BinarySource::SystemPath,
        };
    }

    Resolved::not_found(name)
}

fn find_with_triple_suffix(dir: &std::path::Path, name: &str) -> Option<PathBuf> {
    if !dir.is_dir() {
        return None;
    }
    let entries = std::fs::read_dir(dir).ok()?;
    let prefix = format!("{name}-");
    for e in entries.flatten() {
        let fname = e.file_name();
        let s = fname.to_string_lossy();
        if s.starts_with(&prefix) {
            let p = e.path();
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

fn which_in_path(name: &str) -> Option<PathBuf> {
    let exe_name = if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    };
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        let cand = dir.join(&exe_name);
        if cand.is_file() {
            return Some(cand);
        }
    }
    None
}

static YTDLP_CACHE: RwLock<Option<Resolved>> = RwLock::new(None);
static FFMPEG_CACHE: RwLock<Option<Resolved>> = RwLock::new(None);

fn cached(
    cache: &'static RwLock<Option<Resolved>>,
    app: Option<&tauri::AppHandle>,
    name: &str,
) -> Resolved {
    if let Some(hit) = cache.read().clone() {
        return hit;
    }
    let resolved = resolve(app, name);
    if app.is_some() {
        let mut guard = cache.write();
        if let Some(hit) = guard.clone() {
            return hit;
        }
        *guard = Some(resolved.clone());
    }
    resolved
}

pub fn ytdlp(app: Option<&tauri::AppHandle>) -> Resolved {
    cached(&YTDLP_CACHE, app, "yt-dlp")
}

pub fn ffmpeg(app: Option<&tauri::AppHandle>) -> Resolved {
    cached(&FFMPEG_CACHE, app, "ffmpeg")
}

pub fn invalidate() {
    *YTDLP_CACHE.write() = None;
    *FFMPEG_CACHE.write() = None;
}

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn tokio_command<S: AsRef<std::ffi::OsStr>>(program: S) -> tokio::process::Command {
    let mut cmd = tokio::process::Command::new(program);
    cmd.kill_on_drop(true);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

pub fn std_command<S: AsRef<std::ffi::OsStr>>(program: S) -> std::process::Command {
    #[cfg_attr(not(windows), allow(unused_mut))]
    let mut cmd = std::process::Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn exe_file_name_follows_the_platform() {
        let name = exe_file_name("yt-dlp");
        if cfg!(windows) {
            assert_eq!(name, "yt-dlp.exe");
        } else {
            assert_eq!(name, "yt-dlp");
        }
    }

    #[tokio::test]
    async fn dropping_a_child_stops_the_process() {
        use tokio::io::AsyncReadExt;

        let (program, args): (&str, &[&str]) = if cfg!(windows) {
            ("ping", &["-n", "60", "127.0.0.1"])
        } else {
            ("sleep", &["60"])
        };
        let mut child = tokio_command(program)
            .args(args)
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdout = child.stdout.take().unwrap();
        drop(child);

        let mut out = Vec::new();
        let closed = tokio::time::timeout(
            std::time::Duration::from_secs(20),
            stdout.read_to_end(&mut out),
        )
        .await;
        assert!(closed.is_ok(), "the child kept running");
    }

    #[test]
    fn binary_source_identifiers_are_stable() {
        assert_eq!(BinarySource::Managed.as_str(), "managed");
        assert_eq!(BinarySource::Bundled.as_str(), "bundled");
        assert_eq!(BinarySource::Sidecar.as_str(), "sidecar");
        assert_eq!(BinarySource::SystemPath.as_str(), "system_path");
        assert_eq!(BinarySource::NotFound.as_str(), "not_found");
    }

    #[test]
    fn not_found_keeps_the_bare_name_as_command() {
        let r = Resolved::not_found("yt-dlp");
        assert_eq!(r.command, "yt-dlp");
        assert_eq!(r.source, BinarySource::NotFound);
        assert!(!r.is_found());
        let found = Resolved {
            command: "/usr/bin/yt-dlp".into(),
            source: BinarySource::SystemPath,
        };
        assert!(found.is_found());
    }

    #[test]
    fn managed_paths_need_an_app_handle() {
        assert!(managed_dir(None).is_none());
        assert!(managed_path(None, "yt-dlp").is_none());
    }

    #[test]
    fn resolve_without_app_never_reports_managed() {
        let r = resolve(None, "definitely-not-a-real-binary-name-xyz");
        assert_eq!(r.source, BinarySource::NotFound);
        let s = resolve_skipping_managed(None, "definitely-not-a-real-binary-name-xyz");
        assert_eq!(s.source, BinarySource::NotFound);
    }

    #[test]
    fn resolve_finds_binaries_on_path() {
        let name = if cfg!(windows) { "cmd" } else { "sh" };
        let r = resolve(None, name);
        assert_eq!(r.source, BinarySource::SystemPath);
        let path = std::path::Path::new(&r.command);
        assert!(path.is_absolute(), "絶対パスであること: {}", r.command);
        assert!(path.is_file(), "実在するファイルであること: {}", r.command);
        assert_eq!(
            path.file_name().map(|s| s.to_string_lossy().into_owned()),
            Some(exe_file_name(name))
        );
    }

    #[test]
    fn invalidate_clears_the_cache() {
        invalidate();
        let first = ytdlp(None);
        invalidate();
        let second = ytdlp(None);
        assert_eq!(first.source, second.source);
        assert_eq!(first.command, second.command);
    }
}
