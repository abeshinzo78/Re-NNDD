use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use parking_lot::Mutex;
use tokio::io::AsyncReadExt;

use crate::plugins::manifest::{is_portable_plugin_id, ManifestError, PluginManifest};

static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn unique_suffix() -> String {
    let n = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("{}-{n}", std::process::id())
}

static INSTALL_MUTEX: Mutex<()> = Mutex::new(());

#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("zip error: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("manifest error: {0}")]
    Manifest(#[from] ManifestError),
    #[error("manifest.json not found in zip")]
    ManifestMissing,
    #[error("plugin already installed: {0}")]
    AlreadyInstalled(String),
    #[error("unsafe path in zip: {0}")]
    UnsafePath(String),
    #[error("declared entry {entry:?} not present in zip")]
    EntryMissing { entry: String },
    #[error("size limit exceeded ({reason})")]
    SizeLimit { reason: String },
    #[error("not a regular file: {0}")]
    NotAFile(String),
}

const MAX_ENTRY_BYTES: u64 = 50 * 1024 * 1024;
const MAX_TOTAL_BYTES: u64 = 200 * 1024 * 1024;

#[derive(Debug)]
pub struct InstallResult {
    pub manifest: PluginManifest,
    pub installed_at: PathBuf,
    pub previous: Option<PathBuf>,
}

const MAX_ZIP_FILE_BYTES: u64 = MAX_TOTAL_BYTES;

