use parking_lot::RwLock;
use reqwest::header::{HeaderMap, COOKIE, SET_COOKIE};
use reqwest::redirect::Policy;

use crate::api::nvapi;
use crate::error::{ApiError, LibraryError};
use crate::library::settings;

const SETTINGS_KEY: &str = "auth.user_session";

fn write_trimmed(slot: &RwLock<Option<String>>, value: String) {
    let trimmed = value.trim().to_owned();
    *slot.write() = if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    };
}

const LOGIN_URL: &str = "https://account.nicovideo.jp/api/v1/login?site=niconico";

#[derive(Default)]
pub struct SessionStore {
    user_session: RwLock<Option<String>>,
    domand_bid: RwLock<Option<String>>,
}

impl SessionStore {
    pub const fn empty() -> Self {
        Self {
            user_session: RwLock::new(None),
            domand_bid: RwLock::new(None),
        }
    }

    pub fn load_from_db(&self, conn: &rusqlite::Connection) {
        if let Ok(Some(value)) = settings::get(conn, SETTINGS_KEY) {
            if let Some(normalized) = extract_user_session(&value) {
                *self.user_session.write() = Some(normalized);
                tracing::info!("restored user_session from persistent storage");
            }
        }
    }

    pub fn set_with_conn(
        &self,
        value: String,
        conn: &rusqlite::Connection,
    ) -> Result<(), LibraryError> {
        let normalized = extract_user_session(&value);
        persist_session(conn, normalized.as_deref())?;
        self.store_normalized(normalized);
        Ok(())
    }

    pub fn clear_with_conn(&self, conn: &rusqlite::Connection) -> Result<(), LibraryError> {
        self.clear();
        persist_session(conn, None)
    }

    pub fn set(&self, value: String) {
        self.store_normalized(extract_user_session(&value));
    }

    fn store_normalized(&self, normalized: Option<String>) {
        let normalized = normalized.unwrap_or_default();
        let changed = self.user_session.read().as_deref() != Some(normalized.as_str());
        write_trimmed(&self.user_session, normalized);
        if changed {
            *self.domand_bid.write() = None;
        }
    }

    pub fn clear(&self) {
        *self.user_session.write() = None;
        *self.domand_bid.write() = None;
    }

    pub fn get(&self) -> Option<String> {
        self.user_session.read().clone()
    }

    pub fn is_set(&self) -> bool {
        self.user_session.read().is_some()
    }

    pub fn session_cookie(&self) -> Option<String> {
        self.get().map(|s| format!("user_session={s}"))
    }

    pub fn set_domand_bid(&self, value: String) {
        write_trimmed(&self.domand_bid, value);
    }

    pub fn domand_bid(&self) -> Option<String> {
        self.domand_bid.read().clone()
    }

    pub fn cookie_header(&self) -> Option<String> {
        let mut parts = Vec::with_capacity(2);
        if let Some(s) = self.get() {
            parts.push(format!("user_session={s}"));
        }
        if let Some(b) = self.domand_bid() {
            parts.push(format!("domand_bid={b}"));
        }
        if parts.is_empty() {
            None
        } else {
            Some(parts.join("; "))
        }
    }
}

fn persist_session(conn: &rusqlite::Connection, value: Option<&str>) -> Result<(), LibraryError> {
    match value {
        Some(val) => settings::set(conn, SETTINGS_KEY, val),
        None => settings::delete(conn, SETTINGS_KEY).map(|_| ()),
    }
}

pub fn extract_user_session(input: &str) -> Option<String> {
    let trimmed = input.trim();
    let without_prefix = trimmed
        .strip_prefix("Cookie:")
        .or_else(|| trimmed.strip_prefix("cookie:"))
        .unwrap_or(trimmed)
        .trim();
    if without_prefix.is_empty() {
        return None;
    }
    for part in without_prefix.split([';', ',']) {
        if let Some(value) = part.trim().strip_prefix("user_session=") {
            let value = value.trim();
            if !value.is_empty() && value != "deleted" {
                return Some(value.to_string());
            }
        }
    }
    if without_prefix.contains(['=', ';', ' ', '\t', '\n']) {
        return None;
    }
    Some(without_prefix.to_string())
}

