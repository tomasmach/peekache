# Peekache — Design Spec

Open-source Tauri desktop app for browsing, previewing, and managing cached and exported media from apps like Discord. Gallery-first experience — the primary use case is visually browsing media, with cache management and export as secondary features.

Spiritual successor to [cache-monkey](https://github.com/jamiepine/cache-monkey), rebuilt from scratch with Tauri, React, and a provider-based architecture.

## Tech Stack

| Layer | Technology |
|-------|-----------|
| Desktop shell | Tauri v2 |
| Backend | Rust |
| Frontend | React + TypeScript |
| Styling | Tailwind CSS |
| Database | SQLite via sqlx |
| Thumbnails | `image` crate (images), bundled `ffmpeg` sidecar (video) |

## Provider System

Module root: `src-tauri/src/providers.rs` (no `mod.rs`). Declares submodules and re-exports.

Each data source implements a `DataSource` trait:

```rust
pub trait DataSource: Send + Sync {
    /// Unique identifier, e.g. "discord".
    fn id(&self) -> &str;

    /// Human-readable name, e.g. "Discord".
    fn display_name(&self) -> &str;

    /// Returns the default cache directory for the current OS, if known.
    fn default_cache_path(&self) -> Option<PathBuf>;

    /// Scans a directory and returns discovered media files.
    fn scan(&self, path: &Path) -> Result<Vec<MediaEntry>>;
}
```

Each provider owns its extraction logic entirely. Discord's `scan()` reads raw cache files and sniffs magic bytes. A future Instagram provider might parse structured JSON exports. The trait just says "give me `Vec<MediaEntry>`" — how you get there is the provider's business.

### MediaEntry

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaEntry {
    id: Arc<str>,
    source: Arc<str>,
    original_path: PathBuf,
    media_type: MediaType,
    size: u64,
    discovered_at: chrono::DateTime<chrono::Utc>,
    metadata: EntryMetadata,
}
```

`EntryMetadata` carries optional rich data when the source provides it:

```rust
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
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
```

Discord fills in nothing. Future richer sources (Instagram, Google Takeout) fill in what they have. The UI shows whatever is available.

### MediaType

```rust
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
```

### Provider Errors

```rust
#[derive(Debug, thiserror::Error)]
pub enum ProviderError {
    #[error("cache directory not found: {path}")]
    CacheNotFound { path: PathBuf },
    #[error("failed to read file: {path}")]
    ReadFailed { path: PathBuf, #[source] source: std::io::Error },
    #[error(transparent)]
    Other(#[from] anyhow::Error),
}
```

### ProviderRegistry

Holds `Vec<Box<dyn DataSource>>`. Discord registered by default. Custom directories use a `CustomProvider` that does generic magic-byte scanning without app-specific knowledge.

### Adding a New Provider

1. `src-tauri/src/providers/<name>.rs` — implement `DataSource`, own all extraction logic
2. Register in `ProviderRegistry`
3. `src/providers/index.ts` — add frontend metadata entry (name, icon, color)
4. Optionally: provider-specific settings UI, extra Cargo dependencies, custom thumbnail handling

## Cache Engine

Module: `src-tauri/src/cache.rs`. Orchestrates scanning, thumbnails, and file operations.

```rust
pub struct CacheEngine {
    registry: ProviderRegistry,
    db: SqlitePool,
    thumbnail_dir: PathBuf,
    default_save_dir: PathBuf,
}
```

Operations:

- **scan** — iterates all enabled sources, calls `source.scan()`, deduplicates via `INSERT OR IGNORE` on entry `id`, stores to SQLite. Returns summary (count per source, total size).
- **get_entries** — SQL query with filters (source, media type, date range), sort order, offset/limit for infinite scroll batches.
- **get_thumbnail_path** — generates or returns cached thumbnail (see Thumbnail Generation).
- **get_preview_path** — returns full file as asset URL.
- **save_file** — copies original to `default_save_dir` with readable name (`discord_2024-03-30_abc123.png`).
- **export_file** — copies to user-picked directory via Tauri file dialog.
- **delete_file** — removes from original cache location, deletes entry from SQLite, removes thumbnail.
- **copy_to_clipboard** — reads file bytes, puts on system clipboard via Tauri clipboard API.

Non-critical failures during scan (single unreadable file) are logged with `tracing::warn!` and skipped.

## Thumbnail Generation

Performance-critical path. Thumbnails are lazy-generated on first request, not during scan.

**Images** (png, jpeg, gif, webp): Resized to 200px on the longer side using the `image` crate. Saved as WebP in thumbnail directory. Named `{entry_id}.webp`.

**GIFs**: First frame only, resized like a static image. No animation in grid.

**Videos** (mp4, webm): Frame extracted via bundled `ffmpeg` sidecar. Tauri's sidecar feature handles placing the binary per platform. Called via `tauri::process::Command::sidecar("ffmpeg")`.

**Cache invalidation**: Thumbnails keyed by entry `id` (hash of original path). Changed content gets a new `id` on re-scan, new thumbnail generated. Orphaned thumbnails cleaned up during scan.

## Database

SQLite via `sqlx` in Tauri's app data directory. One file: `peekache.db`. Migrations in `src-tauri/migrations/`.

```sql
CREATE TABLE media_entries (
    id TEXT PRIMARY KEY,
    source TEXT NOT NULL,
    original_path TEXT NOT NULL,
    media_type TEXT NOT NULL,
    size INTEGER NOT NULL,
    discovered_at TEXT NOT NULL,
    caption TEXT,
    author TEXT,
    original_date TEXT,
    source_url TEXT
);

CREATE INDEX idx_entries_source ON media_entries(source);
CREATE INDEX idx_entries_media_type ON media_entries(media_type);
CREATE INDEX idx_entries_discovered_at ON media_entries(discovered_at);
```

Entries persist across sessions — app opens instantly with previous results. Re-scan refreshes.

Settings stay as a JSON file — it's config, not queryable data.

## Tauri Commands (IPC)

Module: `src-tauri/src/commands.rs`. Thin wrappers delegating to `CacheEngine`.

| Command | Args | Returns |
|---------|------|---------|
| `scan` | — | `ScanSummary { total, by_source }` |
| `get_entries` | `offset, limit, filters, sort` | `Vec<MediaEntry>` |
| `get_sources` | — | `Vec<SourceInfo>` |
| `add_custom_directory` | `path` | `SourceInfo` |
| `remove_custom_directory` | `source_id` | — |
| `get_thumbnail_path` | `entry_id` | `String` (asset URL) |
| `get_preview_path` | `entry_id` | `String` (asset URL) |
| `save_file` | `entry_id` | `PathBuf` |
| `export_file` | `entry_id` | `Option<PathBuf>` |
| `delete_file` | `entry_id` | — |
| `copy_to_clipboard` | `entry_id` | — |
| `get_settings` | — | `AppSettings` |
| `update_settings` | `AppSettings` | — |

Errors at the command boundary map to user-facing strings. Internal context stays in logs.

## Error Handling

Top-level `Error` enum in `src-tauri/src/error.rs`:

```rust
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Provider(#[from] ProviderError),
    #[error(transparent)]
    Database(#[from] DatabaseError),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Other(#[from] anyhow::Error),
}

pub type Result<T> = std::result::Result<T, Error>;
```

`DatabaseError` in `db.rs`:

```rust
#[derive(Debug, thiserror::Error)]
pub enum DatabaseError {
    #[error("entry not found: {id}")]
    EntryNotFound { id: String },
    #[error(transparent)]
    Sqlx(#[from] sqlx::Error),
}
```

## Settings

JSON file in Tauri's app config directory.

```rust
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

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemePreference {
    Light,
    Dark,
    #[default]
    System,
}
```

On first launch: auto-detect Discord cache path, write default settings.

## Frontend Architecture

### Component Structure

```
src/
├── App.tsx                 — layout shell, theme provider
├── components/
│   ├── Gallery.tsx         — grid view, infinite scroll
│   ├── Thumbnail.tsx       — single tile, lazy image, media type badge
│   ├── Preview.tsx         — modal, full-size media, actions, metadata
│   ├── FilterBar.tsx       — type chips, source dropdown, date/sort
│   ├── Settings.tsx        — source management, directories, theme
│   ├── Sidebar.tsx         — navigation, scan button, source stats
│   └── TitleBar.tsx        — custom Tauri title bar
├── hooks/
│   ├── useCache.ts         — wraps Tauri invoke calls
│   ├── useTheme.ts         — system detection, preference, persistence
│   └── useInfiniteScroll.ts
├── lib/
│   └── tauri.ts            — typed invoke wrappers
├── providers/
│   └── index.ts            — provider metadata registry (id, name, icon, color)
└── styles/
    └── index.css           — Tailwind directives, theme custom properties
```

### Provider Metadata Registry

```typescript
interface ProviderMeta {
  id: string;
  displayName: string;
  icon: string;
  color: string;
}

const providers: Record<string, ProviderMeta> = {
  discord: {
    id: "discord",
    displayName: "Discord",
    icon: "/icons/discord.svg",
    color: "#5865F2",
  },
  custom: {
    id: "custom",
    displayName: "Custom",
    icon: "/icons/folder.svg",
    color: "#6B7280",
  },
};
```

### Theming

CSS custom properties toggled by `data-theme` attribute on `<html>`. On launch: check `localStorage` for saved preference, fall back to `prefers-color-scheme`. Toggle persists to `localStorage`.

No routing library — single-view app with modal for preview and slide-out/panel for settings.

## UX Flow

**Launch:**
1. Load settings, apply theme
2. Load cached entries from SQLite — gallery appears instantly
3. Sidebar shows sources with entry counts from last scan

**Gallery:**
- Sidebar: scan button, source list with toggles, entry counts, settings link
- Filter bar: media type chips (All, Images, Video, GIF), source dropdown, date range, sort (newest/oldest/largest/smallest)
- Grid of thumbnails with media type text badge (PNG, MP4, GIF, etc.) in corner of each tile
- Infinite scroll loading batches of ~50
- Entry count badge in bottom corner

**Preview modal (click thumbnail):**
- Large preview (image or video with playback controls)
- Info panel: file size, media type, source, discovered date, metadata if available
- Actions: Save, Export, Delete, Copy to Clipboard, Open in System Viewer, Show Original Location
- Arrow key navigation between entries (respects current filters)

**Settings:**
- Source management: auto-detected sources with toggle, add custom directory, remove per source
- Default save directory picker
- Theme toggle (System / Light / Dark)
- Clear thumbnails button with size indicator
- About section (version, GitHub link)

**Scan:**
- Sidebar scan button shows progress (spinner + file count)
- Gallery updates live as entries are inserted
- Toast notification with summary when done

## Project Structure

```
peekache/
├── src-tauri/
│   ├── Cargo.toml
│   ├── migrations/
│   │   └── 001_initial.sql
│   ├── src/
│   │   ├── main.rs
│   │   ├── lib.rs
│   │   ├── commands.rs
│   │   ├── cache.rs
│   │   ├── db.rs
│   │   ├── error.rs
│   │   ├── settings.rs
│   │   ├── providers.rs
│   │   └── providers/
│   │       ├── discord.rs
│   │       └── custom.rs
│   └── tauri.conf.json
├── src/
│   ├── App.tsx
│   ├── components/
│   │   ├── Gallery.tsx
│   │   ├── Thumbnail.tsx
│   │   ├── Preview.tsx
│   │   ├── FilterBar.tsx
│   │   ├── Settings.tsx
│   │   ├── Sidebar.tsx
│   │   └── TitleBar.tsx
│   ├── hooks/
│   │   ├── useCache.ts
│   │   ├── useTheme.ts
│   │   └── useInfiniteScroll.ts
│   ├── lib/
│   │   └── tauri.ts
│   ├── providers/
│   │   └── index.ts
│   └── styles/
│       └── index.css
├── package.json
├── tsconfig.json
├── tailwind.config.ts
└── README.md
```

## Scope — V1

V1 ships with:
- Discord provider only
- Custom directory provider
- Full gallery with infinite scroll, filtering, sorting
- Thumbnail generation for all media types (bundled ffmpeg)
- Preview modal with save/export/delete/copy/open actions
- SQLite persistence
- Light/dark theme with system default
- macOS, Windows, Linux builds

Explicitly not in V1:
- Other providers (Spotify, Slack, Instagram, etc.)
- Search by filename or metadata
- Favorites or collections
- Auto-scan on launch (on-demand only)
- Landing page or website
