//! Core cache scanning, thumbnail generation, and file operations.

use crate::db;
use crate::error::Error;
use crate::providers::{
    CustomProvider, DataSourceDyn, DiscordProvider, MediaEntry, MediaType, ProviderRegistry,
};
use crate::settings::SourceConfig;
use crate::Result;

use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Summary returned after a scan across all enabled sources.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ScanSummary {
    pub total: usize,
    pub by_source: HashMap<String, usize>,
}

/// Orchestrates scanning, thumbnail generation, and file operations for cached media.
pub struct CacheEngine {
    registry: ProviderRegistry,
    pool: SqlitePool,
    thumbnail_dir: PathBuf,
    content_dir: PathBuf,
}

impl CacheEngine {
    /// Creates a new engine, registers Discord and Custom providers, and ensures
    /// the thumbnail and content directories exist.
    pub fn new(pool: SqlitePool, thumbnail_dir: PathBuf, content_dir: PathBuf) -> Result<Self> {
        std::fs::create_dir_all(&thumbnail_dir)?;
        std::fs::create_dir_all(&content_dir)?;

        let mut registry = ProviderRegistry::new();
        registry.register(DiscordProvider::new());
        // Register a placeholder custom path; the actual path comes from SourceConfig at scan time.
        registry.register(CustomProvider::new(PathBuf::from(".")));

        Ok(Self {
            registry,
            pool,
            thumbnail_dir,
            content_dir,
        })
    }

    pub fn pool(&self) -> &SqlitePool {
        &self.pool
    }

    pub fn registry(&self) -> &ProviderRegistry {
        &self.registry
    }

    /// Scans all enabled sources and saves discovered entries to the database.
    pub async fn scan(&self, sources: &[SourceConfig]) -> Result<ScanSummary> {
        let mut summary = ScanSummary::default();

        let enabled_count = sources.iter().filter(|s| s.enabled).count();
        tracing::info!(total = sources.len(), enabled = enabled_count, "starting scan");

        for source in sources {
            if !source.enabled {
                tracing::debug!(source = %source.source_type, "source disabled — skipping");
                continue;
            }

            // Dynamically dispatch through the registry by source_type, falling back to a
            // CustomProvider when the source_type is unknown or is "custom".
            let provider: std::sync::Arc<dyn DataSourceDyn> = match self.registry.get(&source.source_type) {
                Some(p) => p,
                None => {
                    tracing::warn!(
                        source_type = %source.source_type,
                        "no provider registered for source type — skipping"
                    );
                    continue;
                }
            };

            tracing::info!(source = %source.source_type, path = %source.path.display(), "scanning source");

            match provider.scan_boxed(&source.path).await {
                Ok(entries) => {
                    let count = entries.len();
                    tracing::info!(source = %source.source_type, count, "scan found media files");
                    if let Err(error) = db::save_entries(&self.pool, &entries).await {
                        tracing::warn!(%error, source = %source.source_type, "failed to save entries to database");
                    } else {
                        *summary.by_source.entry(source.source_type.clone()).or_insert(0) += count;
                        summary.total += count;
                    }
                }
                Err(error) => {
                    tracing::warn!(%error, source = %source.source_type, path = %source.path.display(), "provider scan failed");
                }
            }
        }

        tracing::info!(total = summary.total, sources = summary.by_source.len(), "scan complete");
        Ok(summary)
    }

    /// Returns the expected thumbnail path for an entry.
    pub fn thumbnail_path(&self, entry: &MediaEntry) -> PathBuf {
        self.thumbnail_dir.join(format!("{}.webp", entry.id))
    }

