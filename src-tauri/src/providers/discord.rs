//! Discord media cache provider.

use crate::error::ProviderError;
use crate::providers::{DataSource, MediaEntry, scan_directory_for_media};

use std::future::Future;
use std::path::{Path, PathBuf};

/// Scans the Discord media cache directory for images and videos.
pub struct DiscordProvider;

impl DiscordProvider {
    pub fn new() -> Self {
        Self
    }
}

impl Default for DiscordProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl DataSource for DiscordProvider {
    fn id(&self) -> &str {
        "discord"
    }

    fn display_name(&self) -> &str {
        "Discord"
    }

    fn default_cache_path(&self) -> Option<PathBuf> {
        let path = dirs::config_dir()?.join("discord/Cache/Cache_Data");
        if path.exists() { Some(path) } else { None }
    }

    fn scan(
        &self,
        path: &Path,
    ) -> impl Future<Output = Result<Vec<MediaEntry>, ProviderError>> + Send {
        let source_id = self.id().to_owned();
        let path = path.to_owned();
        async move { scan_directory_for_media(&source_id, &path).await }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::io::Write as _;

    #[test]
    fn test_discord_provider_id() {
        let provider = DiscordProvider::new();
        assert_eq!(provider.id(), "discord");
        assert_eq!(provider.display_name(), "Discord");
    }

    #[test]
    fn test_discord_default_cache_path_format() {
        let provider = DiscordProvider::new();
        if let Some(path) = provider.default_cache_path() {
            let path_str = path.to_string_lossy().to_lowercase();
            assert!(path_str.contains("discord"), "path should contain 'discord': {path_str}");
            assert!(path_str.contains("cache"), "path should contain 'cache': {path_str}");
        }
        // If None, Discord is not installed — that is a valid outcome on CI.
    }

    #[tokio::test]
    async fn test_discord_scan_with_fixture() {
        let dir = tempfile::tempdir().unwrap();

        // Write a minimal valid PNG (magic bytes + 100 zero bytes).
        let png_path = dir.path().join("image.png");
        let mut png_file = std::fs::File::create(&png_path).unwrap();
        let mut png_bytes = vec![0x89u8, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
        png_bytes.extend(std::iter::repeat(0u8).take(100));
        png_file.write_all(&png_bytes).unwrap();

        // Write a plain text file that should be ignored.
        let text_path = dir.path().join("notes.txt");
        std::fs::write(&text_path, "hello world").unwrap();

        let provider = DiscordProvider::new();
        let entries = provider.scan(dir.path()).await.unwrap();

        assert_eq!(entries.len(), 1, "expected exactly 1 media entry");
        assert_eq!(entries[0].media_type, crate::providers::MediaType::Png);
        assert_eq!(entries[0].source.as_ref(), "discord");
    }
}
