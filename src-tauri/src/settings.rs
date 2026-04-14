//! Application settings load and save.

use anyhow::Context as _;
use serde::{Deserialize, Serialize};

use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    #[serde(default)]
    pub sources: Vec<SourceConfig>,
    #[serde(default = "default_save_dir")]
    pub default_save_dir: PathBuf,
    #[serde(default)]
    pub theme: ThemePreference,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceConfig {
    pub source_type: String,
    pub path: PathBuf,
    pub enabled: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ThemePreference {
    Light,
    Dark,
    #[default]
    System,
}

fn default_save_dir() -> PathBuf {
    dirs::picture_dir().unwrap_or_else(|| dirs::home_dir().unwrap_or_else(|| PathBuf::from(".")))
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            sources: Vec::new(),
            default_save_dir: default_save_dir(),
            theme: ThemePreference::default(),
        }
    }
}

impl AppSettings {
    pub fn load(path: &Path) -> crate::Result<Self> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let content = std::fs::read_to_string(path)
            .with_context(|| format!("failed to read settings from {}", path.display()))?;
        let settings = serde_json::from_str(&content)
            .with_context(|| format!("failed to parse settings from {}", path.display()))?;
        Ok(settings)
    }

    pub fn save(&self, path: &Path) -> crate::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("failed to create settings directory: {}", parent.display()))?;
        }
        let content = serde_json::to_string_pretty(self)
            .context("failed to serialize settings")?;
        std::fs::write(path, content)
            .with_context(|| format!("failed to write settings to {}", path.display()))?;
        Ok(())
    }

    pub fn with_discord_defaults(mut self) -> Self {
        use crate::providers::DataSource;
        let discord = crate::providers::DiscordProvider;
        if let Some(cache_path) = discord.default_cache_path() {
            self.sources.push(SourceConfig {
                source_type: "discord".to_string(),
                path: cache_path,
                enabled: true,
            });
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_settings() {
        let settings = AppSettings::default();
        assert!(settings.sources.is_empty());
        assert_eq!(settings.theme, ThemePreference::System);
    }

    #[test]
    fn test_settings_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");

        let mut settings = AppSettings::default();
        settings.sources.push(SourceConfig {
            source_type: "discord".to_string(),
            path: PathBuf::from("/some/cache/path"),
            enabled: true,
        });
        settings.theme = ThemePreference::Dark;

        settings.save(&path).unwrap();

        let loaded = AppSettings::load(&path).unwrap();
        assert_eq!(loaded.sources.len(), 1);
        assert_eq!(loaded.sources[0].source_type, "discord");
        assert_eq!(loaded.sources[0].path, PathBuf::from("/some/cache/path"));
        assert!(loaded.sources[0].enabled);
        assert_eq!(loaded.theme, ThemePreference::Dark);
    }

    #[test]
    fn test_settings_load_missing_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nonexistent.json");

        let settings = AppSettings::load(&path).unwrap();
        assert!(settings.sources.is_empty());
        assert_eq!(settings.theme, ThemePreference::System);
    }

    #[test]
    fn test_settings_serde_defaults() {
        let json = r#"{"sources": []}"#;
        let settings: AppSettings = serde_json::from_str(json).unwrap();
        assert!(settings.sources.is_empty());
        assert_eq!(settings.theme, ThemePreference::System);
    }
}
