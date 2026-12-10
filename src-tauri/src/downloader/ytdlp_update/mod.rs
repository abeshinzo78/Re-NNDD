mod auto;
mod check;
pub mod commands;
mod install;
mod release;
mod state;
mod version;

pub use auto::spawn_auto_check;
pub use check::YtdlpUpdateCheck;
pub use install::YtdlpInstallResult;
pub use release::{DownloadedAsset, ReleaseInfo, UpdateClient};
pub use state::{UpdateProgress, YtdlpUpdateState};
pub use version::{asset_name, probe_version, UpdateChannel, YtdlpVersion};

pub const KEY_INSTALLED_VERSION: &str = "ytdlp.installed_version";
pub const KEY_CHANNEL: &str = "ytdlp.update_channel";
pub const KEY_AUTO_CHECK: &str = "ytdlp.auto_check";
pub const KEY_AUTO_INSTALL: &str = "ytdlp.auto_install";
pub const KEY_LAST_CHECKED_AT: &str = "ytdlp.last_checked_at";
pub const KEY_LATEST_KNOWN: &str = "ytdlp.latest_known_version";

const AUTO_CHECK_INTERVAL_SECS: i64 = 24 * 60 * 60;
