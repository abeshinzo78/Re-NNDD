use std::sync::Arc;

use tauri::State;

use crate::api::auth::SessionStore;
use crate::api::search::{NvapiSearchClient, SearchApi, SnapshotSearchClient};
use crate::api::suggest::SuggestClient;
use crate::api::types::{SearchQuery, SearchResponse};
use crate::error::{AppError, Result};

#[tauri::command]
pub async fn search_videos_online(
    query: SearchQuery,
    engine: Option<String>,
    store: State<'_, Arc<SessionStore>>,
) -> Result<SearchResponse> {
    let response = match engine.as_deref() {
        Some("nvapi") => {
            let client = NvapiSearchClient::new(store.cookie_header()).map_err(AppError::from)?;
            client.search(&query).await.map_err(AppError::from)?
        }
        _ => {
            let client = SnapshotSearchClient::new().map_err(AppError::from)?;
            client.search(&query).await.map_err(AppError::from)?
        }
    };
    Ok(response)
}

#[tauri::command]
pub async fn fetch_search_suggestions(query: String) -> Result<Vec<String>> {
    let client = SuggestClient::new().map_err(AppError::from)?;
    client.suggest(&query).await.map_err(AppError::from)
}
