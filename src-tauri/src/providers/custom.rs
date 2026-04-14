//! User-defined custom directory provider.

use crate::error::ProviderError;
use crate::providers::{DataSource, MediaEntry, scan_directory_for_media};

use std::future::Future;
use std::path::{Path, PathBuf};

/// Scans an arbitrary user-specified directory for media files.
pub struct CustomProvider {
    path: PathBuf,
}

impl CustomProvider {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }
}

impl DataSource for CustomProvider {
    fn id(&self) -> &str {
        "custom"
    }

    fn display_name(&self) -> &str {
        "Custom"
    }

    /// Custom providers have no fixed default path; the user supplies one at runtime.
    fn default_cache_path(&self) -> Option<PathBuf> {
        None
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
    fn test_custom_provider_id() {
        let provider = CustomProvider::new("/tmp/custom".into());
        assert_eq!(provider.id(), "custom");
        assert_eq!(provider.display_name(), "Custom");
        assert!(
            provider.default_cache_path().is_none(),
            "default_cache_path should return None for the custom provider"
        );
    }

    #[tokio::test]
    async fn test_custom_scan_multiple_types() {
        let dir = tempfile::tempdir().unwrap();

        // PNG magic bytes: 89 50 4E 47 0D 0A 1A 0A + padding.
        let png_path = dir.path().join("image.png");
        let mut png_file = std::fs::File::create(&png_path).unwrap();
        let mut png_bytes = vec![0x89u8, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
        png_bytes.extend(std::iter::repeat(0u8).take(100));
        png_file.write_all(&png_bytes).unwrap();

        // JPEG magic bytes: FF D8 FF E0 + padding.
        let jpeg_path = dir.path().join("photo.jpg");
        let mut jpeg_file = std::fs::File::create(&jpeg_path).unwrap();
        let mut jpeg_bytes = vec![0xFFu8, 0xD8, 0xFF, 0xE0];
        jpeg_bytes.extend(std::iter::repeat(0u8).take(100));
        jpeg_file.write_all(&jpeg_bytes).unwrap();

        // GIF magic bytes: 47 49 46 38 39 61 ("GIF89a") + padding.
        let gif_path = dir.path().join("animation.gif");
        let mut gif_file = std::fs::File::create(&gif_path).unwrap();
        let mut gif_bytes = vec![0x47u8, 0x49, 0x46, 0x38, 0x39, 0x61];
        gif_bytes.extend(std::iter::repeat(0u8).take(100));
        gif_file.write_all(&gif_bytes).unwrap();

        let provider = CustomProvider::new(dir.path().to_owned());
        let entries = provider.scan(dir.path()).await.unwrap();

        assert_eq!(entries.len(), 3, "expected exactly 3 media entries");

        let mut types: Vec<&crate::providers::MediaType> =
            entries.iter().map(|e| &e.media_type).collect();
        types.sort_by_key(|t| t.as_str());

        assert!(
            types.contains(&&crate::providers::MediaType::Png),
            "missing PNG entry"
        );
        assert!(
            types.contains(&&crate::providers::MediaType::Jpeg),
            "missing JPEG entry"
        );
        assert!(
            types.contains(&&crate::providers::MediaType::Gif),
            "missing GIF entry"
        );

        for entry in &entries {
            assert_eq!(entry.source.as_ref(), "custom");
        }
    }

    #[tokio::test]
    async fn test_custom_scan_empty_directory() {
        let dir = tempfile::tempdir().unwrap();

        let provider = CustomProvider::new(dir.path().to_owned());
        let entries = provider.scan(dir.path()).await.unwrap();

        assert_eq!(entries.len(), 0, "expected 0 entries for an empty directory");
    }

    #[tokio::test]
    async fn test_custom_scan_skips_subdirectories() {
        let dir = tempfile::tempdir().unwrap();

        // Create only a subdirectory — no media files directly inside it.
        let sub = dir.path().join("subdir");
        std::fs::create_dir(&sub).unwrap();

        let provider = CustomProvider::new(dir.path().to_owned());
        let entries = provider.scan(dir.path()).await.unwrap();

        // The shared scan helper recurses into subdirectories.  With no media
        // files anywhere in the tree the result must still be empty.
        assert_eq!(
            entries.len(),
            0,
            "expected 0 entries when the only item is an empty subdirectory"
        );
    }
}
