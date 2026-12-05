use std::path::{Path, PathBuf};
use std::sync::Arc;

use rusqlite::Connection;
use tokio::sync::Mutex;

use crate::error::LibraryError;
use crate::library::schema::run_migrations;

pub struct LibraryHandle {
    conn: Mutex<Connection>,
    db_path: PathBuf,
}

impl LibraryHandle {
    pub fn open(path: impl AsRef<Path>) -> Result<Arc<Self>, LibraryError> {
        let path = path.as_ref();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut conn = Connection::open(path)?;
        run_migrations(&mut conn)?;
        Ok(Arc::new(Self {
            conn: Mutex::new(conn),
            db_path: path.to_path_buf(),
        }))
    }

    #[cfg(test)]
    pub fn open_memory() -> Result<Arc<Self>, LibraryError> {
        let mut conn = Connection::open_in_memory()?;
        run_migrations(&mut conn)?;
        Ok(Arc::new(Self {
            conn: Mutex::new(conn),
            db_path: PathBuf::from(":memory:"),
        }))
    }

    pub async fn lock(&self) -> tokio::sync::MutexGuard<'_, Connection> {
        self.conn.lock().await
    }

    pub fn blocking_lock(&self) -> tokio::sync::MutexGuard<'_, Connection> {
        self.conn.blocking_lock()
    }

    pub fn db_path(&self) -> &Path {
        &self.db_path
    }
}
