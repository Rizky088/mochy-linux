use crate::models::{AppSettings, Playlist, SourceProvider, Track};
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use std::path::PathBuf;
use std::sync::Mutex;

pub struct Database {
    conn: Mutex<Connection>,
}

impl Database {
    pub fn open() -> Result<Self, String> {
        let base_dir = dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("mochy-linux");
        std::fs::create_dir_all(&base_dir).map_err(|e| format!("Failed to create data dir: {e}"))?;
        let db_path = base_dir.join("mochy.db");
        let conn = Connection::open(db_path).map_err(|e| format!("Failed to open SQLite db: {e}"))?;
        let db = Self {
            conn: Mutex::new(conn),
        };
        db.init_schema()?;
        Ok(db)
    }

    fn init_schema(&self) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA foreign_keys = ON;

            CREATE TABLE IF NOT EXISTS tracks (
                id TEXT PRIMARY KEY,
                title TEXT NOT NULL,
                artist TEXT NOT NULL,
                album TEXT,
                duration_secs INTEGER NOT NULL DEFAULT 0,
                thumbnail_url TEXT,
                source TEXT NOT NULL DEFAULT 'youtube',
                source_url TEXT,
                local_path TEXT,
                custom_cover_1x1 TEXT,
                custom_cover_3x4 TEXT
            );

