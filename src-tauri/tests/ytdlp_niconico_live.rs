#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::PathBuf;

use nndd_next_lib::downloader::ytdlp_update::{
    asset_name, probe_version, UpdateChannel, UpdateClient,
};
use nndd_next_lib::downloader::{tools, ytdlp};

async fn install_latest_ytdlp(dir: &std::path::Path) -> PathBuf {
    if let Some(existing) = std::env::var_os("NNDD_TEST_YTDLP") {
        let p = PathBuf::from(existing);
        assert!(
            p.is_file(),
            "NNDD_TEST_YTDLP が指すファイルが無い: {}",
            p.display()
        );
        return p;
    }
    let client = UpdateClient::new().expect("client");
    let info = client
        .latest_release(UpdateChannel::Stable)
        .await
        .expect("latest release");
    let dest = dir.join(tools::exe_file_name("yt-dlp"));
    let expected = client.expected_sha256(&info).await;
    let got = client
        .download_asset(&info.asset_url, &dest, |_, _| {})
        .await
        .expect("download");
    if let Some(want) = expected {
        assert_eq!(want, got.sha256, "SHA-256 不一致");
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&dest, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    }
    println!(
        "installed yt-dlp {} ({}) -> {}",
        info.version,
        asset_name(),
        dest.display()
    );
    dest
}

#[tokio::test]
#[ignore = "外部ネットワーク + NNDD_TEST_COOKIE が要る"]
async fn updated_ytdlp_downloads_a_niconico_video() {
    let Ok(cookie) = std::env::var("NNDD_TEST_COOKIE") else {
        eprintln!("NNDD_TEST_COOKIE 未設定のためスキップ");
        return;
    };

    let dir = tempfile::tempdir().expect("tempdir");
    let bin_dir = dir.path().join("bin");
    std::fs::create_dir_all(&bin_dir).expect("mkdir");
    let installed = install_latest_ytdlp(&bin_dir).await;
    let version = probe_version(&installed.to_string_lossy())
        .await
        .expect("--version");

    let installed_dir = installed
        .parent()
        .map(PathBuf::from)
        .unwrap_or_else(|| bin_dir.clone());
    let old_path = std::env::var_os("PATH");
    let mut paths = vec![installed_dir];
    if let Some(p) = old_path.as_ref() {
        paths.extend(std::env::split_paths(p));
    }
    let joined = std::env::join_paths(paths).expect("join_paths");
    std::env::set_var("PATH", &joined);
    tools::invalidate();

    let resolved = tools::ytdlp(None);
    assert_eq!(
        resolved.source,
        tools::BinarySource::SystemPath,
        "用意した yt-dlp が解決されていない: {resolved:?}"
    );
    let ff = tools::ffmpeg(None);
    assert!(
        !matches!(ff.source, tools::BinarySource::NotFound),
        "ffmpeg が見つからない (mp4 マージに必要): PATH={:?}",
        std::env::var("PATH").unwrap_or_default()
    );
    assert!(
        std::path::Path::new(&ff.command).is_file(),
        "--ffmpeg-location に渡す値が実在しない: {}",
        ff.command
    );

    let video = std::env::var("NNDD_TEST_VIDEO").unwrap_or_else(|_| "sm9".to_string());
    let url = format!("https://www.nicovideo.jp/watch/{video}");
    let out = dir.path().join("out");

    let mut seen: Vec<f64> = Vec::new();
    let (_cancel_tx, cancel_rx) = tokio::sync::watch::channel(false);
    let result =
        ytdlp::download_with_cancel(None, &url, &out, Some(cookie), |p| seen.push(p), cancel_rx)
            .await;

    match old_path {
        Some(p) => std::env::set_var("PATH", p),
        None => std::env::remove_var("PATH"),
    }
    tools::invalidate();

    let result = result.expect("yt-dlp での DL が成功すること");
    println!(
        "yt-dlp {version} で {video} を取得: {} ({} bytes)",
        result.video_path.display(),
        std::fs::metadata(&result.video_path)
            .map(|m| m.len())
            .unwrap_or(0)
    );

    assert!(result.video_path.is_file(), "video.mp4 が無い");
    assert!(
        std::fs::metadata(&result.video_path).expect("stat").len() > 100_000,
        "mp4 が小さすぎる"
    );
    assert!(result.info_path.is_file(), "video.info.json が無い");
    assert!(
        result.info_json.get("id").is_some(),
        "info.json が読めていない: {:?}",
        result.info_json
    );
    assert!(result.thumbnail_path.is_some(), "サムネイルが無い");
    assert!(result.description_path.is_some(), "説明文が無い");

    assert!(
        !out.join(".cookies.txt").exists(),
        "一時 Cookie ファイルが残っている"
    );

    assert!(!seen.is_empty(), "進捗が 1 度も来ていない");
    assert!(
        seen.iter().all(|p| (0.0..=1.0).contains(p)),
        "進捗が範囲外: {seen:?}"
    );
    assert!(
        seen.iter().copied().fold(0.0_f64, f64::max) > 0.9,
        "進捗が最後まで来ていない: max={}",
        seen.iter().copied().fold(0.0_f64, f64::max)
    );
}
