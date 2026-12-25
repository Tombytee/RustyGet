use crate::models::{AppSettings, FavoriteRepo, HistoryEntry, RendererMode, ThemeMode};
use crate::sysinfo::default_download_dir;
use chrono::{DateTime, Utc};
use rusqlite::{params, Connection, OptionalExtension};
use std::path::{Path, PathBuf};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum DbError {
    #[error("SQLite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
}

pub struct Database {
    conn: Connection,
}

impl Database {
    pub fn open(path: &Path) -> Result<Self, DbError> {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let conn = Connection::open(path)?;
        let db = Self { conn };
        db.init_schema()?;
        Ok(db)
    }

    pub fn open_in_memory() -> Result<Self, DbError> {
        let conn = Connection::open_in_memory()?;
        let db = Self { conn };
        db.init_schema()?;
        Ok(db)
    }

    fn init_schema(&self) -> Result<(), DbError> {
        self.conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS settings (
                key   TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS recent_repos (
                repo_full_name TEXT PRIMARY KEY,
                last_used      TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS favorites (
                id             INTEGER PRIMARY KEY AUTOINCREMENT,
                repo_full_name TEXT NOT NULL UNIQUE,
                description    TEXT NOT NULL DEFAULT '',
                last_tag       TEXT,
                added_at       TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS history (
                id             INTEGER PRIMARY KEY AUTOINCREMENT,
                repo_full_name TEXT NOT NULL,
                tag_name       TEXT NOT NULL DEFAULT '',
                asset_name     TEXT NOT NULL DEFAULT '',
                file_path      TEXT NOT NULL DEFAULT '',
                download_url   TEXT NOT NULL DEFAULT '',
                sha256         TEXT,
                size_bytes     INTEGER NOT NULL DEFAULT 0,
                action         TEXT NOT NULL,
                created_at     TEXT NOT NULL
            );
            ",
        )?;
        Ok(())
    }

    // ---- Settings ----

    pub fn load_settings(&self) -> AppSettings {
        let theme = match self.get_setting("theme").as_deref() {
            Some("dark") => ThemeMode::Dark,
            Some("light") => ThemeMode::Light,
            _ => ThemeMode::System,
        };
        let renderer_mode = match self.get_setting("renderer_mode").as_deref() {
            Some("opengl") => RendererMode::OpenGl,
            Some("software") => RendererMode::Software,
            _ => RendererMode::Auto,
        };
        let download_dir = self
            .get_setting("download_dir")
            .map(PathBuf::from)
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(default_download_dir);
        let auto_check_updates = self
            .get_setting("auto_check_updates")
            .map(|v| v == "true")
            .unwrap_or(true);
        let include_prereleases = self
            .get_setting("include_prereleases")
            .map(|v| v == "true")
            .unwrap_or(false);
        let verify_checksums_auto = self
            .get_setting("verify_checksums_auto")
            .map(|v| v == "true")
            .unwrap_or(true);
        let github_token = self.get_setting("github_token").unwrap_or_default();

        AppSettings {
            theme,
            renderer_mode,
            download_dir,
            auto_check_updates,
            include_prereleases,
            github_token,
            verify_checksums_auto,
        }
    }

    pub fn save_settings(&self, s: &AppSettings) -> Result<(), DbError> {
        let theme_str = match s.theme {
            ThemeMode::Dark => "dark",
            ThemeMode::Light => "light",
            ThemeMode::System => "system",
        };
        let renderer_str = match s.renderer_mode {
            RendererMode::Auto => "auto",
            RendererMode::OpenGl => "opengl",
            RendererMode::Software => "software",
        };
        self.set_setting("theme", theme_str)?;
        self.set_setting("renderer_mode", renderer_str)?;
        self.set_setting("download_dir", &s.download_dir.to_string_lossy())?;
        self.set_setting(
            "auto_check_updates",
            if s.auto_check_updates { "true" } else { "false" },
        )?;
        self.set_setting(
            "include_prereleases",
            if s.include_prereleases { "true" } else { "false" },
        )?;
        self.set_setting(
            "verify_checksums_auto",
            if s.verify_checksums_auto { "true" } else { "false" },
        )?;
        self.set_setting("github_token", s.github_token.trim())?;
        Ok(())
    }

    pub fn get_setting(&self, key: &str) -> Option<String> {
        self.conn
            .query_row("SELECT value FROM settings WHERE key = ?1", params![key], |r| {
                r.get(0)
            })
            .optional()
            .ok()
            .flatten()
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<(), DbError> {
        self.conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    // ---- Recent Repos ----

    pub fn add_recent_repo(&self, repo_full_name: &str) -> Result<(), DbError> {
        let now = Utc::now().to_rfc3339();
        self.conn.execute(
            "INSERT INTO recent_repos (repo_full_name, last_used) VALUES (?1, ?2)
             ON CONFLICT(repo_full_name) DO UPDATE SET last_used = excluded.last_used",
            params![repo_full_name, now],
        )?;
        Ok(())
    }

    pub fn list_recent_repos(&self, limit: usize) -> Vec<String> {
        let mut stmt = match self
            .conn
            .prepare("SELECT repo_full_name FROM recent_repos ORDER BY last_used DESC LIMIT ?1")
        {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };
        let rows = stmt
            .query_map(params![limit as i64], |r| r.get::<_, String>(0))
            .ok();
        match rows {
            Some(iter) => iter.filter_map(Result::ok).collect(),
            None => Vec::new(),
        }
    }

    // ---- Favorites ----

    pub fn is_favorite(&self, repo_full_name: &str) -> bool {
        self.conn
            .query_row(
                "SELECT 1 FROM favorites WHERE lower(repo_full_name) = lower(?1)",
                params![repo_full_name],
                |_| Ok(true),
            )
            .optional()
            .ok()
            .flatten()
            .unwrap_or(false)
    }

    pub fn add_favorite(
        &self,
        repo_full_name: &str,
        description: &str,
        last_tag: Option<&str>,
    ) -> Result<(), DbError> {
        let now = Utc::now().to_rfc3339();
        self.conn.execute(
            "INSERT INTO favorites (repo_full_name, description, last_tag, added_at)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(repo_full_name) DO UPDATE SET
               description = excluded.description,
               last_tag = COALESCE(excluded.last_tag, favorites.last_tag)",
            params![repo_full_name, description, last_tag, now],
        )?;
        Ok(())
    }

    pub fn remove_favorite(&self, repo_full_name: &str) -> Result<(), DbError> {
        self.conn.execute(
            "DELETE FROM favorites WHERE lower(repo_full_name) = lower(?1)",
            params![repo_full_name],
        )?;
        Ok(())
    }

    pub fn list_favorites(&self) -> Vec<FavoriteRepo> {
        let mut stmt = match self.conn.prepare(
            "SELECT id, repo_full_name, description, last_tag, added_at
             FROM favorites ORDER BY added_at DESC",
        ) {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };
        let rows = stmt
            .query_map([], |r| {
                let ts: String = r.get(4)?;
                Ok(FavoriteRepo {
                    id: r.get(0)?,
                    repo_full_name: r.get(1)?,
                    description: r.get(2)?,
                    last_tag: r.get(3)?,
                    added_at: DateTime::parse_from_rfc3339(&ts)
                        .map(|d| d.with_timezone(&Utc))
                        .unwrap_or_else(|_| Utc::now()),
                })
            })
            .ok();
        match rows {
            Some(iter) => iter.filter_map(Result::ok).collect(),
            None => Vec::new(),
        }
    }

    // ---- History ----

    #[allow(clippy::too_many_arguments)]
    pub fn add_history(
        &self,
        repo_full_name: &str,
        tag_name: &str,
        asset_name: &str,
        file_path: &str,
        download_url: &str,
        sha256: Option<&str>,
        size_bytes: u64,
        action: &str,
    ) -> Result<(), DbError> {
        let now = Utc::now().to_rfc3339();
        self.conn.execute(
            "INSERT INTO history
             (repo_full_name, tag_name, asset_name, file_path, download_url, sha256, size_bytes, action, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                repo_full_name,
                tag_name,
                asset_name,
                file_path,
                download_url,
                sha256,
                size_bytes as i64,
                action,
                now
            ],
        )?;
        Ok(())
    }

    pub fn list_history(&self, limit: usize) -> Vec<HistoryEntry> {
        let mut stmt = match self.conn.prepare(
            "SELECT id, repo_full_name, tag_name, asset_name, file_path, download_url, sha256, size_bytes, action, created_at
             FROM history ORDER BY id DESC LIMIT ?1",
        ) {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };
        let rows = stmt
            .query_map(params![limit as i64], |r| {
                let ts: String = r.get(9)?;
                Ok(HistoryEntry {
                    id: r.get(0)?,
                    repo_full_name: r.get(1)?,
                    tag_name: r.get(2)?,
                    asset_name: r.get(3)?,
                    file_path: r.get(4)?,
                    download_url: r.get(5)?,
                    sha256: r.get(6)?,
                    size_bytes: r.get::<_, i64>(7)?.max(0) as u64,
                    action: r.get(8)?,
                    created_at: DateTime::parse_from_rfc3339(&ts)
                        .map(|d| d.with_timezone(&Utc))
                        .unwrap_or_else(|_| Utc::now()),
                })
            })
            .ok();
        match rows {
            Some(iter) => iter.filter_map(Result::ok).collect(),
            None => Vec::new(),
        }
    }

    pub fn delete_history(&self, id: i64) -> Result<(), DbError> {
        self.conn
            .execute("DELETE FROM history WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn clear_history(&self) -> Result<(), DbError> {
        self.conn.execute("DELETE FROM history", [])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn persists_settings_favorites_recent_and_history() {
        let db = Database::open_in_memory().unwrap();

        let mut settings = db.load_settings();
        settings.theme = ThemeMode::Dark;
        settings.renderer_mode = RendererMode::Software;
        settings.include_prereleases = true;
        db.save_settings(&settings).unwrap();

        let loaded = db.load_settings();
        assert_eq!(loaded.theme, ThemeMode::Dark);
        assert_eq!(loaded.renderer_mode, RendererMode::Software);
        assert!(loaded.include_prereleases);

        db.add_recent_repo("Tombytee/RustyGet").unwrap();
        assert_eq!(db.list_recent_repos(5), vec!["Tombytee/RustyGet"]);

        db.add_favorite("Tombytee/RustyGet", "Release downloader", Some("v1.0.0"))
            .unwrap();
        assert!(db.is_favorite("tombytee/rustyget"));
        assert_eq!(db.list_favorites().len(), 1);
        db.remove_favorite("Tombytee/RustyGet").unwrap();
        assert!(!db.is_favorite("Tombytee/RustyGet"));

        db.add_history(
            "Tombytee/RustyGet",
            "v1.0.0",
            "RustyGet-Setup.exe",
            "C:\\Downloads\\RustyGet-Setup.exe",
            "https://example.com/setup.exe",
            Some("abc"),
            1024,
            "downloaded",
        )
        .unwrap();
        let hist = db.list_history(10);
        assert_eq!(hist.len(), 1);
        db.delete_history(hist[0].id).unwrap();
        assert!(db.list_history(10).is_empty());
    }
}
