CREATE TABLE IF NOT EXISTS media_entries (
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

CREATE INDEX IF NOT EXISTS idx_entries_source ON media_entries(source);
CREATE INDEX IF NOT EXISTS idx_entries_media_type ON media_entries(media_type);
CREATE INDEX IF NOT EXISTS idx_entries_discovered_at ON media_entries(discovered_at);
