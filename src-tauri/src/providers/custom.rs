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
        "Custom Folder"
    }

    fn default_cache_path(&self) -> Option<PathBuf> {
        Some(self.path.clone())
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