#[derive(Debug, Clone)]
pub enum LoginOutcome {
    Success { user_session: String },
    Mfa { mfa_session: Option<String> },
    InvalidCredentials,
    Unsupported { status: u16 },
}

fn login_endpoint_gone(status: reqwest::StatusCode) -> bool {
    matches!(status.as_u16(), 404 | 405 | 410)
}

fn login_client() -> Result<reqwest::Client, ApiError> {
    Ok(nvapi::client_builder().redirect(Policy::none()).build()?)
}

#[derive(Default)]
struct LoginCookies {
    user_session: Option<String>,
    mfa_session: Option<String>,
}

fn read_login_cookies(headers: &HeaderMap) -> LoginCookies {
    let mut cookies = LoginCookies::default();
    for header_value in headers.get_all(SET_COOKIE) {
        let raw = match header_value.to_str() {
            Ok(s) => s,
            Err(_) => continue,
        };
        if let Some(rest) = raw.strip_prefix("user_session=") {
            let value = rest.split(';').next().unwrap_or("");
            if !value.is_empty() && value != "deleted" {
                cookies.user_session = Some(value.to_string());
            }
        } else if let Some(rest) = raw.strip_prefix("mfa_session=") {
            let value = rest.split(';').next().unwrap_or("");
            if !value.is_empty() {
                cookies.mfa_session = Some(value.to_string());
            }
        }
    }
    cookies
}

pub async fn login_with_password(email: &str, password: &str) -> Result<LoginOutcome, ApiError> {
    if email.is_empty() || password.is_empty() {
        return Err(ApiError::InvalidQuery(
            "email and password must be provided".into(),
        ));
    }

    let client = login_client()?;

    let form = [("mail_tel", email), ("password", password)];
    let response = client.post(LOGIN_URL).form(&form).send().await?;
    if login_endpoint_gone(response.status()) {
        tracing::warn!(status = %response.status(), "password login endpoint is gone");
        return Ok(LoginOutcome::Unsupported {
            status: response.status().as_u16(),
        });
    }

    let LoginCookies {
        user_session,
        mfa_session,
    } = read_login_cookies(response.headers());

    if let Some(token) = user_session {
        return Ok(LoginOutcome::Success {
            user_session: token,
        });
    }
    if mfa_session.is_some() {
        return Ok(LoginOutcome::Mfa { mfa_session });
    }
    Ok(LoginOutcome::InvalidCredentials)
}

