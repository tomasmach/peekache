//! SQLite persistence layer for media entries.

use crate::error::DatabaseError;
use crate::providers::{EntryMetadata, MediaEntry, MediaType};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePool, SqlitePoolOptions};
use sqlx::Row as _;

use std::path::Path;
use std::sync::Arc;

/// Raw database row shape matching the media_entries table.
#[derive(Debug, sqlx::FromRow)]
struct MediaEntryRow {
    id: String,
    source: String,
    original_path: String,
    media_type: String,
    size: i64,
    discovered_at: String,
    caption: Option<String>,
    author: Option<String>,
    original_date: Option<String>,
    source_url: Option<String>,
}

/// Controls sort order when listing entries.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SortOrder {
    #[default]
    NewestFirst,
    OldestFirst,
    LargestFirst,
    SmallestFirst,
}

/// Narrows the result set when querying entries.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EntryFilter {
    pub source: Option<String>,
    pub media_type: Option<MediaType>,
    pub date_from: Option<DateTime<Utc>>,
    pub date_to: Option<DateTime<Utc>>,
}

/// Open or create the SQLite database at `path` and apply all pending migrations.
pub async fn connect(path: &Path) -> Result<SqlitePool, DatabaseError> {
    let options = SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(true);

    let pool = SqlitePoolOptions::new()
        .connect_with(options)
        .await
        .map_err(DatabaseError::Sqlx)?;

    sqlx::query(include_str!("../migrations/001_initial.sql"))
        .execute(&pool)
        .await
        .map_err(DatabaseError::Sqlx)?;

    Ok(pool)
}

/// Create an in-memory SQLite database suitable for tests.
pub async fn connect_in_memory() -> Result<SqlitePool, DatabaseError> {
    let pool = SqlitePool::connect("sqlite::memory:")
        .await
        .map_err(DatabaseError::Sqlx)?;

    sqlx::query(include_str!("../migrations/001_initial.sql"))
        .execute(&pool)
        .await
        .map_err(DatabaseError::Sqlx)?;

    Ok(pool)
}

