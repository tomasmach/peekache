//! Fossick — browse and manage cached media from apps like Discord.

pub(crate) mod cache;
mod commands;
pub(crate) mod db;
mod error;
pub mod providers;
mod settings;

pub use error::{Error, Result};
pub use settings::{AppSettings, SourceConfig, ThemePreference};

use tauri::Manager as _;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::from_default_env()
                .add_directive("fossick=debug".parse().expect("valid directive")),
        )
        .init();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_fs::init())
        .setup(|app| {
            let app_data = app.path().app_data_dir()?;
            std::fs::create_dir_all(&app_data)?;

            let db_path = app_data.join("fossick.db");
            let thumbnail_dir = app_data.join("thumbnails");
            let content_dir = app_data.join("content");
            let settings_path = app_data.join("settings.json");

            let rt = tauri::async_runtime::handle();
            let pool = rt
                .block_on(db::connect(&db_path))
                .map_err(|error| anyhow::anyhow!("failed to connect to database: {error}"))?;

            let mut settings = AppSettings::load(&settings_path)
                .map_err(|error| anyhow::anyhow!("failed to load settings: {error}"))?;
            if settings.sources.is_empty() {
                settings = settings.with_discord_defaults();
                settings
                    .save(&settings_path)
                    .map_err(|error| anyhow::anyhow!("failed to save default settings: {error}"))?;
            }

            let engine = cache::CacheEngine::new(pool, thumbnail_dir, content_dir)
                .map_err(|error| anyhow::anyhow!("failed to create cache engine: {error}"))?;

            app.manage(engine);
            app.manage(tokio::sync::Mutex::new(settings));
            app.manage(settings_path);

            tracing::info!("fossick started");
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::scan,
            commands::get_entries,
            commands::get_sources,
            commands::get_thumbnail_path,
            commands::get_preview_path,
            commands::save_file,
            commands::export_file,
            commands::delete_file,
            commands::copy_to_clipboard,
            commands::clear_thumbnails,
            commands::get_thumbnail_stats,
            commands::get_settings,
            commands::update_settings,
        ])
        .run(tauri::generate_context!())
        .expect("failed to run fossick");
}
