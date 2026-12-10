use parking_lot::Mutex;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProgress {
    pub phase: String,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub version: Option<String>,
    pub message: Option<String>,
}

impl Default for UpdateProgress {
    fn default() -> Self {
        Self {
            phase: "idle".into(),
            downloaded_bytes: 0,
            total_bytes: None,
            version: None,
            message: None,
        }
    }
}

#[derive(Default)]
pub struct YtdlpUpdateState {
    progress: Mutex<UpdateProgress>,
}

impl YtdlpUpdateState {
    pub(super) fn snapshot(&self) -> UpdateProgress {
        self.progress.lock().clone()
    }

    pub(super) fn set(&self, progress: UpdateProgress) {
        *self.progress.lock() = progress;
    }

    pub(super) fn set_phase(&self, phase: &str, version: Option<&str>) {
        let mut p = self.progress.lock();
        p.phase = phase.to_string();
        if let Some(v) = version {
            p.version = Some(v.to_string());
        }
        p.message = None;
    }

    pub(super) fn set_bytes(&self, downloaded: u64, total: Option<u64>) {
        let mut p = self.progress.lock();
        p.downloaded_bytes = downloaded;
        p.total_bytes = total;
    }

    pub(super) fn set_error(&self, message: String) {
        let mut p = self.progress.lock();
        p.phase = "error".into();
        p.message = Some(message);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn progress_starts_idle() {
        let state = YtdlpUpdateState::default();
        let p = state.snapshot();
        assert_eq!(p.phase, "idle");
        assert_eq!(p.downloaded_bytes, 0);
        assert!(p.total_bytes.is_none());
    }

    #[test]
    fn progress_transitions_and_errors() {
        let state = YtdlpUpdateState::default();
        state.set_phase("downloading", Some("2026.08.19"));
        state.set_bytes(1024, Some(4096));
        let p = state.snapshot();
        assert_eq!(p.phase, "downloading");
        assert_eq!(p.version.as_deref(), Some("2026.08.19"));
        assert_eq!(p.downloaded_bytes, 1024);
        assert_eq!(p.total_bytes, Some(4096));

        state.set_error("boom".into());
        let p = state.snapshot();
        assert_eq!(p.phase, "error");
        assert_eq!(p.message.as_deref(), Some("boom"));
        assert_eq!(p.version.as_deref(), Some("2026.08.19"));
    }
}
