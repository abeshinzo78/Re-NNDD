use std::path::PathBuf;

use axum::{
    http::{HeaderValue, Method},
    Router,
};
use tower_http::{cors::CorsLayer, services::ServeDir};

pub fn start(videos_root: PathBuf) -> std::io::Result<u16> {
    let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
    listener.set_nonblocking(true)?;
    let port = listener.local_addr()?.port();

    tauri::async_runtime::spawn(async move {
        let listener = match tokio::net::TcpListener::from_std(listener) {
            Ok(l) => l,
            Err(e) => {
                tracing::error!(error = %e, "local_server: TcpListener::from_std failed");
                return;
            }
        };
        let cors = CorsLayer::new()
            .allow_origin(HeaderValue::from_static("*"))
            .allow_methods([Method::GET, Method::HEAD])
            .allow_headers([axum::http::header::RANGE]);
        let app = Router::new()
            .nest_service("/v", ServeDir::new(videos_root))
            .layer(cors);
        tracing::info!(port, "local_server: listening on 127.0.0.1:{port}/v/");
        if let Err(e) = axum::serve(listener, app).await {
            tracing::error!(error = %e, "local_server: serve failed");
        }
    });

    Ok(port)
}

#[derive(Debug, Clone)]
pub struct LocalServer {
    pub port: u16,
}
