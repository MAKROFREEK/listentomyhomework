use std::path::Path;

use rusqlite::{Connection, Result, params};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Txt,
    Markdown,
    Pdf,
    Epub,
}

impl Format {
    pub fn from_path(path: &Path) -> Option<Self> {
        match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
            "txt" => Some(Self::Txt),
            "md" | "markdown" => Some(Self::Markdown),
            "pdf" => Some(Self::Pdf),
            "epub" => Some(Self::Epub),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Txt => "txt",
            Self::Markdown => "md",
            Self::Pdf => "pdf",
            Self::Epub => "epub",
        }
    }

    fn from_db(value: &str) -> Self {
        match value {
            "md" => Self::Markdown,
            "pdf" => Self::Pdf,
            "epub" => Self::Epub,
            _ => Self::Txt,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentRecord {
    pub id: i64,
    pub path: String,
    pub content_hash: String,
    pub format: Format,
    pub title: String,
    pub added_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookmarkRow {
    pub id: i64,
    pub document_id: i64,
    pub paragraph: usize,
    pub word: Option<usize>,
    pub label: Option<String>,
    pub created_at: i64,
    pub document_hash: String,
    pub paragraph_key: String,
    pub char_offset: usize,
    pub snippet: String,
}

pub const INFERENCE_THREADS_KEY: &str = "inference_threads";
pub const VOICE_KEY: &str = "voice";
pub const SPEED_KEY: &str = "speed_percent";
pub const VOLUME_KEY: &str = "volume";
pub const PRONUNCIATIONS_KEY: &str = "pronunciations";

const MIGRATIONS: &[&str] = &[
    r#"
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
"#,
    r#"
ALTER TABLE bookmarks ADD COLUMN document_hash TEXT NOT NULL DEFAULT '';
ALTER TABLE bookmarks ADD COLUMN paragraph_key TEXT NOT NULL DEFAULT '';
ALTER TABLE bookmarks ADD COLUMN char_offset INTEGER NOT NULL DEFAULT 0;
ALTER TABLE bookmarks ADD COLUMN snippet TEXT NOT NULL DEFAULT '';
"#,
];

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

    pub fn open_document(
        &self,
        path: &Path,
        content_hash: &str,
        format: Format,
        title: &str,
        now: i64,
    ) -> Result<DocumentRecord> {
        let path = path.to_string_lossy().into_owned();

        self.conn.execute(
            "INSERT INTO documents (path, content_hash, format, title, added_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(path) DO UPDATE SET
                 content_hash = excluded.content_hash,
                 format = excluded.format,
                 title = excluded.title",
            params![&path, content_hash, format.as_str(), title, now],
        )?;

        let id: i64 = self.conn.query_row(
            "SELECT id FROM documents WHERE path = ?1",
            params![&path],
            |row| row.get(0),
        )?;

        self.conn.execute(
            "INSERT INTO recents (document_id, last_opened_at) VALUES (?1, ?2)
             ON CONFLICT(document_id) DO UPDATE SET
                 last_opened_at = excluded.last_opened_at",
            params![id, now],
        )?;

        self.document_record(id)
    }

    pub fn document_record(&self, id: i64) -> Result<DocumentRecord> {
        self.conn.query_row(
            "SELECT id, path, content_hash, format, COALESCE(title, ''), added_at
             FROM documents WHERE id = ?1",
            [id],
            document_record_from_row,
        )
    }

    pub fn recents(&self) -> Result<Vec<DocumentRecord>> {
        let mut stmt = self.conn.prepare(
            "SELECT d.id, d.path, d.content_hash, d.format, COALESCE(d.title, ''), d.added_at
             FROM documents d
             JOIN recents r ON r.document_id = d.id
             ORDER BY r.last_opened_at DESC, d.id DESC",
        )?;

        stmt.query_map([], document_record_from_row)?.collect()
    }

    pub fn document_by_path(&self, path: &Path) -> Result<Option<DocumentRecord>> {
        use rusqlite::OptionalExtension;
        self.conn
            .query_row(
                "SELECT id, path, content_hash, format, COALESCE(title, ''), added_at
                 FROM documents WHERE path = ?1",
                [path.to_string_lossy().as_ref()],
                document_record_from_row,
            )
            .optional()
    }

    /// Re-links a library entry to a new path. The document id, recents row,
    /// positions, and bookmarks stay attached to the same content hash.
    pub fn relink_document(
        &self,
        id: i64,
        path: &Path,
        content_hash: &str,
        format: Format,
        title: &str,
    ) -> Result<DocumentRecord> {
        self.conn.execute(
            "UPDATE documents
             SET path = ?2, content_hash = ?3, format = ?4, title = ?5
             WHERE id = ?1",
            params![
                id,
                path.to_string_lossy().as_ref(),
                content_hash,
                format.as_str(),
                title
            ],
        )?;
        self.document_record(id)
    }

    pub fn add_bookmark(
        &self,
        document_id: i64,
        label: Option<&str>,
        now: i64,
        anchor: &crate::bookmark::BookmarkAnchor,
        snippet: &str,
    ) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO bookmarks (
                 document_id, visual_paragraph, word, label, created_at,
                 document_hash, paragraph_key, char_offset, snippet
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                document_id,
                anchor.paragraph as i64,
                anchor.word.map(|word| word as i64),
                label,
                now,
                anchor.document_hash,
                anchor.paragraph_key,
                anchor.char_offset as i64,
                snippet
            ],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn bookmarks(&self, document_id: i64) -> Result<Vec<BookmarkRow>> {
        let mut statement = self.conn.prepare(
            "SELECT id, document_id, visual_paragraph, word, label, created_at,
                    document_hash, paragraph_key, char_offset, snippet
             FROM bookmarks WHERE document_id = ?1
             ORDER BY visual_paragraph, word, id",
        )?;
        statement
            .query_map([document_id], |row| {
                Ok(BookmarkRow {
                    id: row.get(0)?,
                    document_id: row.get(1)?,
                    paragraph: row.get::<_, i64>(2)?.max(0) as usize,
                    word: row
                        .get::<_, Option<i64>>(3)?
                        .map(|word| word.max(0) as usize),
                    label: row.get(4)?,
                    created_at: row.get(5)?,
                    document_hash: row.get(6)?,
                    paragraph_key: row.get(7)?,
                    char_offset: row.get::<_, i64>(8)?.max(0) as usize,
                    snippet: row.get(9)?,
                })
            })?
            .collect()
    }

    pub fn delete_bookmark(&self, id: i64) -> Result<()> {
        self.conn
            .execute("DELETE FROM bookmarks WHERE id = ?1", [id])?;
        Ok(())
    }

    /// Rewrites a rekeyed or approximate anchor after an explicit jump.
    pub fn rewrite_bookmark(
        &self,
        id: i64,
        paragraph: usize,
        word: Option<usize>,
        anchor: &crate::bookmark::BookmarkAnchor,
        snippet: &str,
    ) -> Result<()> {
        self.conn.execute(
            "UPDATE bookmarks
             SET visual_paragraph = ?2, word = ?3, document_hash = ?4,
                 paragraph_key = ?5, char_offset = ?6, snippet = ?7
             WHERE id = ?1",
            params![
                id,
                paragraph as i64,
                word.map(|word| word as i64),
                anchor.document_hash,
                anchor.paragraph_key,
                anchor.char_offset as i64,
                snippet
            ],
        )?;
        Ok(())
    }

    pub fn setting(&self, key: &str) -> Result<Option<String>> {
        use rusqlite::OptionalExtension;
        self.conn
            .query_row("SELECT value FROM settings WHERE key = ?1", [key], |row| {
                row.get(0)
            })
            .optional()
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    /// Saved inference thread count. Missing or malformed values read as
    /// unset so the physical-core default still applies.
    pub fn inference_threads(&self) -> Result<Option<usize>> {
        Ok(self
            .setting(INFERENCE_THREADS_KEY)?
            .and_then(|value| value.parse().ok())
            .filter(|threads| *threads > 0))
    }

    pub fn set_inference_threads(&self, threads: usize) -> Result<()> {
        self.set_setting(INFERENCE_THREADS_KEY, &threads.to_string())
    }

    /// The pronunciation editor text. `None` until the reader saves a map;
    /// an empty string is a deliberately cleared map.
    pub fn pronunciations(&self) -> Result<Option<String>> {
        self.setting(PRONUNCIATIONS_KEY)
    }

    pub fn set_pronunciations(&self, text: &str) -> Result<()> {
        self.set_setting(PRONUNCIATIONS_KEY, text)
    }

    pub fn keybinds(&self) -> Result<Vec<(String, String)>> {
        let mut statement = self
            .conn
            .prepare("SELECT action, binding FROM keybinds ORDER BY action")?;
        statement
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect()
    }

    pub fn set_keybinds(&self, entries: &[(String, String)]) -> Result<()> {
        self.conn.execute("DELETE FROM keybinds", [])?;
        let mut statement = self
            .conn
            .prepare("INSERT INTO keybinds (action, binding) VALUES (?1, ?2)")?;
        for (action, binding) in entries {
            statement.execute(params![action, binding])?;
        }
        Ok(())
    }
}

fn document_record_from_row(row: &rusqlite::Row<'_>) -> Result<DocumentRecord> {
    let format: String = row.get(3)?;

    Ok(DocumentRecord {
        id: row.get(0)?,
        path: row.get(1)?,
        content_hash: row.get(2)?,
        format: Format::from_db(&format),
        title: row.get(4)?,
        added_at: row.get(5)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_db(label: &str) -> (PathBuf, PathBuf) {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("ltmh-db-{label}-{}-{unique}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("library.db");
        (dir, path)
    }

    #[test]
    fn empty_database_gets_the_full_schema() {
        let (dir, path) = temp_db("schema");
        let library = Library::open(&path).unwrap();

        assert_eq!(library.schema_version().unwrap(), 2);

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
    fn settings_round_trip_and_overwrite() {
        let (dir, path) = temp_db("settings");
        let library = Library::open(&path).unwrap();

        assert_eq!(library.setting("theme").unwrap(), None);
        library.set_setting("theme", "dark").unwrap();
        library.set_setting("theme", "light").unwrap();
        assert_eq!(library.setting("theme").unwrap().as_deref(), Some("light"));

        drop(library);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn keybinds_round_trip_and_replace_old_rows() {
        let (dir, path) = temp_db("keybinds");
        let library = Library::open(&path).unwrap();

        assert!(library.keybinds().unwrap().is_empty());
        library
            .set_keybinds(&[
                ("play_pause".to_owned(), "Ctrl+P".to_owned()),
                ("theme".to_owned(), "Y".to_owned()),
            ])
            .unwrap();
        assert_eq!(
            library.keybinds().unwrap(),
            [
                ("play_pause".to_owned(), "Ctrl+P".to_owned()),
                ("theme".to_owned(), "Y".to_owned()),
            ]
        );
        library
            .set_keybinds(&[("quit".to_owned(), "Ctrl+Q".to_owned())])
            .unwrap();
        assert_eq!(
            library.keybinds().unwrap(),
            [("quit".to_owned(), "Ctrl+Q".to_owned())]
        );

        drop(library);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn pronunciation_setting_round_trips_and_clears() {
        let (dir, path) = temp_db("pronunciations");
        let library = Library::open(&path).unwrap();

        assert_eq!(library.pronunciations().unwrap(), None);
        library
            .set_pronunciations("nastenka = Nah-STEN-kuh")
            .unwrap();
        assert_eq!(
            library.pronunciations().unwrap().as_deref(),
            Some("nastenka = Nah-STEN-kuh")
        );
        library.set_pronunciations("").unwrap();
        assert_eq!(library.pronunciations().unwrap().as_deref(), Some(""));

        drop(library);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn inference_threads_ignore_missing_and_malformed_values() {
        let (dir, path) = temp_db("threads");
        let library = Library::open(&path).unwrap();

        assert_eq!(library.inference_threads().unwrap(), None);
        library.set_setting(INFERENCE_THREADS_KEY, "many").unwrap();
        assert_eq!(library.inference_threads().unwrap(), None);
        library.set_inference_threads(6).unwrap();
        assert_eq!(library.inference_threads().unwrap(), Some(6));

        drop(library);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn volume_setting_round_trips_and_ignores_malformed_values() {
        let (dir, path) = temp_db("volume");
        let library = Library::open(&path).unwrap();

        assert_eq!(library.setting(VOLUME_KEY).unwrap(), None);
        library.set_setting(VOLUME_KEY, "loud").unwrap();
        assert!(
            library
                .setting(VOLUME_KEY)
                .unwrap()
                .unwrap()
                .parse::<f32>()
                .is_err()
        );

        library
            .set_setting(VOLUME_KEY, &0.65f32.to_string())
            .unwrap();
        let stored: f32 = library
            .setting(VOLUME_KEY)
            .unwrap()
            .unwrap()
            .parse()
            .unwrap();
        assert!((stored - 0.65).abs() < 1e-6);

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
            .query_row(
                "SELECT value FROM settings WHERE key = 'theme'",
                [],
                |row| row.get(0),
            )
            .unwrap();

        assert_eq!(library.schema_version().unwrap(), 2);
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

    #[test]
    fn format_from_extension_is_case_insensitive() {
        assert_eq!(Format::from_path(Path::new("book.TXT")), Some(Format::Txt));
        assert_eq!(
            Format::from_path(Path::new("book.Markdown")),
            Some(Format::Markdown)
        );
        assert_eq!(Format::from_path(Path::new("book.pdf")), Some(Format::Pdf));
        assert_eq!(
            Format::from_path(Path::new("book.epub")),
            Some(Format::Epub)
        );
        assert_eq!(Format::from_path(Path::new("book.doc")), None);
    }

    #[test]
    fn opening_a_document_records_and_refreshes_its_recent() {
        let (dir, path) = temp_db("recent");
        let library = Library::open(&path).unwrap();
        let book = Path::new("/tmp/book.md");

        let first = library
            .open_document(book, "hash-1", Format::Markdown, "book", 10)
            .unwrap();
        assert_eq!(library.recents().unwrap(), vec![first.clone()]);

        let second = library
            .open_document(book, "hash-2", Format::Markdown, "renamed", 20)
            .unwrap();

        assert_eq!(second.id, first.id);
        assert_eq!(second.content_hash, "hash-2");
        assert_eq!(second.title, "renamed");
        assert_eq!(library.recents().unwrap(), vec![second]);

        drop(library);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn recents_are_ordered_by_last_opened() {
        let (dir, path) = temp_db("order");
        let library = Library::open(&path).unwrap();

        let alpha = library
            .open_document(Path::new("/tmp/alpha.txt"), "a", Format::Txt, "alpha", 10)
            .unwrap();
        let beta = library
            .open_document(Path::new("/tmp/beta.txt"), "b", Format::Txt, "beta", 20)
            .unwrap();

        let paths = |recents: &[DocumentRecord]| {
            recents
                .iter()
                .map(|document| document.path.clone())
                .collect::<Vec<_>>()
        };

        assert_eq!(
            paths(&library.recents().unwrap()),
            [beta.path.clone(), alpha.path.clone()]
        );

        let alpha = library
            .open_document(Path::new("/tmp/alpha.txt"), "a2", Format::Txt, "alpha", 30)
            .unwrap();

        assert_eq!(paths(&library.recents().unwrap()), [alpha.path, beta.path]);

        drop(library);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn bookmarks_round_trip_with_the_anchor_columns() {
        let (dir, path) = temp_db("bookmarks");
        let library = Library::open(&path).unwrap();
        let record = library
            .open_document(
                Path::new("/tmp/book.md"),
                "hash",
                Format::Markdown,
                "book",
                10,
            )
            .unwrap();
        let anchor = crate::bookmark::BookmarkAnchor {
            document_hash: "hash".to_owned(),
            paragraph_key: "key".to_owned(),
            paragraph: 3,
            word: Some(2),
            char_offset: 9,
        };

        let id = library
            .add_bookmark(record.id, Some("note"), 20, &anchor, "snippet")
            .unwrap();
        let rows = library.bookmarks(record.id).unwrap();

        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].id, id);
        assert_eq!(rows[0].paragraph, 3);
        assert_eq!(rows[0].word, Some(2));
        assert_eq!(rows[0].label.as_deref(), Some("note"));
        assert_eq!(rows[0].document_hash, "hash");
        assert_eq!(rows[0].paragraph_key, "key");
        assert_eq!(rows[0].char_offset, 9);
        assert_eq!(rows[0].snippet, "snippet");

        let rewritten = crate::bookmark::BookmarkAnchor {
            document_hash: "hash-2".to_owned(),
            paragraph_key: "key-2".to_owned(),
            paragraph: 4,
            word: None,
            char_offset: 1,
        };
        library
            .rewrite_bookmark(id, 4, None, &rewritten, "new snippet")
            .unwrap();
        let rows = library.bookmarks(record.id).unwrap();
        assert_eq!(rows[0].paragraph, 4);
        assert_eq!(rows[0].word, None);
        assert_eq!(rows[0].document_hash, "hash-2");

        library.delete_bookmark(id).unwrap();
        assert!(library.bookmarks(record.id).unwrap().is_empty());

        drop(library);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn version_one_databases_gain_the_bookmark_anchor_columns() {
        let (dir, path) = temp_db("migrate-bookmarks");
        let conn = Connection::open(&path).unwrap();
        conn.execute_batch(MIGRATIONS[0]).unwrap();
        conn.pragma_update(None, "user_version", 1).unwrap();
        drop(conn);

        let library = Library::open(&path).unwrap();
        assert_eq!(library.schema_version().unwrap(), 2);
        let mut stmt = library
            .connection()
            .prepare("PRAGMA table_info(bookmarks)")
            .unwrap();
        let columns: Vec<String> = stmt
            .query_map([], |row| row.get(1))
            .unwrap()
            .map(|row| row.unwrap())
            .collect();
        for column in ["document_hash", "paragraph_key", "char_offset", "snippet"] {
            assert!(columns.iter().any(|candidate| candidate == column));
        }

        drop(stmt);
        drop(library);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn relinking_keeps_the_document_id_and_attached_rows() {
        let (dir, path) = temp_db("relink");
        let library = Library::open(&path).unwrap();
        let record = library
            .open_document(
                Path::new("/tmp/old.md"),
                "hash",
                Format::Markdown,
                "book",
                10,
            )
            .unwrap();
        let anchor = crate::bookmark::BookmarkAnchor {
            document_hash: "hash".to_owned(),
            paragraph_key: "key".to_owned(),
            paragraph: 1,
            word: None,
            char_offset: 0,
        };
        library
            .add_bookmark(record.id, None, 20, &anchor, "snippet")
            .unwrap();

        let relinked = library
            .relink_document(
                record.id,
                Path::new("/tmp/new.md"),
                "hash",
                Format::Markdown,
                "renamed",
            )
            .unwrap();

        assert_eq!(relinked.id, record.id);
        assert_eq!(relinked.path, "/tmp/new.md");
        assert_eq!(relinked.title, "renamed");
        assert_eq!(library.bookmarks(record.id).unwrap().len(), 1);
        assert_eq!(library.recents().unwrap(), vec![relinked]);

        drop(library);
        fs::remove_dir_all(dir).unwrap();
    }
}