pub async fn install_from_zip_path(
    plugins_root: &Path,
    zip_path: &Path,
    replace: bool,
    app_version: &str,
) -> Result<InstallResult, InstallError> {
    let too_large = |size: u64| InstallError::SizeLimit {
        reason: format!("zip file size {size} exceeds limit {MAX_ZIP_FILE_BYTES}"),
    };
    let meta = tokio::fs::metadata(zip_path).await?;
    if !meta.is_file() {
        return Err(InstallError::NotAFile(zip_path.display().to_string()));
    }
    if meta.len() > MAX_ZIP_FILE_BYTES {
        return Err(too_large(meta.len()));
    }
    let mut bytes = Vec::new();
    tokio::fs::File::open(zip_path)
        .await?
        .take(MAX_ZIP_FILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .await?;
    if bytes.len() as u64 > MAX_ZIP_FILE_BYTES {
        return Err(too_large(bytes.len() as u64));
    }
    install_from_zip_bytes(plugins_root, &bytes, replace, app_version)
}

pub fn install_from_zip_bytes(
    plugins_root: &Path,
    zip_bytes: &[u8],
    replace: bool,
    app_version: &str,
) -> Result<InstallResult, InstallError> {
    let _guard = INSTALL_MUTEX.lock();
    let cursor = Cursor::new(zip_bytes);
    let mut archive = zip::ZipArchive::new(cursor)?;

    let manifest_text = read_manifest_text(&mut archive)?;
    let manifest = PluginManifest::parse_and_validate(&manifest_text, Some(app_version))?;
    if cfg!(windows) && !is_portable_plugin_id(&manifest.id) {
        return Err(ManifestError::Invalid(format!(
            "id {:?} cannot be a folder name on Windows",
            manifest.id
        ))
        .into());
    }

    if !contains_file(&mut archive, &manifest.entry)? {
        return Err(InstallError::EntryMissing {
            entry: manifest.entry.clone(),
        });
    }

    let target = plugins_root.join(&manifest.id);
    if target.exists() && !replace {
        return Err(InstallError::AlreadyInstalled(manifest.id.clone()));
    }

    let suffix = unique_suffix();
    let tmp = plugins_root.join(format!("{}.tmp~{}", manifest.id, suffix));
    if tmp.exists() {
        std::fs::remove_dir_all(&tmp)?;
    }
    std::fs::create_dir_all(&tmp)?;

    if let Err(e) = extract_all(&mut archive, &tmp) {
        let _ = std::fs::remove_dir_all(&tmp);
        return Err(e);
    }

    let backup = plugins_root.join(format!("{}.bak~{}", manifest.id, suffix));
    let previous = swap_into_place(&tmp, &target, &backup)?;

    Ok(InstallResult {
        manifest,
        installed_at: target,
        previous,
    })
}

pub fn finish_install(result: &InstallResult) {
    let Some(previous) = result.previous.as_deref() else {
        return;
    };
    let _guard = INSTALL_MUTEX.lock();
    if let Err(e) = std::fs::remove_dir_all(previous) {
        tracing::warn!(path = %previous.display(), error = %e, "removing the replaced plugin dir failed");
    }
}

pub fn rollback_install(result: &InstallResult) -> Result<(), InstallError> {
    let _guard = INSTALL_MUTEX.lock();
    if result.installed_at.exists() {
        std::fs::remove_dir_all(&result.installed_at)?;
    }
    if let Some(previous) = result.previous.as_deref() {
        std::fs::rename(previous, &result.installed_at)?;
    }
    Ok(())
}

fn contains_file<R: Read + std::io::Seek>(
    archive: &mut zip::ZipArchive<R>,
    entry: &str,
) -> Result<bool, InstallError> {
    for i in 0..archive.len() {
        let file = archive.by_index(i)?;
        let safe = safe_relative_path(&file)?;
        if !file.is_dir() && safe.to_string_lossy() == entry {
            return Ok(true);
        }
    }
    Ok(false)
}

fn extract_all<R: Read + std::io::Seek>(
    archive: &mut zip::ZipArchive<R>,
    dest: &Path,
) -> Result<(), InstallError> {
    let mut total_bytes: u64 = 0;
    for i in 0..archive.len() {
        let mut file = archive.by_index(i)?;
        let safe = safe_relative_path(&file)?;
        let out_path = dest.join(&safe);
        if file.is_dir() {
            std::fs::create_dir_all(&out_path)?;
            continue;
        }
        if let Some(parent) = out_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut out = std::fs::File::create(&out_path)?;
        let mut limited = std::io::Read::take(file.by_ref(), MAX_ENTRY_BYTES + 1);
        let copied = std::io::copy(&mut limited, &mut out)?;
        if copied > MAX_ENTRY_BYTES {
            return Err(InstallError::SizeLimit {
                reason: format!(
                    "entry {} exceeded {} bytes",
                    safe.display(),
                    MAX_ENTRY_BYTES
                ),
            });
        }
        total_bytes = total_bytes.saturating_add(copied);
        if total_bytes > MAX_TOTAL_BYTES {
            return Err(InstallError::SizeLimit {
                reason: format!("total extracted size exceeded {} bytes", MAX_TOTAL_BYTES),
            });
        }
    }
    Ok(())
}

fn swap_into_place(
    tmp: &Path,
    target: &Path,
    backup: &Path,
) -> Result<Option<PathBuf>, InstallError> {
    let backup = if target.exists() {
        if backup.exists() {
            std::fs::remove_dir_all(backup)?;
        }
        if let Err(e) = std::fs::rename(target, backup) {
            let _ = std::fs::remove_dir_all(tmp);
            return Err(InstallError::Io(e));
        }
        Some(backup)
    } else {
        None
    };

    if let Err(e) = std::fs::rename(tmp, target) {
        let _ = std::fs::remove_dir_all(tmp);
        if let Some(bk) = backup {
            let _ = std::fs::rename(bk, target);
        }
        return Err(InstallError::Io(e));
    }

    Ok(backup.map(Path::to_path_buf))
}

pub fn cleanup_stale_dirs(plugins_root: &Path) {
    let read_dir = match std::fs::read_dir(plugins_root) {
        Ok(rd) => rd,
        Err(e) => {
            tracing::warn!(error = %e, "plugins cleanup: read_dir failed");
            return;
        }
    };
    let mut removed = 0usize;
    for entry in read_dir.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if !is_stale_dir_name(&name) {
            continue;
        }
        let path = entry.path();
        match std::fs::remove_dir_all(&path) {
            Ok(()) => {
                removed += 1;
                tracing::info!(path = %path.display(), "plugins cleanup: removed stale dir");
            }
            Err(e) => {
                tracing::warn!(path = %path.display(), error = %e, "plugins cleanup: remove failed");
            }
        }
    }
    if removed > 0 {
        tracing::info!(removed, "plugins cleanup completed");
    }
}

fn is_stale_dir_name(name: &str) -> bool {
    fn strip_digit_run(s: &str) -> Option<&str> {
        let trim_end = s.trim_end_matches(|c: char| c.is_ascii_digit());
        if trim_end.len() == s.len() {
            return None;
        }
        Some(trim_end)
    }
    let s = match strip_digit_run(name) {
        Some(s) => s,
        None => return false,
    };
    let s = match s.strip_suffix('-') {
        Some(s) => s,
        None => return false,
    };
    let s = match strip_digit_run(s) {
        Some(s) => s,
        None => return false,
    };
    let base = if let Some(b) = s.strip_suffix(".tmp~") {
        b
    } else if let Some(b) = s.strip_suffix(".bak~") {
        b
    } else {
        return false;
    };
    !base.is_empty()
}

