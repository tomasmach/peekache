//! Media provider trait, registry, and shared scanning utilities.

mod custom;
mod discord;

pub use custom::CustomProvider;
pub use discord::DiscordProvider;

use crate::error::ProviderError;

use chrono::Utc;
use serde::{Deserialize, Serialize};

use std::collections::HashMap;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Unique identifier for a media entry, derived from source and path via FNV-1a hash.
pub type EntryId = Arc<str>;

/// Stable identifier for a provider source (e.g. "discord", "custom").
pub type SourceId = Arc<str>;

/// A discovered media item from a provider.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaEntry {
    pub id: EntryId,
    pub source: SourceId,
    pub original_path: PathBuf,
    pub media_type: MediaType,
    pub size: u64,
    pub discovered_at: chrono::DateTime<Utc>,
    pub metadata: EntryMetadata,
}

/// Optional metadata attached to a media entry.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct EntryMetadata {
    #[serde(default)]
    pub caption: Option<String>,
    #[serde(default)]
    pub author: Option<String>,
    #[serde(default)]
    pub original_date: Option<chrono::DateTime<chrono::Utc>>,
    #[serde(default)]
    pub source_url: Option<String>,
}

/// Supported media types detected via magic bytes.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MediaType {
    Png,
    Jpeg,
    Gif,
    Webp,
    Mp4,
    Webm,
}

impl MediaType {
    pub fn as_str(&self) -> &'static str {
        match self {
            MediaType::Png => "png",
            MediaType::Jpeg => "jpeg",
            MediaType::Gif => "gif",
            MediaType::Webp => "webp",
            MediaType::Mp4 => "mp4",
            MediaType::Webm => "webm",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "png" => Some(MediaType::Png),
            "jpeg" => Some(MediaType::Jpeg),
            "gif" => Some(MediaType::Gif),
            "webp" => Some(MediaType::Webp),
            "mp4" => Some(MediaType::Mp4),
            "webm" => Some(MediaType::Webm),
            _ => None,
        }
    }

    pub fn extension(&self) -> &'static str {
        match self {
            MediaType::Png => "png",
            MediaType::Jpeg => "jpg",
            MediaType::Gif => "gif",
            MediaType::Webp => "webp",
            MediaType::Mp4 => "mp4",
            MediaType::Webm => "webm",
        }
    }

    /// Map a MIME type string to a MediaType variant.
    pub fn from_mime(mime: &str) -> Option<Self> {
        match mime {
            "image/png" => Some(MediaType::Png),
            "image/jpeg" => Some(MediaType::Jpeg),
            "image/gif" => Some(MediaType::Gif),
            "image/webp" => Some(MediaType::Webp),
            "video/mp4" => Some(MediaType::Mp4),
            "video/webm" => Some(MediaType::Webm),
            _ => None,
        }
    }
}

/// A registered data source that can scan for media entries.
pub trait DataSource: Send + Sync {
    /// Stable identifier for this source (e.g. "discord").
    fn id(&self) -> &str;

    /// Human-readable name shown in the UI.
    fn display_name(&self) -> &str;

    /// Default filesystem path where this app caches media.
    fn default_cache_path(&self) -> Option<PathBuf>;

    /// Walk the cache directory and return discovered media entries.
    fn scan(
        &self,
        path: &Path,
    ) -> impl Future<Output = Result<Vec<MediaEntry>, ProviderError>> + Send;
}

/// Registry of all registered data sources.
pub struct ProviderRegistry {
    providers: HashMap<Arc<str>, Arc<dyn DataSourceDyn>>,
}

impl ProviderRegistry {
    pub fn new() -> Self {
        Self {
            providers: HashMap::new(),
        }
    }

    /// Register a provider. Replaces any existing provider with the same id.
    pub fn register(&mut self, provider: impl DataSource + 'static) {
        let id: Arc<str> = Arc::from(provider.id());
        self.providers.insert(id, Arc::new(DataSourceDynWrapper(provider)));
    }

    /// Look up a provider by its stable id.
    pub fn get(&self, id: &str) -> Option<Arc<dyn DataSourceDyn>> {
        self.providers.get(id).cloned()
    }

    /// List all registered providers in arbitrary order.
    pub fn list(&self) -> Vec<Arc<dyn DataSourceDyn>> {
        self.providers.values().cloned().collect()
    }
}

impl Default for ProviderRegistry {
    fn default() -> Self {
        Self::new()
    }
}

/// Object-safe version of DataSource used for dynamic dispatch inside the registry.
pub trait DataSourceDyn: Send + Sync {
    fn id(&self) -> &str;
    fn display_name(&self) -> &str;
    fn default_cache_path(&self) -> Option<PathBuf>;
    fn scan_boxed<'a>(
        &'a self,
        path: &'a Path,
    ) -> std::pin::Pin<Box<dyn Future<Output = Result<Vec<MediaEntry>, ProviderError>> + Send + 'a>>;
}

struct DataSourceDynWrapper<T: DataSource>(T);

impl<T: DataSource> DataSourceDyn for DataSourceDynWrapper<T> {
    fn id(&self) -> &str {
        self.0.id()
    }

    fn display_name(&self) -> &str {
        self.0.display_name()
    }

