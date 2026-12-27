use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderRow {
    pub id: i64,
    pub path: String,
    pub is_default: bool,
    pub added_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackRow {
    pub id: i64,
    pub path: String,
    pub folder_id: Option<i64>,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration: f64,
    pub is_video: bool,
    pub thumb_key: Option<String>,
    pub is_favorite: bool,
    pub play_count: i64,
    pub last_played_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistRow {
    pub id: i64,
    pub name: String,
    pub sort_order: i64,
    pub track_count: i64,
}

#[derive(Debug, Clone)]
pub struct ScannedTrack {
    pub path: String,
    pub folder_id: i64,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration: f64,
    pub is_video: bool,
    pub thumb_key: Option<String>,
    pub file_size: i64,
    pub mtime: i64,
}

pub type ExistingFilesMap = HashMap<String, (i64, i64, Option<String>)>;

pub struct Database {
    conn: Mutex<Connection>,
}

fn now_ts() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

impl Database {
    pub fn open(path: &Path) -> Result<Self, String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let conn = Connection::open(path).map_err(|e| format!("Error abriendo SQLite: {}", e))?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA foreign_keys = ON;
             PRAGMA temp_store = MEMORY;",
        )
        .map_err(|e| format!("Error configurando SQLite: {}", e))?;

        let db = Self {
            conn: Mutex::new(conn),
        };
        db.init_schema()?;
        Ok(db)
    }

    fn init_schema(&self) -> Result<(), String> {
        let conn = self.conn.lock().unwrap();
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS folders (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                path TEXT NOT NULL UNIQUE,
                is_default INTEGER NOT NULL DEFAULT 0,
                added_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS tracks (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                path TEXT NOT NULL UNIQUE,
                folder_id INTEGER REFERENCES folders(id) ON DELETE CASCADE,
                title TEXT NOT NULL,
                artist TEXT NOT NULL DEFAULT '',
                album TEXT NOT NULL DEFAULT '',
                duration REAL NOT NULL DEFAULT 0,
                is_video INTEGER NOT NULL DEFAULT 0,
                thumb_key TEXT,
                file_size INTEGER NOT NULL DEFAULT 0,
                mtime INTEGER NOT NULL DEFAULT 0,
                is_favorite INTEGER NOT NULL DEFAULT 0,
                play_count INTEGER NOT NULL DEFAULT 0,
                last_played_at INTEGER,
                added_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS playlists (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL,
                sort_order INTEGER NOT NULL DEFAULT 0,
                created_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS playlist_tracks (
                playlist_id INTEGER NOT NULL REFERENCES playlists(id) ON DELETE CASCADE,
                track_id INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
                position INTEGER NOT NULL,
                PRIMARY KEY (playlist_id, track_id)
            );

            CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_tracks_title ON tracks(title COLLATE NOCASE);
            CREATE INDEX IF NOT EXISTS idx_tracks_artist ON tracks(artist COLLATE NOCASE);
            CREATE INDEX IF NOT EXISTS idx_tracks_album ON tracks(album COLLATE NOCASE);
            CREATE INDEX IF NOT EXISTS idx_tracks_fav ON tracks(is_favorite);
            CREATE INDEX IF NOT EXISTS idx_tracks_plays ON tracks(play_count DESC);
            CREATE INDEX IF NOT EXISTS idx_tracks_folder ON tracks(folder_id);",
        )
        .map_err(|e| format!("Error inicializando tablas SQLite: {}", e))
    }

    pub fn list_folders(&self) -> Result<Vec<FolderRow>, String> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare("SELECT id, path, is_default, added_at FROM folders ORDER BY is_default DESC, id ASC")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                Ok(FolderRow {
                    id: r.get(0)?,
                    path: r.get(1)?,
                    is_default: r.get::<_, i64>(2)? != 0,
                    added_at: r.get(3)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    pub fn add_folder(&self, path: &str, is_default: bool) -> Result<FolderRow, String> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction().map_err(|e| e.to_string())?;
        if is_default {
            tx.execute("UPDATE folders SET is_default = 0", [])
                .map_err(|e| e.to_string())?;
        }
        let ts = now_ts();
        tx.execute(
            "INSERT INTO folders (path, is_default, added_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(path) DO UPDATE SET is_default = CASE WHEN excluded.is_default = 1 THEN 1 ELSE folders.is_default END",
            params![path, if is_default { 1 } else { 0 }, ts],
        )
        .map_err(|e| e.to_string())?;

        let row = tx
            .query_row(
                "SELECT id, path, is_default, added_at FROM folders WHERE path = ?1",
                params![path],
                |r| {
                    Ok(FolderRow {
                        id: r.get(0)?,
                        path: r.get(1)?,
                        is_default: r.get::<_, i64>(2)? != 0,
                        added_at: r.get(3)?,
                    })
                },
            )
            .map_err(|e| e.to_string())?;
        tx.commit().map_err(|e| e.to_string())?;
        Ok(row)
    }

    pub fn set_default_folder(&self, id: i64) -> Result<(), String> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction().map_err(|e| e.to_string())?;
        tx.execute("UPDATE folders SET is_default = 0", [])
            .map_err(|e| e.to_string())?;
        tx.execute("UPDATE folders SET is_default = 1 WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        tx.commit().map_err(|e| e.to_string())
    }

    pub fn remove_folder(&self, id: i64) -> Result<(), String> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM folders WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn existing_folder_files(&self, folder_id: i64) -> Result<ExistingFilesMap, String> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare("SELECT path, file_size, mtime, thumb_key FROM tracks WHERE folder_id = ?1")
            .map_err(|e| e.to_string())?;
        let mut map = HashMap::new();
        let rows = stmt
            .query_map(params![folder_id], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, i64>(2)?,
                    r.get::<_, Option<String>>(3)?,
                ))
            })
            .map_err(|e| e.to_string())?;
        for row in rows {
            let (p, sz, mt, th) = row.map_err(|e| e.to_string())?;
            map.insert(p, (sz, mt, th));
        }
        Ok(map)
    }

    pub fn upsert_tracks_batch(&self, tracks: &[ScannedTrack]) -> Result<usize, String> {
        if tracks.is_empty() {
            return Ok(0);
        }
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction().map_err(|e| e.to_string())?;
        let ts = now_ts();
        let mut stmt = tx
            .prepare_cached(
                "INSERT INTO tracks (path, folder_id, title, artist, album, duration, is_video, thumb_key, file_size, mtime, added_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
                 ON CONFLICT(path) DO UPDATE SET
                   folder_id = excluded.folder_id,
                   title = excluded.title,
                   artist = excluded.artist,
                   album = excluded.album,
                   duration = excluded.duration,
                   is_video = excluded.is_video,
                   thumb_key = COALESCE(excluded.thumb_key, tracks.thumb_key),
                   file_size = excluded.file_size,
                   mtime = excluded.mtime",
            )
            .map_err(|e| e.to_string())?;

        for t in tracks {
            stmt.execute(params![
                t.path,
                t.folder_id,
                t.title,
                t.artist,
                t.album,
                t.duration,
                if t.is_video { 1 } else { 0 },
                t.thumb_key,
                t.file_size,
                t.mtime,
                ts,
            ])
            .map_err(|e| e.to_string())?;
        }
        drop(stmt);
        tx.commit().map_err(|e| e.to_string())?;
        Ok(tracks.len())
    }

    pub fn remove_missing_in_folder(&self, folder_id: i64, present: &HashSet<String>) -> Result<usize, String> {
        let mut conn = self.conn.lock().unwrap();
        let existing: Vec<String> = {
            let mut stmt = conn
                .prepare("SELECT path FROM tracks WHERE folder_id = ?1")
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map(params![folder_id], |r| r.get::<_, String>(0))
                .map_err(|e| e.to_string())?;
            rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?
        };
        let to_delete: Vec<String> = existing
            .into_iter()
            .filter(|p| !present.contains(p))
            .collect();
        if to_delete.is_empty() {
            return Ok(0);
        }
        let tx = conn.transaction().map_err(|e| e.to_string())?;
        let mut stmt = tx
            .prepare_cached("DELETE FROM tracks WHERE folder_id = ?1 AND path = ?2")
            .map_err(|e| e.to_string())?;
        for p in &to_delete {
            stmt.execute(params![folder_id, p])
                .map_err(|e| e.to_string())?;
        }
        drop(stmt);
        tx.commit().map_err(|e| e.to_string())?;
        Ok(to_delete.len())
    }

    pub fn query_tracks(&self, filter: &str, search: Option<&str>) -> Result<Vec<TrackRow>, String> {
        let conn = self.conn.lock().unwrap();
        let q = search.map(str::trim).filter(|s| !s.is_empty());

        let base_where = match filter {
            "audio" => "is_video = 0",
            "video" => "is_video = 1",
            "favorites" => "is_favorite = 1",
            "most_played" => "play_count > 0",
            _ => "1 = 1",
        };

        let order_by = match filter {
            "most_played" => "play_count DESC, last_played_at DESC, title COLLATE NOCASE ASC",
            _ => "title COLLATE NOCASE ASC, artist COLLATE NOCASE ASC",
        };

        let sql = if q.is_some() {
            format!(
                "SELECT id, path, folder_id, title, artist, album, duration, is_video, thumb_key, is_favorite, play_count, last_played_at
                 FROM tracks
                 WHERE ({}) AND (title LIKE ?1 OR artist LIKE ?1 OR album LIKE ?1 OR path LIKE ?1)
                 ORDER BY {}",
                base_where, order_by
            )
        } else {
            format!(
                "SELECT id, path, folder_id, title, artist, album, duration, is_video, thumb_key, is_favorite, play_count, last_played_at
                 FROM tracks
                 WHERE {}
                 ORDER BY {}",
                base_where, order_by
            )
        };

        let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
        let map_row = |r: &rusqlite::Row| -> rusqlite::Result<TrackRow> {
            Ok(TrackRow {
                id: r.get(0)?,
                path: r.get(1)?,
                folder_id: r.get(2)?,
                title: r.get(3)?,
                artist: r.get(4)?,
                album: r.get(5)?,
                duration: r.get(6)?,
                is_video: r.get::<_, i64>(7)? != 0,
                thumb_key: r.get(8)?,
                is_favorite: r.get::<_, i64>(9)? != 0,
                play_count: r.get(10)?,
                last_played_at: r.get(11)?,
            })
        };

        if let Some(term) = q {
            let pattern = format!("%{}%", term);
            let rows = stmt.query_map(params![pattern], map_row).map_err(|e| e.to_string())?;
            rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
        } else {
            let rows = stmt.query_map([], map_row).map_err(|e| e.to_string())?;
            rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
        }
    }

    pub fn count_tracks(&self) -> Result<i64, String> {
        let conn = self.conn.lock().unwrap();
        conn.query_row("SELECT COUNT(*) FROM tracks", [], |r| r.get(0))
            .map_err(|e| e.to_string())
    }

    pub fn toggle_favorite(&self, track_id: i64) -> Result<bool, String> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE tracks SET is_favorite = CASE WHEN is_favorite = 1 THEN 0 ELSE 1 END WHERE id = ?1",
            params![track_id],
        )
        .map_err(|e| e.to_string())?;
        let fav: Option<i64> = conn
            .query_row(
                "SELECT is_favorite FROM tracks WHERE id = ?1",
                params![track_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        Ok(fav.unwrap_or(0) != 0)
    }

    /// Marca o desmarca varios elementos como favoritos a la vez.
    pub fn set_favorites(&self, ids_to_set: &[i64], favorite: bool) -> Result<(), String> {
        if ids_to_set.is_empty() {
            return Ok(());
        }
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction().map_err(|e| e.to_string())?;
        let value = if favorite { 1 } else { 0 };
        for id in ids_to_set {
            tx.execute(
                "UPDATE tracks SET is_favorite = ?1 WHERE id = ?2",
                params![value, id],
            )
            .map_err(|e| e.to_string())?;
        }
        tx.commit().map_err(|e| e.to_string())
    }

    /// Devuelve la ruta del archivo y la clave de miniatura de las pistas
    /// indicadas, para poder eliminar sus archivos reales del disco antes de
    /// borrar sus registros.
    pub fn track_file_refs(&self, ids: &[i64]) -> Result<Vec<(String, Option<String>)>, String> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare_cached("SELECT path, thumb_key FROM tracks WHERE id = ?1")
            .map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for id in ids {
            let row = stmt
                .query_row(params![id], |r| {
                    Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?))
                })
                .optional()
                .map_err(|e| e.to_string())?;
            if let Some(entry) = row {
                out.push(entry);
            }
        }
        Ok(out)
    }

    /// Elimina uno o varios elementos de la biblioteca. Sus entradas en
    /// playlists se borran también.
    pub fn delete_tracks(&self, ids_to_delete: &[i64]) -> Result<(), String> {
        if ids_to_delete.is_empty() {
            return Ok(());
        }
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction().map_err(|e| e.to_string())?;
        for id in ids_to_delete {
            tx.execute(
                "DELETE FROM playlist_tracks WHERE track_id = ?1",
                params![id],
            )
            .map_err(|e| e.to_string())?;
            tx.execute("DELETE FROM tracks WHERE id = ?1", params![id])
                .map_err(|e| e.to_string())?;
        }
        tx.commit().map_err(|e| e.to_string())
    }

    pub fn record_play_by_path(&self, path: &str) -> Result<Option<i64>, String> {
        let conn = self.conn.lock().unwrap();
        let ts = now_ts();
        let changed = conn
            .execute(
                "UPDATE tracks SET play_count = play_count + 1, last_played_at = ?1 WHERE path = ?2",
                params![ts, path],
            )
            .map_err(|e| e.to_string())?;
        if changed == 0 {
            return Ok(None);
        }
        let count: Option<i64> = conn
            .query_row(
                "SELECT play_count FROM tracks WHERE path = ?1",
                params![path],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        Ok(count)
    }

    pub fn list_playlists(&self) -> Result<Vec<PlaylistRow>, String> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare(
                "SELECT p.id, p.name, p.sort_order, COUNT(pt.track_id) as cnt
                 FROM playlists p
                 LEFT JOIN playlist_tracks pt ON pt.playlist_id = p.id
                 GROUP BY p.id
                 ORDER BY p.sort_order ASC, p.id ASC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                Ok(PlaylistRow {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    sort_order: r.get(2)?,
                    track_count: r.get(3)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    pub fn create_playlist(&self, name: &str) -> Result<PlaylistRow, String> {
        let conn = self.conn.lock().unwrap();
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err("El nombre de la playlist no puede estar vacío".into());
        }
        let max_order: i64 = conn
            .query_row("SELECT COALESCE(MAX(sort_order), -1) FROM playlists", [], |r| r.get(0))
            .map_err(|e| e.to_string())?;
        let ts = now_ts();
        conn.execute(
            "INSERT INTO playlists (name, sort_order, created_at) VALUES (?1, ?2, ?3)",
            params![trimmed, max_order + 1, ts],
        )
        .map_err(|e| e.to_string())?;
        let id = conn.last_insert_rowid();
        Ok(PlaylistRow {
            id,
            name: trimmed.to_string(),
            sort_order: max_order + 1,
            track_count: 0,
        })
    }

    pub fn rename_playlist(&self, id: i64, name: &str) -> Result<(), String> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err("El nombre de la playlist no puede estar vacío".into());
        }
        let conn = self.conn.lock().unwrap();
        conn.execute("UPDATE playlists SET name = ?1 WHERE id = ?2", params![trimmed, id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn delete_playlist(&self, id: i64) -> Result<(), String> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM playlists WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn reorder_playlists(&self, ids: &[i64]) -> Result<(), String> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction().map_err(|e| e.to_string())?;
        for (idx, id) in ids.iter().enumerate() {
            tx.execute(
                "UPDATE playlists SET sort_order = ?1 WHERE id = ?2",
                params![idx as i64, id],
            )
            .map_err(|e| e.to_string())?;
        }
        tx.commit().map_err(|e| e.to_string())
    }

    pub fn get_playlist_tracks(&self, playlist_id: i64, search: Option<&str>) -> Result<Vec<TrackRow>, String> {
        let conn = self.conn.lock().unwrap();
        let q = search.map(str::trim).filter(|s| !s.is_empty());
        let sql = if q.is_some() {
            "SELECT t.id, t.path, t.folder_id, t.title, t.artist, t.album, t.duration, t.is_video, t.thumb_key, t.is_favorite, t.play_count, t.last_played_at
             FROM playlist_tracks pt
             JOIN tracks t ON t.id = pt.track_id
             WHERE pt.playlist_id = ?1 AND (t.title LIKE ?2 OR t.artist LIKE ?2 OR t.album LIKE ?2)
             ORDER BY pt.position ASC"
        } else {
            "SELECT t.id, t.path, t.folder_id, t.title, t.artist, t.album, t.duration, t.is_video, t.thumb_key, t.is_favorite, t.play_count, t.last_played_at
             FROM playlist_tracks pt
             JOIN tracks t ON t.id = pt.track_id
             WHERE pt.playlist_id = ?1
             ORDER BY pt.position ASC"
        };

        let mut stmt = conn.prepare(sql).map_err(|e| e.to_string())?;
        let map_row = |r: &rusqlite::Row| -> rusqlite::Result<TrackRow> {
            Ok(TrackRow {
                id: r.get(0)?,
                path: r.get(1)?,
                folder_id: r.get(2)?,
                title: r.get(3)?,
                artist: r.get(4)?,
                album: r.get(5)?,
                duration: r.get(6)?,
                is_video: r.get::<_, i64>(7)? != 0,
                thumb_key: r.get(8)?,
                is_favorite: r.get::<_, i64>(9)? != 0,
                play_count: r.get(10)?,
                last_played_at: r.get(11)?,
            })
        };

        if let Some(term) = q {
            let pattern = format!("%{}%", term);
            let rows = stmt
                .query_map(params![playlist_id, pattern], map_row)
                .map_err(|e| e.to_string())?;
            rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
        } else {
            let rows = stmt
                .query_map(params![playlist_id], map_row)
                .map_err(|e| e.to_string())?;
            rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
        }
    }

    pub fn add_track_to_playlist(&self, playlist_id: i64, track_id: i64) -> Result<(), String> {
        let conn = self.conn.lock().unwrap();
        let max_pos: i64 = conn
            .query_row(
                "SELECT COALESCE(MAX(position), -1) FROM playlist_tracks WHERE playlist_id = ?1",
                params![playlist_id],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT OR IGNORE INTO playlist_tracks (playlist_id, track_id, position) VALUES (?1, ?2, ?3)",
            params![playlist_id, track_id, max_pos + 1],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Agrega varios elementos al final de una playlist conservando el orden.
    pub fn add_tracks_to_playlist(&self, playlist_id: i64, ids_to_add: &[i64]) -> Result<(), String> {
        if ids_to_add.is_empty() {
            return Ok(());
        }
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction().map_err(|e| e.to_string())?;
        let mut pos: i64 = tx
            .query_row(
                "SELECT COALESCE(MAX(position), -1) FROM playlist_tracks WHERE playlist_id = ?1",
                params![playlist_id],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        for id in ids_to_add {
            pos += 1;
            tx.execute(
                "INSERT OR IGNORE INTO playlist_tracks (playlist_id, track_id, position) VALUES (?1, ?2, ?3)",
                params![playlist_id, id, pos],
            )
            .map_err(|e| e.to_string())?;
        }
        tx.commit().map_err(|e| e.to_string())
    }

    pub fn remove_track_from_playlist(&self, playlist_id: i64, track_id: i64) -> Result<(), String> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "DELETE FROM playlist_tracks WHERE playlist_id = ?1 AND track_id = ?2",
            params![playlist_id, track_id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn reorder_playlist_tracks(&self, playlist_id: i64, track_ids: &[i64]) -> Result<(), String> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction().map_err(|e| e.to_string())?;
        for (idx, tid) in track_ids.iter().enumerate() {
            tx.execute(
                "UPDATE playlist_tracks SET position = ?1 WHERE playlist_id = ?2 AND track_id = ?3",
                params![idx as i64, playlist_id, tid],
            )
            .map_err(|e| e.to_string())?;
        }
        tx.commit().map_err(|e| e.to_string())
    }

    pub fn get_setting(&self, key: &str) -> Result<Option<String>, String> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT value FROM settings WHERE key = ?1",
            params![key],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<(), String> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_settings_volume_persists_across_reopen() {
        let tmp = std::env::temp_dir().join(format!("flaxx_settings_{}.db", now_ts()));
        let _ = std::fs::remove_file(&tmp);

        {
            let db = Database::open(&tmp).unwrap();
            assert_eq!(db.get_setting("volume").unwrap(), None);
            db.set_setting("volume", "10.0").unwrap();
            assert_eq!(db.get_setting("volume").unwrap().as_deref(), Some("10.0"));
            db.set_setting("volume", "67.0").unwrap();
        }

        {
            let db2 = Database::open(&tmp).unwrap();
            assert_eq!(db2.get_setting("volume").unwrap().as_deref(), Some("67.0"));
        }

        let _ = std::fs::remove_file(&tmp);
    }

    #[test]
    fn test_db_folders_tracks_search_favorites_playlists() {
        let tmp = std::env::temp_dir().join(format!("flaxx_test_{}.db", now_ts()));
        let _ = std::fs::remove_file(&tmp);
        let db = Database::open(&tmp).unwrap();

        let f1 = db.add_folder("C:\\Music", true).unwrap();
        assert!(f1.is_default);
        let f2 = db.add_folder("D:\\Videos", false).unwrap();
        assert!(!f2.is_default);

        let batch = vec![
            ScannedTrack {
                path: "C:\\Music\\song1.flac".into(),
                folder_id: f1.id,
                title: "Midnight City".into(),
                artist: "M83".into(),
                album: "Hurry Up".into(),
                duration: 243.5,
                is_video: false,
                thumb_key: Some("abc.jpg".into()),
                file_size: 30_000_000,
                mtime: 100,
            },
            ScannedTrack {
                path: "D:\\Videos\\clip.mp4".into(),
                folder_id: f2.id,
                title: "Live Session".into(),
                artist: "FLAXX".into(),
                album: "".into(),
                duration: 120.0,
                is_video: true,
                thumb_key: None,
                file_size: 10_000_000,
                mtime: 200,
            },
        ];
        assert_eq!(db.upsert_tracks_batch(&batch).unwrap(), 2);

        let all = db.query_tracks("all", None).unwrap();
        assert_eq!(all.len(), 2);

        let search_res = db.query_tracks("all", Some("midnight")).unwrap();
        assert_eq!(search_res.len(), 1);
        let tid = search_res[0].id;

        assert!(db.toggle_favorite(tid).unwrap());
        assert_eq!(db.query_tracks("favorites", None).unwrap().len(), 1);

        assert_eq!(db.record_play_by_path("C:\\Music\\song1.flac").unwrap(), Some(1));
        assert_eq!(db.query_tracks("most_played", None).unwrap().len(), 1);

        let pl = db.create_playlist("Favoritas Chill").unwrap();
        db.add_track_to_playlist(pl.id, tid).unwrap();
        assert_eq!(db.get_playlist_tracks(pl.id, None).unwrap().len(), 1);
        db.rename_playlist(pl.id, "Chill").unwrap();
        assert_eq!(db.list_playlists().unwrap()[0].name, "Chill");

        db.remove_folder(f1.id).unwrap();
        assert_eq!(db.count_tracks().unwrap(), 1);

        drop(db);
        let _ = std::fs::remove_file(&tmp);
    }
}
