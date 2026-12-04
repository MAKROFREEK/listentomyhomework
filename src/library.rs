use std::path::Path;

use rusqlite::{Connection, Result};

const MIGRATIONS: &[&str] = &[r#"
CREATE TABLE documents (
    id INTEGER PRIMARY KEY,
    path TEXT NOT NULL,
    content_hash TEXT NOT NULL,
    format TEXT NOT NULL,
    title TEXT,
    added_at INTEGER NOT NULL
);

CREATE UNIQUE INDEX documents_path ON documents(path);
CREATE INDEX documents_content_hash ON documents(content_hash);

CREATE TABLE recents (
    document_id INTEGER PRIMARY KEY REFERENCES documents(id) ON DELETE CASCADE,
    last_opened_at INTEGER NOT NULL
);

CREATE TABLE positions (
    document_id INTEGER PRIMARY KEY REFERENCES documents(id) ON DELETE CASCADE,
    visual_paragraph INTEGER NOT NULL,
    word INTEGER NOT NULL DEFAULT 0,
    updated_at INTEGER NOT NULL
);

CREATE TABLE bookmarks (
    id INTEGER PRIMARY KEY,
    document_id INTEGER NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
    visual_paragraph INTEGER NOT NULL,
    word INTEGER,
    label TEXT,
    created_at INTEGER NOT NULL
);

CREATE INDEX bookmarks_document ON bookmarks(document_id);

CREATE TABLE settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE TABLE keybinds (
    action TEXT PRIMARY KEY,
    binding TEXT NOT NULL
);
"#];

pub struct Library {
    conn: Connection,
}

impl Library {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let mut conn = Connection::open(path)?;
        conn.query_row("PRAGMA journal_mode = WAL", [], |_| Ok(()))?;
        conn.pragma_update(None, "foreign_keys", true)?;
        Self::migrate(&mut conn)?;
        Ok(Self { conn })
    }

    fn migrate(conn: &mut Connection) -> Result<()> {
        let version: i64 = conn.pragma_query_value(None, "user_version", |row| row.get(0))?;
        for (index, migration) in MIGRATIONS.iter().enumerate().skip(version as usize) {
            let tx = conn.transaction()?;
            tx.execute_batch(migration)?;
            tx.pragma_update(None, "user_version", (index + 1) as i64)?;
            tx.commit()?;
        }
        Ok(())
    }

    pub fn connection(&self) -> &Connection {
        &self.conn
    }

    pub fn schema_version(&self) -> Result<i64> {
        self.conn
            .pragma_query_value(None, "user_version", |row| row.get(0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_db(label: &str) -> (PathBuf, PathBuf) {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "ltmh-db-{label}-{}-{unique}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("library.db");
        (dir, path)
    }

    #[test]
    fn empty_database_gets_the_full_schema() {
        let (dir, path) = temp_db("schema");
        let library = Library::open(&path).unwrap();

        assert_eq!(library.schema_version().unwrap(), 1);

        let mut stmt = library
            .connection()
            .prepare(
                "SELECT name FROM sqlite_master
                 WHERE type = 'table' AND name NOT LIKE 'sqlite_%'
                 ORDER BY name",
            )
            .unwrap();
        let tables: Vec<String> = stmt
            .query_map([], |row| row.get(0))
            .unwrap()
            .map(|row| row.unwrap())
            .collect();

        assert_eq!(
            tables,
            [
                "bookmarks",
                "documents",
                "keybinds",
                "positions",
                "recents",
                "settings"
            ]
        );

        drop(stmt);
        drop(library);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn file_database_uses_wal() {
        let (dir, path) = temp_db("wal");
        let library = Library::open(&path).unwrap();

        let mode: String = library
            .connection()
            .query_row("PRAGMA journal_mode", [], |row| row.get(0))
            .unwrap();

        assert_eq!(mode, "wal");

        drop(library);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn reopening_keeps_data_and_does_not_rerun_migrations() {
        let (dir, path) = temp_db("reopen");

        let library = Library::open(&path).unwrap();
        library
            .connection()
            .execute(
                "INSERT INTO settings (key, value) VALUES (?1, ?2)",
                ("theme", "dark"),
            )
            .unwrap();
        drop(library);

        let library = Library::open(&path).unwrap();
        let value: String = library
            .connection()
            .query_row("SELECT value FROM settings WHERE key = 'theme'", [], |row| {
                row.get(0)
            })
            .unwrap();

        assert_eq!(library.schema_version().unwrap(), 1);
        assert_eq!(value, "dark");

        drop(library);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn deleting_a_document_cascades_to_recents() {
        let (dir, path) = temp_db("cascade");
        let library = Library::open(&path).unwrap();
        let conn = library.connection();

        conn.execute(
            "INSERT INTO documents (id, path, content_hash, format, added_at)
             VALUES (1, '/tmp/book.txt', 'abc', 'txt', 0)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO recents (document_id, last_opened_at) VALUES (1, 0)",
            [],
        )
        .unwrap();
        conn.execute("DELETE FROM documents WHERE id = 1", [])
            .unwrap();

        let recents: i64 = conn
            .query_row("SELECT COUNT(*) FROM recents", [], |row| row.get(0))
            .unwrap();

        assert_eq!(recents, 0);

        drop(library);
        fs::remove_dir_all(dir).unwrap();
    }
}
