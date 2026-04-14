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
        tracing::warn!(source = source_id, path = %path.display(), "cache directory does not exist");
        return Err(ProviderError::CacheNotFound {
            path: path.to_owned(),
        });
    }

    tracing::debug!(source = source_id, path = %path.display(), "walking directory tree");
    let mut entries = Vec::new();
    let mut skipped: usize = 0;
    collect_media_entries(source_id, path, &mut entries, &mut skipped)?;
    tracing::debug!(source = source_id, found = entries.len(), skipped, "directory walk complete");
    Ok(entries)
}

fn collect_media_entries(
    source_id: &str,
    dir: &Path,
    entries: &mut Vec<MediaEntry>,
    skipped: &mut usize,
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
            collect_media_entries(source_id, &file_path, entries, skipped)?;
            continue;
        }

        let Some(media_type) = detect_media_type(&file_path) else {
            *skipped += 1;
            tracing::trace!(path = %file_path.display(), "file skipped — unrecognized type");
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
    // Try raw magic bytes first (works for regular media files).
    match infer::get_from_path(path) {
        Ok(Some(kind)) => {
            let mime = kind.mime_type();
            if let Some(media_type) = MediaType::from_mime(mime) {
                return Some(media_type);
            }
            tracing::trace!(path = %path.display(), mime, "known mime but unsupported media type");
            return None;
        }
        Ok(None) => {
            // No type from raw bytes — fall through to Chromium cache check.
        }
        Err(error) => {
            tracing::trace!(path = %path.display(), %error, "failed to read file for type detection");
            return None;
        }
    }

    // Fallback: try parsing as a Chromium Simple Cache entry.
    if let Some(media_type) = detect_media_type_chromium_cache(path) {
        return Some(media_type);
    }

    tracing::trace!(path = %path.display(), "no media type detected");
    None
}

/// Chromium Simple Cache header magic (`0xfcfb6d1ba7725c30`, little-endian).
const CHROMIUM_CACHE_MAGIC: u64 = 0xfcfb6d1ba7725c30;

/// Header size: magic(8) + version(4) + key_length(4) + key_hash(4) + padding(4).
/// The struct is padded to 24 bytes for uint64_t alignment.
const CHROMIUM_CACHE_HEADER_LEN: usize = 24;

/// Magic prefix found in Chromium v9 `_s` cache entries after the key.
/// These entries contain a 32-byte metadata block before the actual content.
const CHROMIUM_V9_META_MAGIC: u64 = 0xeb97bf016553676b;

/// Size of the v9 metadata block (magic(8) + zeros(8) + stream_info(16)).
const CHROMIUM_V9_META_LEN: u64 = 32;

/// Returns the byte offset where media content begins inside a Chromium Simple
/// Cache entry, or `None` if the file is not a cache entry.
///
/// Handles both v5 `_0` entries (content immediately after the key) and v9 `_s`
/// entries (32-byte metadata block between key and content).
pub(crate) fn chromium_content_offset(path: &Path) -> Option<u64> {
    use std::io::{Read, Seek, SeekFrom};

    let mut file = std::fs::File::open(path).ok()?;
    let mut header = [0u8; CHROMIUM_CACHE_HEADER_LEN];
    file.read_exact(&mut header).ok()?;

    let magic = u64::from_le_bytes(header[0..8].try_into().ok()?);
    if magic != CHROMIUM_CACHE_MAGIC {
        return None;
    }

    let key_length = u32::from_le_bytes(header[12..16].try_into().ok()?) as u64;
    if key_length > 10_000 {
        return None;
    }

    let mut offset = CHROMIUM_CACHE_HEADER_LEN as u64 + key_length;

    // v9 `_s` entries have a 32-byte metadata block after the key.
    file.seek(SeekFrom::Start(offset)).ok()?;
    let mut meta_magic_buf = [0u8; 8];
    if file.read_exact(&mut meta_magic_buf).is_ok() {
        let meta_magic = u64::from_le_bytes(meta_magic_buf);
        if meta_magic == CHROMIUM_V9_META_MAGIC {
            offset += CHROMIUM_V9_META_LEN;
        }
    }

    Some(offset)
}

/// Attempt to detect media type inside a Chromium Simple Cache entry.
fn detect_media_type_chromium_cache(path: &Path) -> Option<MediaType> {
    use std::io::{Read, Seek, SeekFrom};

    let offset = chromium_content_offset(path)?;
    let mut file = std::fs::File::open(path).ok()?;
    file.seek(SeekFrom::Start(offset)).ok()?;

    let mut buf = [0u8; 8192];
    let n = file.read(&mut buf).ok()?;
    if n == 0 {
        return None;
    }

    let kind = infer::get(&buf[..n])?;
    MediaType::from_mime(kind.mime_type())
}