pub fn uninstall(plugins_root: &Path, plugin_id: &str) -> Result<(), InstallError> {
    if !crate::plugins::manifest::is_valid_plugin_id(plugin_id) {
        return Err(InstallError::UnsafePath(plugin_id.to_string()));
    }
    let _guard = INSTALL_MUTEX.lock();
    let target = plugins_root.join(plugin_id);
    if target.exists() {
        std::fs::remove_dir_all(&target)?;
    }
    Ok(())
}

const MAX_MANIFEST_BYTES: u64 = 1024 * 1024;

fn read_manifest_text<R: Read + std::io::Seek>(
    archive: &mut zip::ZipArchive<R>,
) -> Result<String, InstallError> {
    let mut file = match archive.by_name("manifest.json") {
        Ok(f) => f,
        Err(zip::result::ZipError::FileNotFound) => return Err(InstallError::ManifestMissing),
        Err(e) => return Err(InstallError::Zip(e)),
    };
    let mut bytes = Vec::with_capacity(4096);
    let mut limited = std::io::Read::take(file.by_ref(), MAX_MANIFEST_BYTES + 1);
    std::io::Read::read_to_end(&mut limited, &mut bytes)?;
    if bytes.len() as u64 > MAX_MANIFEST_BYTES {
        return Err(InstallError::SizeLimit {
            reason: format!("manifest.json exceeded {MAX_MANIFEST_BYTES} bytes"),
        });
    }
    String::from_utf8(bytes).map_err(|e| {
        InstallError::Manifest(crate::plugins::manifest::ManifestError::Parse(format!(
            "manifest.json is not valid UTF-8: {e}"
        )))
    })
}

