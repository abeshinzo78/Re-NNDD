pub mod db;
pub mod history;
pub mod playlists;
pub mod query;
pub mod queue;
pub mod schema;
pub mod settings;
pub mod snapshots;
pub mod videos;

pub(crate) fn now_unix_secs() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}