/// Read the raw media content bytes from a file.
///
/// If the file is a Chromium Simple Cache entry, the cache header and key are
/// stripped and only the response body is returned. Regular files are read as-is.
pub fn read_content_bytes(path: &Path) -> std::io::Result<Vec<u8>> {
    use std::io::{Read, Seek, SeekFrom};

    if let Some(offset) = chromium_content_offset(path) {
        let mut file = std::fs::File::open(path)?;
        file.seek(SeekFrom::Start(offset))?;
        let mut buf = Vec::new();
        file.read_to_end(&mut buf)?;
        Ok(buf)
    } else {
        std::fs::read(path)
    }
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

    /// Build a fake Chromium v5 `_0` cache entry (header + key + raw content).
    fn make_v5_cache_entry(key: &[u8], content: &[u8]) -> Vec<u8> {
        let mut buf = Vec::new();
        buf.extend_from_slice(&CHROMIUM_CACHE_MAGIC.to_le_bytes());
        buf.extend_from_slice(&5u32.to_le_bytes()); // version 5
        buf.extend_from_slice(&(key.len() as u32).to_le_bytes());
        buf.extend_from_slice(&0u32.to_le_bytes()); // key_hash
        buf.extend_from_slice(&0u32.to_le_bytes()); // padding
        buf.extend_from_slice(key);
        buf.extend_from_slice(content);
        buf
    }

    /// Build a fake Chromium v9 `_s` cache entry (header + key + 32-byte meta + content).
    fn make_v9_cache_entry(key: &[u8], content: &[u8]) -> Vec<u8> {
        let mut buf = Vec::new();
        buf.extend_from_slice(&CHROMIUM_CACHE_MAGIC.to_le_bytes());
        buf.extend_from_slice(&9u32.to_le_bytes()); // version 9
        buf.extend_from_slice(&(key.len() as u32).to_le_bytes());
        buf.extend_from_slice(&0u32.to_le_bytes()); // key_hash
        buf.extend_from_slice(&0u32.to_le_bytes()); // padding
        buf.extend_from_slice(key);
        // 32-byte v9 metadata block
        buf.extend_from_slice(&CHROMIUM_V9_META_MAGIC.to_le_bytes());
        buf.extend_from_slice(&[0u8; 24]);
        buf.extend_from_slice(content);
        buf
    }

    #[test]
    fn chromium_v5_content_offset_is_header_plus_key() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("entry_0");
        let key = b"1/0/https://cdn.discordapp.com/emojis/123.webp";
        std::fs::write(&path, make_v5_cache_entry(key, b"CONTENT")).unwrap();

        let offset = chromium_content_offset(&path).unwrap();
        assert_eq!(offset, (CHROMIUM_CACHE_HEADER_LEN + key.len()) as u64);

        let content = read_content_bytes(&path).unwrap();
        assert!(content.starts_with(b"CONTENT"));
    }

    #[test]
    fn chromium_v9_content_offset_skips_metadata() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("entry_s");
        let key = b"1/0/https://cdn.discordapp.com/attachments/123/video.mp4";

        // Minimal MP4 ftyp box
        let mut mp4_content = vec![0u8; 4]; // box size placeholder
        mp4_content.extend_from_slice(b"ftypisom");
        let box_size = mp4_content.len() as u32;
        mp4_content[..4].copy_from_slice(&box_size.to_be_bytes());

        std::fs::write(&path, make_v9_cache_entry(key, &mp4_content)).unwrap();

        let offset = chromium_content_offset(&path).unwrap();
        let expected = CHROMIUM_CACHE_HEADER_LEN as u64
            + key.len() as u64
            + CHROMIUM_V9_META_LEN;
        assert_eq!(offset, expected);

        let content = read_content_bytes(&path).unwrap();
        assert_eq!(&content[4..8], b"ftyp");
    }

    #[test]
    fn chromium_v9_entry_detects_mp4() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("video_s");
        let key = b"1/0/https://cdn.discordapp.com/attachments/123/clip.mp4";

        // Minimal MP4: ftyp box with "isom" brand (recognized by infer)
        let mut mp4 = Vec::new();
        mp4.extend_from_slice(&20u32.to_be_bytes()); // box size
        mp4.extend_from_slice(b"ftypisom");          // type + brand
        mp4.extend_from_slice(&0u32.to_be_bytes());  // minor version
        mp4.extend_from_slice(b"isom");              // compatible brand
        mp4.extend_from_slice(&[0u8; 100]);          // padding

        std::fs::write(&path, make_v9_cache_entry(key, &mp4)).unwrap();

        let detected = detect_media_type(&path);
        assert_eq!(detected, Some(MediaType::Mp4));
    }
}
