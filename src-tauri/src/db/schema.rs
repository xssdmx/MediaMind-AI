//! Database schema initialization and migration

/// Current database schema version
///
/// v1: initial schema
/// v2: add ai_model table + media_asset.ai_model_id binding for model upgrades
/// v3: video/movie metadata: frame indexes, movie meta, transcript FTS
/// v4: media_source.enabled for excluding sources from browse/search
/// v5: face detection — media_face + person tables
/// v6: search_history for recent queries
/// v7: person.sort_order + smart collections
/// v8: asset_tag.source (ai vs manual) for auto-generated tags
pub const SCHEMA_VERSION: i32 = 8;

/// Initialize the database with all required tables and indexes
pub fn init_schema(conn: &rusqlite::Connection) -> rusqlite::Result<()> {
    conn.execute_batch("PRAGMA foreign_keys = ON;")?;
    conn.execute_batch("PRAGMA journal_mode = WAL;")?;
    conn.execute_batch("PRAGMA synchronous = NORMAL;")?;
    conn.execute_batch("PRAGMA cache_size = -64000;")?;

    // Media sources (physical volumes / directories)
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS media_source (
            id TEXT PRIMARY KEY,
            root_path TEXT NOT NULL,
            volume_id TEXT,
            display_name TEXT,
            source_type TEXT DEFAULT 'local',
            status TEXT DEFAULT 'online',
            created_at INTEGER NOT NULL,
            last_scan_at INTEGER,
            enabled INTEGER DEFAULT 1
        );
        "#,
    )?;

    // Media assets (individual files)
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS media_asset (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            source_id TEXT NOT NULL,
            relative_path TEXT NOT NULL,
            filename TEXT NOT NULL,
            extension TEXT,
            media_type TEXT NOT NULL,
            file_size INTEGER,
            modified_at INTEGER,
            captured_at INTEGER,
            width INTEGER,
            height INTEGER,
            duration_ms INTEGER,
            file_hash TEXT,
            perceptual_hash TEXT,
            thumbnail_path TEXT,
            status TEXT DEFAULT 'active',
            ai_indexed INTEGER DEFAULT 0,
            face_indexed INTEGER DEFAULT 0,
            FOREIGN KEY(source_id) REFERENCES media_source(id) ON DELETE CASCADE,
            UNIQUE(source_id, relative_path)
        );
        "#,
    )?;

    // Indexes for media_asset
    conn.execute_batch(
        r#"
        CREATE INDEX IF NOT EXISTS idx_asset_captured ON media_asset(captured_at);
        CREATE INDEX IF NOT EXISTS idx_asset_type ON media_asset(media_type);
        CREATE INDEX IF NOT EXISTS idx_asset_hash ON media_asset(file_hash);
        CREATE INDEX IF NOT EXISTS idx_asset_source ON media_asset(source_id);
        CREATE INDEX IF NOT EXISTS idx_asset_status ON media_asset(status);
        CREATE INDEX IF NOT EXISTS idx_asset_size ON media_asset(file_size);
        "#,
    )?;

    // Media frames (key frames extracted from videos)
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS media_frame (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            asset_id INTEGER NOT NULL,
            timestamp_ms INTEGER NOT NULL,
            thumbnail_path TEXT,
            FOREIGN KEY(asset_id) REFERENCES media_asset(id) ON DELETE CASCADE
        );
        CREATE INDEX IF NOT EXISTS idx_frame_asset ON media_frame(asset_id);
        CREATE INDEX IF NOT EXISTS idx_frame_asset_ts ON media_frame(asset_id, timestamp_ms);
        "#,
    )?;

    // Media embeddings (AI-generated vectors)
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS media_embedding (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            asset_id INTEGER NOT NULL,
            frame_id INTEGER,
            model_id TEXT NOT NULL,
            vector BLOB NOT NULL,
            FOREIGN KEY(asset_id) REFERENCES media_asset(id) ON DELETE CASCADE,
            FOREIGN KEY(frame_id) REFERENCES media_frame(id) ON DELETE SET NULL
        );
        "#,
    )?;

    // Index for embeddings
    conn.execute_batch(
        r#"
        CREATE INDEX IF NOT EXISTS idx_embedding_asset ON media_embedding(asset_id);
        CREATE INDEX IF NOT EXISTS idx_embedding_model ON media_embedding(model_id);
        CREATE INDEX IF NOT EXISTS idx_embedding_frame ON media_embedding(frame_id);
        "#,
    )?;

    // Media transcripts (ASR output)
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS media_transcript (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            asset_id INTEGER NOT NULL,
            start_ms INTEGER,
            end_ms INTEGER,
            content TEXT,
            FOREIGN KEY(asset_id) REFERENCES media_asset(id) ON DELETE CASCADE
        );
        CREATE INDEX IF NOT EXISTS idx_transcript_asset ON media_transcript(asset_id);
        CREATE INDEX IF NOT EXISTS idx_transcript_asset_start ON media_transcript(asset_id, start_ms);

        -- Subtitle-text search. Trigram tokenizer keeps Chinese phrases
        -- searchable without a language-specific tokenizer.
        CREATE VIRTUAL TABLE IF NOT EXISTS transcript_fts USING fts5(
            content,
            content='media_transcript',
            content_rowid='id',
            tokenize='trigram'
        );
        CREATE TRIGGER IF NOT EXISTS transcript_fts_ai AFTER INSERT ON media_transcript BEGIN
            INSERT INTO transcript_fts(rowid, content) VALUES (new.id, new.content);
        END;
        CREATE TRIGGER IF NOT EXISTS transcript_fts_ad AFTER DELETE ON media_transcript BEGIN
            INSERT INTO transcript_fts(transcript_fts, rowid, content) VALUES ('delete', old.id, old.content);
        END;
        CREATE TRIGGER IF NOT EXISTS transcript_fts_au AFTER UPDATE ON media_transcript BEGIN
            INSERT INTO transcript_fts(transcript_fts, rowid, content) VALUES ('delete', old.id, old.content);
            INSERT INTO transcript_fts(rowid, content) VALUES (new.id, new.content);
        END;

        -- Movie-level metadata parsed from filename, NFO or embedded tags.
        CREATE TABLE IF NOT EXISTS media_movie_meta (
            asset_id INTEGER PRIMARY KEY,
            title TEXT,
            year INTEGER,
            actors TEXT,
            director TEXT,
            plot TEXT,
            source TEXT,
            updated_at INTEGER NOT NULL,
            FOREIGN KEY(asset_id) REFERENCES media_asset(id) ON DELETE CASCADE
        );
        CREATE INDEX IF NOT EXISTS idx_movie_title ON media_movie_meta(title);
        "#,
    )?;

    // Full-text search virtual table for text content
    conn.execute_batch(
        r#"
        CREATE VIRTUAL TABLE IF NOT EXISTS asset_fts USING fts5(
            filename,
            relative_path,
            content='media_asset',
            content_rowid='id',
            tokenize='unicode61'
        );
        "#,
    )?;

    // Collections (user-created groups)
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS collection (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            description TEXT,
            created_at INTEGER NOT NULL
        );
        "#,
    )?;

    // Collection items
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS collection_item (
            collection_id TEXT NOT NULL,
            asset_id INTEGER NOT NULL,
            added_at INTEGER NOT NULL,
            PRIMARY KEY(collection_id, asset_id),
            FOREIGN KEY(collection_id) REFERENCES collection(id) ON DELETE CASCADE,
            FOREIGN KEY(asset_id) REFERENCES media_asset(id) ON DELETE CASCADE
        );
        "#,
    )?;

    // Favorites
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS favorite (
            asset_id INTEGER PRIMARY KEY,
            added_at INTEGER NOT NULL,
            FOREIGN KEY(asset_id) REFERENCES media_asset(id) ON DELETE CASCADE
        );
        "#,
    )?;

    // Tags
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS tag (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT UNIQUE NOT NULL
        );

        CREATE TABLE IF NOT EXISTS asset_tag (
            asset_id INTEGER NOT NULL,
            tag_id INTEGER NOT NULL,
            -- 'ai' = generated by CLIP zero-shot tagging, 'manual' = user-edited
            source TEXT NOT NULL DEFAULT 'manual',
            PRIMARY KEY(asset_id, tag_id),
            FOREIGN KEY(asset_id) REFERENCES media_asset(id) ON DELETE CASCADE,
            FOREIGN KEY(tag_id) REFERENCES tag(id) ON DELETE CASCADE
        );
        "#,
    )?;

    // Task queue for background processing
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS media_task (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            asset_id INTEGER,
            source_id TEXT,
            task_type TEXT NOT NULL,
            status TEXT NOT NULL DEFAULT 'pending',
            retry_count INTEGER DEFAULT 0,
            max_retries INTEGER DEFAULT 3,
            error_message TEXT,
            progress REAL DEFAULT 0.0,
            payload TEXT,
            created_at INTEGER NOT NULL,
            updated_at INTEGER NOT NULL,
            FOREIGN KEY(asset_id) REFERENCES media_asset(id) ON DELETE SET NULL
        );

        CREATE INDEX IF NOT EXISTS idx_task_status ON media_task(status);
        CREATE INDEX IF NOT EXISTS idx_task_type ON media_task(task_type);
        CREATE INDEX IF NOT EXISTS idx_task_asset ON media_task(asset_id);
        "#,
    )?;

    // AI model registry. Records which embedding model produced each vector so
    // models can be upgraded without mixing incompatible vectors in search.
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS ai_model (            id TEXT PRIMARY KEY,
            model_name TEXT NOT NULL,
            model_version TEXT NOT NULL,
            embedding_dim INTEGER NOT NULL,
            preprocessing_version TEXT NOT NULL,
            model_path TEXT,
            checksum TEXT,
            status TEXT NOT NULL DEFAULT 'not_installed',
            created_at INTEGER NOT NULL
        );
        "#,
    )?;

    // Configuration (key-value)
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS app_config (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL,
            updated_at INTEGER NOT NULL
        );
        "#,
    )?;

    // Detected faces. Coordinates are normalized (0..1) so they stay valid
    // regardless of the source resolution. `frame_id` distinguishes a video
    // keyframe from a still image (NULL for images).
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS media_face (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            asset_id INTEGER NOT NULL,
            frame_id INTEGER,
            x REAL NOT NULL,
            y REAL NOT NULL,
            w REAL NOT NULL,
            h REAL NOT NULL,
            det_score REAL NOT NULL,
            embedding BLOB,
            person_id INTEGER,
            ignored INTEGER NOT NULL DEFAULT 0,
            model_id TEXT NOT NULL,
            created_at INTEGER NOT NULL,
            FOREIGN KEY(asset_id) REFERENCES media_asset(id) ON DELETE CASCADE,
            FOREIGN KEY(frame_id) REFERENCES media_frame(id) ON DELETE CASCADE
        );
        CREATE INDEX IF NOT EXISTS idx_face_asset ON media_face(asset_id);
        CREATE INDEX IF NOT EXISTS idx_face_person ON media_face(person_id);
        CREATE INDEX IF NOT EXISTS idx_face_frame ON media_face(frame_id);
        "#,
    )?;

    // Clusters of visually similar faces. Names can be edited by the user;
    // unnamed groups are labelled "Person N" in the UI.
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS person (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT,
            cover_face_id INTEGER,
            face_count INTEGER NOT NULL DEFAULT 0,
            sort_order INTEGER NOT NULL DEFAULT 0,
            created_at INTEGER NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_person_count ON person(face_count DESC);
        "#,
    )?;

    // Smart collections: a saved rule set instead of a list of asset ids.
    // `auto_update = 1` re-evaluates the rules on every read; otherwise the
    // matched ids are snapshotted into smart_collection_item.
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS smart_collection (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            rules TEXT NOT NULL,
            auto_update INTEGER NOT NULL DEFAULT 1,
            created_at INTEGER NOT NULL,
            updated_at INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS smart_collection_item (
            collection_id TEXT NOT NULL,
            asset_id INTEGER NOT NULL,
            PRIMARY KEY(collection_id, asset_id),
            FOREIGN KEY(collection_id) REFERENCES smart_collection(id) ON DELETE CASCADE,
            FOREIGN KEY(asset_id) REFERENCES media_asset(id) ON DELETE CASCADE
        );
        CREATE INDEX IF NOT EXISTS idx_smart_collection_item
            ON smart_collection_item(collection_id);
        "#,
    )?;

    // Recent searches. One row per distinct query: recording the same query
    // again only bumps its timestamp, which keeps the list short and useful.
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS search_history (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            query TEXT NOT NULL,
            filters TEXT,
            result_count INTEGER NOT NULL DEFAULT 0,
            created_at INTEGER NOT NULL
        );
        CREATE UNIQUE INDEX IF NOT EXISTS idx_search_history_query ON search_history(query);
        CREATE INDEX IF NOT EXISTS idx_search_history_created ON search_history(created_at DESC);
        "#,
    )?;

    // Schema version tracking
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS schema_migration (
            version INTEGER PRIMARY KEY,
            applied_at INTEGER NOT NULL
        );
        "#,
    )?;

    // Insert initial schema version if not exists
    let now = chrono::Utc::now().timestamp();
    conn.execute(
        "INSERT OR IGNORE INTO schema_migration (version, applied_at) VALUES (?1, ?2)",
        rusqlite::params![SCHEMA_VERSION, now],
    )?;

    // Migration v4: add enabled column to existing media_source tables.
    let has_enabled = conn
        .prepare("PRAGMA table_info(media_source)")?
        .query_map([], |row| row.get::<_, String>(1))?
        .any(|name| matches!(name, Ok(n) if n == "enabled"));
    if !has_enabled {
        conn.execute_batch("ALTER TABLE media_source ADD COLUMN enabled INTEGER DEFAULT 1")?;
    }

    // Migration v5: track which assets have already been scanned for faces.
    // Without this an asset with zero faces would be re-analysed forever.
    let has_face_indexed = conn
        .prepare("PRAGMA table_info(media_asset)")?
        .query_map([], |row| row.get::<_, String>(1))?
        .any(|name| matches!(name, Ok(n) if n == "face_indexed"));
    if !has_face_indexed {
        conn.execute_batch("ALTER TABLE media_asset ADD COLUMN face_indexed INTEGER DEFAULT 0")?;
    }

    // Migration v7: manual ordering for people.
    let has_sort_order = conn
        .prepare("PRAGMA table_info(person)")?
        .query_map([], |row| row.get::<_, String>(1))?
        .any(|name| matches!(name, Ok(n) if n == "sort_order"));
    if !has_sort_order {
        conn.execute_batch("ALTER TABLE person ADD COLUMN sort_order INTEGER NOT NULL DEFAULT 0")?;
    }

    // Migration v8: distinguish AI-generated tags from manual tags. Existing
    // links are treated as manual so nothing changes for current users.
    let has_source = conn
        .prepare("PRAGMA table_info(asset_tag)")?
        .query_map([], |row| row.get::<_, String>(1))?
        .any(|name| matches!(name, Ok(n) if n == "source"));
    if !has_source {
        conn.execute_batch(
            "ALTER TABLE asset_tag ADD COLUMN source TEXT NOT NULL DEFAULT 'manual'",
        )?;
    }
    // The index must only be created once the column exists: on an existing
    // (pre-v8) database the CREATE TABLE above is a no-op, so building the
    // index there would fail with "no such column: source" before this ALTER.
    conn.execute_batch("CREATE INDEX IF NOT EXISTS idx_asset_tag_source ON asset_tag(source)")?;

    Ok(())
}
