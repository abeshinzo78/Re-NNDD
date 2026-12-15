use std::path::Path;
use std::time::Duration;

use serde::Deserialize;
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;

use crate::error::ApiError;

use super::{asset_name, UpdateChannel, YtdlpVersion};

const SUMS_ASSET: &str = "SHA2-256SUMS";

#[derive(Debug, Clone)]
pub struct ReleaseInfo {
    pub version: YtdlpVersion,
    pub asset_url: String,
    pub sums_url: String,
    pub release_url: String,
    pub via: &'static str,
}

const GITHUB_API_BASE: &str = "https://api.github.com";
const GITHUB_WEB_BASE: &str = "https://github.com";

pub struct UpdateClient {
    http: reqwest::Client,
    probe: reqwest::Client,
    api_base: String,
    web_base: String,
}

fn user_agent() -> String {
    format!(
        "Re-NNDD/{} (+https://github.com/abeshinzo78/Re-NNDD)",
        env!("CARGO_PKG_VERSION")
    )
}

impl UpdateClient {
    pub fn new() -> std::result::Result<Self, ApiError> {
        Self::with_bases(GITHUB_API_BASE, GITHUB_WEB_BASE)
    }

    fn with_bases(api_base: &str, web_base: &str) -> std::result::Result<Self, ApiError> {
        let http = reqwest::Client::builder()
            .user_agent(user_agent())
            .connect_timeout(Duration::from_secs(15))
            .read_timeout(Duration::from_secs(60))
            .build()?;
        let probe = reqwest::Client::builder()
            .user_agent(user_agent())
            .connect_timeout(Duration::from_secs(15))
            .timeout(Duration::from_secs(30))
            .redirect(reqwest::redirect::Policy::none())
            .build()?;
        Ok(Self {
            http,
            probe,
            api_base: api_base.trim_end_matches('/').to_string(),
            web_base: web_base.trim_end_matches('/').to_string(),
        })
    }

    pub async fn latest_release(
        &self,
        channel: UpdateChannel,
    ) -> std::result::Result<ReleaseInfo, ApiError> {
        match self.latest_via_api(channel).await {
            Ok(info) => Ok(info),
            Err(api_err) => {
                tracing::warn!(
                    error = %api_err,
                    "GitHub API で yt-dlp の最新版を取れなかった。リダイレクト経由で再試行する"
                );
                self.latest_via_redirect(channel).await.map_err(|redirect_err| {
                    ApiError::Downloader(format!(
                        "yt-dlp の最新版を取得できませんでした (API: {api_err} / リダイレクト: {redirect_err})"
                    ))
                })
            }
        }
    }

    async fn latest_via_api(
        &self,
        channel: UpdateChannel,
    ) -> std::result::Result<ReleaseInfo, ApiError> {
        #[derive(Deserialize)]
        struct ApiAsset {
            name: String,
            browser_download_url: String,
        }
        #[derive(Deserialize)]
        struct ApiRelease {
            tag_name: String,
            html_url: Option<String>,
            #[serde(default)]
            assets: Vec<ApiAsset>,
        }

        let repo = channel.repo();
        let url = format!("{}/repos/{repo}/releases/latest", self.api_base);
        let resp = self
            .http
            .get(&url)
            .header(reqwest::header::ACCEPT, "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .timeout(Duration::from_secs(30))
            .send()
            .await?;
        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            let preview: String = body.chars().take(200).collect();
            return Err(ApiError::ServerError {
                status: status.as_u16(),
                message: format!("GET {url} -> {status}: {preview}"),
            });
        }
        let release: ApiRelease = resp.json().await?;
        let version = YtdlpVersion::parse(&release.tag_name).ok_or_else(|| {
            ApiError::ResponseShape(format!("tag 名を版として読めない: {}", release.tag_name))
        })?;
        let wanted = asset_name();
        let asset_url = release
            .assets
            .iter()
            .find(|a| a.name == wanted)
            .map(|a| a.browser_download_url.clone())
            .ok_or_else(|| {
                ApiError::ResponseShape(format!(
                    "リリース {} に {wanted} が含まれていない",
                    release.tag_name
                ))
            })?;
        let sums_url = release
            .assets
            .iter()
            .find(|a| a.name == SUMS_ASSET)
            .map(|a| a.browser_download_url.clone())
            .unwrap_or_else(|| download_url(&self.web_base, repo, &release.tag_name, SUMS_ASSET));
        Ok(ReleaseInfo {
            release_url: release.html_url.unwrap_or_else(|| {
                format!("{}/{repo}/releases/tag/{}", self.web_base, release.tag_name)
            }),
            version,
            asset_url,
            sums_url,
            via: "api",
        })
    }