            CREATE TABLE IF NOT EXISTS liked_tracks (
                track_id TEXT PRIMARY KEY,
                liked_at INTEGER NOT NULL,
                FOREIGN KEY(track_id) REFERENCES tracks(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS hidden_tracks (
                track_id TEXT PRIMARY KEY,
                hidden_at INTEGER NOT NULL,
                FOREIGN KEY(track_id) REFERENCES tracks(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS play_history (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                track_id TEXT NOT NULL,
                played_at INTEGER NOT NULL,
                FOREIGN KEY(track_id) REFERENCES tracks(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS playlists (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL,
                created_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS playlist_tracks (
                playlist_id INTEGER NOT NULL,
                track_id TEXT NOT NULL,
                position INTEGER NOT NULL,
                PRIMARY KEY (playlist_id, track_id),
                FOREIGN KEY(playlist_id) REFERENCES playlists(id) ON DELETE CASCADE,
                FOREIGN KEY(track_id) REFERENCES tracks(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS lyrics_overrides (
                track_id TEXT PRIMARY KEY,
                offset_ms INTEGER NOT NULL DEFAULT 0,
                custom_lrc TEXT
            );

            CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );
            ",
        )
        .map_err(|e| format!("Failed to initialize DB schema: {e}"))?;
        Ok(())
    }

    pub fn upsert_track(&self, track: &Track) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT INTO tracks (id, title, artist, album, duration_secs, thumbnail_url, source, source_url, local_path, custom_cover_1x1, custom_cover_3x4)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
             ON CONFLICT(id) DO UPDATE SET
               title = excluded.title,
               artist = excluded.artist,
               album = COALESCE(excluded.album, tracks.album),
               duration_secs = CASE WHEN excluded.duration_secs > 0 THEN excluded.duration_secs ELSE tracks.duration_secs END,
               thumbnail_url = COALESCE(excluded.thumbnail_url, tracks.thumbnail_url),
               source_url = COALESCE(excluded.source_url, tracks.source_url),
               local_path = COALESCE(excluded.local_path, tracks.local_path),
               custom_cover_1x1 = COALESCE(excluded.custom_cover_1x1, tracks.custom_cover_1x1),
               custom_cover_3x4 = COALESCE(excluded.custom_cover_3x4, tracks.custom_cover_3x4)",
            params![
                track.id,
                track.title,
                track.artist,
                track.album,
                track.duration_secs as i64,
                track.thumbnail_url,
                track.source.as_str(),
                track.source_url,
                track.local_path,
                track.custom_cover_1x1,
                track.custom_cover_3x4
            ],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn set_local_path(&self, track_id: &str, path: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE tracks SET local_path = ?1 WHERE id = ?2",
            params![path, track_id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn set_custom_cover(&self, track_id: &str, aspect: &str, path: Option<&str>) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let sql = if aspect == "3x4" {
            "UPDATE tracks SET custom_cover_3x4 = ?1 WHERE id = ?2"
        } else {
            "UPDATE tracks SET custom_cover_1x1 = ?1 WHERE id = ?2"
        };
        conn.execute(sql, params![path, track_id]).map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn record_play(&self, track: &Track) -> Result<(), String> {
        self.upsert_track(track)?;
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT INTO play_history (track_id, played_at) VALUES (?1, ?2)",
            params![track.id, Utc::now().timestamp()],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn get_recent_tracks(&self, limit: usize) -> Result<Vec<Track>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT t.id, t.title, t.artist, t.album, t.duration_secs, t.thumbnail_url, t.source, t.source_url, t.local_path, t.custom_cover_1x1, t.custom_cover_3x4
                 FROM tracks t
                 JOIN (SELECT track_id, MAX(played_at) AS last_played FROM play_history GROUP BY track_id) h
                   ON t.id = h.track_id
                 WHERE t.id NOT IN (SELECT track_id FROM hidden_tracks)
                 ORDER BY h.last_played DESC
                 LIMIT ?1",
            )
            .map_err(|e| e.to_string())?;
        Self::collect_tracks(&mut stmt, params![limit as i64])
    }

    pub fn toggle_like(&self, track: &Track) -> Result<bool, String> {
        self.upsert_track(track)?;
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let exists: Option<i64> = conn
            .query_row(
                "SELECT liked_at FROM liked_tracks WHERE track_id = ?1",
                params![track.id],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        if exists.is_some() {
            conn.execute("DELETE FROM liked_tracks WHERE track_id = ?1", params![track.id])
                .map_err(|e| e.to_string())?;
            Ok(false)
        } else {
            conn.execute(
                "INSERT INTO liked_tracks (track_id, liked_at) VALUES (?1, ?2)",
                params![track.id, Utc::now().timestamp()],
            )
            .map_err(|e| e.to_string())?;
            Ok(true)
        }
    }

    pub fn get_liked_tracks(&self) -> Result<Vec<Track>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT t.id, t.title, t.artist, t.album, t.duration_secs, t.thumbnail_url, t.source, t.source_url, t.local_path, t.custom_cover_1x1, t.custom_cover_3x4
                 FROM tracks t
                 JOIN liked_tracks l ON t.id = l.track_id
                 ORDER BY l.liked_at DESC",
            )
            .map_err(|e| e.to_string())?;
        Self::collect_tracks(&mut stmt, [])
    }

    pub fn hide_track(&self, track: &Track) -> Result<(), String> {
        self.upsert_track(track)?;
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT OR REPLACE INTO hidden_tracks (track_id, hidden_at) VALUES (?1, ?2)",
            params![track.id, Utc::now().timestamp()],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn unhide_track(&self, track_id: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("DELETE FROM hidden_tracks WHERE track_id = ?1", params![track_id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn is_hidden(&self, track_id: &str) -> bool {
        let Ok(conn) = self.conn.lock() else { return false };
        conn.query_row(
            "SELECT 1 FROM hidden_tracks WHERE track_id = ?1",
            params![track_id],
            |_| Ok(true),
        )
        .unwrap_or(false)
    }

    pub fn get_hidden_tracks(&self) -> Result<Vec<Track>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT t.id, t.title, t.artist, t.album, t.duration_secs, t.thumbnail_url, t.source, t.source_url, t.local_path, t.custom_cover_1x1, t.custom_cover_3x4
                 FROM tracks t
                 JOIN hidden_tracks h ON t.id = h.track_id
                 ORDER BY h.hidden_at DESC",
            )
            .map_err(|e| e.to_string())?;
        Self::collect_tracks(&mut stmt, [])
    }

    pub fn get_downloaded_tracks(&self) -> Result<Vec<Track>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT id, title, artist, album, duration_secs, thumbnail_url, source, source_url, local_path, custom_cover_1x1, custom_cover_3x4
                 FROM tracks
                 WHERE local_path IS NOT NULL AND local_path != ''",
            )
            .map_err(|e| e.to_string())?;
        Self::collect_tracks(&mut stmt, [])
    }

    pub fn create_playlist(&self, name: &str) -> Result<Playlist, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let now = Utc::now().timestamp();
        conn.execute(
            "INSERT INTO playlists (name, created_at) VALUES (?1, ?2)",
            params![name, now],
        )
        .map_err(|e| e.to_string())?;
        let id = conn.last_insert_rowid();
        Ok(Playlist {
            id,
            name: name.to_string(),
            created_at: now,
            track_count: 0,
        })
    }

    pub fn get_playlists(&self) -> Result<Vec<Playlist>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT p.id, p.name, p.created_at, COUNT(pt.track_id)
                 FROM playlists p
                 LEFT JOIN playlist_tracks pt ON p.id = pt.playlist_id
                 GROUP BY p.id
                 ORDER BY p.created_at DESC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |row| {
                Ok(Playlist {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    created_at: row.get(2)?,
                    track_count: row.get::<_, i64>(3)? as usize,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    pub fn add_to_playlist(&self, playlist_id: i64, track: &Track) -> Result<(), String> {
        self.upsert_track(track)?;
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let next_pos: i64 = conn
            .query_row(
                "SELECT COALESCE(MAX(position), 0) + 1 FROM playlist_tracks WHERE playlist_id = ?1",
                params![playlist_id],
                |r| r.get(0),
            )
            .unwrap_or(1);
        conn.execute(
            "INSERT OR IGNORE INTO playlist_tracks (playlist_id, track_id, position) VALUES (?1, ?2, ?3)",
            params![playlist_id, track.id, next_pos],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn get_playlist_tracks(&self, playlist_id: i64) -> Result<Vec<Track>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT t.id, t.title, t.artist, t.album, t.duration_secs, t.thumbnail_url, t.source, t.source_url, t.local_path, t.custom_cover_1x1, t.custom_cover_3x4
                 FROM tracks t
                 JOIN playlist_tracks pt ON t.id = pt.track_id
                 WHERE pt.playlist_id = ?1
                 ORDER BY pt.position ASC",
            )
            .map_err(|e| e.to_string())?;
        Self::collect_tracks(&mut stmt, params![playlist_id])
    }

    pub fn get_lyrics_override(&self, track_id: &str) -> (i64, Option<String>) {
        let Ok(conn) = self.conn.lock() else {
            return (0, None);
        };
        conn.query_row(
            "SELECT offset_ms, custom_lrc FROM lyrics_overrides WHERE track_id = ?1",
            params![track_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap_or((0, None))
    }

    pub fn save_lyrics_override(
        &self,
        track_id: &str,
        offset_ms: i64,
        custom_lrc: Option<&str>,
    ) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT INTO lyrics_overrides (track_id, offset_ms, custom_lrc)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(track_id) DO UPDATE SET
               offset_ms = excluded.offset_ms,
               custom_lrc = COALESCE(excluded.custom_lrc, lyrics_overrides.custom_lrc)",
            params![track_id, offset_ms, custom_lrc],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn load_settings(&self) -> AppSettings {
        let Ok(conn) = self.conn.lock() else {
            return AppSettings::default();
        };
        let json: Option<String> = conn
            .query_row(
                "SELECT value FROM settings WHERE key = 'app_settings'",
                [],
                |r| r.get(0),
            )
            .optional()
            .ok()
            .flatten();
        json.and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<(), String> {
        let json = serde_json::to_string(settings).map_err(|e| e.to_string())?;
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT OR REPLACE INTO settings (key, value) VALUES ('app_settings', ?1)",
            params![json],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    fn collect_tracks<P: rusqlite::Params>(
        stmt: &mut rusqlite::Statement<'_>,
        params: P,
    ) -> Result<Vec<Track>, String> {
        let rows = stmt
            .query_map(params, |row| {
                Ok(Track {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    artist: row.get(2)?,
                    album: row.get(3)?,
                    duration_secs: row.get::<_, i64>(4)?.max(0) as u64,
                    thumbnail_url: row.get(5)?,
                    source: SourceProvider::from_str(&row.get::<_, String>(6)?),
                    source_url: row.get(7)?,
                    local_path: row.get(8)?,
                    custom_cover_1x1: row.get(9)?,
                    custom_cover_3x4: row.get(10)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }
}