    /// Returns a path to the raw media content for an entry.
    ///
    /// For Chromium cache files the content is extracted to `content_dir` on
    /// first access. Regular files are returned as-is.
    pub fn content_path(&self, entry: &MediaEntry) -> Result<PathBuf> {
        let extracted = self.content_dir.join(format!(
            "{}.{}",
            entry.id,
            entry.media_type.extension()
        ));

        if extracted.exists() {
            return Ok(extracted);
        }

        // Regular files don't need extraction.
        if crate::providers::chromium_content_offset(&entry.original_path).is_none() {
            return Ok(entry.original_path.clone());
        }

        let bytes = crate::providers::read_content_bytes(&entry.original_path)
            .map_err(|error| anyhow::anyhow!("failed to extract content from {}: {error}", entry.original_path.display()))?;
        std::fs::write(&extracted, &bytes)?;
        tracing::debug!(entry_id = %entry.id, path = %extracted.display(), "extracted content from cache entry");
        Ok(extracted)
    }

    /// Returns the cached thumbnail if it exists, otherwise generates and saves it.
    pub async fn generate_thumbnail(&self, entry: &MediaEntry) -> Result<PathBuf> {
        let destination = self.thumbnail_path(entry);

        if destination.exists() {
            return Ok(destination);
        }

        let source_path = self.content_path(entry)?;

        match entry.media_type {
            MediaType::Png
            | MediaType::Jpeg
            | MediaType::Gif
            | MediaType::Webp => {
                self.generate_image_thumbnail(&source_path, &destination).await?;
            }
            MediaType::Mp4 | MediaType::Webm => {
                self.generate_video_thumbnail(&source_path, &destination).await?;
            }
        }

        Ok(destination)
    }

    async fn generate_image_thumbnail(
        &self,
        source_path: &Path,
        destination: &Path,
    ) -> Result<()> {
        let source_path = source_path.to_owned();
        let destination = destination.to_owned();

        // Run blocking image I/O on the thread pool.
        tokio::task::spawn_blocking(move || -> anyhow::Result<()> {
            let image = image::open(&source_path)
                .map_err(|error| anyhow::anyhow!("failed to open image {}: {error}", source_path.display()))?;
            let thumbnail = image.thumbnail(200, 200);
            thumbnail
                .save(&destination)
                .map_err(|error| anyhow::anyhow!("failed to save thumbnail to {}: {error}", destination.display()))?;
            Ok(())
        })
        .await
        .map_err(|error| anyhow::anyhow!("thumbnail task panicked: {error}"))??;

        Ok(())
    }

    async fn generate_video_thumbnail(
        &self,
        source_path: &Path,
        destination: &Path,
    ) -> Result<()> {
        let source_path = source_path.to_owned();
        let destination = destination.to_owned();

        tokio::task::spawn_blocking(move || -> anyhow::Result<()> {
            // ffmpeg may lack a WebP encoder, so extract a frame as PNG first.
            let tmp_png = destination.with_extension("thumb.png");

            let output = std::process::Command::new("ffmpeg")
                .args([
                    "-i",
                    &source_path.to_string_lossy(),
                    "-vframes",
                    "1",
                    "-vf",
                    "scale=200:-1",
                    "-y",
                    &tmp_png.to_string_lossy(),
                ])
                .output()
                .map_err(|error| anyhow::anyhow!("failed to run ffmpeg — is it installed? Video thumbnails require ffmpeg: {error}"))?;

            if !output.status.success() {
                let stderr = String::from_utf8_lossy(&output.stderr);
                return Err(anyhow::anyhow!("ffmpeg exited with non-zero status: {stderr}"));
            }

            // Convert the PNG frame to the final thumbnail format (WebP).
            let img = image::open(&tmp_png)
                .map_err(|error| anyhow::anyhow!("failed to open ffmpeg frame: {error}"))?;
            img.save(&destination)
                .map_err(|error| anyhow::anyhow!("failed to save video thumbnail: {error}"))?;
            let _ = std::fs::remove_file(&tmp_png);

            Ok(())
        })
        .await
        .map_err(|error| anyhow::anyhow!("ffmpeg task panicked: {error}"))??;

        Ok(())
    }

