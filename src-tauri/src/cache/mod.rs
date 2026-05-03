use crate::error::AppResult;
use r2d2::Pool;
use r2d2_sqlite::SqliteConnectionManager;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::path::Path;

pub type DbPool = Pool<SqliteConnectionManager>;

#[derive(Clone)]
pub struct Db {
    pub pool: DbPool,
}

impl Db {
    pub fn open(path: &Path) -> AppResult<Self> {
        let manager = SqliteConnectionManager::file(path);
        let pool = Pool::builder().max_size(8).build(manager)?;
        let db = Self { pool };
        db.migrate()?;
        Ok(db)
    }

    pub fn migrate(&self) -> AppResult<()> {
        let conn = self.pool.get()?;
        conn.execute_batch(
            r#"
            PRAGMA journal_mode = WAL;
            PRAGMA foreign_keys = ON;

            CREATE TABLE IF NOT EXISTS projects (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                source TEXT NOT NULL,
                source_ref TEXT NOT NULL,
                cache_key TEXT NOT NULL,
                opened_at INTEGER NOT NULL,
                created_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS files (
                project_id TEXT NOT NULL,
                rel_path TEXT NOT NULL,
                lang TEXT,
                size INTEGER NOT NULL,
                sha256 TEXT NOT NULL,
                in_degree INTEGER NOT NULL DEFAULT 0,
                out_degree INTEGER NOT NULL DEFAULT 0,
                PRIMARY KEY (project_id, rel_path),
                FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS file_summaries (
                project_id TEXT NOT NULL,
                rel_path TEXT NOT NULL,
                content_sha TEXT NOT NULL,
                prompt_version INTEGER NOT NULL,
                one_liner TEXT NOT NULL,
                summary TEXT,
                key_symbols TEXT,
                external_deps TEXT,
                created_at INTEGER NOT NULL,
                PRIMARY KEY (project_id, rel_path),
                FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS project_summaries (
                project_id TEXT PRIMARY KEY,
                content_json TEXT NOT NULL,
                prompt_version INTEGER NOT NULL,
                created_at INTEGER NOT NULL,
                FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS edges (
                project_id TEXT NOT NULL,
                from_path TEXT NOT NULL,
                to_path TEXT NOT NULL,
                kind TEXT NOT NULL,
                PRIMARY KEY (project_id, from_path, to_path, kind),
                FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE
            );
            CREATE INDEX IF NOT EXISTS idx_edges_from ON edges(project_id, from_path);
            CREATE INDEX IF NOT EXISTS idx_edges_to ON edges(project_id, to_path);

            CREATE TABLE IF NOT EXISTS learning_paths (
                project_id TEXT PRIMARY KEY,
                content_json TEXT NOT NULL,
                created_at INTEGER NOT NULL,
                FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS chat_conversations (
                id TEXT PRIMARY KEY,
                project_id TEXT NOT NULL,
                created_at INTEGER NOT NULL,
                FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS chat_messages (
                id TEXT PRIMARY KEY,
                conversation_id TEXT NOT NULL,
                role TEXT NOT NULL,
                content TEXT NOT NULL,
                created_at INTEGER NOT NULL,
                FOREIGN KEY (conversation_id) REFERENCES chat_conversations(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS usage_log (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                project_id TEXT,
                model TEXT NOT NULL,
                stage TEXT NOT NULL,
                input_tokens INTEGER NOT NULL,
                output_tokens INTEGER NOT NULL,
                cost_usd REAL NOT NULL,
                created_at INTEGER NOT NULL
            );

            CREATE VIRTUAL TABLE IF NOT EXISTS file_search USING fts5(
                project_id UNINDEXED,
                rel_path,
                symbols,
                summary,
                content,
                tokenize='unicode61'
            );
            "#,
        )?;
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectMeta {
    pub id: String,
    pub name: String,
    pub source: String,
    pub source_ref: String,
    pub opened_at: i64,
}

pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

impl Db {
    pub fn upsert_project(
        &self,
        id: &str,
        name: &str,
        source: &str,
        source_ref: &str,
        cache_key: &str,
    ) -> AppResult<()> {
        let conn = self.pool.get()?;
        let now = now_ms();
        conn.execute(
            "INSERT INTO projects (id, name, source, source_ref, cache_key, opened_at, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)
             ON CONFLICT(id) DO UPDATE SET name=excluded.name, source_ref=excluded.source_ref,
                cache_key=excluded.cache_key, opened_at=excluded.opened_at",
            params![id, name, source, source_ref, cache_key, now],
        )?;
        Ok(())
    }

    pub fn touch_project(&self, id: &str) -> AppResult<()> {
        let conn = self.pool.get()?;
        conn.execute(
            "UPDATE projects SET opened_at = ?2 WHERE id = ?1",
            params![id, now_ms()],
        )?;
        Ok(())
    }

    pub fn get_project(&self, id: &str) -> AppResult<Option<ProjectMeta>> {
        let conn = self.pool.get()?;
        let mut stmt = conn.prepare(
            "SELECT id, name, source, source_ref, opened_at FROM projects WHERE id = ?1",
        )?;
        let mut rows = stmt.query(params![id])?;
        if let Some(row) = rows.next()? {
            Ok(Some(ProjectMeta {
                id: row.get(0)?,
                name: row.get(1)?,
                source: row.get(2)?,
                source_ref: row.get(3)?,
                opened_at: row.get(4)?,
            }))
        } else {
            Ok(None)
        }
    }

    pub fn list_recent_projects(&self, limit: i64) -> AppResult<Vec<ProjectMeta>> {
        let conn = self.pool.get()?;
        let mut stmt = conn.prepare(
            "SELECT id, name, source, source_ref, opened_at FROM projects
             ORDER BY opened_at DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit], |row| {
            Ok(ProjectMeta {
                id: row.get(0)?,
                name: row.get(1)?,
                source: row.get(2)?,
                source_ref: row.get(3)?,
                opened_at: row.get(4)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn delete_project(&self, id: &str) -> AppResult<()> {
        let conn = self.pool.get()?;
        conn.execute("DELETE FROM projects WHERE id = ?1", params![id])?;
        conn.execute(
            "DELETE FROM file_search WHERE project_id = ?1",
            params![id],
        )?;
        Ok(())
    }

    pub fn upsert_file(
        &self,
        project_id: &str,
        rel_path: &str,
        lang: Option<&str>,
        size: u64,
        sha256: &str,
    ) -> AppResult<()> {
        let conn = self.pool.get()?;
        conn.execute(
            "INSERT INTO files (project_id, rel_path, lang, size, sha256)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(project_id, rel_path) DO UPDATE SET
               lang=excluded.lang, size=excluded.size, sha256=excluded.sha256",
            params![project_id, rel_path, lang, size as i64, sha256],
        )?;
        Ok(())
    }

    pub fn clear_files(&self, project_id: &str) -> AppResult<()> {
        let conn = self.pool.get()?;
        conn.execute("DELETE FROM files WHERE project_id = ?1", params![project_id])?;
        conn.execute("DELETE FROM edges WHERE project_id = ?1", params![project_id])?;
        Ok(())
    }
}
