use std::sync::Arc;

use serde::Serialize;
use tauri::State;

use crate::api::account::{self, AccountState};
use crate::api::auth::{self, LoginOutcome, SessionStore};
use crate::error::{AppError, Result};
use crate::library::db::LibraryHandle;

#[tauri::command]
pub async fn save_session_cookie(
    value: String,
    store: State<'_, Arc<SessionStore>>,
    library: State<'_, Arc<LibraryHandle>>,
) -> Result<()> {
    let conn = library.lock().await;
    store.set_with_conn(value, &conn);
    Ok(())
}

#[tauri::command]
pub async fn clear_session_cookie(
    store: State<'_, Arc<SessionStore>>,
    library: State<'_, Arc<LibraryHandle>>,
) -> Result<()> {
    let conn = library.lock().await;
    store.clear_with_conn(&conn);
    Ok(())
}

#[tauri::command]
pub fn session_cookie_status(store: State<'_, Arc<SessionStore>>) -> bool {
    store.is_set()
}

#[tauri::command]
pub async fn get_account_state(store: State<'_, Arc<SessionStore>>) -> Result<AccountState> {
    Ok(account::fetch_account_state(&store).await)
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LoginResult {
    Success,
    Mfa { mfa_session: Option<String> },
    InvalidCredentials,
    Unsupported { message: String },
}

const LOGIN_UNSUPPORTED_MESSAGE: &str =
    "niconico のログイン方式が変わったため、メールアドレスとパスワードでは\
     ログインできなくなりました。「ブラウザでログイン」を使ってください。";

fn unsupported_login(status: u16) -> LoginResult {
    LoginResult::Unsupported {
        message: format!("{LOGIN_UNSUPPORTED_MESSAGE} (HTTP {status})"),
    }
}

#[tauri::command]
pub async fn login_password(
    email: String,
    password: String,
    store: State<'_, Arc<SessionStore>>,
    library: State<'_, Arc<LibraryHandle>>,
) -> Result<LoginResult> {
    let outcome = auth::login_with_password(&email, &password)
        .await
        .map_err(AppError::from)?;
    Ok(match outcome {
        LoginOutcome::Success { user_session } => {
            store_session(user_session, &store, &library).await
        }
        LoginOutcome::Mfa { mfa_session } => LoginResult::Mfa { mfa_session },
        LoginOutcome::InvalidCredentials => LoginResult::InvalidCredentials,
        LoginOutcome::Unsupported { status } => unsupported_login(status),
    })
}

#[tauri::command]
pub async fn login_mfa(
    mfa_session: String,
    one_time_password: String,
    store: State<'_, Arc<SessionStore>>,
    library: State<'_, Arc<LibraryHandle>>,
) -> Result<LoginResult> {
    let outcome = auth::login_mfa(&mfa_session, &one_time_password)
        .await
        .map_err(AppError::from)?;
    Ok(match outcome {
        LoginOutcome::Success { user_session } => {
            store_session(user_session, &store, &library).await
        }
        LoginOutcome::Mfa { .. } => LoginResult::Mfa {
            mfa_session: Some(mfa_session),
        },
        LoginOutcome::InvalidCredentials => LoginResult::InvalidCredentials,
        LoginOutcome::Unsupported { status } => unsupported_login(status),
    })
}

async fn store_session(
    user_session: String,
    store: &SessionStore,
    library: &LibraryHandle,
) -> LoginResult {
    let conn = library.lock().await;
    store.set_with_conn(user_session, &conn);
    LoginResult::Success
}