    /// Copies the original file to `save_dir` using a human-readable name.
    ///
    /// The filename format is `{source}_{date}_{short_id}.{ext}`, e.g.
    /// `discord_2024-03-30_abc123ef.png`.
    pub async fn save_file(&self, entry: &MediaEntry, save_dir: &Path) -> Result<PathBuf> {
        std::fs::create_dir_all(save_dir)?;

        let source_path = self.content_path(entry)?;

        let extension = entry.media_type.extension();
        let date = entry.discovered_at.format("%Y-%m-%d");
        let short_id = &entry.id[..8.min(entry.id.len())];
        let filename = format!("{}_{}_{}.{}", entry.source, date, short_id, extension);
        let destination = save_dir.join(&filename);

        std::fs::copy(&source_path, &destination)?;

        Ok(destination)
    }

    /// Removes the original file, extracted content, thumbnail, and database entry.
    pub async fn delete_entry(&self, entry: &MediaEntry) -> Result<()> {
        // Remove original file; ignore errors if the file is already gone.
        if entry.original_path.exists() {
            if let Err(error) = std::fs::remove_file(&entry.original_path) {
                tracing::warn!(%error, path = %entry.original_path.display(), "failed to remove original file");
            }
        }

        // Remove extracted content if it exists.
        let content = self.content_dir.join(format!(
            "{}.{}",
            entry.id,
            entry.media_type.extension()
        ));
        if content.exists() {
            if let Err(error) = std::fs::remove_file(&content) {
                tracing::warn!(%error, path = %content.display(), "failed to remove extracted content");
            }
        }

        // Remove thumbnail; ignore errors if the thumbnail was never generated.
        let thumbnail = self.thumbnail_path(entry);
        if thumbnail.exists() {
            if let Err(error) = std::fs::remove_file(&thumbnail) {
                tracing::warn!(%error, path = %thumbnail.display(), "failed to remove thumbnail");
            }
        }

        db::delete_entry(&self.pool, entry.id.as_ref()).await?;

        Ok(())
    }

