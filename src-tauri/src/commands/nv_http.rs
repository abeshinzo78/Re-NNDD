use crate::api::nvapi;
use crate::error::{ApiError, AppError, Result};

pub(super) fn build_nv_client() -> Result<reqwest::Client> {
    nvapi::build_plain_http().map_err(AppError::from)
}

pub(super) async fn nv_get_raw(
    client: &reqwest::Client,
    url: &str,
    cookie: Option<String>,
) -> Result<(reqwest::StatusCode, String)> {
    let req = nvapi::with_frontend_headers(client.get(url));
    let resp = nvapi::with_cookie(req, cookie)
        .send()
        .await
        .map_err(ApiError::from)?;
    let status = resp.status();
    let body = resp.text().await.map_err(ApiError::from)?;
    Ok((status, body))
}

pub(super) async fn nv_get_json(
    client: &reqwest::Client,
    url: &str,
    cookie: Option<String>,
    err_label: &str,
) -> Result<(serde_json::Value, String)> {
    let (status, body) = nv_get_raw(client, url, cookie).await?;

    if !status.is_success() {
        let preview: String = body.chars().take(200).collect();
        tracing::warn!(%url, %status, body = %preview, "{err_label}");
        return Err(AppError::Other(format!(
            "{err_label} ({status}): {preview}"
        )));
    }

    let json: serde_json::Value = serde_json::from_str(&body).map_err(ApiError::from)?;
    Ok((json, body))
}

pub(super) async fn nv_fetch_paged_list(
    client: &reqwest::Client,
    url: &str,
    cookie: Option<String>,
    err_label: &str,
    primary_array: &str,
) -> Result<(Vec<serde_json::Value>, i64)> {
    let (json, _body) = nv_get_json(client, url, cookie, err_label).await?;
    let total_count = json["data"]["totalCount"].as_i64().unwrap_or(0);
    let items_val = json["data"][primary_array]
        .as_array()
        .or_else(|| json["data"]["items"].as_array())
        .cloned()
        .unwrap_or_default();
    Ok((items_val, total_count))
}