fn safe_relative_path<R: Read>(file: &zip::read::ZipFile<'_, R>) -> Result<PathBuf, InstallError> {
    let raw = file
        .name()
        .map_err(|e| InstallError::UnsafePath(format!("undecodable entry name: {e}")))?
        .to_string();
    if raw.is_empty() {
        return Err(InstallError::UnsafePath(raw));
    }
    let enclosed = file
        .enclosed_name()
        .ok_or_else(|| InstallError::UnsafePath(raw.clone()))?;
    if raw.contains("..") || raw.starts_with('/') || raw.starts_with('\\') || raw.contains(':') {
        return Err(InstallError::UnsafePath(raw));
    }
    Ok(enclosed)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::TempDir;
    use zip::write::SimpleFileOptions;

    fn zip_with(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut buf = Vec::new();
        {
            let mut writer = zip::ZipWriter::new(Cursor::new(&mut buf));
            let opts =
                SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
            for (name, body) in files {
                writer.start_file(*name, opts).unwrap();
                writer.write_all(body).unwrap();
            }
            writer.finish().unwrap();
        }
        buf
    }

    fn manifest_bytes(id: &str) -> Vec<u8> {
        serde_json::json!({
            "id": id,
            "name": "Demo",
            "version": "0.1.0",
            "entry": "index.js"
        })
        .to_string()
        .into_bytes()
    }

    #[test]
    fn happy_path_extracts() {
        let tmp = TempDir::new().unwrap();
        let body = zip_with(&[
            ("manifest.json", &manifest_bytes("com.example.ok")),
            ("index.js", b"export const x = 1;"),
        ]);
        let res = install_from_zip_bytes(tmp.path(), &body, false, "0.1.0").unwrap();
        assert_eq!(res.manifest.id, "com.example.ok");
        let entry = res.installed_at.join("index.js");
        assert!(entry.exists());
    }

    #[test]
    fn unsafe_entry_paths_rejected() {
        for bad in [
            "../evil.js",
            "sub/../../evil.js",
            "/abs/evil.js",
            "C:/evil.js",
            "..\\evil.js",
        ] {
            let tmp = TempDir::new().unwrap();
            let root = tmp.path().join("plugins");
            std::fs::create_dir_all(&root).unwrap();
            let body = zip_with(&[
                ("manifest.json", &manifest_bytes("com.example.evil")),
                ("index.js", b"export const x = 1;"),
                (bad, b"pwned"),
            ]);
            let err = install_from_zip_bytes(&root, &body, false, "0.1.0").unwrap_err();
            assert!(
                matches!(err, InstallError::UnsafePath(_)),
                "{bad}: expected UnsafePath, got {err:?}"
            );
            assert!(
                !tmp.path().join("evil.js").exists(),
                "{bad}: escaped the plugins root"
            );
            assert!(
                std::fs::read_dir(&root).unwrap().next().is_none(),
                "{bad}: left files behind"
            );
        }
    }

    #[test]
    fn missing_manifest_rejected() {
        let tmp = TempDir::new().unwrap();
        let body = zip_with(&[("index.js", b"")]);
        let err = install_from_zip_bytes(tmp.path(), &body, false, "0.1.0").unwrap_err();
        matches!(err, InstallError::ManifestMissing);
    }

    #[test]
    fn missing_entry_rejected() {
        let tmp = TempDir::new().unwrap();
        let body = zip_with(&[("manifest.json", &manifest_bytes("com.example.x"))]);
        let err = install_from_zip_bytes(tmp.path(), &body, false, "0.1.0").unwrap_err();
        matches!(err, InstallError::EntryMissing { .. });
    }

    #[test]
    fn directory_entry_does_not_satisfy_entry_field() {
        let tmp = TempDir::new().unwrap();
        let mut buf = Vec::new();
        {
            let mut writer = zip::ZipWriter::new(Cursor::new(&mut buf));
            let opts = zip::write::SimpleFileOptions::default();
            writer.start_file("manifest.json", opts).unwrap();
            std::io::Write::write_all(&mut writer, &manifest_bytes("com.example.dir")).unwrap();
            writer.add_directory("index.js", opts).unwrap();
            writer.finish().unwrap();
        }
        let err = install_from_zip_bytes(tmp.path(), &buf, false, "0.1.0").unwrap_err();
        assert!(
            matches!(err, InstallError::EntryMissing { .. }),
            "expected EntryMissing, got {err:?}"
        );
    }

    #[test]
    fn duplicate_install_without_replace_rejected() {
        let tmp = TempDir::new().unwrap();
        let body = zip_with(&[
            ("manifest.json", &manifest_bytes("com.example.dup")),
            ("index.js", b""),
        ]);
        install_from_zip_bytes(tmp.path(), &body, false, "0.1.0").unwrap();
        let err = install_from_zip_bytes(tmp.path(), &body, false, "0.1.0").unwrap_err();
        matches!(err, InstallError::AlreadyInstalled(_));
    }

    #[test]
    fn duplicate_with_replace_succeeds() {
        let tmp = TempDir::new().unwrap();
        let body = zip_with(&[
            ("manifest.json", &manifest_bytes("com.example.dup2")),
            ("index.js", b""),
        ]);
        install_from_zip_bytes(tmp.path(), &body, false, "0.1.0").unwrap();
        install_from_zip_bytes(tmp.path(), &body, true, "0.1.0").unwrap();
    }

    #[test]
    fn replace_swaps_contents_to_new_version() {
        let tmp = TempDir::new().unwrap();
        let v1 = zip_with(&[
            ("manifest.json", &manifest_bytes("com.example.swap")),
            ("index.js", b"export const v = 1;"),
        ]);
        let v2 = zip_with(&[
            ("manifest.json", &manifest_bytes("com.example.swap")),
            ("index.js", b"export const v = 2;"),
        ]);
        let r1 = install_from_zip_bytes(tmp.path(), &v1, false, "0.1.0").unwrap();
        let written_v1 = std::fs::read_to_string(r1.installed_at.join("index.js")).unwrap();
        assert_eq!(written_v1, "export const v = 1;");
        let r2 = install_from_zip_bytes(tmp.path(), &v2, true, "0.1.0").unwrap();
        let written_v2 = std::fs::read_to_string(r2.installed_at.join("index.js")).unwrap();
        assert_eq!(written_v2, "export const v = 2;");
        assert!(r2.previous.as_deref().is_some_and(Path::exists));
        finish_install(&r2);
        let leftovers: Vec<_> = std::fs::read_dir(tmp.path())
            .unwrap()
            .filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().into_owned()))
            .filter(|n| n.contains(".bak~") || n.contains(".tmp~"))
            .collect();
        assert!(leftovers.is_empty(), "leftover dirs: {leftovers:?}");
    }

    #[test]
    fn rolling_back_a_replace_restores_the_previous_version() {
        let tmp = TempDir::new().unwrap();
        let v1 = zip_with(&[
            ("manifest.json", &manifest_bytes("com.example.back")),
            ("index.js", b"export const v = 1;"),
        ]);
        let v2 = zip_with(&[
            ("manifest.json", &manifest_bytes("com.example.back")),
            ("index.js", b"export const v = 2;"),
        ]);
        let r1 = install_from_zip_bytes(tmp.path(), &v1, false, "0.1.0").unwrap();
        assert!(r1.previous.is_none());
        let r2 = install_from_zip_bytes(tmp.path(), &v2, true, "0.1.0").unwrap();

        rollback_install(&r2).unwrap();
        assert_eq!(
            std::fs::read_to_string(r1.installed_at.join("index.js")).unwrap(),
            "export const v = 1;"
        );
        let leftovers: Vec<_> = std::fs::read_dir(tmp.path())
            .unwrap()
            .filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().into_owned()))
            .filter(|n| n.contains(".bak~") || n.contains(".tmp~"))
            .collect();
        assert!(leftovers.is_empty(), "leftover dirs: {leftovers:?}");
    }

    #[test]
    fn rolling_back_a_fresh_install_removes_it() {
        let tmp = TempDir::new().unwrap();
        let body = zip_with(&[
            ("manifest.json", &manifest_bytes("com.example.fresh")),
            ("index.js", b""),
        ]);
        let res = install_from_zip_bytes(tmp.path(), &body, false, "0.1.0").unwrap();
        rollback_install(&res).unwrap();
        assert!(!res.installed_at.exists());
    }

    #[test]
    fn uninstall_removes_dir() {
        let tmp = TempDir::new().unwrap();
        let body = zip_with(&[
            ("manifest.json", &manifest_bytes("com.example.rm")),
            ("index.js", b""),
        ]);
        let res = install_from_zip_bytes(tmp.path(), &body, false, "0.1.0").unwrap();
        assert!(res.installed_at.exists());
        uninstall(tmp.path(), "com.example.rm").unwrap();
        assert!(!res.installed_at.exists());
    }

    #[test]
    fn uninstall_invalid_id_rejected() {
        let tmp = TempDir::new().unwrap();
        let err = uninstall(tmp.path(), "../etc").unwrap_err();
        matches!(err, InstallError::UnsafePath(_));
    }

    #[test]
    fn cleanup_removes_tmp_and_bak_only() {
        let tmp = TempDir::new().unwrap();
        std::fs::create_dir_all(tmp.path().join("com.example.live")).unwrap();
        std::fs::create_dir_all(tmp.path().join("com.example.live.tmp~12345-0")).unwrap();
        std::fs::create_dir_all(tmp.path().join("com.example.live.bak~12345-1")).unwrap();
        std::fs::create_dir_all(tmp.path().join("tmpid")).unwrap();
        std::fs::create_dir_all(tmp.path().join("com.example.bak-feature")).unwrap();
        std::fs::create_dir_all(tmp.path().join("com.tmp-helper.real")).unwrap();
        std::fs::create_dir_all(tmp.path().join("foo.tmp-1-2")).unwrap();
        std::fs::create_dir_all(tmp.path().join("a.bak-9-99")).unwrap();
        std::fs::create_dir_all(tmp.path().join("com.example.live.tmp~12345-xyz")).unwrap();
        cleanup_stale_dirs(tmp.path());
        let names: std::collections::HashSet<String> = std::fs::read_dir(tmp.path())
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        assert!(names.contains("com.example.live"), "live dir must survive");
        assert!(
            names.contains("tmpid"),
            "id with 'tmp' substring must survive"
        );
        assert!(
            names.contains("com.example.bak-feature"),
            "id with '.bak-feature' must survive"
        );
        assert!(
            names.contains("com.tmp-helper.real"),
            "id with '.tmp-' inside must survive"
        );
        assert!(
            names.contains("foo.tmp-1-2"),
            "valid plugin id `foo.tmp-1-2` must survive (Codex r3299045269 regression guard)"
        );
        assert!(
            names.contains("a.bak-9-99"),
            "valid plugin id `a.bak-9-99` must survive (Codex r3299045269 regression guard)"
        );
        assert!(
            names.contains("com.example.live.tmp~12345-xyz"),
            "non-numeric counter suffix must not be treated as stale"
        );
        assert!(!names.contains("com.example.live.tmp~12345-0"));
        assert!(!names.contains("com.example.live.bak~12345-1"));
    }

    #[test]
    fn is_stale_dir_name_anchored() {
        assert!(is_stale_dir_name("a.tmp~1-0"));
        assert!(is_stale_dir_name("a.bak~12345-99"));
        assert!(is_stale_dir_name("com.example.x.tmp~1-2"));
        assert!(!is_stale_dir_name("a.tmp~1"));
        assert!(!is_stale_dir_name("a.tmp~-1"));
        assert!(!is_stale_dir_name(".tmp~1-2"));
        assert!(!is_stale_dir_name("a.tmp~a-1"));
        assert!(!is_stale_dir_name("a.bak~1-x"));
        assert!(!is_stale_dir_name("a.tmp-1-2"));
        assert!(!is_stale_dir_name("a.bak-1-2"));
        assert!(!is_stale_dir_name("foo.tmp-99-0"));
        assert!(!is_stale_dir_name("com.example.bak-feature"));
        assert!(!is_stale_dir_name("regular.plugin"));
    }

    #[test]
    fn cleanup_missing_root_does_not_panic() {
        let tmp = TempDir::new().unwrap();
        let nonexistent = tmp.path().join("nope");
        cleanup_stale_dirs(&nonexistent);
    }

    #[tokio::test]
    async fn installs_from_a_file_and_refuses_anything_else() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path().join("plugins");
        std::fs::create_dir(&root).unwrap();
        let zip_path = tmp.path().join("demo.zip");
        let body = zip_with(&[
            ("manifest.json", &manifest_bytes("com.example.file")),
            ("index.js", b"export const x = 1;"),
        ]);
        std::fs::write(&zip_path, body).unwrap();
        let installed = install_from_zip_path(&root, &zip_path, false, "0.1.0")
            .await
            .unwrap();
        assert_eq!(installed.manifest.id, "com.example.file");

        let err = install_from_zip_path(&root, tmp.path(), false, "0.1.0")
            .await
            .unwrap_err();
        assert!(matches!(err, InstallError::NotAFile(_)), "{err:?}");
    }

    #[cfg(windows)]
    #[test]
    fn ids_that_share_a_folder_on_windows_are_refused() {
        let tmp = TempDir::new().unwrap();
        let install = |id: &str| {
            let body = zip_with(&[
                ("manifest.json", &manifest_bytes(id)),
                ("index.js", b"export const x = 1;"),
            ]);
            install_from_zip_bytes(tmp.path(), &body, true, "0.1.0")
        };
        let original = install("com.example.demo").unwrap();
        for id in ["com.example.demo.", "nul", "com1.example"] {
            let err = install(id).unwrap_err();
            assert!(matches!(err, InstallError::Manifest(_)), "{id}: {err:?}");
        }
        assert!(original.installed_at.join("index.js").exists());
    }

    #[test]
    fn per_entry_size_limit_rejects_oversized_entry() {
        let tmp = TempDir::new().unwrap();
        let mut buf = Vec::new();
        {
            let mut writer = zip::ZipWriter::new(Cursor::new(&mut buf));
            let opts = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored);
            writer.start_file("manifest.json", opts).unwrap();
            std::io::Write::write_all(&mut writer, &manifest_bytes("com.example.bomb")).unwrap();
            writer.start_file("index.js", opts).unwrap();
            std::io::Write::write_all(&mut writer, b"export const x = 1;").unwrap();
            writer.start_file("big.bin", opts).unwrap();
            let chunk = vec![0u8; 1024 * 1024];
            for _ in 0..50 {
                std::io::Write::write_all(&mut writer, &chunk).unwrap();
            }
            std::io::Write::write_all(&mut writer, b"X").unwrap();
            writer.finish().unwrap();
        }
        let err = install_from_zip_bytes(tmp.path(), &buf, false, "0.1.0").unwrap_err();
        assert!(
            matches!(err, InstallError::SizeLimit { .. }),
            "expected SizeLimit, got {err:?}"
        );
        let leftovers: Vec<_> = std::fs::read_dir(tmp.path())
            .unwrap()
            .filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().into_owned()))
            .filter(|n| n.contains(".tmp-") || n == "com.example.bomb")
            .collect();
        assert!(
            leftovers.is_empty(),
            "leftover dirs after rejection: {leftovers:?}"
        );
    }
}