pub async fn login_mfa(
    mfa_session: &str,
    one_time_password: &str,
) -> Result<LoginOutcome, ApiError> {
    if mfa_session.is_empty() || one_time_password.is_empty() {
        return Err(ApiError::InvalidQuery(
            "mfa_session and one_time_password must be provided".into(),
        ));
    }

    let client = login_client()?;

    let form = [("oneTimePassword", one_time_password)];
    let response = client
        .post(LOGIN_URL)
        .header(COOKIE, format!("mfa_session={mfa_session}"))
        .form(&form)
        .send()
        .await?;
    if login_endpoint_gone(response.status()) {
        tracing::warn!(status = %response.status(), "MFA login endpoint is gone");
        return Ok(LoginOutcome::Unsupported {
            status: response.status().as_u16(),
        });
    }

    if let Some(token) = read_login_cookies(response.headers()).user_session {
        return Ok(LoginOutcome::Success {
            user_session: token,
        });
    }
    Ok(LoginOutcome::InvalidCredentials)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_session() {
        let store = SessionStore::empty();
        assert!(!store.is_set());
        store.set("abc".into());
        assert_eq!(store.get().as_deref(), Some("abc"));
        assert_eq!(store.cookie_header().as_deref(), Some("user_session=abc"));
    }

    #[test]
    fn empty_string_clears() {
        let store = SessionStore::empty();
        store.set("abc".into());
        store.set("   ".into());
        assert!(!store.is_set());
    }

    #[test]
    fn extracts_user_session_from_pasted_forms() {
        let value = "user_session_123_abcdef";
        assert_eq!(extract_user_session(value).as_deref(), Some(value));
        assert_eq!(
            extract_user_session(&format!("  user_session={value}  ")).as_deref(),
            Some(value)
        );
        assert_eq!(
            extract_user_session(&format!(
                "Cookie: nicosid=1.2; user_session={value}; domand_bid=x"
            ))
            .as_deref(),
            Some(value)
        );
        assert_eq!(extract_user_session("user_session=deleted"), None);
        assert_eq!(extract_user_session("nicosid=1.2; other=3"), None);
        assert_eq!(extract_user_session("   "), None);
    }

    #[test]
    fn set_normalizes_cookie_pairs() {
        let store = SessionStore::empty();
        store.set("user_session=user_session_1_x".into());
        assert_eq!(store.get().as_deref(), Some("user_session_1_x"));
        assert_eq!(
            store.session_cookie().as_deref(),
            Some("user_session=user_session_1_x")
        );
    }

    #[test]
    fn reads_login_cookies_from_set_cookie_headers() {
        let mut headers = HeaderMap::new();
        for raw in [
            "nicosid=1.2; Path=/",
            "user_session=deleted; Path=/",
            "mfa_session=mfa-1; Path=/",
            "user_session=user_session_1_x; Path=/; HttpOnly",
        ] {
            headers.append(SET_COOKIE, raw.parse().unwrap());
        }
        let cookies = read_login_cookies(&headers);
        assert_eq!(cookies.user_session.as_deref(), Some("user_session_1_x"));
        assert_eq!(cookies.mfa_session.as_deref(), Some("mfa-1"));

        let mut only_deleted = HeaderMap::new();
        only_deleted.append(SET_COOKIE, "user_session=deleted".parse().unwrap());
        only_deleted.append(SET_COOKIE, "mfa_session=; Path=/".parse().unwrap());
        let cookies = read_login_cookies(&only_deleted);
        assert_eq!(cookies.user_session, None);
        assert_eq!(cookies.mfa_session, None);
    }

    fn settings_db() -> rusqlite::Connection {
        let mut conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::library::schema::run_migrations(&mut conn).unwrap();
        conn
    }

    #[test]
    fn set_and_clear_with_conn_persist_the_session() {
        let conn = settings_db();
        let store = SessionStore::empty();
        store
            .set_with_conn("user_session=user_session_1_x".into(), &conn)
            .unwrap();
        assert_eq!(store.get().as_deref(), Some("user_session_1_x"));
        assert_eq!(
            settings::get(&conn, SETTINGS_KEY).unwrap().as_deref(),
            Some("user_session_1_x")
        );

        store.clear_with_conn(&conn).unwrap();
        assert!(!store.is_set());
        assert_eq!(settings::get(&conn, SETTINGS_KEY).unwrap(), None);
    }

    #[test]
    fn the_session_is_stored_under_a_secret_key() {
        assert!(settings::is_secret(SETTINGS_KEY));
    }

    #[test]
    fn a_failed_save_keeps_the_current_session() {
        let broken = rusqlite::Connection::open_in_memory().unwrap();
        let store = SessionStore::empty();
        store.set("user_session_1_x".into());
        assert!(store
            .set_with_conn("user_session_2_y".into(), &broken)
            .is_err());
        assert_eq!(store.get().as_deref(), Some("user_session_1_x"));
    }

    #[test]
    fn a_failed_clear_still_stops_using_the_session_and_reports_it() {
        let broken = rusqlite::Connection::open_in_memory().unwrap();
        let store = SessionStore::empty();
        store.set("user_session_1_x".into());
        assert!(store.clear_with_conn(&broken).is_err());
        assert!(!store.is_set());
    }

    #[test]
    fn changing_the_session_drops_the_domand_bid() {
        let store = SessionStore::empty();
        store.set_domand_bid("guest-bid".into());
        store.set("user_session_1_x".into());
        assert_eq!(
            store.domand_bid(),
            None,
            "ゲストの bid を持ち越してはいけない"
        );

        store.set_domand_bid("user-bid".into());
        store.set("user_session_1_x".into());
        assert_eq!(
            store.domand_bid().as_deref(),
            Some("user-bid"),
            "同じセッションの再設定では捨てない"
        );
    }
}
