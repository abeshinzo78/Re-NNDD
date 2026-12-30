pub mod api;
pub mod commands;
pub mod downloader;
pub mod error;
pub mod library;
pub mod local_server;
pub mod login_window;
pub mod plugins;
pub mod util;

use std::sync::Arc;

use tauri::Manager;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

use crate::api::auth::SessionStore;
use crate::downloader::tasks::DownloadTasks;
use crate::downloader::ytdlp_update::YtdlpUpdateState;
use crate::library::db::LibraryHandle;
use crate::plugins::runtime::PluginRuntime;

fn init_tracing() {
    let filter = EnvFilter::try_from_env("NNDD_LOG")
        .unwrap_or_else(|_| EnvFilter::new("info,nndd_next_lib=debug,web=debug"));
    let _ = tracing_subscriber::registry()
        .with(filter)
        .with(tracing_subscriber::fmt::layer().with_target(true))
        .try_init();
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    init_tracing();

    let session = Arc::new(SessionStore::default());

    let plugin_runtime: Arc<PluginRuntime> = Arc::new(PluginRuntime::default());
    let ytdlp_update: Arc<YtdlpUpdateState> = Arc::new(YtdlpUpdateState::default());
    let download_tasks = DownloadTasks::default();

    if let Err(err) = tauri::Builder::default()
        .manage(Arc::clone(&session))
        .manage(download_tasks.clone())
        .manage(crate::downloader::burnin::BurnInSessions::default())
        .manage(Arc::clone(&plugin_runtime))
        .manage(Arc::clone(&ytdlp_update))
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(move |app| {
            let data_dir = app
                .path()
                .app_data_dir()
                .map_err(|e| format!("app_data_dir resolution failed: {e}"))?;
            let db_path = data_dir.join("library.db");
            tracing::info!(path = %db_path.display(), "opening library db");
            let library = LibraryHandle::open(&db_path)
                .map_err(|e| format!("library db init failed: {e}"))?;

            {
                let conn = library.blocking_lock();
                session.load_from_db(&conn);
                if let Err(e) = crate::library::queue::pause_interrupted(&conn) {
                    tracing::warn!(error = %e, "failed to pause interrupted downloads");
                }
            }

            app.manage(Arc::clone(&library));

            crate::downloader::cookie_file::purge_leftovers(&data_dir);
            tauri::async_runtime::spawn_blocking({
                let data_dir = data_dir.clone();
                move || {
                    crate::downloader::cookie_file::purge_legacy_leftovers(
                        &data_dir,
                        &std::env::temp_dir(),
                    );
                }
            });

            let videos_root = data_dir.join("videos");
            std::fs::create_dir_all(&videos_root).map_err(|e| format!("create videos dir: {e}"))?;
            let dev_origin = tauri::is_dev()
                .then(|| app.config().build.dev_url.as_ref())
                .flatten()
                .map(|url| url.origin().ascii_serialization());
            let local_server = local_server::start(videos_root, dev_origin.as_deref())
                .map_err(|e| format!("local server start: {e}"))?;
            app.manage(local_server);

            let plugins_dir = data_dir.join("plugins");
            if let Err(e) = std::fs::create_dir_all(&plugins_dir) {
                tracing::warn!(error = %e, "could not create plugins dir");
            }
            crate::plugins::installer::cleanup_stale_dirs(&plugins_dir);
            crate::plugins::bootstrap_blocking(&plugin_runtime, &library);

            crate::downloader::ytdlp_update::spawn_auto_check(
                app.handle().clone(),
                Arc::clone(&library),
                ytdlp_update,
                download_tasks,
            );
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app::get_app_version,
            commands::app::web_log,
            commands::search::search_videos_online,
            commands::session::save_session_cookie,
            commands::session::clear_session_cookie,
            commands::session::session_cookie_status,
            commands::session::login_password,
            commands::session::login_mfa,
            login_window::open_login_window,
            commands::session::get_account_state,
            commands::watch::prepare_playback,
            commands::watch::record_watch_view,
            commands::watch::fetch_video_comments,
            commands::watch::issue_hls_url,
            commands::watch::fetch_hls_resource,
            commands::owner_lists::user_videos::fetch_user_videos,
            commands::owner_lists::series::fetch_series_videos,
            commands::owner_lists::mylists::fetch_user_mylists,
            commands::owner_lists::series::fetch_user_series_list,
            commands::owner_lists::mylists::fetch_mylist_videos,
            commands::downloads::enqueue_download,
            commands::downloads::list_downloads,
            commands::downloads::cancel_download,
            commands::downloads::clear_finished_downloads,
            commands::downloads::start_download,
            commands::local_playback::prepare_local_playback,
            commands::local_playback::list_comment_snapshots,
            commands::local_playback::load_snapshot_comments,
            commands::local_playback::delete_comment_snapshot,
            commands::local_playback::update_snapshot_note,
            commands::local_playback::refetch_video_comments,
            commands::burnin::burnin_start,
            commands::burnin::burnin_feed,
            commands::burnin::burnin_finish,
            commands::burnin::burnin_cancel,
            commands::library::query_library_videos,
            commands::library::get_library_stats,
            commands::library::list_library_tags,
            commands::library::list_library_resolutions,
            commands::library::search_library_comments,
            commands::library::list_library_uploaders,
            commands::local_media::extract_video_frame,
            commands::local_media::extract_online_frame,
            commands::local_media::remux_local_video,
            commands::local_media::delete_library_video,
            commands::local_media::cleanup_storage,
            commands::local_media::local_video_url,
            commands::local_media::local_audio_url,
            commands::settings::get_settings,
            commands::settings::set_setting,
            commands::settings::delete_setting,
            commands::app::get_app_info,
            commands::ranking::fetch_ranking_html,
            commands::ranking::search_short_ranking,
            commands::video_info::fetch_video_tags,
            commands::video_info::fetch_watch_html,
            commands::video_info::fetch_video_info,
            commands::video_info::fetch_related_videos,
            commands::video_info::resolve_thumbnail_url,
            commands::watch::fetch_storyboard,
            commands::watch::save_niconico_playback_position,
            commands::watch::fetch_niconico_ng_settings,
            commands::search::fetch_search_suggestions,
            commands::watch::fetch_contents_tree,
            downloader::ytdlp_update::commands::ytdlp_check_update,
            downloader::ytdlp_update::commands::ytdlp_install_update,
            downloader::ytdlp_update::commands::ytdlp_update_status,
            downloader::ytdlp_update::commands::ytdlp_remove_managed,
            plugins::commands::plugin_list_installed,
            plugins::commands::plugin_install_from_zip,
            plugins::commands::plugin_uninstall,
            plugins::commands::plugin_set_enabled,
            plugins::commands::plugin_invoke,
        ])
        .run(tauri::generate_context!())
    {
        tracing::error!(error = %err, "tauri runtime failed");
        std::process::exit(1);
    }
}