/// Persist a slice of entries using INSERT OR IGNORE (duplicate ids are skipped).
pub async fn save_entries(pool: &SqlitePool, entries: &[MediaEntry]) -> Result<(), DatabaseError> {
    for entry in entries {
        sqlx::query(
            r#"
            INSERT OR IGNORE INTO media_entries
                (id, source, original_path, media_type, size, discovered_at,
                 caption, author, original_date, source_url)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(entry.id.as_ref())
        .bind(entry.source.as_ref())
        .bind(entry.original_path.to_string_lossy().as_ref())
        .bind(entry.media_type.as_str())
        .bind(entry.size as i64)
        .bind(entry.discovered_at.to_rfc3339())
        .bind(&entry.metadata.caption)
        .bind(&entry.metadata.author)
        .bind(entry.metadata.original_date.map(|d| d.to_rfc3339()))
        .bind(&entry.metadata.source_url)
        .execute(pool)
        .await
        .map_err(DatabaseError::Sqlx)?;
    }

    Ok(())
}

/// Query entries with optional filtering and sorting, with pagination.
pub async fn get_entries(
    pool: &SqlitePool,
    filter: &EntryFilter,
    sort: &SortOrder,
    offset: i64,
    limit: i64,
) -> Result<Vec<MediaEntry>, DatabaseError> {
    // Build the WHERE clause conditions.
    let mut conditions: Vec<&str> = Vec::new();
    if filter.source.is_some() {
        conditions.push("source = ?");
    }
    if filter.media_type.is_some() {
        conditions.push("media_type = ?");
    }
    if filter.date_from.is_some() {
        conditions.push("discovered_at >= ?");
    }
    if filter.date_to.is_some() {
        conditions.push("discovered_at <= ?");
    }

    let where_clause = if conditions.is_empty() {
        String::new()
    } else {
        format!("WHERE {}", conditions.join(" AND "))
    };

    let order_clause = match sort {
        SortOrder::NewestFirst => "ORDER BY discovered_at DESC",
        SortOrder::OldestFirst => "ORDER BY discovered_at ASC",
        SortOrder::LargestFirst => "ORDER BY size DESC",
        SortOrder::SmallestFirst => "ORDER BY size ASC",
    };

    let sql = format!(
        "SELECT id, source, original_path, media_type, size, discovered_at, \
         caption, author, original_date, source_url \
         FROM media_entries {where_clause} {order_clause} LIMIT ? OFFSET ?"
    );

    let mut query = sqlx::query(&sql);

    if let Some(source) = &filter.source {
        query = query.bind(source);
    }
    if let Some(media_type) = &filter.media_type {
        query = query.bind(media_type.as_str());
    }
    if let Some(date_from) = &filter.date_from {
        query = query.bind(date_from.to_rfc3339());
    }
    if let Some(date_to) = &filter.date_to {
        query = query.bind(date_to.to_rfc3339());
    }

    query = query.bind(limit).bind(offset);

    let rows = query.fetch_all(pool).await.map_err(DatabaseError::Sqlx)?;

    rows.into_iter().map(|row| {
        let db_row = MediaEntryRow {
            id: row.try_get("id").map_err(DatabaseError::Sqlx)?,
            source: row.try_get("source").map_err(DatabaseError::Sqlx)?,
            original_path: row.try_get("original_path").map_err(DatabaseError::Sqlx)?,
            media_type: row.try_get("media_type").map_err(DatabaseError::Sqlx)?,
            size: row.try_get("size").map_err(DatabaseError::Sqlx)?,
            discovered_at: row.try_get("discovered_at").map_err(DatabaseError::Sqlx)?,
            caption: row.try_get("caption").map_err(DatabaseError::Sqlx)?,
            author: row.try_get("author").map_err(DatabaseError::Sqlx)?,
            original_date: row.try_get("original_date").map_err(DatabaseError::Sqlx)?,
            source_url: row.try_get("source_url").map_err(DatabaseError::Sqlx)?,
        };
        row_to_entry(db_row)
    }).collect()
}

/// Fetch a single entry by its id.
pub async fn get_entry(pool: &SqlitePool, id: &str) -> Result<MediaEntry, DatabaseError> {
    let row = sqlx::query_as::<_, MediaEntryRow>(
        "SELECT id, source, original_path, media_type, size, discovered_at, \
         caption, author, original_date, source_url \
         FROM media_entries WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(pool)
    .await
    .map_err(DatabaseError::Sqlx)?
    .ok_or_else(|| DatabaseError::EntryNotFound { id: id.to_owned() })?;

    row_to_entry(row)
}

/// Remove an entry by id. Silently succeeds if the entry does not exist.
pub async fn delete_entry(pool: &SqlitePool, id: &str) -> Result<(), DatabaseError> {
    sqlx::query("DELETE FROM media_entries WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await
        .map_err(DatabaseError::Sqlx)?;
    Ok(())
}

/// Return entry counts grouped by source, sorted by count descending.
pub async fn entry_count_by_source(pool: &SqlitePool) -> Result<Vec<(String, i64)>, DatabaseError> {
    let rows = sqlx::query("SELECT source, COUNT(*) as count FROM media_entries GROUP BY source ORDER BY count DESC")
        .fetch_all(pool)
        .await
        .map_err(DatabaseError::Sqlx)?;

    rows.into_iter()
        .map(|row| {
            let source: String = row.try_get("source").map_err(DatabaseError::Sqlx)?;
            let count: i64 = row.try_get("count").map_err(DatabaseError::Sqlx)?;
            Ok((source, count))
        })
        .collect()
}

/// Convert a raw database row into a domain MediaEntry.
fn row_to_entry(row: MediaEntryRow) -> Result<MediaEntry, DatabaseError> {
    let media_type = MediaType::from_str(&row.media_type).ok_or_else(|| {
        DatabaseError::Sqlx(sqlx::Error::Decode(
            format!("unknown media_type: {}", row.media_type).into(),
        ))
    })?;

    let discovered_at = DateTime::parse_from_rfc3339(&row.discovered_at)
        .map_err(|error| {
            DatabaseError::Sqlx(sqlx::Error::Decode(
                format!("invalid discovered_at timestamp: {error}").into(),
            ))
        })?
        .with_timezone(&Utc);

    Ok(MediaEntry {
        id: Arc::from(row.id.as_str()),
        source: Arc::from(row.source.as_str()),
        original_path: std::path::PathBuf::from(row.original_path),
        media_type,
        size: row.size as u64,
        discovered_at,
        metadata: EntryMetadata {
            caption: row.caption,
            author: row.author,
            original_date: row.original_date.and_then(|d| {
                DateTime::parse_from_rfc3339(&d).ok().map(|dt| dt.with_timezone(&Utc))
            }),
            source_url: row.source_url,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::providers::EntryMetadata;

    use chrono::Utc;
    use std::path::PathBuf;
    use std::sync::Arc;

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

    #[tokio::test]
    async fn save_and_get_entry() {
        let pool = connect_in_memory().await.unwrap();
        let entry = make_entry("abc123", "discord", MediaType::Png);
        save_entries(&pool, &[entry.clone()]).await.unwrap();

        let loaded = get_entry(&pool, "abc123").await.unwrap();
        assert_eq!(loaded.id.as_ref(), "abc123");
        assert_eq!(loaded.source.as_ref(), "discord");
        assert_eq!(loaded.media_type, MediaType::Png);
        assert_eq!(loaded.size, 1024);
    }

    #[tokio::test]
    async fn duplicate_insert_ignored() {
        let pool = connect_in_memory().await.unwrap();
        let entry = make_entry("dup001", "discord", MediaType::Jpeg);
        save_entries(&pool, &[entry.clone()]).await.unwrap();
        // Second save must not error and must not create a duplicate.
        save_entries(&pool, &[entry]).await.unwrap();

        let results = get_entries(
            &pool,
            &EntryFilter::default(),
            &SortOrder::NewestFirst,
            0,
            100,
        )
        .await
        .unwrap();
        assert_eq!(results.len(), 1);
    }

    #[tokio::test]
    async fn filter_by_source() {
        let pool = connect_in_memory().await.unwrap();
        save_entries(
            &pool,
            &[
                make_entry("e1", "discord", MediaType::Png),
                make_entry("e2", "custom", MediaType::Jpeg),
                make_entry("e3", "discord", MediaType::Gif),
            ],
        )
        .await
        .unwrap();

        let filter = EntryFilter {
            source: Some("discord".to_owned()),
            ..Default::default()
        };
        let results = get_entries(&pool, &filter, &SortOrder::NewestFirst, 0, 100)
            .await
            .unwrap();
        assert_eq!(results.len(), 2);
        assert!(results.iter().all(|e| e.source.as_ref() == "discord"));
    }

    #[tokio::test]
    async fn delete_entry_test() {
        let pool = connect_in_memory().await.unwrap();
        let entry = make_entry("del001", "discord", MediaType::Mp4);
        save_entries(&pool, &[entry]).await.unwrap();

        delete_entry(&pool, "del001").await.unwrap();

        let result = get_entry(&pool, "del001").await;
        assert!(matches!(result, Err(DatabaseError::EntryNotFound { .. })));
    }
}
