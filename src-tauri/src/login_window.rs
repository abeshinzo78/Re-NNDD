use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{Manager, State, WebviewUrl, WebviewWindowBuilder};

use crate::api::account::{fetch_account_state, AccountInfo, AccountState};
use crate::api::auth::SessionStore;
use crate::error::{AppError, Result};
use crate::library::db::LibraryHandle;

const LABEL: &str = "niconico-login";
const LOGIN_URL: &str = "https://account.nicovideo.jp/login?site=niconico&next_url=%2F";
const COOKIE_URL: &str = "https://www.nicovideo.jp/";
const POLL_INTERVAL: Duration = Duration::from_millis(800);
const TIMEOUT: Duration = Duration::from_secs(15 * 60);

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LoginWindowResult {
    Success { account: Option<AccountInfo> },
    Canceled,
    TimedOut,
}

fn parse_url(raw: &str) -> Result<tauri::Url> {
    raw.parse()
        .map_err(|e| AppError::Other(format!("invalid url {raw}: {e}")))
}

fn read_user_session(window: &tauri::WebviewWindow) -> Option<String> {
    let url = parse_url(COOKIE_URL).ok()?;
    let cookies = match window.cookies_for_url(url) {
        Ok(c) => c,
        Err(e) => {
            tracing::debug!(error = %e, "reading login window cookies failed");
            return None;
        }
    };
    cookies
        .iter()
        .find(|c| c.name() == "user_session" && !c.value().is_empty() && c.value() != "deleted")
        .map(|c| c.value().to_string())
}

fn forget_session_cookies(window: &tauri::WebviewWindow) {
    let Ok(url) = parse_url(COOKIE_URL) else {
        return;
    };
    let Ok(cookies) = window.cookies_for_url(url) else {
        return;
    };
    for cookie in cookies {
        if matches!(cookie.name(), "user_session" | "user_session_secure") {
            if let Err(e) = window.delete_cookie(cookie) {
                tracing::debug!(error = %e, "could not delete a stale session cookie");
            }
        }
    }
}

#[tauri::command]
pub async fn open_login_window(
    app: tauri::AppHandle,
    store: State<'_, Arc<SessionStore>>,
    library: State<'_, Arc<LibraryHandle>>,
) -> Result<LoginWindowResult> {
    if let Some(existing) = app.get_webview_window(LABEL) {
        let _ = existing.set_focus();
        return Err(AppError::Other(
            "ログイン用のウィンドウは既に開いています".into(),
        ));
    }

    let window =
        WebviewWindowBuilder::new(&app, LABEL, WebviewUrl::External(parse_url("about:blank")?))
            .title("ニコニコにログイン — Re:NNDD")
            .inner_size(520.0, 800.0)
            .min_inner_size(400.0, 560.0)
            .center()
            .focused(true)
            .on_navigation(|url| matches!(url.scheme(), "https" | "about"))
            .build()
            .map_err(|e| {
                AppError::Other(format!("ログイン用のウィンドウを開けませんでした: {e}"))
            })?;

    forget_session_cookies(&window);
    window
        .navigate(parse_url(LOGIN_URL)?)
        .map_err(|e| AppError::Other(format!("ログインページを開けませんでした: {e}")))?;

    let started = Instant::now();
    loop {
        tokio::time::sleep(POLL_INTERVAL).await;
        let Some(window) = app.get_webview_window(LABEL) else {
            tracing::info!("login window closed before logging in");
            return Ok(LoginWindowResult::Canceled);
        };
        if started.elapsed() > TIMEOUT {
            let _ = window.close();
            return Ok(LoginWindowResult::TimedOut);
        }
        let Some(value) = read_user_session(&window) else {
            continue;
        };

        let probe = SessionStore::empty();
        probe.set(value.clone());
        let account = match fetch_account_state(&probe).await {
            AccountState::Valid { account } => Some(account),
            AccountState::Unknown { message } => {
                tracing::warn!(%message, "could not verify the new session; saving it anyway");
                None
            }
            AccountState::Expired | AccountState::LoggedOut => continue,
        };

        let saved = {
            let conn = library.lock().await;
            store.set_with_conn(value, &conn)
        };
        let _ = window.close();
        saved.map_err(AppError::from)?;
        tracing::info!("logged in through the login window");
        return Ok(LoginWindowResult::Success { account });
    }
}
