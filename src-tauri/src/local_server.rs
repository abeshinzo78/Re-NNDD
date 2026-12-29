use std::path::PathBuf;

use axum::{
    http::{header, HeaderValue, Method},
    Router,
};
use rand::{distributions::Alphanumeric, Rng};
use tower_http::{cors::CorsLayer, services::ServeDir};

const APP_ORIGINS: [&str; 3] = [
    "tauri://localhost",
    "http://tauri.localhost",
    "https://tauri.localhost",
];
const TOKEN_LEN: usize = 32;

pub struct LocalServer {
    pub port: u16,
    token: String,
}

impl LocalServer {
    pub fn base_url(&self) -> String {
        format!("http://127.0.0.1:{}/v/{}/", self.port, self.token)
    }
}

pub fn start(videos_root: PathBuf, dev_origin: Option<&str>) -> std::io::Result<LocalServer> {
    let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
    listener.set_nonblocking(true)?;
    let port = listener.local_addr()?.port();

    let token: String = rand::thread_rng()
        .sample_iter(Alphanumeric)
        .take(TOKEN_LEN)
        .map(char::from)
        .collect();
    let origins = APP_ORIGINS
        .into_iter()
        .chain(dev_origin)
        .filter_map(|origin| HeaderValue::from_str(origin).ok())
        .collect();
    let app = router(videos_root, &token, origins);

    tauri::async_runtime::spawn(async move {
        let listener = match tokio::net::TcpListener::from_std(listener) {
            Ok(l) => l,
            Err(e) => {
                tracing::error!(error = %e, "local_server: TcpListener::from_std failed");
                return;
            }
        };
        tracing::info!(port, "local_server: listening on 127.0.0.1:{port}");
        if let Err(e) = axum::serve(listener, app).await {
            tracing::error!(error = %e, "local_server: serve failed");
        }
    });

    Ok(LocalServer { port, token })
}

fn router(videos_root: PathBuf, token: &str, origins: Vec<HeaderValue>) -> Router {
    let cors = CorsLayer::new()
        .allow_origin(origins)
        .allow_methods([Method::GET, Method::HEAD])
        .allow_headers([header::RANGE]);
    Router::new()
        .nest_service(&format!("/v/{token}"), ServeDir::new(videos_root))
        .layer(cors)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn serve_one_video() -> (tempfile::TempDir, LocalServer) {
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir(root.path().join("sm9")).unwrap();
        std::fs::write(root.path().join("sm9").join("video.mp4"), b"0123456789").unwrap();
        let server = start(root.path().to_owned(), Some("http://localhost:1420")).unwrap();
        (root, server)
    }

    async fn get(url: &str, headers: &[(&str, &str)]) -> reqwest::Response {
        let mut request = reqwest::Client::new().get(url);
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        request.send().await.unwrap()
    }

    #[tokio::test]
    async fn serves_ranges_under_the_token_path() {
        let (_root, server) = serve_one_video();
        let url = format!("{}sm9/video.mp4", server.base_url());
        let response = get(&url, &[("range", "bytes=2-4")]).await;
        assert_eq!(response.status(), 206);
        assert_eq!(response.headers()["content-range"], "bytes 2-4/10");
        assert_eq!(response.headers()["content-type"], "video/mp4");
        assert_eq!(response.bytes().await.unwrap(), "234");
    }

    #[tokio::test]
    async fn requests_without_the_token_find_nothing() {
        let (_root, server) = serve_one_video();
        let origin = format!("http://127.0.0.1:{}", server.port);
        let wrong = "a".repeat(TOKEN_LEN);
        for path in [
            "/".to_string(),
            "/v/sm9/video.mp4".to_string(),
            format!("/v/{wrong}/sm9/video.mp4"),
        ] {
            let response = get(&format!("{origin}{path}"), &[]).await;
            assert_eq!(response.status(), 404, "{path}");
        }
    }

    #[tokio::test]
    async fn only_the_app_origins_may_read_responses() {
        let (_root, server) = serve_one_video();
        let url = format!("{}sm9/video.mp4", server.base_url());
        for origin in APP_ORIGINS.into_iter().chain(["http://localhost:1420"]) {
            let response = get(&url, &[("origin", origin)]).await;
            assert_eq!(response.headers()["access-control-allow-origin"], origin);
        }
        for origin in ["https://www.nicovideo.jp", "http://localhost:3000", "null"] {
            let response = get(&url, &[("origin", origin)]).await;
            assert!(
                !response
                    .headers()
                    .contains_key("access-control-allow-origin"),
                "{origin}"
            );
        }
    }

    #[test]
    fn every_launch_uses_another_token() {
        let (_root_a, a) = serve_one_video();
        let (_root_b, b) = serve_one_video();
        assert_eq!(a.token.len(), TOKEN_LEN);
        assert_ne!(a.token, b.token);
    }
}
