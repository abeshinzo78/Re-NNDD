use serde::{Deserialize, Serialize, Serializer};

use crate::downloader::tools;

#[derive(Debug, Clone)]
pub struct YtdlpVersion {
    parts: [u64; 4],
    raw: String,
}

impl YtdlpVersion {
    pub fn parse(s: &str) -> Option<Self> {
        let token = s
            .lines()
            .map(str::trim)
            .find(|l| !l.is_empty())?
            .split_whitespace()
            .next()?;
        let body = token
            .strip_prefix('v')
            .or_else(|| token.strip_prefix('V'))
            .unwrap_or(token);
        let mut parts = [0u64; 4];
        let mut count = 0usize;
        for seg in body.split('.') {
            if count >= 4 {
                return None;
            }
            if seg.is_empty() || seg.len() > 12 || !seg.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            parts[count] = seg.parse::<u64>().ok()?;
            count += 1;
        }
        if count < 3 {
            return None;
        }
        Some(Self {
            parts,
            raw: body.to_string(),
        })
    }

    pub fn is_nightly(&self) -> bool {
        self.parts[3] > 0
    }

    pub fn as_str(&self) -> &str {
        &self.raw
    }
}

impl PartialEq for YtdlpVersion {
    fn eq(&self, other: &Self) -> bool {
        self.parts == other.parts
    }
}
impl Eq for YtdlpVersion {}
impl PartialOrd for YtdlpVersion {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for YtdlpVersion {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.parts.cmp(&other.parts)
    }
}
impl std::fmt::Display for YtdlpVersion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.raw)
    }
}
impl Serialize for YtdlpVersion {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.raw)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UpdateChannel {
    #[default]
    Stable,
    Nightly,
}

impl UpdateChannel {
    pub fn parse(s: &str) -> Self {
        if s.trim().eq_ignore_ascii_case("nightly") {
            Self::Nightly
        } else {
            Self::Stable
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Stable => "stable",
            Self::Nightly => "nightly",
        }
    }

    pub fn repo(self) -> &'static str {
        match self {
            Self::Stable => "yt-dlp/yt-dlp",
            Self::Nightly => "yt-dlp/yt-dlp-nightly-builds",
        }
    }
}

pub const fn asset_name() -> &'static str {
    if cfg!(target_os = "windows") {
        if cfg!(target_arch = "aarch64") {
            "yt-dlp_arm64.exe"
        } else if cfg!(target_arch = "x86") {
            "yt-dlp_x86.exe"
        } else {
            "yt-dlp.exe"
        }
    } else if cfg!(target_os = "linux") {
        if cfg!(target_arch = "aarch64") {
            "yt-dlp_linux_aarch64"
        } else if cfg!(target_arch = "x86_64") {
            "yt-dlp_linux"
        } else {
            "yt-dlp"
        }
    } else if cfg!(target_os = "macos") {
        "yt-dlp_macos"
    } else {
        "yt-dlp"
    }
}

