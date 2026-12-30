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
    settings::get_all_public(&conn).map_err(AppError::from)
}

fn ensure_public_key(key: &str) -> Result<()> {
    if settings::is_secret(key) {
        return Err(AppError::Other(format!("この設定は変更できません: {key}")));
    }
    Ok(())
}

#[tauri::command]
pub async fn set_setting(
    key: String,
    value: String,
    library: State<'_, Arc<LibraryHandle>>,
) -> Result<()> {
    ensure_public_key(&key)?;
    let conn = library.lock().await;
    settings::set(&conn, &key, &value).map_err(AppError::from)
}

#[tauri::command]
pub async fn delete_setting(key: String, library: State<'_, Arc<LibraryHandle>>) -> Result<()> {
    ensure_public_key(&key)?;
    let conn = library.lock().await;
    settings::delete(&conn, &key).map_err(AppError::from)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn login_session_keys_cannot_be_edited_as_settings() {
        assert!(ensure_public_key("auth.user_session").is_err());
        assert!(ensure_public_key("appearance.theme").is_ok());
        assert!(ensure_public_key("plugin:com.example.demo:k").is_ok());
    }
}
