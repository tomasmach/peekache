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
        // Discord stores its cache under the platform-specific user cache directory.
        let cache = dirs::cache_dir()?;
        Some(cache.join("discord").join("Cache").join("Cache_Data"))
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
