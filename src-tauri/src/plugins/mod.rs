pub mod commands;
pub mod dispatcher;
pub mod installer;
pub mod manifest;
pub mod registry;
pub mod runtime;

pub use dispatcher::{dispatch, DispatchError};
pub use installer::{install_from_zip_path, uninstall, InstallError, InstallResult};
pub use manifest::{PluginManifest, ALLOWED_PERMISSIONS};
pub use runtime::{bootstrap_blocking, PluginEntry, PluginRuntime};

pub fn emit_event(app: &tauri::AppHandle, name: &str, payload: serde_json::Value) {
    use tauri::Emitter;
    let envelope = serde_json::json!({
        "name": name,
        "payload": payload,
    });
    if let Err(e) = app.emit("nndd:plugin:event", envelope) {
        tracing::warn!(event = name, error = %e, "plugin event emit failed");
    }
}
