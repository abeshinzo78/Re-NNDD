use std::sync::Arc;

use serde::Serialize;
use tauri::State;

use crate::api::account::{self, AccountState};
use crate::api::auth::{self, LoginOutcome, SessionStore};
use crate::error::{AppError, Result};
use crate::library::db::LibraryHandle;

const UNREADABLE_COOKIE_MESSAGE: &str =
    "貼り付けた内容から user_session を読み取れませんでした。user_session の値、\
     または user_session=… を含む Cookie を貼り付けてください。";

fn save_cookie(store: &SessionStore, value: String, conn: &rusqlite::Connection) -> Result<()> {
    if value.trim().is_empty() {
        return store.clear_with_conn(conn).map_err(AppError::from);
    }
    if auth::extract_user_session(&value).is_none() {
        return Err(AppError::Other(UNREADABLE_COOKIE_MESSAGE.into()));
    }
    store.set_with_conn(value, conn).map_err(AppError::from)
}

#[tauri::command]
pub async fn save_session_cookie(
    value: String,
    store: State<'_, Arc<SessionStore>>,
    library: State<'_, Arc<LibraryHandle>>,
) -> Result<()> {
    let conn = library.lock().await;
    save_cookie(&store, value, &conn)
}

#[tauri::command]
pub async fn clear_session_cookie(
    store: State<'_, Arc<SessionStore>>,
    library: State<'_, Arc<LibraryHandle>>,
) -> Result<()> {
    let conn = library.lock().await;
    store.clear_with_conn(&conn).map_err(AppError::from)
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
            store_session(user_session, &store, &library).await?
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
            store_session(user_session, &store, &library).await?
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
) -> Result<LoginResult> {
    let conn = library.lock().await;
    store
        .set_with_conn(user_session, &conn)
        .map_err(AppError::from)?;
    Ok(LoginResult::Success)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn settings_db() -> rusqlite::Connection {
        let mut conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::library::schema::run_migrations(&mut conn).unwrap();
        conn
    }

    #[test]
    fn an_unreadable_paste_keeps_the_current_session() {
        let conn = settings_db();
        let store = SessionStore::empty();
        save_cookie(&store, "user_session_1_x".into(), &conn).unwrap();

        for pasted in ["nicosid=1.2; other=3", "user_session=deleted"] {
            let err = save_cookie(&store, pasted.into(), &conn).unwrap_err();
            assert_eq!(err.to_string(), UNREADABLE_COOKIE_MESSAGE);
            assert_eq!(store.get().as_deref(), Some("user_session_1_x"));
        }
    }

    #[test]
    fn pasting_a_cookie_header_saves_the_session() {
        let conn = settings_db();
        let store = SessionStore::empty();
        save_cookie(
            &store,
            "Cookie: nicosid=1.2; user_session=user_session_2_y".into(),
            &conn,
        )
        .unwrap();
        assert_eq!(store.get().as_deref(), Some("user_session_2_y"));
    }

    #[test]
    fn an_empty_value_still_clears_the_session() {
        let conn = settings_db();
        let store = SessionStore::empty();
        save_cookie(&store, "user_session_1_x".into(), &conn).unwrap();
        save_cookie(&store, "  ".into(), &conn).unwrap();
        assert!(!store.is_set());
    }
}
