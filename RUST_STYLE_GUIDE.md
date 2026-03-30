# Rust Style Guide

Conventions for Peekache. Follow these exactly. When in doubt, consistency with existing code wins over personal preference.

## Project Structure

Tauri v2 desktop app. Rust backend in `src-tauri/`, React frontend in `src/`. Library root is `src-tauri/src/lib.rs`, binary entry is `src-tauri/src/main.rs`.

```
src-tauri/src/
├── main.rs             — binary entry, calls lib::run()
├── lib.rs              — module declarations, re-exports, Tauri setup
├── error.rs            — top-level Error enum, Result alias
├── commands.rs         — Tauri #[command] handlers
├── cache.rs            — CacheEngine: scan, thumbnails, file ops
├── db.rs               — SQLite connection, queries, migrations
├── settings.rs         — AppSettings load/save from JSON
├── providers.rs        — DataSource trait, types, registry, shared scan helper
└── providers/
    ├── discord.rs      — Discord cache provider
    └── custom.rs       — generic directory scanner
```

Never create `mod.rs` files. Use `src-tauri/src/providers.rs` as the module root, not `src-tauri/src/providers/mod.rs`. The module root file contains `mod` declarations and re-exports:

```rust
mod custom;
mod discord;

pub use custom::CustomProvider;
pub use discord::DiscordProvider;
```

Prefer implementing functionality in existing files unless it's a new logical component. Don't create many small files.

## Lint Configuration

Enforce these clippy lints in `Cargo.toml`:

```toml
[lints.clippy]
dbg_macro = "forbid"
todo = "forbid"
unimplemented = "forbid"
```

`dbg!` and `todo!`/`unimplemented!` should never ship. Use `tracing::debug!` for debug output. Use `// TODO:` comments for tracked future work instead of `todo!()` panics.

## Imports

Grouped into tiers separated by blank lines. Alphabetical within each tier.

```rust
// 1. Crate-local imports
use crate::db;
use crate::error::ProviderError;
use crate::providers::{MediaEntry, MediaType, ProviderRegistry};

// 2. External crates (alphabetical by crate name)
use anyhow::Context as _;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

// 3. Standard library
use std::path::{Path, PathBuf};
use std::sync::Arc;
```

Key patterns:
- **Suppress unused trait warnings with `as _`:** `use anyhow::Context as _;`, `use tauri::Manager as _;`
- **Group nested imports** into `{}` blocks from the same crate
- **Alias long crate names** when it improves readability

## Naming

| Kind | Convention | Examples |
|------|-----------|----------|
| Variables | `snake_case`, full words, no abbreviations | `cache_engine`, `entry_filter`, `thumbnail_dir` |
| Functions (actions) | `snake_case`, verb-first | `scan_directory`, `save_entries`, `generate_thumbnail` |
| Functions (getters) | `snake_case`, noun-first | `fn pool(&self)`, `fn thumbnail_path(&self)` |
| Boolean getters | `is_`/`has_` prefix | `fn is_video(&self)` |
| Types | `PascalCase`, descriptive, no abbreviations | `CacheEngine`, `MediaEntry`, `ProviderRegistry` |
| Constants | `SCREAMING_SNAKE_CASE` | `FNV_OFFSET`, `FNV_PRIME` |
| Type aliases | `type` keyword for clarity | `pub type EntryId = Arc<str>;` |

Never abbreviate variable names. `entry` not `e`, `source` not `src`, `thumbnail` not `thumb`. Common abbreviations like `config` are fine when universally understood.

## Struct Definitions

**Derive ordering:** `Debug`, `Clone`, then serialization/comparison traits.

```rust
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
```

**Field ordering convention:**
1. Identity fields (`id`, `name`)
2. State/data fields
3. Handles to shared resources (`pool`, `registry`)
4. Configuration (`thumbnail_dir`, `default_save_dir`)
5. Internal state

```rust
pub struct CacheEngine {
    registry: ProviderRegistry,
    pool: SqlitePool,
    thumbnail_dir: PathBuf,
}
```

**Struct initialization** uses shorthand when variable names match fields:

```rust
Self {
    registry,
    pool,
    thumbnail_dir,
}
```

## Visibility

Fields are private by default. Use `pub(crate)` for internal cross-module access. Only use `pub` for types and methods that form the actual public API.

```rust
pub struct CacheEngine {
    registry: ProviderRegistry,       // private
    pool: SqlitePool,                 // private
    thumbnail_dir: PathBuf,           // private
}

// pub(crate) for modules used across the crate
pub(crate) mod db;
pub(crate) mod cache;
```