pub async fn probe_version(command: &str) -> Option<YtdlpVersion> {
    let out = tools::tokio_command(command)
        .arg("--version")
        .output()
        .await
        .ok()?;
    if !out.status.success() {
        return None;
    }
    YtdlpVersion::parse(&String::from_utf8_lossy(&out.stdout))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    #[cfg(unix)]
    use crate::downloader::ytdlp_update::install::set_executable;

    #[test]
    fn parses_stable_version() {
        let v = YtdlpVersion::parse("2026.08.19").unwrap();
        assert_eq!(v.to_string(), "2026.08.19");
        assert!(!v.is_nightly());
    }

    #[test]
    fn parses_nightly_version() {
        let v = YtdlpVersion::parse("2026.08.20.234504").unwrap();
        assert_eq!(v.to_string(), "2026.08.20.234504");
        assert!(v.is_nightly());
    }

    #[test]
    fn parses_version_command_output() {
        assert_eq!(
            YtdlpVersion::parse("2026.08.19\n").unwrap().to_string(),
            "2026.08.19"
        );
        assert_eq!(
            YtdlpVersion::parse("  2026.08.19 (dev)\n")
                .unwrap()
                .to_string(),
            "2026.08.19"
        );
        assert_eq!(
            YtdlpVersion::parse("v2026.08.19").unwrap().to_string(),
            "2026.08.19"
        );
    }

    #[test]
    fn rejects_malformed_versions() {
        for s in [
            "",
            "\n\n",
            "stable",
            "2026.08",
            "2026.08.19.1.2",
            "2026..19",
            "2026.08.19-rc1",
            "2026.08.1a",
        ] {
            assert!(YtdlpVersion::parse(s).is_none(), "should reject: {s:?}");
        }
    }

    #[test]
    fn orders_versions_by_date() {
        let older = YtdlpVersion::parse("2026.07.31").unwrap();
        let newer = YtdlpVersion::parse("2026.08.19").unwrap();
        assert!(newer > older);
        let sep = YtdlpVersion::parse("2026.9.1").unwrap();
        let oct = YtdlpVersion::parse("2026.10.01").unwrap();
        assert!(oct > sep);
    }

    #[test]
    fn nightly_of_same_day_is_newer_than_stable() {
        let stable = YtdlpVersion::parse("2026.08.20").unwrap();
        let nightly = YtdlpVersion::parse("2026.08.20.234504").unwrap();
        assert!(nightly > stable);
        let next = YtdlpVersion::parse("2026.08.21").unwrap();
        assert!(next > nightly);
    }

    #[test]
    fn equality_ignores_zero_padding() {
        assert_eq!(
            YtdlpVersion::parse("2026.08.19").unwrap(),
            YtdlpVersion::parse("2026.8.19").unwrap()
        );
    }

    #[test]
    fn channel_parsing_and_repos() {
        assert_eq!(UpdateChannel::parse("nightly"), UpdateChannel::Nightly);
        assert_eq!(UpdateChannel::parse("Nightly"), UpdateChannel::Nightly);
        assert_eq!(UpdateChannel::parse("stable"), UpdateChannel::Stable);
        assert_eq!(UpdateChannel::parse("beta"), UpdateChannel::Stable);
        assert_eq!(UpdateChannel::parse(""), UpdateChannel::Stable);
        assert_eq!(UpdateChannel::Stable.repo(), "yt-dlp/yt-dlp");
        assert_eq!(
            UpdateChannel::Nightly.repo(),
            "yt-dlp/yt-dlp-nightly-builds"
        );
    }

    #[test]
    fn asset_name_matches_platform() {
        let name = asset_name();
        if cfg!(target_os = "linux") && cfg!(target_arch = "x86_64") {
            assert_eq!(name, "yt-dlp_linux");
        } else if cfg!(target_os = "linux") && cfg!(target_arch = "aarch64") {
            assert_eq!(name, "yt-dlp_linux_aarch64");
        } else if cfg!(target_os = "macos") {
            assert_eq!(name, "yt-dlp_macos");
        } else if cfg!(target_os = "windows") && cfg!(target_arch = "x86_64") {
            assert_eq!(name, "yt-dlp.exe");
        }
        assert!(!name.is_empty());
    }

    #[tokio::test]
    async fn probe_version_reads_stub_output() {
        #[cfg(unix)]
        {
            let dir = tempfile::tempdir().unwrap();
            let p = dir.path().join("fake-ytdlp");
            tokio::fs::write(&p, "#!/bin/sh\necho 2026.08.19\n")
                .await
                .unwrap();
            set_executable(&p).await.unwrap();
            let v = probe_version(&p.to_string_lossy()).await.unwrap();
            assert_eq!(v.to_string(), "2026.08.19");
        }
    }

    #[tokio::test]
    async fn probe_version_returns_none_on_failure() {
        let v = probe_version("/nonexistent/definitely-not-a-binary").await;
        assert!(v.is_none());
        #[cfg(unix)]
        {
            let dir = tempfile::tempdir().unwrap();
            let p = dir.path().join("failing");
            tokio::fs::write(&p, "#!/bin/sh\nexit 1\n").await.unwrap();
            set_executable(&p).await.unwrap();
            assert!(probe_version(&p.to_string_lossy()).await.is_none());
        }
    }
}
