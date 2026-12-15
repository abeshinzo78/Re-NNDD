use std::collections::HashMap;
use std::sync::Arc;

use tauri::State;

use crate::error::{AppError, Result};
use crate::library::db::LibraryHandle;
use crate::library::settings;

#[tauri::command]
pub async fn get_settings(
    library: State<'_, Arc<LibraryHandle>>,
) -> Result<HashMap<String, String>> {
    let conn = library.lock().await;
    settings::get_all(&conn).map_err(AppError::from)
}

#[tauri::command]
pub async fn set_setting(
    key: String,
    value: String,
    library: State<'_, Arc<LibraryHandle>>,
) -> Result<()> {
    let conn = library.lock().await;
    settings::set(&conn, &key, &value).map_err(AppError::from)
}

#[tauri::command]
pub async fn delete_setting(key: String, library: State<'_, Arc<LibraryHandle>>) -> Result<()> {
    let conn = library.lock().await;
    settings::delete(&conn, &key).map_err(AppError::from)?;
    Ok(())
}