## Comments

Comments explain **why**, never **what**. No organizational or summary comments. No section-divider comments. No comments documenting removed code during refactors.

**Module-level doc comments (`//!`)** at the top of every file. One line describing the module's purpose:

```rust
//! Core cache scanning, thumbnail generation, and file operations.
```

```rust
//! Media provider trait, registry, and shared scanning utilities.
```

```rust
// Good: explains non-obvious behavior
// FNV-1a produces a deterministic 64-bit hash suitable for entry deduplication
// without needing a cryptographic hash library.
let hash = fnv1a_hash(input.as_bytes());

// Bad: restates the code
// Save the entry to the database
db::save_entries(&pool, &entries).await?;
```

**Doc comments (`///`)** on public APIs and constants that benefit from context:

```rust
/// Unique identifier for a media entry, derived from source and path via FNV-1a hash.
pub type EntryId = Arc<str>;
```

**TODO comments** for tracked future work:

```rust
// TODO: Add per-source scan throttling.
```

Frame comments in a timeless, neutral way. Avoid `CRITICAL:`, `IMPORTANT FIX:`, or alarmist language.

## Error Handling

**Error organization:** Define a top-level `Error` enum in `src-tauri/src/error.rs` that wraps domain-specific error types via `#[from]`. The crate root re-exports a `Result` type alias:

```rust
// src-tauri/src/error.rs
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

The `Error` type implements `serde::Serialize` for Tauri command compatibility — serialized as the Display string.

```rust
// src-tauri/src/lib.rs
pub use error::{Error, Result};
```

Never silently discard errors with `let _ =`. Always handle them.

**Propagate with `?`:**
```rust
let entry = db::get_entry(&pool, &entry_id).await?;
```

**Add context with `.context()`:**
```rust
let pool = db::connect(&db_path)
    .await
    .context("failed to connect to database")?;
```

**Log non-critical failures with `tracing`:**
```rust
if let Err(error) = std::fs::remove_file(&thumb_path) {
    tracing::warn!(%error, "failed to delete thumbnail");
}
```

**Custom error enums with `thiserror`:**
```rust
#[derive(Debug, thiserror::Error)]
pub enum ProviderError {
    #[error("cache directory not found: {path}")]
    CacheNotFound { path: PathBuf },
    #[error("failed to read file: {path}")]
    ReadFailed {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error(transparent)]
    Other(#[from] anyhow::Error),
}
```

Use `anyhow::Result` for application-level code where callers don't need to match on specific variants. Use `thiserror` enums when callers need to handle specific failure modes differently.

## Function Signatures

**Parameter ordering:**
1. `&self` / `&mut self`
2. Primary data parameters
3. Shared resource handles
4. Configuration/options

```rust
pub async fn scan(
    &self,
    sources: &[SourceConfig],
) -> crate::Result<ScanSummary>
```

**Unused parameters** use `_` prefix:
```rust
fn default_cache_path(&self) -> Option<PathBuf> { None }
```

**Generics** use `impl Trait` in argument position:
```rust
pub fn new(title: impl Into<String>) -> Self
```

## Async Patterns

Peekache runs on tokio (via Tauri). Tauri commands are async by default.

**`tokio::task::spawn_blocking` for CPU-bound or synchronous I/O:**
```rust
let thumbnail = tokio::task::spawn_blocking(move || {
    let img = image::open(&source_path)?;
    let thumb = img.thumbnail(200, 200);
    thumb.save(&dest_path)?;
    Ok::<_, anyhow::Error>(dest_path)
}).await??;
```

**Provider scanning is async with blocking I/O internally:**
```rust
pub trait DataSource: Send + Sync {
    fn scan(&self, path: &Path)
        -> impl Future<Output = Result<Vec<MediaEntry>, ProviderError>> + Send;
}
```

When a trait needs to be object-safe (used as `dyn Trait`), provide a companion `Dyn` trait with a blanket impl that boxes the future:

```rust
pub trait DataSourceDyn: Send + Sync {
    fn scan_boxed<'a>(
        &'a self, path: &'a Path,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<MediaEntry>, ProviderError>> + Send + 'a>>;
}

impl<T: DataSource> DataSourceDyn for T {
    fn scan_boxed<'a>(
        &'a self, path: &'a Path,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<MediaEntry>, ProviderError>> + Send + 'a>> {
        Box::pin(self.scan(path))
    }
}
```

## Tauri Command Patterns

Commands are async functions with `#[tauri::command]`, using `State<'_, T>` for managed state:

```rust
#[tauri::command]
pub async fn scan(
    engine: State<'_, CacheEngine>,
    settings: State<'_, Mutex<AppSettings>>,
) -> Result<ScanSummary, Error> {
    let settings = settings.lock().await;
    engine.scan(&settings.sources).await
}
```

Use `tokio::sync::Mutex` for async state access (not `std::sync::Mutex`).

## Serde Patterns

**`#[serde(default)]` for backward-compatible deserialization:**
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
```

**`#[serde(rename_all = "snake_case")]` for enum variants:**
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

## Database Patterns

SQLite via `sqlx` for all persistent data. One database file (`peekache.db`) in Tauri's app data directory.

```rust
pub async fn connect(path: &Path) -> Result<SqlitePool, DatabaseError> {
    let options = SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(true);

    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect_with(options)
        .await?;

    sqlx::query(include_str!("../migrations/001_initial.sql"))
        .execute(&pool)
        .await?;

    Ok(pool)
}
```

Queries live in the modules that use them. `db.rs` has entry queries, `cache.rs` orchestrates through `db` functions.

**Dynamic query building with `sqlx`:**
```rust
let mut query = String::from("SELECT ... FROM media_entries WHERE 1=1");
if let Some(source) = &filter.source {
    query.push_str(" AND source = ?");
}
// bind in order
```

Settings stay as a JSON file — it's config, not queryable data.

## String Handling

- **`Arc<str>`** for immutable string IDs shared across contexts: `pub type EntryId = Arc<str>;`
- **`String`** for owned mutable data
- **`&str`** for borrowed references
- **`format!`** for string construction
- **`.into()`** for conversions where the target type is unambiguous

## Iterators

**Chained iterator methods** are the preferred way to transform collections:
```rust
let counts: HashMap<String, usize> = sources
    .iter()
    .filter(|s| s.enabled)
    .map(|s| (s.source_type.clone(), 0))
    .collect();
```

**Turbofish on `.collect()`** to specify the target type:
```rust
.collect::<Vec<_>>()
.collect::<HashMap<_, _>>()
```

## Logging and Tracing

Use the `tracing` crate. Structure log fields as key-value pairs.

```rust
tracing::info!(source = %source_type, count, "scan complete for source");
tracing::warn!(%error, path = %path.display(), "failed to detect file type");
tracing::error!(%error, "cache engine initialization failed");
```

**Log levels:**
- `error` — something is broken and needs attention
- `warn` — something failed but the system can continue (e.g., single unreadable file during scan)
- `info` — significant lifecycle events (app started, scan complete)
- `debug` — detailed operational info (thumbnail generated, entry saved)
- `trace` — very verbose (full file paths, raw data)

## Panics

Avoid functions that panic. Prefer `?` for error propagation.

- Never use `.unwrap()` on `Result` or `Option` in production code
- Prefer `.get()` or iterators over `collection[index]`
- `.expect("description")` is acceptable only when the invariant is truly guaranteed by construction (e.g., hardcoded regex compilation, infallible conversions, tracing directive parsing)

## Unsafe

Don't use `unsafe`. If you think you need it, you probably don't.

## Testing

**Test module placement:**
```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn save_and_get_entry() {
        let pool = connect_in_memory().await.unwrap();
        let entry = make_entry("abc123", "discord", MediaType::Png);
        save_entries(&pool, &[entry.clone()]).await.unwrap();

        let loaded = get_entry(&pool, "abc123").await.unwrap();
        assert_eq!(loaded.id.as_ref(), "abc123");
    }
}
```

Note: `.unwrap()` is acceptable in tests.

**Common test setup helpers:**
```rust
fn make_entry(id: &str, source: &str, media_type: MediaType) -> MediaEntry {
    MediaEntry {
        id: Arc::from(id),
        source: Arc::from(source),
        original_path: PathBuf::from(format!("/tmp/{id}.png")),
        media_type,
        size: 1024,
        discovered_at: Utc::now(),
        metadata: EntryMetadata::default(),
    }
}
```

Use `tempfile` crate for test fixtures that need real files on disk.

**Assertion patterns:**
```rust
assert_eq!(entries.len(), 3);
assert!(matches!(result, Err(DatabaseError::EntryNotFound { .. })));
assert!(results.iter().all(|e| e.source.as_ref() == "discord"));
```

## `..Default::default()` for Partial Initialization

```rust
let filter = EntryFilter {
    source: Some("discord".to_owned()),
    ..Default::default()
};
```
