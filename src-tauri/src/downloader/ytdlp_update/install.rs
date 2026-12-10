use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;

use crate::downloader::tasks::DownloadTasks;
use crate::downloader::tools;
use crate::error::{AppError, Result};
use crate::library::db::LibraryHandle;
use crate::library::settings;
use crate::util::time::now_unix_secs;

use super::{
    probe_version, UpdateChannel, UpdateClient, UpdateProgress, YtdlpUpdateState, KEY_CHANNEL,
    KEY_INSTALLED_VERSION, KEY_LAST_CHECKED_AT, KEY_LATEST_KNOWN,
};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct YtdlpInstallResult {
    pub version: String,
    pub path: String,
    pub bytes: u64,
    pub sha256_verified: bool,
    pub channel: String,
}

pub(super) async fn install_update_inner(
    channel: UpdateChannel,
    library: &LibraryHandle,
    state: &Arc<YtdlpUpdateState>,
    tasks: &DownloadTasks,
    app: &tauri::AppHandle,
) -> Result<YtdlpInstallResult> {
    let Some(_swap) = tasks.try_begin_binary_swap() else {
        return Err(AppError::Other(
            "yt-dlp を更新できません。実行中のダウンロード、または別の更新の\
             完了を待ってからやり直してください。"
                .into(),
        ));
    };

    let result = install_update_run(channel, library, state, app).await;
    match &result {
        Ok(r) => {
            state.set(UpdateProgress {
                phase: "done".into(),
                downloaded_bytes: r.bytes,
                total_bytes: Some(r.bytes),
                version: Some(r.version.clone()),
                message: None,
            });
        }
        Err(e) => state.set_error(e.to_string()),
    }
    result
}

async fn install_update_run(
    channel: UpdateChannel,
    library: &LibraryHandle,
    state: &Arc<YtdlpUpdateState>,
    app: &tauri::AppHandle,
) -> Result<YtdlpInstallResult> {
    state.set(UpdateProgress {
        phase: "checking".into(),
        ..UpdateProgress::default()
    });

    let client = UpdateClient::new().map_err(AppError::from)?;
    let release = client
        .latest_release(channel)
        .await
        .map_err(AppError::from)?;
    let version_str = release.version.to_string();
    tracing::info!(
        version = %version_str,
        channel = channel.as_str(),
        via = release.via,
        url = %release.asset_url,
        "yt-dlp のアップデートを開始"
    );

    let dir = tools::managed_dir(Some(app))
        .ok_or_else(|| AppError::Other("app_data_dir を解決できませんでした".into()))?;
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|e| AppError::Other(format!("{} を作成できません: {e}", dir.display())))?;
    let dest = dir.join(tools::exe_file_name("yt-dlp"));
    cleanup_temp_files(&dir).await;
    let tmp = dir.join(format!("{TEMP_PREFIX}{}", std::process::id()));

    state.set_phase("downloading", Some(&version_str));
    let expected = client.expected_sha256(&release).await;
    let downloaded = match client
        .download_asset(&release.asset_url, &tmp, |done, total| {
            state.set_bytes(done, total);
        })
        .await
    {
        Ok(d) => d,
        Err(e) => {
            let _ = tokio::fs::remove_file(&tmp).await;
            return Err(AppError::from(e));
        }
    };

    state.set_phase("verifying", Some(&version_str));
    let sha256_verified = match expected {
        Some(want) => {
            if want != downloaded.sha256 {
                let _ = tokio::fs::remove_file(&tmp).await;
                return Err(AppError::Other(format!(
                    "yt-dlp {version_str} の SHA-256 が一致しません (期待 {want} / 実測 {})。\
                     ダウンロードが壊れているか、途中で差し替えられた可能性があります。",
                    downloaded.sha256
                )));
            }
            true
        }
        None => {
            tracing::warn!(
                version = %version_str,
                "SHA2-256SUMS を取得できなかったのでハッシュ照合をスキップした"
            );
            false
        }
    };

    set_executable(&tmp).await?;
    let Some(installed_version) = probe_version(&tmp.to_string_lossy()).await else {
        let _ = tokio::fs::remove_file(&tmp).await;
        return Err(AppError::Other(format!(
            "ダウンロードした yt-dlp {version_str} を実行できませんでした。\
             アーキテクチャが合っていないか、ファイルが壊れています。"
        )));
    };
    if installed_version != release.version {
        tracing::warn!(
            tag = %version_str,
            reported = %installed_version,
            "リリース tag と yt-dlp --version が食い違っている"
        );
    }

    state.set_phase("installing", Some(&installed_version.to_string()));
    replace_with_retry(&tmp, &dest).await?;
    set_executable(&dest).await?;

    {
        let conn = library.lock().await;
        let _ = settings::set(&conn, KEY_INSTALLED_VERSION, installed_version.as_str());
        let _ = settings::set(&conn, KEY_LATEST_KNOWN, release.version.as_str());
        let _ = settings::set(&conn, KEY_LAST_CHECKED_AT, &now_unix_secs().to_string());
        let _ = settings::set(&conn, KEY_CHANNEL, channel.as_str());
    }
    tools::invalidate();

    tracing::info!(
        version = %installed_version,
        path = %dest.display(),
        bytes = downloaded.bytes,
        sha256_verified,
        "yt-dlp を更新した"
    );

    Ok(YtdlpInstallResult {
        version: installed_version.to_string(),
        path: dest.to_string_lossy().into_owned(),
        bytes: downloaded.bytes,
        sha256_verified,
        channel: channel.as_str().to_string(),
    })
}