    /// Deletes all files in the thumbnail directory and returns the bytes freed.
    pub fn clear_all_thumbnails(&self) -> crate::Result<u64> {
        let mut freed = 0u64;
        if let Ok(entries) = std::fs::read_dir(&self.thumbnail_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if let Ok(meta) = entry.metadata() {
                    freed += meta.len();
                }
                if let Err(error) = std::fs::remove_file(&path) {
                    tracing::warn!(%error, path = %path.display(), "failed to remove thumbnail");
                }
            }
        }
        Ok(freed)
    }

    /// Returns the total size in bytes of all files in the thumbnail directory.
    pub fn thumbnail_dir_size(&self) -> u64 {
        std::fs::read_dir(&self.thumbnail_dir)
            .map(|entries| {
                entries
                    .flatten()
                    .filter_map(|entry| entry.metadata().ok())
                    .map(|meta| meta.len())
                    .sum()
            })
            .unwrap_or(0)
    }

    /// Removes thumbnails that no longer correspond to any entry in the database.
    pub async fn cleanup_thumbnails(&self) -> Result<()> {
        let read_dir = match std::fs::read_dir(&self.thumbnail_dir) {
            Ok(dir) => dir,
            Err(error) => {
                tracing::warn!(%error, path = %self.thumbnail_dir.display(), "failed to read thumbnail directory");
                return Ok(());
            }
        };

        for dir_entry in read_dir {
            let dir_entry = match dir_entry {
                Ok(entry) => entry,
                Err(error) => {
                    tracing::warn!(%error, "failed to read thumbnail directory entry");
                    continue;
                }
            };

            let file_path = dir_entry.path();
            let Some(stem) = file_path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };

            // Each thumbnail is named {entry_id}.webp — check whether the DB still knows it.
            match db::get_entry(&self.pool, stem).await {
                Ok(_) => {}
                Err(crate::error::DatabaseError::EntryNotFound { .. }) => {
                    if let Err(error) = std::fs::remove_file(&file_path) {
                        tracing::warn!(%error, path = %file_path.display(), "failed to remove orphaned thumbnail");
                    }
                }
                Err(error) => {
                    tracing::warn!(%error, "database error while checking thumbnail {stem}");
                }
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::db;
    use crate::providers::{EntryMetadata, MediaType, entry_id};
    use crate::settings::SourceConfig;

    use chrono::Utc;
    use std::sync::Arc;

    /// Writes a minimal but structurally valid 1×1 PNG to `path`.
    ///
    /// Bytes were verified by Python's `zlib` and `struct` modules to have
    /// correct chunk CRCs and a valid zlib-compressed IDAT payload.
    fn write_minimal_png(path: &Path) {
        #[rustfmt::skip]
        let bytes: &[u8] = &[
            0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A,   // PNG signature
            0x00, 0x00, 0x00, 0x0D,                             // IHDR length = 13
            0x49, 0x48, 0x44, 0x52,                             // "IHDR"
            0x00, 0x00, 0x00, 0x01,                             // width = 1
            0x00, 0x00, 0x00, 0x01,                             // height = 1
            0x08, 0x02, 0x00, 0x00, 0x00,                       // 8-bit RGB, no interlace
            0x90, 0x77, 0x53, 0xDE,                             // IHDR CRC
            0x00, 0x00, 0x00, 0x0C,                             // IDAT length = 12
            0x49, 0x44, 0x41, 0x54,                             // "IDAT"
            0x78, 0x9C, 0x63, 0xF8, 0xCF, 0xC0, 0x00, 0x00,   // zlib: filter=0, R=255, G=0, B=0
            0x03, 0x01, 0x01, 0x00,                             // zlib adler32
            0xC9, 0xFE, 0x92, 0xEF,                             // IDAT CRC
            0x00, 0x00, 0x00, 0x00,                             // IEND length = 0
            0x49, 0x45, 0x4E, 0x44,                             // "IEND"
            0xAE, 0x42, 0x60, 0x82,                             // IEND CRC
        ];
        std::fs::write(path, bytes).unwrap();
    }

    async fn make_engine(pool: SqlitePool, thumbnail_dir: &Path) -> CacheEngine {
        let content_dir = thumbnail_dir.parent().unwrap().join("content");
        CacheEngine::new(pool, thumbnail_dir.to_owned(), content_dir).unwrap()
    }

    #[tokio::test]
    async fn test_scan_saves_to_db() {
        let dir = tempfile::tempdir().unwrap();
        let thumbnail_dir = tempfile::tempdir().unwrap();
        let pool = db::connect_in_memory().await.unwrap();

        let png_path = dir.path().join("image.png");
        write_minimal_png(&png_path);

        let engine = make_engine(pool.clone(), thumbnail_dir.path()).await;

        let sources = vec![SourceConfig {
            source_type: "discord".to_string(),
            path: dir.path().to_owned(),
            enabled: true,
        }];

        let summary = engine.scan(&sources).await.unwrap();

        assert_eq!(summary.total, 1, "expected 1 entry from scan");
        assert_eq!(summary.by_source.get("discord"), Some(&1));

        // Verify the entry was actually persisted to the database.
        let entries = db::get_entries(
            &pool,
            &crate::db::EntryFilter::default(),
            &crate::db::SortOrder::NewestFirst,
            0,
            100,
        )
        .await
        .unwrap();

        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].source.as_ref(), "discord");
    }

    #[tokio::test]
    async fn test_scan_skips_disabled_sources() {
        let dir = tempfile::tempdir().unwrap();
        let thumbnail_dir = tempfile::tempdir().unwrap();
        let pool = db::connect_in_memory().await.unwrap();

        let png_path = dir.path().join("image.png");
        write_minimal_png(&png_path);

        let engine = make_engine(pool.clone(), thumbnail_dir.path()).await;

        let sources = vec![SourceConfig {
            source_type: "discord".to_string(),
            path: dir.path().to_owned(),
            enabled: false,
        }];

        let summary = engine.scan(&sources).await.unwrap();

        assert_eq!(summary.total, 0, "disabled source should not be scanned");

        let entries = db::get_entries(
            &pool,
            &crate::db::EntryFilter::default(),
            &crate::db::SortOrder::NewestFirst,
            0,
            100,
        )
        .await
        .unwrap();

        assert_eq!(entries.len(), 0);
    }

    #[tokio::test]
    async fn test_generate_image_thumbnail() {
        let dir = tempfile::tempdir().unwrap();
        let thumbnail_dir = tempfile::tempdir().unwrap();
        let pool = db::connect_in_memory().await.unwrap();

        let png_path = dir.path().join("image.png");
        write_minimal_png(&png_path);

        let engine = make_engine(pool, thumbnail_dir.path()).await;

        let entry = MediaEntry {
            id: entry_id("discord", &png_path),
            source: Arc::from("discord"),
            original_path: png_path.clone(),
            media_type: MediaType::Png,
            size: std::fs::metadata(&png_path).unwrap().len(),
            discovered_at: Utc::now(),
            metadata: EntryMetadata::default(),
        };

        let thumbnail_path = engine.generate_thumbnail(&entry).await.unwrap();

        assert!(thumbnail_path.exists(), "thumbnail webp file should exist");
        assert_eq!(
            thumbnail_path.extension().and_then(|ext| ext.to_str()),
            Some("webp"),
            "thumbnail should have .webp extension"
        );
    }

    #[tokio::test]
    async fn test_save_file() {
        let dir = tempfile::tempdir().unwrap();
        let save_dir = tempfile::tempdir().unwrap();
        let thumbnail_dir = tempfile::tempdir().unwrap();
        let pool = db::connect_in_memory().await.unwrap();

        let original_path = dir.path().join("media.png");
        write_minimal_png(&original_path);

        let engine = make_engine(pool, thumbnail_dir.path()).await;

        let entry = MediaEntry {
            id: entry_id("discord", &original_path),
            source: Arc::from("discord"),
            original_path: original_path.clone(),
            media_type: MediaType::Png,
            size: std::fs::metadata(&original_path).unwrap().len(),
            discovered_at: Utc::now(),
            metadata: EntryMetadata::default(),
        };

        let saved_path = engine.save_file(&entry, save_dir.path()).await.unwrap();

        assert!(saved_path.exists(), "saved file should exist");
        assert_eq!(
            saved_path.extension().and_then(|ext| ext.to_str()),
            Some("png"),
            "saved file should have .png extension matching original media type"
        );

        // Verify the filename uses the new {source}_{date}_{short_id}.{ext} format.
        let filename = saved_path.file_name().and_then(|n| n.to_str()).unwrap();
        assert!(
            filename.starts_with("discord_"),
            "filename should start with source: {filename}"
        );
        assert!(
            filename.ends_with(".png"),
            "filename should end with extension: {filename}"
        );
        // The filename should match the pattern source_YYYY-MM-DD_shortid.ext.
        let parts: Vec<&str> = filename.trim_end_matches(".png").split('_').collect();
        assert_eq!(parts.len(), 3, "filename should have 3 underscore-separated parts: {filename}");
        assert_eq!(parts[0], "discord");
        assert_eq!(parts[2].len(), 8, "short_id should be 8 chars: {filename}");
    }

    #[tokio::test]
    async fn test_clear_all_thumbnails() {
        let dir = tempfile::tempdir().unwrap();
        let thumbnail_dir = tempfile::tempdir().unwrap();
        let pool = db::connect_in_memory().await.unwrap();

        let png_path = dir.path().join("image.png");
        write_minimal_png(&png_path);

        let engine = make_engine(pool, thumbnail_dir.path()).await;

        let entry = MediaEntry {
            id: entry_id("discord", &png_path),
            source: Arc::from("discord"),
            original_path: png_path.clone(),
            media_type: MediaType::Png,
            size: std::fs::metadata(&png_path).unwrap().len(),
            discovered_at: Utc::now(),
            metadata: EntryMetadata::default(),
        };

        // Generate a thumbnail so the directory is non-empty.
        engine.generate_thumbnail(&entry).await.unwrap();
        let size_before = engine.thumbnail_dir_size();
        assert!(size_before > 0, "thumbnail directory should have content after generating a thumbnail");

        let freed = engine.clear_all_thumbnails().unwrap();
        assert_eq!(freed, size_before, "freed bytes should match the size before clearing");

        let size_after = engine.thumbnail_dir_size();
        assert_eq!(size_after, 0, "thumbnail directory should be empty after clearing");
    }
}