    async fn latest_via_redirect(
        &self,
        channel: UpdateChannel,
    ) -> std::result::Result<ReleaseInfo, ApiError> {
        let repo = channel.repo();
        let probe_url = format!(
            "{}/{repo}/releases/latest/download/{SUMS_ASSET}",
            self.web_base
        );
        let resp = self.probe.get(&probe_url).send().await?;
        let status = resp.status();
        if !status.is_redirection() {
            return Err(ApiError::ServerError {
                status: status.as_u16(),
                message: format!("GET {probe_url} がリダイレクトしなかった ({status})"),
            });
        }
        let location = resp
            .headers()
            .get(reqwest::header::LOCATION)
            .and_then(|v| v.to_str().ok())
            .ok_or_else(|| ApiError::ResponseShape(format!("{probe_url} に Location が無い")))?;
        let tag = tag_from_download_url(location).ok_or_else(|| {
            ApiError::ResponseShape(format!("Location から tag を読めない: {location}"))
        })?;
        let version = YtdlpVersion::parse(tag)
            .ok_or_else(|| ApiError::ResponseShape(format!("tag 名を版として読めない: {tag}")))?;
        Ok(ReleaseInfo {
            asset_url: download_url(&self.web_base, repo, tag, asset_name()),
            sums_url: download_url(&self.web_base, repo, tag, SUMS_ASSET),
            release_url: format!("{}/{repo}/releases/tag/{tag}", self.web_base),
            version,
            via: "redirect",
        })
    }

    pub async fn expected_sha256(&self, release: &ReleaseInfo) -> Option<String> {
        let resp = self
            .http
            .get(&release.sums_url)
            .timeout(Duration::from_secs(30))
            .send()
            .await
            .ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let body = resp.text().await.ok()?;
        find_sha256(&body, asset_name())
    }

    pub async fn download_asset<F>(
        &self,
        url: &str,
        dest: &Path,
        mut on_progress: F,
    ) -> std::result::Result<DownloadedAsset, ApiError>
    where
        F: FnMut(u64, Option<u64>) + Send,
    {
        let mut resp = self.http.get(url).send().await?;
        let status = resp.status();
        if !status.is_success() {
            return Err(ApiError::ServerError {
                status: status.as_u16(),
                message: format!("GET {url} -> {status}"),
            });
        }
        let total = resp.content_length();
        let mut file = tokio::fs::File::create(dest).await?;
        let mut hasher = Sha256::new();
        let mut downloaded: u64 = 0;
        let mut last_reported: u64 = 0;
        on_progress(0, total);
        while let Some(chunk) = resp.chunk().await? {
            hasher.update(&chunk);
            file.write_all(&chunk).await?;
            downloaded += chunk.len() as u64;
            if downloaded - last_reported >= 128 * 1024 {
                last_reported = downloaded;
                on_progress(downloaded, total);
            }
        }
        file.flush().await?;
        file.sync_all().await?;
        drop(file);
        on_progress(downloaded, total);
        Ok(DownloadedAsset {
            bytes: downloaded,
            sha256: hex_lower(&hasher.finalize()),
        })
    }
}

#[derive(Debug, Clone)]
pub struct DownloadedAsset {
    pub bytes: u64,
    pub sha256: String,
}

fn download_url(web_base: &str, repo: &str, tag: &str, asset: &str) -> String {
    format!("{web_base}/{repo}/releases/download/{tag}/{asset}")
}

fn tag_from_download_url(url: &str) -> Option<&str> {
    let rest = url.split("/releases/download/").nth(1)?;
    let tag = rest.split('/').next()?;
    if tag.is_empty() {
        None
    } else {
        Some(tag)
    }
}