pub(super) async fn set_executable(path: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let perms = std::fs::Permissions::from_mode(0o755);
        tokio::fs::set_permissions(path, perms).await.map_err(|e| {
            AppError::Other(format!(
                "{} に実行権限を付けられません: {e}",
                path.display()
            ))
        })?;
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
    Ok(())
}

const REPLACE_ATTEMPTS: u32 = 5;
const REPLACE_RETRY_DELAY: Duration = Duration::from_millis(300);

async fn replace_with_retry(tmp: &Path, dest: &Path) -> Result<()> {
    let mut last_err = None;
    for attempt in 1..=REPLACE_ATTEMPTS {
        match tokio::fs::rename(tmp, dest).await {
            Ok(()) => return Ok(()),
            Err(e) => {
                tracing::warn!(
                    attempt,
                    error = %e,
                    dest = %dest.display(),
                    "yt-dlp の差し替えに失敗。リトライする"
                );
                last_err = Some(e);
                if attempt < REPLACE_ATTEMPTS {
                    tokio::time::sleep(REPLACE_RETRY_DELAY).await;
                }
            }
        }
    }
    Err(AppError::Other(format!(
        "{} への設置に失敗しました ({REPLACE_ATTEMPTS} 回試行): {}",
        dest.display(),
        last_err
            .map(|e| e.to_string())
            .unwrap_or_else(|| "unknown".into())
    )))
}

const TEMP_PREFIX: &str = "yt-dlp.download-";

const STALE_TEMP_AGE: Duration = Duration::from_secs(60 * 60);

async fn cleanup_temp_files(dir: &Path) {
    let own = format!("{TEMP_PREFIX}{}", std::process::id());
    let Ok(mut entries) = tokio::fs::read_dir(dir).await else {
        return;
    };
    while let Ok(Some(entry)) = entries.next_entry().await {
        let file_name = entry.file_name();
        let name = file_name.to_string_lossy();
        if !name.starts_with(TEMP_PREFIX) {
            continue;
        }
        if name != own {
            let fresh = entry
                .metadata()
                .await
                .ok()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.elapsed().ok())
                .is_none_or(|age| age < STALE_TEMP_AGE);
            if fresh {
                continue;
            }
        }
        let _ = tokio::fs::remove_file(entry.path()).await;
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn age_file(path: &Path, age: Duration) {
        let f = std::fs::File::options().write(true).open(path).unwrap();
        let when = std::time::SystemTime::now() - age;
        f.set_modified(when).unwrap();
    }

    #[tokio::test]
    async fn cleanup_removes_own_and_stale_temporaries_only() {
        let dir = tempfile::tempdir().unwrap();
        let keep_binary = dir.path().join("yt-dlp");
        let own = dir
            .path()
            .join(format!("{TEMP_PREFIX}{}", std::process::id()));
        let other_fresh = dir.path().join(format!("{TEMP_PREFIX}999999"));
        let other_stale = dir.path().join(format!("{TEMP_PREFIX}999998"));
        for p in [&keep_binary, &own, &other_fresh, &other_stale] {
            tokio::fs::write(p, b"x").await.unwrap();
        }
        age_file(&other_stale, STALE_TEMP_AGE + Duration::from_secs(60));

        cleanup_temp_files(dir.path()).await;

        assert!(keep_binary.exists(), "本体は消してはいけない");
        assert!(!own.exists(), "自分の残骸は消す");
        assert!(
            other_fresh.exists(),
            "他プロセスが書いている最中の物を消してはいけない"
        );
        assert!(!other_stale.exists(), "十分に古い残骸は消す");
    }

    #[tokio::test]
    async fn replace_swaps_over_an_existing_destination() {
        let dir = tempfile::tempdir().unwrap();
        let tmp = dir.path().join("new");
        let dest = dir.path().join("yt-dlp");
        tokio::fs::write(&dest, b"old").await.unwrap();
        tokio::fs::write(&tmp, b"new").await.unwrap();

        replace_with_retry(&tmp, &dest).await.unwrap();

        assert_eq!(tokio::fs::read(&dest).await.unwrap(), b"new");
        assert!(!tmp.exists(), "tmp は移動して消えている");
    }

    #[tokio::test]
    async fn replace_reports_the_last_error_after_retrying() {
        let dir = tempfile::tempdir().unwrap();
        let tmp = dir.path().join("missing");
        let dest = dir.path().join("yt-dlp");
        tokio::fs::write(&dest, b"old").await.unwrap();

        let err = replace_with_retry(&tmp, &dest)
            .await
            .unwrap_err()
            .to_string();
        assert!(err.contains(&REPLACE_ATTEMPTS.to_string()), "{err}");
        assert_eq!(
            tokio::fs::read(&dest).await.unwrap(),
            b"old",
            "諦めても動く yt-dlp を消してはいけない"
        );
    }

    #[tokio::test]
    async fn cleanup_on_missing_dir_is_noop() {
        cleanup_temp_files(Path::new("/nonexistent/nndd-test-dir")).await;
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn set_executable_sets_mode_755() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("bin");
        tokio::fs::write(&p, b"#!/bin/sh\n").await.unwrap();
        set_executable(&p).await.unwrap();
        let mode = std::fs::metadata(&p).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o755);
    }
}