    fn default_cache_path(&self) -> Option<PathBuf> {
        self.0.default_cache_path()
    }

    fn scan_boxed<'a>(
        &'a self,
        path: &'a Path,
    ) -> std::pin::Pin<Box<dyn Future<Output = Result<Vec<MediaEntry>, ProviderError>> + Send + 'a>>
    {
        Box::pin(self.0.scan(path))
    }
}

/// Compute a deterministic 16-character hex entry ID using FNV-1a hash.
pub fn entry_id(source: &str, path: &Path) -> EntryId {
    const FNV_OFFSET: u64 = 14695981039346656037;
    const FNV_PRIME: u64 = 1099511628211;

    let mut hash = FNV_OFFSET;
    for byte in source.as_bytes() {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    // Separator byte to avoid collisions between source/path combinations.
    hash ^= b'/' as u64;
    hash = hash.wrapping_mul(FNV_PRIME);
    for byte in path.to_string_lossy().as_bytes() {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(FNV_PRIME);
    }

    Arc::from(format!("{:016x}", hash).as_str())
}

/// Walk `path` and return a MediaEntry for every file whose magic bytes match
/// a supported media type.
pub async fn scan_directory_for_media(
    source_id: &str,
    path: &Path,
) -> Result<Vec<MediaEntry>, ProviderError> {
    if !path.exists() {
        return Err(ProviderError::CacheNotFound {
            path: path.to_owned(),
        });
    }

    let mut entries = Vec::new();
    collect_media_entries(source_id, path, &mut entries)?;
    Ok(entries)
}

fn collect_media_entries(
    source_id: &str,
    dir: &Path,
    entries: &mut Vec<MediaEntry>,
) -> Result<(), ProviderError> {
    let read_dir = std::fs::read_dir(dir).map_err(|source| ProviderError::ReadFailed {
        path: dir.to_owned(),
        source,
    })?;

    for dir_entry in read_dir {
        let dir_entry = dir_entry.map_err(|source| ProviderError::ReadFailed {
            path: dir.to_owned(),
            source,
        })?;
        let file_path = dir_entry.path();

        if file_path.is_dir() {
            collect_media_entries(source_id, &file_path, entries)?;
            continue;
        }

        let Some(media_type) = detect_media_type(&file_path) else {
            continue;
        };

        let size = file_path
            .metadata()
            .map(|meta| meta.len())
            .unwrap_or(0);

        let id = entry_id(source_id, &file_path);

        entries.push(MediaEntry {
            id,
            source: Arc::from(source_id),
            original_path: file_path,
            media_type,
            size,
            discovered_at: Utc::now(),
            metadata: EntryMetadata::default(),
        });
    }

    Ok(())
}

fn detect_media_type(path: &Path) -> Option<MediaType> {
    let kind = infer::get_from_path(path).ok()??;
    MediaType::from_mime(kind.mime_type())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entry_id_is_deterministic() {
        let path = Path::new("/some/path/image.png");
        let id1 = entry_id("discord", path);
        let id2 = entry_id("discord", path);
        assert_eq!(id1, id2);
        assert_eq!(id1.len(), 16);
    }

    #[test]
    fn entry_id_differs_by_source() {
        let path = Path::new("/some/path/image.png");
        let discord_id = entry_id("discord", path);
        let custom_id = entry_id("custom", path);
        assert_ne!(discord_id, custom_id);
    }

    #[test]
    fn media_type_roundtrip() {
        for variant in [
            MediaType::Png,
            MediaType::Jpeg,
            MediaType::Gif,
            MediaType::Webp,
            MediaType::Mp4,
            MediaType::Webm,
        ] {
            let s = variant.as_str();
            let parsed = MediaType::from_str(s).expect("roundtrip failed");
            assert_eq!(parsed, variant);
        }
    }

    #[test]
    fn media_type_from_mime() {
        assert_eq!(MediaType::from_mime("image/png"), Some(MediaType::Png));
        assert_eq!(MediaType::from_mime("image/jpeg"), Some(MediaType::Jpeg));
        assert_eq!(MediaType::from_mime("image/gif"), Some(MediaType::Gif));
        assert_eq!(MediaType::from_mime("image/webp"), Some(MediaType::Webp));
        assert_eq!(MediaType::from_mime("video/mp4"), Some(MediaType::Mp4));
        assert_eq!(MediaType::from_mime("video/webm"), Some(MediaType::Webm));
        assert_eq!(MediaType::from_mime("application/octet-stream"), None);
    }

    #[test]
    fn registry_register_and_get() {
        let mut registry = ProviderRegistry::new();
        registry.register(DiscordProvider::new());
        registry.register(CustomProvider::new("/tmp/custom".into()));

        assert!(registry.get("discord").is_some());
        assert!(registry.get("custom").is_some());
        assert!(registry.get("nonexistent").is_none());

        let all = registry.list();
        assert_eq!(all.len(), 2);
    }

    #[tokio::test]
    async fn scan_nonexistent_directory_returns_error() {
        let result = scan_directory_for_media("discord", Path::new("/nonexistent/path/xyz")).await;
        assert!(matches!(result, Err(ProviderError::CacheNotFound { .. })));
    }
}