fn find_sha256(body: &str, filename: &str) -> Option<String> {
    for line in body.lines() {
        let mut it = line.split_whitespace();
        let (Some(hash), Some(name)) = (it.next(), it.next()) else {
            continue;
        };
        let name = name.strip_prefix('*').unwrap_or(name);
        if name == filename && hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

fn hex_lower(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes
        .iter()
        .fold(String::with_capacity(bytes.len() * 2), |mut acc, b| {
            let _ = write!(acc, "{b:02x}");
            acc
        })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn extracts_tag_from_redirect_location() {
        assert_eq!(
            tag_from_download_url(
                "https://github.com/yt-dlp/yt-dlp/releases/download/2026.08.19/SHA2-256SUMS"
            ),
            Some("2026.08.19")
        );
        assert_eq!(
            tag_from_download_url(
                "https://github.com/yt-dlp/yt-dlp-nightly-builds/releases/download/2026.08.20.234504/SHA2-256SUMS"
            ),
            Some("2026.08.20.234504")
        );
        assert_eq!(
            tag_from_download_url("https://github.com/yt-dlp/yt-dlp"),
            None
        );
        assert_eq!(
            tag_from_download_url("https://github.com/o/r/releases/download//SHA2-256SUMS"),
            None
        );
    }

    #[test]
    fn builds_download_urls() {
        assert_eq!(
            download_url(
                GITHUB_WEB_BASE,
                "yt-dlp/yt-dlp",
                "2026.08.19",
                "yt-dlp_linux"
            ),
            "https://github.com/yt-dlp/yt-dlp/releases/download/2026.08.19/yt-dlp_linux"
        );
        let client =
            UpdateClient::with_bases("https://api.example/", "https://web.example/").unwrap();
        assert_eq!(client.web_base, "https://web.example");
        assert_eq!(client.api_base, "https://api.example");
    }

    #[test]
    fn finds_sha256_for_asset() {
        let body = "\
1fa6733c37ea6fb51c99ad8fe785e7b7e5f3246c9b980230329d4fb72ed8d4d6  yt-dlp
58162f9bfdc27458ea47bfcb311cf47028f17d8154a8bf7d689861d46399230a  yt-dlp_linux
b16e4dab368a816cd05d477d698a605a6ae87ccee1c8ffd38fa21d7254141fcc  yt-dlp_linux_aarch64
";
        assert_eq!(
            find_sha256(body, "yt-dlp_linux").as_deref(),
            Some("58162f9bfdc27458ea47bfcb311cf47028f17d8154a8bf7d689861d46399230a")
        );
        assert_eq!(
            find_sha256(body, "yt-dlp").as_deref(),
            Some("1fa6733c37ea6fb51c99ad8fe785e7b7e5f3246c9b980230329d4fb72ed8d4d6")
        );
        assert!(find_sha256(body, "yt-dlp_macos").is_none());
    }

    #[test]
    fn ignores_malformed_sums_lines() {
        let body = "\
notahash  yt-dlp_linux
1fa6733c37ea6fb51c99ad8fe785e7b7e5f3246c9b980230329d4fb72ed8d4d6
58162f9bfdc27458ea47bfcb311cf47028f17d8154a8bf7d689861d46399230a  *yt-dlp_linux
";
        assert_eq!(
            find_sha256(body, "yt-dlp_linux").as_deref(),
            Some("58162f9bfdc27458ea47bfcb311cf47028f17d8154a8bf7d689861d46399230a")
        );
    }

    #[test]
    fn hex_encodes_lowercase() {
        assert_eq!(hex_lower(&[0x00, 0x0f, 0xa5, 0xff]), "000fa5ff");
        assert_eq!(hex_lower(&[]), "");
    }

    #[test]
    fn sha256_of_known_input() {
        let digest = Sha256::digest([]);
        assert_eq!(
            hex_lower(&digest),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }

    fn api_release_body(tag: &str, base: &str) -> String {
        let asset = asset_name();
        format!(
            r#"{{
              "tag_name": "{tag}",
              "html_url": "{base}/yt-dlp/yt-dlp/releases/tag/{tag}",
              "assets": [
                {{"name": "{asset}", "browser_download_url": "{base}/dl/{asset}"}},
                {{"name": "SHA2-256SUMS", "browser_download_url": "{base}/dl/SHA2-256SUMS"}}
              ]
            }}"#
        )
    }

    #[tokio::test]
    async fn latest_release_prefers_the_api() {
        let mut server = mockito::Server::new_async().await;
        let base = server.url();
        let m = server
            .mock("GET", "/repos/yt-dlp/yt-dlp/releases/latest")
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(api_release_body("2026.08.19", &base))
            .create_async()
            .await;

        let client = UpdateClient::with_bases(&base, &base).unwrap();
        let info = client.latest_release(UpdateChannel::Stable).await.unwrap();
        assert_eq!(info.version.to_string(), "2026.08.19");
        assert_eq!(info.via, "api");
        assert_eq!(info.asset_url, format!("{base}/dl/{}", asset_name()));
        assert_eq!(info.sums_url, format!("{base}/dl/SHA2-256SUMS"));
        m.assert_async().await;
    }

    #[tokio::test]
    async fn nightly_channel_hits_the_nightly_repo() {
        let mut server = mockito::Server::new_async().await;
        let base = server.url();
        let m = server
            .mock("GET", "/repos/yt-dlp/yt-dlp-nightly-builds/releases/latest")
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(api_release_body("2026.08.20.234504", &base))
            .create_async()
            .await;

        let client = UpdateClient::with_bases(&base, &base).unwrap();
        let info = client.latest_release(UpdateChannel::Nightly).await.unwrap();
        assert!(info.version.is_nightly());
        assert_eq!(info.version.to_string(), "2026.08.20.234504");
        m.assert_async().await;
    }

    #[tokio::test]
    async fn falls_back_to_redirect_when_api_is_rate_limited() {
        let mut server = mockito::Server::new_async().await;
        let base = server.url();
        let api = server
            .mock("GET", "/repos/yt-dlp/yt-dlp/releases/latest")
            .with_status(403)
            .with_body(r#"{"message":"API rate limit exceeded"}"#)
            .create_async()
            .await;
        let redirect = server
            .mock(
                "GET",
                "/yt-dlp/yt-dlp/releases/latest/download/SHA2-256SUMS",
            )
            .with_status(302)
            .with_header(
                "location",
                &format!("{base}/yt-dlp/yt-dlp/releases/download/2026.08.19/SHA2-256SUMS"),
            )
            .create_async()
            .await;

        let client = UpdateClient::with_bases(&base, &base).unwrap();
        let info = client.latest_release(UpdateChannel::Stable).await.unwrap();
        assert_eq!(info.version.to_string(), "2026.08.19");
        assert_eq!(info.via, "redirect");
        assert_eq!(
            info.asset_url,
            format!(
                "{base}/yt-dlp/yt-dlp/releases/download/2026.08.19/{}",
                asset_name()
            )
        );
        api.assert_async().await;
        redirect.assert_async().await;
    }

    #[tokio::test]
    async fn reports_both_failures_when_neither_path_works() {
        let mut server = mockito::Server::new_async().await;
        let base = server.url();
        let _api = server
            .mock("GET", "/repos/yt-dlp/yt-dlp/releases/latest")
            .with_status(500)
            .create_async()
            .await;
        let _redirect = server
            .mock(
                "GET",
                "/yt-dlp/yt-dlp/releases/latest/download/SHA2-256SUMS",
            )
            .with_status(404)
            .create_async()
            .await;

        let client = UpdateClient::with_bases(&base, &base).unwrap();
        let err = client
            .latest_release(UpdateChannel::Stable)
            .await
            .unwrap_err()
            .to_string();
        assert!(err.contains("500"), "{err}");
        assert!(err.contains("404"), "{err}");
    }

    #[tokio::test]
    async fn rejects_api_release_without_our_asset() {
        let mut server = mockito::Server::new_async().await;
        let base = server.url();
        let _api = server
            .mock("GET", "/repos/yt-dlp/yt-dlp/releases/latest")
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(r#"{"tag_name":"2026.08.19","assets":[{"name":"other.zip","browser_download_url":"http://x/other.zip"}]}"#)
            .create_async()
            .await;
        let _redirect = server
            .mock(
                "GET",
                "/yt-dlp/yt-dlp/releases/latest/download/SHA2-256SUMS",
            )
            .with_status(404)
            .create_async()
            .await;

        let client = UpdateClient::with_bases(&base, &base).unwrap();
        let err = client
            .latest_release(UpdateChannel::Stable)
            .await
            .unwrap_err()
            .to_string();
        assert!(err.contains(asset_name()), "{err}");
    }

    #[tokio::test]
    async fn downloads_asset_with_progress_and_hash() {
        let mut server = mockito::Server::new_async().await;
        let base = server.url();
        let payload = vec![0xABu8; 300 * 1024];
        let _m = server
            .mock("GET", "/dl/asset")
            .with_status(200)
            .with_body(payload.clone())
            .create_async()
            .await;

        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("downloaded");
        let client = UpdateClient::with_bases(&base, &base).unwrap();
        let mut samples: Vec<(u64, Option<u64>)> = Vec::new();
        let got = client
            .download_asset(&format!("{base}/dl/asset"), &dest, |done, total| {
                samples.push((done, total))
            })
            .await
            .unwrap();

        assert_eq!(got.bytes, payload.len() as u64);
        assert_eq!(got.sha256, hex_lower(&Sha256::digest(&payload)));
        assert_eq!(tokio::fs::read(&dest).await.unwrap(), payload);
        assert_eq!(samples.first().map(|s| s.0), Some(0));
        assert_eq!(samples.last().map(|s| s.0), Some(payload.len() as u64));
        assert!(samples.windows(2).all(|w| w[0].0 <= w[1].0));
        assert!(samples.len() >= 3, "進捗が刻まれていない: {samples:?}");
    }

    #[tokio::test]
    async fn download_asset_surfaces_http_errors() {
        let mut server = mockito::Server::new_async().await;
        let base = server.url();
        let _m = server
            .mock("GET", "/dl/missing")
            .with_status(404)
            .create_async()
            .await;
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("downloaded");
        let client = UpdateClient::with_bases(&base, &base).unwrap();
        let err = client
            .download_asset(&format!("{base}/dl/missing"), &dest, |_, _| {})
            .await
            .unwrap_err()
            .to_string();
        assert!(err.contains("404"), "{err}");
        assert!(!dest.exists());
    }

    #[tokio::test]
    async fn expected_sha256_reads_the_sums_asset() {
        let mut server = mockito::Server::new_async().await;
        let base = server.url();
        let asset = asset_name();
        let want = "58162f9bfdc27458ea47bfcb311cf47028f17d8154a8bf7d689861d46399230a";
        let _m = server
            .mock("GET", "/dl/SHA2-256SUMS")
            .with_status(200)
            .with_body(format!("{want}  {asset}\n"))
            .create_async()
            .await;

        let client = UpdateClient::with_bases(&base, &base).unwrap();
        let release = ReleaseInfo {
            version: YtdlpVersion::parse("2026.08.19").unwrap(),
            asset_url: format!("{base}/dl/{asset}"),
            sums_url: format!("{base}/dl/SHA2-256SUMS"),
            release_url: base.clone(),
            via: "test",
        };
        assert_eq!(
            client.expected_sha256(&release).await.as_deref(),
            Some(want)
        );
    }

    #[tokio::test]
    async fn expected_sha256_is_none_when_sums_missing() {
        let mut server = mockito::Server::new_async().await;
        let base = server.url();
        let _m = server
            .mock("GET", "/dl/SHA2-256SUMS")
            .with_status(404)
            .create_async()
            .await;
        let client = UpdateClient::with_bases(&base, &base).unwrap();
        let release = ReleaseInfo {
            version: YtdlpVersion::parse("2026.08.19").unwrap(),
            asset_url: format!("{base}/dl/x"),
            sums_url: format!("{base}/dl/SHA2-256SUMS"),
            release_url: base.clone(),
            via: "test",
        };
        assert!(client.expected_sha256(&release).await.is_none());
    }
}
