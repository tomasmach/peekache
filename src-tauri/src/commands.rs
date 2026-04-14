//! Tauri command handlers exposed to the frontend.

use crate::cache::CacheEngine;
use crate::db::{EntryFilter, SortOrder};
use crate::error::Error;
use crate::providers::MediaEntry;
use crate::settings::AppSettings;
use crate::Result;

use serde::{Deserialize, Serialize};
use tauri::State;
use tokio::sync::Mutex;

use std::path::PathBuf;

/// Information about a registered provider source, including its cached entry count.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceInfo {
    pub id: String,
    pub name: String,
    pub path: String,
    pub entry_count: i64,
}

/// Scan all enabled sources and persist discovered entries to the database.
#[tauri::command]
pub async fn scan(
    engine: State<'_, CacheEngine>,
    settings: State<'_, Mutex<AppSettings>>,
) -> Result<crate::cache::ScanSummary> {
    let sources = {
        let guard = settings.lock().await;
        guard.sources.clone()
    };
    engine.scan(&sources).await
}

/// Query entries with optional filtering, sorting, and pagination.
#[tauri::command]
pub async fn get_entries(
    engine: State<'_, CacheEngine>,
    filter: EntryFilter,
    sort: SortOrder,
    offset: i64,
    limit: i64,
) -> Result<Vec<MediaEntry>> {
    crate::db::get_entries(engine.pool(), &filter, &sort, offset, limit)
        .await
        .map_err(Error::from)
}

/// List all registered providers with their current entry counts from the database.
#[tauri::command]
pub async fn get_sources(engine: State<'_, CacheEngine>) -> Result<Vec<SourceInfo>> {
    let counts = crate::db::entry_count_by_source(engine.pool()).await?;
    let count_map: std::collections::HashMap<String, i64> = counts.into_iter().collect();

    let providers = engine.registry().list();
    let sources = providers
        .into_iter()
        .map(|provider| {
            let id = provider.id().to_owned();
            let entry_count = count_map.get(&id).copied().unwrap_or(0);
            let path = provider
                .default_cache_path()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default();
            SourceInfo {
                name: provider.display_name().to_owned(),
                id,
                path,
                entry_count,
            }
        })
        .collect();

    Ok(sources)
}

/// Get or generate the thumbnail for an entry and return its filesystem path.
#[tauri::command]
pub async fn get_thumbnail_path(
    engine: State<'_, CacheEngine>,
    entry_id: String,
) -> Result<String> {
    let entry = crate::db::get_entry(engine.pool(), &entry_id).await?;
    let thumbnail_path = engine.generate_thumbnail(&entry).await?;
    Ok(thumbnail_path.to_string_lossy().into_owned())
}

/// Return a path to the raw media content for an entry (used for in-place preview).
#[tauri::command]
pub async fn get_preview_path(
    engine: State<'_, CacheEngine>,
    entry_id: String,
) -> Result<String> {
    let entry = crate::db::get_entry(engine.pool(), &entry_id).await?;
    let path = engine.content_path(&entry)?;
    Ok(path.to_string_lossy().into_owned())
}

/// Copy the original file to the configured default save directory.
#[tauri::command]
pub async fn save_file(
    engine: State<'_, CacheEngine>,
    settings: State<'_, Mutex<AppSettings>>,
    entry_id: String,
) -> Result<String> {
    let save_dir = {
        let guard = settings.lock().await;
        guard.default_save_dir.clone()
    };
    let entry = crate::db::get_entry(engine.pool(), &entry_id).await?;
    let saved_path = engine.save_file(&entry, &save_dir).await?;
    Ok(saved_path.to_string_lossy().into_owned())
}

/// Copy the original file to a caller-specified destination directory.
#[tauri::command]
pub async fn export_file(
    engine: State<'_, CacheEngine>,
    entry_id: String,
    destination: String,
) -> Result<String> {
    let destination = PathBuf::from(destination);
    let entry = crate::db::get_entry(engine.pool(), &entry_id).await?;
    let saved_path = engine.save_file(&entry, &destination).await?;
    Ok(saved_path.to_string_lossy().into_owned())
}

/// Delete the original file, its thumbnail, and the database record.
#[tauri::command]
pub async fn delete_file(engine: State<'_, CacheEngine>, entry_id: String) -> Result<()> {
    let entry = crate::db::get_entry(engine.pool(), &entry_id).await?;
    engine.delete_entry(&entry).await
}

/// Copy the entry's file to the system clipboard.
///
/// For image types, decodes the file and writes actual image data. For video
/// types, falls back to writing the file path as text since clipboard image
/// APIs don't support video formats.
#[tauri::command]
pub async fn copy_to_clipboard(
    app: tauri::AppHandle,
    engine: State<'_, CacheEngine>,
    entry_id: String,
) -> Result<()> {
    use crate::providers::MediaType;
    use tauri_plugin_clipboard_manager::ClipboardExt as _;

    let entry = crate::db::get_entry(engine.pool(), &entry_id).await?;

    match entry.media_type {
        MediaType::Png | MediaType::Jpeg | MediaType::Gif | MediaType::Webp => {
            let path = engine.content_path(&entry)?;
            let (raw_pixels, width, height) =
                tokio::task::spawn_blocking(move || -> anyhow::Result<(Vec<u8>, u32, u32)> {
                    let img = image::open(&path)
                        .map_err(|error| anyhow::anyhow!("failed to open image: {error}"))?;
                    let rgba = img.to_rgba8();
                    let (width, height) = rgba.dimensions();
                    Ok((rgba.into_raw(), width, height))
                })
                .await
                .map_err(|error| anyhow::anyhow!("image decode task panicked: {error}"))??;

            let tauri_image = tauri::image::Image::new_owned(raw_pixels, width, height);
            app.clipboard()
                .write_image(&tauri_image)
                .map_err(|error| {
                    Error::Other(anyhow::anyhow!(
                        "failed to write image to clipboard: {error}"
                    ))
                })?;
        }
        MediaType::Mp4 | MediaType::Webm => {
            app.clipboard()
                .write_text(entry.original_path.to_string_lossy())
                .map_err(|error| {
                    Error::Other(anyhow::anyhow!("failed to write to clipboard: {error}"))
                })?;
        }
    }

    Ok(())
}

/// Delete all files in the thumbnail directory and return the number of bytes freed.
#[tauri::command]
pub async fn clear_thumbnails(engine: State<'_, CacheEngine>) -> Result<u64> {
    engine.clear_all_thumbnails().map_err(Error::from)
}

/// Return the total size in bytes of the thumbnail cache directory.
#[tauri::command]
pub async fn get_thumbnail_stats(engine: State<'_, CacheEngine>) -> Result<u64> {
    Ok(engine.thumbnail_dir_size())
}

/// Return the current application settings.
#[tauri::command]
pub async fn get_settings(settings: State<'_, Mutex<AppSettings>>) -> Result<AppSettings> {
    let guard = settings.lock().await;
    Ok(guard.clone())
}

/// Persist new settings to disk and update the in-memory state.
#[tauri::command]
pub async fn update_settings(
    settings_state: State<'_, Mutex<AppSettings>>,
    settings_path: State<'_, PathBuf>,
    new_settings: AppSettings,
) -> Result<()> {
    new_settings.save(&settings_path)?;
    let mut guard = settings_state.lock().await;
    *guard = new_settings;
    Ok(())
}
