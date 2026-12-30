use std::path::Path;
use std::sync::Arc;

use rusqlite::Connection;
use tokio::sync::Mutex;

use crate::error::LibraryError;
use crate::library::schema::run_migrations;

pub struct LibraryHandle {
    conn: Mutex<Connection>,
}

impl LibraryHandle {
    pub fn open(path: impl AsRef<Path>) -> Result<Arc<Self>, LibraryError> {
        let path = path.as_ref();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        #[cfg(unix)]
        if let Err(e) = restrict_to_owner(path) {
            tracing::warn!(error = %e, "could not restrict the library db to its owner");
        }
        let mut conn = Connection::open(path)?;
        run_migrations(&mut conn)?;
        Ok(Arc::new(Self {
            conn: Mutex::new(conn),
        }))
    }

    #[cfg(test)]
    pub fn open_memory() -> Result<Arc<Self>, LibraryError> {
        let mut conn = Connection::open_in_memory()?;
        run_migrations(&mut conn)?;
        Ok(Arc::new(Self {
            conn: Mutex::new(conn),
        }))
    }

    pub async fn lock(&self) -> tokio::sync::MutexGuard<'_, Connection> {
        self.conn.lock().await
    }

    pub fn blocking_lock(&self) -> tokio::sync::MutexGuard<'_, Connection> {
        self.conn.blocking_lock()
    }
}

#[cfg(unix)]
fn restrict_to_owner(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

    let owner_only = std::fs::Permissions::from_mode(0o600);
    std::fs::OpenOptions::new()
        .append(true)
        .create(true)
        .mode(0o600)
        .open(path)?
        .set_permissions(owner_only.clone())?;
    for suffix in ["-wal", "-shm"] {
        let mut side_file = path.as_os_str().to_owned();
        side_file.push(suffix);
        match std::fs::set_permissions(side_file, owner_only.clone()) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
    }
    Ok(())
}

#[cfg(all(test, unix))]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn mode(path: &Path) -> u32 {
        std::fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    #[test]
    fn the_library_is_readable_only_by_its_owner() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.db");
        let library = LibraryHandle::open(&path).unwrap();
        crate::library::settings::set(&library.blocking_lock(), "k", "v").unwrap();
        assert_eq!(mode(&path), 0o600);
        assert_eq!(mode(&dir.path().join("library.db-wal")), 0o600);
    }

    #[test]
    fn an_existing_library_is_restricted_and_keeps_its_data() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.db");
        let library = LibraryHandle::open(&path).unwrap();
        crate::library::settings::set(&library.blocking_lock(), "k", "v").unwrap();
        drop(library);
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();

        let library = LibraryHandle::open(&path).unwrap();
        assert_eq!(mode(&path), 0o600);
        assert_eq!(
            crate::library::settings::get(&library.blocking_lock(), "k")
                .unwrap()
                .as_deref(),
            Some("v")
        );
    }
}
