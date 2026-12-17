//! Encrypted local database (SQLCipher via rusqlite `bundled-sqlcipher`).
//! File: `<app folder>/data/greenroom.db`. Key: 32 random bytes from
//! `secrets.enc` (protected by the user passphrase with Argon2id).
//! WAL mode; schema migrations with `rusqlite_migration`.

use crate::hex;
use crate::question_bank::{filter_questions, QuestionFilter};
use crate::question_seeds::SEED_QUESTIONS;
use crate::tokens::estimate_tokens;
use crate::AppPaths;
use rand::RngCore;
use rusqlite::{params, Connection, OptionalExtension};
use rusqlite_migration::{Migrations, M};
use std::fmt;
use std::fs;
use std::io;
use std::path::Path;
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug)]
pub enum DbError {
    Sqlite(rusqlite::Error),
    Migration(String),
    InvalidKey(String),
    NotFound,
    Io(io::Error),
}

impl fmt::Display for DbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DbError::Sqlite(err) => write!(f, "Database error: {err}"),
            DbError::Migration(msg) => write!(f, "Database migration failed: {msg}"),
            DbError::InvalidKey(msg) => write!(f, "{msg}"),
            DbError::NotFound => write!(f, "The item was not found."),
            DbError::Io(err) => write!(f, "File error: {err}"),
        }
    }
}

impl std::error::Error for DbError {}

impl From<rusqlite::Error> for DbError {
    fn from(err: rusqlite::Error) -> Self {
        DbError::Sqlite(err)
    }
}

impl From<io::Error> for DbError {
    fn from(err: io::Error) -> Self {
        DbError::Io(err)
    }
}

const SCHEMA_V1: &str = r#"
CREATE TABLE sessions (
    id TEXT PRIMARY KEY,
    mode TEXT NOT NULL,
    title TEXT NOT NULL,
    started_at INTEGER NOT NULL,
    ended_at INTEGER,
    provider TEXT NOT NULL DEFAULT '',
    model TEXT NOT NULL DEFAULT '',
    meta TEXT NOT NULL DEFAULT '{}',
    updated_at INTEGER NOT NULL
);
CREATE INDEX idx_sessions_started ON sessions(started_at DESC);

CREATE TABLE messages (
    id TEXT PRIMARY KEY,
    session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    role TEXT NOT NULL,
    content TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    tokens INTEGER NOT NULL DEFAULT 0,
    meta TEXT NOT NULL DEFAULT ''
);
CREATE INDEX idx_messages_session ON messages(session_id, created_at);

CREATE TABLE notes (
    id TEXT PRIMARY KEY,
    session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    body TEXT NOT NULL,
    created_at INTEGER NOT NULL
);
CREATE INDEX idx_notes_session ON notes(session_id, created_at);

CREATE TABLE reviews (
    id TEXT PRIMARY KEY,
    session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    summary TEXT NOT NULL DEFAULT '',
    strengths TEXT NOT NULL DEFAULT '[]',
    gaps TEXT NOT NULL DEFAULT '[]',
    plan TEXT NOT NULL DEFAULT '[]',
    total_score REAL,
    created_at INTEGER NOT NULL
);
CREATE INDEX idx_reviews_session ON reviews(session_id);

CREATE TABLE stories (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    tags TEXT NOT NULL DEFAULT '[]',
    situation TEXT NOT NULL DEFAULT '',
    task TEXT NOT NULL DEFAULT '',
    action TEXT NOT NULL DEFAULT '',
    result TEXT NOT NULL DEFAULT '',
    draft TEXT NOT NULL DEFAULT '',
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE TABLE questions (
    id TEXT PRIMARY KEY,
    text TEXT NOT NULL,
    category TEXT NOT NULL,
    role_group TEXT NOT NULL,
    difficulty TEXT NOT NULL,
    custom INTEGER NOT NULL DEFAULT 0,
    favorite INTEGER NOT NULL DEFAULT 0,
    used_count INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE answers (
    id TEXT PRIMARY KEY,
    text TEXT NOT NULL,
    tags TEXT NOT NULL DEFAULT '[]',
    favorite INTEGER NOT NULL DEFAULT 0,
    source_session_id TEXT,
    created_at INTEGER NOT NULL
);

CREATE TABLE prep_documents (
    id TEXT PRIMARY KEY,
    kind TEXT NOT NULL,
    body TEXT NOT NULL,
    created_at INTEGER NOT NULL
);

CREATE TABLE usage_stats (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    sessions INTEGER NOT NULL DEFAULT 0,
    questions INTEGER NOT NULL DEFAULT 0,
    stories INTEGER NOT NULL DEFAULT 0
);
INSERT INTO usage_stats (id, sessions, questions, stories) VALUES (1, 0, 0, 0);
"#;

fn migrations() -> &'static Migrations<'static> {
    static MIGRATIONS: OnceLock<Migrations<'static>> = OnceLock::new();
    MIGRATIONS.get_or_init(|| Migrations::new(vec![M::up(SCHEMA_V1)]))
}

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Local time text for a timestamp in milliseconds (for example 2026-12-17 20:15).
pub fn format_time_ms(ms: i64) -> String {
    chrono::DateTime::from_timestamp_millis(ms)
        .map(|d| {
            d.with_timezone(&chrono::Local)
                .format("%Y-%m-%d %H:%M")
                .to_string()
        })
        .unwrap_or_default()
}

/// Random hex id with a short prefix, e.g. "s_9f3a...".
pub fn new_id(prefix: &str) -> String {
    let mut bytes = [0u8; 10];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    format!("{prefix}_{}", hex::encode(&bytes))
}

fn map_open_error(err: rusqlite::Error) -> DbError {
    let text = err.to_string().to_ascii_lowercase();
    if text.contains("not a database") || text.contains("encrypted") || text.contains("malformed") {
        DbError::InvalidKey(
            "The history database could not be opened. The key is wrong or the file is damaged."
                .to_string(),
        )
    } else {
        DbError::Sqlite(err)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    pub id: String,
    pub mode: String,
    pub title: String,
    pub started_at: i64,
    pub ended_at: Option<i64>,
    pub provider: String,
    pub model: String,
    pub meta: String,
    pub updated_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub id: String,
    pub session_id: String,
    pub role: String,
    pub content: String,
    pub created_at: i64,
    pub tokens: i64,
    pub meta: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    pub id: String,
    pub session_id: String,
    pub body: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Review {
    pub id: String,
    pub session_id: String,
    pub summary: String,
    pub strengths: Vec<String>,
    pub gaps: Vec<String>,
    pub plan: Vec<String>,
    pub total_score: Option<f64>,
    pub created_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionSummary {
    pub id: String,
    pub mode: String,
    pub title: String,
    pub started_at: i64,
    pub ended_at: Option<i64>,
    pub message_count: i64,
    pub note_count: i64,
    pub has_review: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SessionDetail {
    pub session: Session,
    pub messages: Vec<Message>,
    pub notes: Vec<Note>,
    pub review: Option<Review>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Story {
    pub id: String,
    pub title: String,
    pub tags: Vec<String>,
    pub situation: String,
    pub task: String,
    pub action: String,
    pub result: String,
    pub draft: String,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    pub id: String,
    pub text: String,
    pub category: String,
    pub role_group: String,
    pub difficulty: String,
    pub custom: bool,
    pub favorite: bool,
    pub used_count: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrepDoc {
    pub id: String,
    pub kind: String,
    pub body: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    pub id: String,
    pub text: String,
    pub tags: Vec<String>,
    pub favorite: bool,
    pub source_session_id: Option<String>,
    pub created_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UsageStats {
    pub sessions: i64,
    pub questions: i64,
    pub stories: i64,
}

fn tags_to_json(tags: &[String]) -> String {
    serde_json::to_string(tags).unwrap_or_else(|_| "[]".to_string())
}

fn tags_from_json(text: &str) -> Vec<String> {
    serde_json::from_str::<Vec<String>>(text).unwrap_or_default()
}

fn normalize_tags(tags: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for raw in tags {
        let tag = raw.trim().trim_start_matches('#').trim();
        if tag.is_empty() {
            continue;
        }
        if !out.iter().any(|t| t.eq_ignore_ascii_case(tag)) {
            out.push(tag.to_string());
        }
    }
    out
}

pub struct Database {
    conn: Connection,
}

impl Database {
    /// Open or create the encrypted database. The key is 32 bytes as 64 hex
    /// characters (from `secrets.enc`).
    pub fn open(path: &Path, key_hex: &str) -> Result<Self, DbError> {
        let key_hex = key_hex.trim().to_ascii_lowercase();
        let valid = key_hex.len() == 64 && key_hex.bytes().all(|b| b.is_ascii_hexdigit());
        if !valid {
            return Err(DbError::InvalidKey(
                "The database key is not valid.".to_string(),
            ));
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut conn = Connection::open(path).map_err(map_open_error)?;
        // Raw 256-bit key. key_hex is checked hex, so the SQL text is safe.
        conn.execute_batch(&format!("PRAGMA key = \"x'{key_hex}'\";"))
            .map_err(map_open_error)?;
        // Reading the schema proves the key works (or the file is new).
        conn.query_row("SELECT count(*) FROM sqlite_master", [], |row| {
            row.get::<_, i64>(0)
        })
        .map_err(map_open_error)?;
        conn.execute_batch(
            "PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL;",
        )?;
        migrations()
            .to_latest(&mut conn)
            .map_err(|err| DbError::Migration(err.to_string()))?;
        let db = Self { conn };
        db.seed_questions()?;
        Ok(db)
    }

    fn seed_questions(&self) -> Result<(), DbError> {
        let count: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM questions WHERE custom = 0",
            [],
            |row| row.get(0),
        )?;
        if count > 0 {
            return Ok(());
        }
        let tx = self.conn.unchecked_transaction()?;
        {
            let mut stmt = tx.prepare(
                "INSERT OR IGNORE INTO questions
                 (id, text, category, role_group, difficulty, custom, favorite, used_count)
                 VALUES (?1, ?2, ?3, ?4, ?5, 0, 0, 0)",
            )?;
            for (i, (category, role_group, difficulty, text)) in SEED_QUESTIONS.iter().enumerate() {
                let id = format!("seed-{:03}", i + 1);
                stmt.execute(params![id, text, category, role_group, difficulty])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    // ---------- Sessions ----------

    pub fn create_session(
        &self,
        mode: &str,
        title: &str,
        provider: &str,
        model: &str,
    ) -> Result<Session, DbError> {
        let now = now_ms();
        let session = Session {
            id: new_id("s"),
            mode: mode.to_string(),
            title: title.trim().to_string(),
            started_at: now,
            ended_at: None,
            provider: provider.to_string(),
            model: model.to_string(),
            meta: "{}".to_string(),
            updated_at: now,
        };
        let tx = self.conn.unchecked_transaction()?;
        tx.execute(
            "INSERT INTO sessions (id, mode, title, started_at, ended_at, provider, model, meta, updated_at)
             VALUES (?1, ?2, ?3, ?4, NULL, ?5, ?6, ?7, ?8)",
            params![
                session.id,
                session.mode,
                session.title,
                session.started_at,
                session.provider,
                session.model,
                session.meta,
                session.updated_at
            ],
        )?;
        tx.execute(
            "UPDATE usage_stats SET sessions = sessions + 1 WHERE id = 1",
            [],
        )?;
        tx.commit()?;
        Ok(session)
    }

    pub fn session_exists(&self, id: &str) -> Result<bool, DbError> {
        let found: Option<i64> = self
            .conn
            .query_row("SELECT 1 FROM sessions WHERE id = ?1", params![id], |r| {
                r.get(0)
            })
            .optional()?;
        Ok(found.is_some())
    }

    pub fn set_session_title(&self, id: &str, title: &str) -> Result<(), DbError> {
        let changed = self.conn.execute(
            "UPDATE sessions SET title = ?1, updated_at = ?2 WHERE id = ?3",
            params![title.trim(), now_ms(), id],
        )?;
        if changed == 0 {
            Err(DbError::NotFound)
        } else {
            Ok(())
        }
    }

    pub fn set_session_meta(&self, id: &str, meta: &str) -> Result<(), DbError> {
        let changed = self.conn.execute(
            "UPDATE sessions SET meta = ?1, updated_at = ?2 WHERE id = ?3",
            params![meta, now_ms(), id],
        )?;
        if changed == 0 {
            Err(DbError::NotFound)
        } else {
            Ok(())
        }
    }

    /// End a session. Keeps the first end time if it is already ended.
    pub fn end_session(&self, id: &str) -> Result<(), DbError> {
        let now = now_ms();
        let changed = self.conn.execute(
            "UPDATE sessions SET ended_at = COALESCE(ended_at, ?1), updated_at = ?2 WHERE id = ?3",
            params![now, now, id],
        )?;
        if changed == 0 {
            Err(DbError::NotFound)
        } else {
            Ok(())
        }
    }

    pub fn get_session(&self, id: &str) -> Result<Option<SessionDetail>, DbError> {
        let session: Option<Session> = self
            .conn
            .query_row(
                "SELECT id, mode, title, started_at, ended_at, provider, model, meta, updated_at
                 FROM sessions WHERE id = ?1",
                params![id],
                |row| {
                    Ok(Session {
                        id: row.get(0)?,
                        mode: row.get(1)?,
                        title: row.get(2)?,
                        started_at: row.get(3)?,
                        ended_at: row.get(4)?,
                        provider: row.get(5)?,
                        model: row.get(6)?,
                        meta: row.get(7)?,
                        updated_at: row.get(8)?,
                    })
                },
            )
            .optional()?;
        let Some(session) = session else {
            return Ok(None);
        };

        let messages = {
            let mut stmt = self.conn.prepare(
                "SELECT id, session_id, role, content, created_at, tokens, meta
                 FROM messages WHERE session_id = ?1 ORDER BY created_at ASC, rowid ASC",
            )?;
            let rows = stmt.query_map(params![id], |row| {
                Ok(Message {
                    id: row.get(0)?,
                    session_id: row.get(1)?,
                    role: row.get(2)?,
                    content: row.get(3)?,
                    created_at: row.get(4)?,
                    tokens: row.get(5)?,
                    meta: row.get(6)?,
                })
            })?;
            rows.collect::<Result<Vec<_>, _>>()?
        };
        let notes = self.notes_for(id)?;
        let review = self.review_for(id)?;
        Ok(Some(SessionDetail {
            session,
            messages,
            notes,
            review,
        }))
    }

    /// List sessions, newest first. `mode` filters by mode when Some.
    pub fn list_sessions(&self, mode: Option<&str>) -> Result<Vec<SessionSummary>, DbError> {
        let sql = "SELECT s.id, s.mode, s.title, s.started_at, s.ended_at,
                    (SELECT COUNT(*) FROM messages m WHERE m.session_id = s.id),
                    (SELECT COUNT(*) FROM notes n WHERE n.session_id = s.id),
                    (SELECT COUNT(*) FROM reviews r WHERE r.session_id = s.id)
                   FROM sessions s
                   WHERE (?1 IS NULL OR s.mode = ?1)
                   ORDER BY s.started_at DESC, s.rowid DESC";
        let mut stmt = self.conn.prepare(sql)?;
        let rows = stmt.query_map(params![mode], |row| {
            Ok(SessionSummary {
                id: row.get(0)?,
                mode: row.get(1)?,
                title: row.get(2)?,
                started_at: row.get(3)?,
                ended_at: row.get(4)?,
                message_count: row.get(5)?,
                note_count: row.get(6)?,
                has_review: row.get::<_, i64>(7)? > 0,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    /// Delete one session. Messages, notes, and reviews go with it (cascade).
    pub fn delete_session(&self, id: &str) -> Result<bool, DbError> {
        let tx = self.conn.unchecked_transaction()?;
        // Explicit deletes for old schemas where foreign keys might be off,
        // then the session row. One transaction.
        tx.execute("DELETE FROM messages WHERE session_id = ?1", params![id])?;
        tx.execute("DELETE FROM notes WHERE session_id = ?1", params![id])?;
        tx.execute("DELETE FROM reviews WHERE session_id = ?1", params![id])?;
        let removed = tx.execute("DELETE FROM sessions WHERE id = ?1", params![id])?;
        tx.commit()?;
        Ok(removed > 0)
    }

    /// Clear all session history and reset session/question usage counts.
    /// Stories and the question bank stay.
    pub fn clear_history(&self) -> Result<(), DbError> {
        let tx = self.conn.unchecked_transaction()?;
        tx.execute("DELETE FROM messages", [])?;
        tx.execute("DELETE FROM notes", [])?;
        tx.execute("DELETE FROM reviews", [])?;
        tx.execute("DELETE FROM sessions", [])?;
        tx.execute(
            "UPDATE usage_stats SET sessions = 0, questions = 0,
             stories = (SELECT COUNT(*) FROM stories) WHERE id = 1",
            [],
        )?;
        tx.commit()?;
        Ok(())
    }

    // ---------- Messages ----------

    /// Save one message and touch its session in one transaction.
    pub fn add_message(
        &self,
        session_id: &str,
        role: &str,
        content: &str,
        meta: &str,
    ) -> Result<Message, DbError> {
        if !self.session_exists(session_id)? {
            return Err(DbError::NotFound);
        }
        let now = now_ms();
        let message = Message {
            id: new_id("m"),
            session_id: session_id.to_string(),
            role: role.to_string(),
            content: content.to_string(),
            created_at: now,
            tokens: estimate_tokens(content) as i64,
            meta: meta.to_string(),
        };
        let tx = self.conn.unchecked_transaction()?;
        tx.execute(
            "INSERT INTO messages (id, session_id, role, content, created_at, tokens, meta)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                message.id,
                message.session_id,
                message.role,
                message.content,
                message.created_at,
                message.tokens,
                message.meta
            ],
        )?;
        tx.execute(
            "UPDATE sessions SET updated_at = ?1 WHERE id = ?2",
            params![now, session_id],
        )?;
        if role == "user" {
            tx.execute(
                "UPDATE usage_stats SET questions = questions + 1 WHERE id = 1",
                [],
            )?;
        }
        tx.commit()?;
        Ok(message)
    }

    pub fn set_message_content(&self, id: &str, content: &str) -> Result<(), DbError> {
        let changed = self.conn.execute(
            "UPDATE messages SET content = ?1, tokens = ?2 WHERE id = ?3",
            params![content, estimate_tokens(content) as i64, id],
        )?;
        if changed == 0 {
            Err(DbError::NotFound)
        } else {
            Ok(())
        }
    }

    pub fn set_message_meta(&self, id: &str, meta: &str) -> Result<(), DbError> {
        let changed = self.conn.execute(
            "UPDATE messages SET meta = ?1 WHERE id = ?2",
            params![meta, id],
        )?;
        if changed == 0 {
            Err(DbError::NotFound)
        } else {
            Ok(())
        }
    }

    // ---------- Notes ----------

    pub fn add_note(&self, session_id: &str, body: &str) -> Result<Note, DbError> {
        if !self.session_exists(session_id)? {
            return Err(DbError::NotFound);
        }
        let note = Note {
            id: new_id("n"),
            session_id: session_id.to_string(),
            body: body.to_string(),
            created_at: now_ms(),
        };
        let tx = self.conn.unchecked_transaction()?;
        tx.execute(
            "INSERT INTO notes (id, session_id, body, created_at) VALUES (?1, ?2, ?3, ?4)",
            params![note.id, note.session_id, note.body, note.created_at],
        )?;
        tx.execute(
            "UPDATE sessions SET updated_at = ?1 WHERE id = ?2",
            params![note.created_at, session_id],
        )?;
        tx.commit()?;
        Ok(note)
    }

    pub fn delete_note(&self, id: &str) -> Result<bool, DbError> {
        let removed = self
            .conn
            .execute("DELETE FROM notes WHERE id = ?1", params![id])?;
        Ok(removed > 0)
    }

    pub fn notes_for(&self, session_id: &str) -> Result<Vec<Note>, DbError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, session_id, body, created_at FROM notes
             WHERE session_id = ?1 ORDER BY created_at ASC, rowid ASC",
        )?;
        let rows = stmt.query_map(params![session_id], |row| {
            Ok(Note {
                id: row.get(0)?,
                session_id: row.get(1)?,
                body: row.get(2)?,
                created_at: row.get(3)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    // ---------- Reviews (end reports) ----------

    /// Save a review or report for a session.
    pub fn save_review(
        &self,
        session_id: &str,
        summary: &str,
        strengths: &[String],
        gaps: &[String],
        plan: &[String],
        total_score: Option<f64>,
    ) -> Result<Review, DbError> {
        if !self.session_exists(session_id)? {
            return Err(DbError::NotFound);
        }
        let review = Review {
            id: new_id("r"),
            session_id: session_id.to_string(),
            summary: summary.to_string(),
            strengths: strengths.to_vec(),
            gaps: gaps.to_vec(),
            plan: plan.to_vec(),
            total_score,
            created_at: now_ms(),
        };
        let tx = self.conn.unchecked_transaction()?;
        tx.execute(
            "INSERT INTO reviews (id, session_id, summary, strengths, gaps, plan, total_score, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                review.id,
                review.session_id,
                review.summary,
                tags_to_json(&review.strengths),
                tags_to_json(&review.gaps),
                tags_to_json(&review.plan),
                review.total_score,
                review.created_at
            ],
        )?;
        tx.execute(
            "UPDATE sessions SET updated_at = ?1 WHERE id = ?2",
            params![review.created_at, session_id],
        )?;
        tx.commit()?;
        Ok(review)
    }

    /// The newest review for a session, if any.
    pub fn review_for(&self, session_id: &str) -> Result<Option<Review>, DbError> {
        let review = self
            .conn
            .query_row(
                "SELECT id, session_id, summary, strengths, gaps, plan, total_score, created_at
                 FROM reviews WHERE session_id = ?1 ORDER BY created_at DESC, rowid DESC LIMIT 1",
                params![session_id],
                |row| {
                    Ok(Review {
                        id: row.get(0)?,
                        session_id: row.get(1)?,
                        summary: row.get(2)?,
                        strengths: tags_from_json(&row.get::<_, String>(3)?),
                        gaps: tags_from_json(&row.get::<_, String>(4)?),
                        plan: tags_from_json(&row.get::<_, String>(5)?),
                        total_score: row.get(6)?,
                        created_at: row.get(7)?,
                    })
                },
            )
            .optional()?;
        Ok(review)
    }

    // ---------- Stories ----------

    /// Create or update a STAR story. Pass `id` = None to create.
    #[allow(clippy::too_many_arguments)]
    pub fn save_story(
        &self,
        id: Option<&str>,
        title: &str,
        tags: &[String],
        situation: &str,
        task: &str,
        action: &str,
        result: &str,
        draft: &str,
    ) -> Result<Story, DbError> {
        let now = now_ms();
        let tags = normalize_tags(tags);
        let title = title.trim();
        let title = if title.is_empty() {
            "Untitled story"
        } else {
            title
        };
        let tx = self.conn.unchecked_transaction()?;
        let story = if let Some(existing_id) = id {
            let created_at: Option<i64> = tx
                .query_row(
                    "SELECT created_at FROM stories WHERE id = ?1",
                    params![existing_id],
                    |row| row.get(0),
                )
                .optional()?;
            let Some(created_at) = created_at else {
                return Err(DbError::NotFound);
            };
            tx.execute(
                "UPDATE stories SET title = ?1, tags = ?2, situation = ?3, task = ?4,
                 action = ?5, result = ?6, draft = ?7, updated_at = ?8 WHERE id = ?9",
                params![
                    title,
                    tags_to_json(&tags),
                    situation,
                    task,
                    action,
                    result,
                    draft,
                    now,
                    existing_id
                ],
            )?;
            Story {
                id: existing_id.to_string(),
                title: title.to_string(),
                tags,
                situation: situation.to_string(),
                task: task.to_string(),
                action: action.to_string(),
                result: result.to_string(),
                draft: draft.to_string(),
                created_at,
                updated_at: now,
            }
        } else {
            let story = Story {
                id: new_id("st"),
                title: title.to_string(),
                tags,
                situation: situation.to_string(),
                task: task.to_string(),
                action: action.to_string(),
                result: result.to_string(),
                draft: draft.to_string(),
                created_at: now,
                updated_at: now,
            };
            tx.execute(
                "INSERT INTO stories (id, title, tags, situation, task, action, result, draft, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    story.id,
                    story.title,
                    tags_to_json(&story.tags),
                    story.situation,
                    story.task,
                    story.action,
                    story.result,
                    story.draft,
                    story.created_at,
                    story.updated_at
                ],
            )?;
            tx.execute(
                "UPDATE usage_stats SET stories = stories + 1 WHERE id = 1",
                [],
            )?;
            story
        };
        tx.commit()?;
        Ok(story)
    }

    pub fn delete_story(&self, id: &str) -> Result<bool, DbError> {
        let tx = self.conn.unchecked_transaction()?;
        let removed = tx.execute("DELETE FROM stories WHERE id = ?1", params![id])?;
        tx.execute(
            "UPDATE usage_stats SET stories = (SELECT COUNT(*) FROM stories) WHERE id = 1",
            [],
        )?;
        tx.commit()?;
        Ok(removed > 0)
    }

    pub fn get_story(&self, id: &str) -> Result<Option<Story>, DbError> {
        let story = self
            .conn
            .query_row(
                "SELECT id, title, tags, situation, task, action, result, draft, created_at, updated_at
                 FROM stories WHERE id = ?1",
                params![id],
                story_from_row,
            )
            .optional()?;
        Ok(story)
    }

    /// List stories newest first, with optional text search and tag filter.
    pub fn list_stories(&self, search: &str, tag: Option<&str>) -> Result<Vec<Story>, DbError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, title, tags, situation, task, action, result, draft, created_at, updated_at
             FROM stories ORDER BY updated_at DESC, rowid DESC",
        )?;
        let rows = stmt.query_map([], story_from_row)?;
        let all = rows.collect::<Result<Vec<_>, _>>()?;
        let search = search.trim().to_ascii_lowercase();
        let tag = tag
            .map(|t| t.trim().to_ascii_lowercase())
            .filter(|t| !t.is_empty());
        Ok(all
            .into_iter()
            .filter(|s| {
                if let Some(tag) = &tag {
                    if !s.tags.iter().any(|t| t.eq_ignore_ascii_case(tag)) {
                        return false;
                    }
                }
                if !search.is_empty() {
                    let hay = format!(
                        "{} {} {} {} {} {} {}",
                        s.title,
                        s.tags.join(" "),
                        s.draft,
                        s.situation,
                        s.task,
                        s.action,
                        s.result
                    )
                    .to_ascii_lowercase();
                    if !hay.contains(&search) {
                        return false;
                    }
                }
                true
            })
            .collect())
    }

    /// All tags used by saved stories, sorted and unique.
    pub fn story_tags(&self) -> Result<Vec<String>, DbError> {
        let stories = self.list_stories("", None)?;
        let mut tags: Vec<String> = Vec::new();
        for s in stories {
            for tag in s.tags {
                if !tags.iter().any(|t| t.eq_ignore_ascii_case(&tag)) {
                    tags.push(tag);
                }
            }
        }
        tags.sort_by_key(|t| t.to_ascii_lowercase());
        Ok(tags)
    }

    // ---------- Questions ----------

    pub fn all_questions(&self) -> Result<Vec<Question>, DbError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, text, category, role_group, difficulty, custom, favorite, used_count
             FROM questions ORDER BY custom ASC, id ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(Question {
                id: row.get(0)?,
                text: row.get(1)?,
                category: row.get(2)?,
                role_group: row.get(3)?,
                difficulty: row.get(4)?,
                custom: row.get::<_, i64>(5)? != 0,
                favorite: row.get::<_, i64>(6)? != 0,
                used_count: row.get(7)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn list_questions(&self, filter: &QuestionFilter) -> Result<Vec<Question>, DbError> {
        let all = self.all_questions()?;
        Ok(filter_questions(&all, filter))
    }

    pub fn get_question(&self, id: &str) -> Result<Option<Question>, DbError> {
        let q = self
            .conn
            .query_row(
                "SELECT id, text, category, role_group, difficulty, custom, favorite, used_count
                 FROM questions WHERE id = ?1",
                params![id],
                |row| {
                    Ok(Question {
                        id: row.get(0)?,
                        text: row.get(1)?,
                        category: row.get(2)?,
                        role_group: row.get(3)?,
                        difficulty: row.get(4)?,
                        custom: row.get::<_, i64>(5)? != 0,
                        favorite: row.get::<_, i64>(6)? != 0,
                        used_count: row.get(7)?,
                    })
                },
            )
            .optional()?;
        Ok(q)
    }

    pub fn question_count(&self) -> Result<i64, DbError> {
        Ok(self
            .conn
            .query_row("SELECT COUNT(*) FROM questions", [], |row| row.get(0))?)
    }

    /// Toggle favorite. Returns the new favorite state.
    pub fn toggle_favorite(&self, id: &str) -> Result<bool, DbError> {
        let changed = self.conn.execute(
            "UPDATE questions SET favorite = 1 - favorite WHERE id = ?1",
            params![id],
        )?;
        if changed == 0 {
            return Err(DbError::NotFound);
        }
        let favorite: i64 = self.conn.query_row(
            "SELECT favorite FROM questions WHERE id = ?1",
            params![id],
            |row| row.get(0),
        )?;
        Ok(favorite != 0)
    }

    /// Mark a question as used (increments its used count).
    pub fn mark_question_used(&self, id: &str) -> Result<(), DbError> {
        let changed = self.conn.execute(
            "UPDATE questions SET used_count = used_count + 1 WHERE id = ?1",
            params![id],
        )?;
        if changed == 0 {
            Err(DbError::NotFound)
        } else {
            Ok(())
        }
    }

    pub fn add_custom_question(
        &self,
        text: &str,
        category: &str,
        role_group: &str,
        difficulty: &str,
    ) -> Result<Question, DbError> {
        let text = text.trim();
        if text.is_empty() {
            return Err(DbError::InvalidKey("Type a question first.".to_string()));
        }
        let question = Question {
            id: new_id("q"),
            text: text.to_string(),
            category: category.to_string(),
            role_group: role_group.to_string(),
            difficulty: difficulty.to_string(),
            custom: true,
            favorite: false,
            used_count: 0,
        };
        self.conn.execute(
            "INSERT INTO questions (id, text, category, role_group, difficulty, custom, favorite, used_count)
             VALUES (?1, ?2, ?3, ?4, ?5, 1, 0, 0)",
            params![
                question.id,
                question.text,
                question.category,
                question.role_group,
                question.difficulty
            ],
        )?;
        Ok(question)
    }

    // ---------- Prep documents (resume and job description) ----------

    /// Save a resume or job description. One document per kind: a new save
    /// replaces the old one. Text is capped at 50,000 characters.
    pub fn save_prep_document(&self, kind: &str, body: &str) -> Result<PrepDoc, DbError> {
        if !crate::prep::DOC_KINDS.contains(&kind) {
            return Err(DbError::InvalidKey("Unknown document kind.".to_string()));
        }
        let (body, _) = crate::prep::cap_document(body);
        let doc = PrepDoc {
            id: new_id("doc"),
            kind: kind.to_string(),
            body,
            created_at: now_ms(),
        };
        let tx = self.conn.unchecked_transaction()?;
        tx.execute("DELETE FROM prep_documents WHERE kind = ?1", params![kind])?;
        tx.execute(
            "INSERT INTO prep_documents (id, kind, body, created_at) VALUES (?1, ?2, ?3, ?4)",
            params![doc.id, doc.kind, doc.body, doc.created_at],
        )?;
        tx.commit()?;
        Ok(doc)
    }

    pub fn get_prep_document(&self, kind: &str) -> Result<Option<PrepDoc>, DbError> {
        let doc = self
            .conn
            .query_row(
                "SELECT id, kind, body, created_at FROM prep_documents WHERE kind = ?1 ORDER BY created_at DESC LIMIT 1",
                params![kind],
                |row| {
                    Ok(PrepDoc {
                        id: row.get(0)?,
                        kind: row.get(1)?,
                        body: row.get(2)?,
                        created_at: row.get(3)?,
                    })
                },
            )
            .optional()?;
        Ok(doc)
    }

    pub fn list_prep_documents(&self) -> Result<Vec<PrepDoc>, DbError> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, kind, body, created_at FROM prep_documents ORDER BY kind ASC")?;
        let rows = stmt.query_map([], |row| {
            Ok(PrepDoc {
                id: row.get(0)?,
                kind: row.get(1)?,
                body: row.get(2)?,
                created_at: row.get(3)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    /// Clear one document kind. Returns true when a document was removed.
    pub fn clear_prep_document(&self, kind: &str) -> Result<bool, DbError> {
        let removed = self
            .conn
            .execute("DELETE FROM prep_documents WHERE kind = ?1", params![kind])?;
        Ok(removed > 0)
    }

    pub fn clear_prep_documents(&self) -> Result<(), DbError> {
        self.conn.execute("DELETE FROM prep_documents", [])?;
        Ok(())
    }

    // ---------- Answer library ----------

    pub fn save_answer(
        &self,
        text: &str,
        tags: &[String],
        favorite: bool,
        source_session_id: Option<&str>,
    ) -> Result<Answer, DbError> {
        let text = text.trim();
        if text.is_empty() {
            return Err(DbError::InvalidKey("The answer text is empty.".to_string()));
        }
        let answer = Answer {
            id: new_id("a"),
            text: text.to_string(),
            tags: normalize_tags(tags),
            favorite,
            source_session_id: source_session_id.map(str::to_string),
            created_at: now_ms(),
        };
        self.conn.execute(
            "INSERT INTO answers (id, text, tags, favorite, source_session_id, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                answer.id,
                answer.text,
                tags_to_json(&answer.tags),
                i64::from(answer.favorite),
                answer.source_session_id,
                answer.created_at
            ],
        )?;
        Ok(answer)
    }

    /// List saved answers, newest first, with optional search and favorite filter.
    pub fn list_answers(&self, search: &str, favorites_only: bool) -> Result<Vec<Answer>, DbError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, text, tags, favorite, source_session_id, created_at
             FROM answers ORDER BY created_at DESC, rowid DESC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(Answer {
                id: row.get(0)?,
                text: row.get(1)?,
                tags: tags_from_json(&row.get::<_, String>(2)?),
                favorite: row.get::<_, i64>(3)? != 0,
                source_session_id: row.get(4)?,
                created_at: row.get(5)?,
            })
        })?;
        let all = rows.collect::<Result<Vec<_>, _>>()?;
        let search = search.trim().to_ascii_lowercase();
        Ok(all
            .into_iter()
            .filter(|a| {
                if favorites_only && !a.favorite {
                    return false;
                }
                if !search.is_empty() {
                    let hay = format!("{} {}", a.text, a.tags.join(" ")).to_ascii_lowercase();
                    if !hay.contains(&search) {
                        return false;
                    }
                }
                true
            })
            .collect())
    }

    pub fn toggle_answer_favorite(&self, id: &str) -> Result<bool, DbError> {
        let changed = self.conn.execute(
            "UPDATE answers SET favorite = 1 - favorite WHERE id = ?1",
            params![id],
        )?;
        if changed == 0 {
            return Err(DbError::NotFound);
        }
        let favorite: i64 = self.conn.query_row(
            "SELECT favorite FROM answers WHERE id = ?1",
            params![id],
            |row| row.get(0),
        )?;
        Ok(favorite != 0)
    }

    pub fn delete_answer(&self, id: &str) -> Result<bool, DbError> {
        let removed = self
            .conn
            .execute("DELETE FROM answers WHERE id = ?1", params![id])?;
        Ok(removed > 0)
    }

    // ---------- Usage stats ----------

    pub fn stats(&self) -> Result<UsageStats, DbError> {
        let stats = self.conn.query_row(
            "SELECT sessions, questions, stories FROM usage_stats WHERE id = 1",
            [],
            |row| {
                Ok(UsageStats {
                    sessions: row.get(0)?,
                    questions: row.get(1)?,
                    stories: row.get(2)?,
                })
            },
        )?;
        Ok(stats)
    }

    /// Reset the local usage counters to zero. Sessions, stories, and other
    /// data are kept.
    pub fn reset_stats(&self) -> Result<(), DbError> {
        self.conn.execute(
            "UPDATE usage_stats SET sessions = 0, questions = 0, stories = 0 WHERE id = 1",
            [],
        )?;
        Ok(())
    }

    /// All notes across all sessions, oldest first (used by the prep pack).
    pub fn all_notes(&self) -> Result<Vec<Note>, DbError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, session_id, body, created_at FROM notes ORDER BY created_at ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(Note {
                id: row.get(0)?,
                session_id: row.get(1)?,
                body: row.get(2)?,
                created_at: row.get(3)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }
}

fn story_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Story> {
    Ok(Story {
        id: row.get(0)?,
        title: row.get(1)?,
        tags: tags_from_json(&row.get::<_, String>(2)?),
        situation: row.get(3)?,
        task: row.get(4)?,
        action: row.get(5)?,
        result: row.get(6)?,
        draft: row.get(7)?,
        created_at: row.get(8)?,
        updated_at: row.get(9)?,
    })
}

/// Wipe all app data: removes the whole `<app folder>/data` folder.
/// The caller must close the database and exit without saving again.
pub fn wipe_all_data(paths: &AppPaths) -> io::Result<()> {
    if paths.data_dir.exists() {
        fs::remove_dir_all(&paths.data_dir)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    const KEY: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";

    fn temp_db(tag: &str) -> std::path::PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir()
            .join(format!("greenroom-db-{tag}-{nanos}"))
            .join("greenroom.db")
    }

    fn open(tag: &str) -> (std::path::PathBuf, Database) {
        let path = temp_db(tag);
        let db = Database::open(&path, KEY).unwrap();
        (path, db)
    }

    #[test]
    fn opens_with_wal_and_schema_version() {
        let (_path, db) = open("open");
        let mode: String = db
            .conn
            .query_row("PRAGMA journal_mode", [], |r| r.get(0))
            .unwrap();
        assert_eq!(mode.to_ascii_lowercase(), "wal");
        let version: i64 = db
            .conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, 1);
        let fk: i64 = db
            .conn
            .query_row("PRAGMA foreign_keys", [], |r| r.get(0))
            .unwrap();
        assert_eq!(fk, 1);
    }

    #[test]
    fn wrong_key_and_damaged_file_fail() {
        let (path, db) = open("wrongkey");
        db.create_session("coach", "Secret title", "local", "m")
            .unwrap();
        drop(db);
        let wrong = "ffeeddccbbaa99887766554433221100ffeeddccbbaa99887766554433221100";
        let err = Database::open(&path, wrong)
            .err()
            .expect("wrong key must fail");
        assert!(matches!(err, DbError::InvalidKey(_)), "{err:?}");
        let err = Database::open(&path, "not-a-key").err().unwrap();
        assert!(matches!(err, DbError::InvalidKey(_)));
        // The raw file must not contain plaintext.
        let raw = fs::read(&path).unwrap();
        let needle = b"Secret title";
        assert!(
            !raw.windows(needle.len()).any(|w| w == needle),
            "database file must be encrypted"
        );
    }

    #[test]
    fn session_messages_notes_review_round_trip() {
        let (path, db) = open("roundtrip");
        let s = db
            .create_session("coach", "Practice", "openrouter", "model-x")
            .unwrap();
        let m1 = db
            .add_message(&s.id, "user", "Tell me about a conflict.", "")
            .unwrap();
        let m2 = db
            .add_message(
                &s.id,
                "assistant",
                "Use the STAR steps.",
                "{\"kind\":\"answer\",\"score\":4,\"reason\":\"Clear.\"}",
            )
            .unwrap();
        assert!(m1.tokens > 0);
        db.set_message_content(&m2.id, "Use the STAR steps. Add a result.")
            .unwrap();
        db.set_message_meta(
            &m2.id,
            "{\"kind\":\"answer\",\"score\":5,\"reason\":\"Great.\"}",
        )
        .unwrap();
        let n = db.add_note(&s.id, "Ask about the release date").unwrap();
        let review = db
            .save_review(
                &s.id,
                "Solid practice.",
                &["Clear structure".to_string()],
                &["More numbers".to_string()],
                &["Practice aloud".to_string()],
                Some(4.5),
            )
            .unwrap();
        assert_eq!(review.total_score, Some(4.5));
        db.end_session(&s.id).unwrap();
        drop(db);

        let db = Database::open(&path, KEY).unwrap();
        let detail = db.get_session(&s.id).unwrap().unwrap();
        assert_eq!(detail.session.title, "Practice");
        assert_eq!(detail.session.provider, "openrouter");
        assert!(detail.session.ended_at.is_some());
        assert_eq!(detail.messages.len(), 2);
        assert_eq!(detail.messages[0].content, "Tell me about a conflict.");
        assert!(detail.messages[1].content.contains("Add a result"));
        assert!(detail.messages[1].meta.contains("\"score\":5"));
        assert_eq!(detail.notes.len(), 1);
        assert_eq!(detail.notes[0].body, "Ask about the release date");
        let r = detail.review.unwrap();
        assert_eq!(r.summary, "Solid practice.");
        assert_eq!(r.strengths, vec!["Clear structure".to_string()]);
        assert_eq!(r.gaps, vec!["More numbers".to_string()]);
        assert_eq!(r.plan, vec!["Practice aloud".to_string()]);
        assert_eq!(r.total_score, Some(4.5));
        assert_eq!(n.id, detail.notes[0].id);
    }

    #[test]
    fn list_filter_and_delete_cascade() {
        let (_path, db) = open("cascade");
        let a = db.create_session("coach", "Coach one", "", "").unwrap();
        let b = db.create_session("notes", "Notes one", "", "").unwrap();
        let c = db.create_session("mock", "Mock one", "", "").unwrap();
        db.add_message(&a.id, "user", "q", "").unwrap();
        db.add_message(&a.id, "assistant", "a", "").unwrap();
        db.add_note(&a.id, "note").unwrap();
        db.save_review(&a.id, "ok", &[], &[], &[], None).unwrap();
        db.add_message(&b.id, "user", "q", "").unwrap();

        let all = db.list_sessions(None).unwrap();
        assert_eq!(all.len(), 3);
        let coach = db.list_sessions(Some("coach")).unwrap();
        assert_eq!(coach.len(), 1);
        assert_eq!(coach[0].message_count, 2);
        assert_eq!(coach[0].note_count, 1);
        assert!(coach[0].has_review);
        assert_eq!(db.list_sessions(Some("mock")).unwrap()[0].id, c.id);

        assert!(db.delete_session(&a.id).unwrap());
        assert!(!db.delete_session(&a.id).unwrap());
        // Cascade: messages, notes, reviews are gone.
        let msg_count: i64 = db
            .conn
            .query_row(
                "SELECT COUNT(*) FROM messages WHERE session_id = ?1",
                params![a.id],
                |r| r.get(0),
            )
            .unwrap();
        let note_count: i64 = db
            .conn
            .query_row(
                "SELECT COUNT(*) FROM notes WHERE session_id = ?1",
                params![a.id],
                |r| r.get(0),
            )
            .unwrap();
        let review_count: i64 = db
            .conn
            .query_row(
                "SELECT COUNT(*) FROM reviews WHERE session_id = ?1",
                params![a.id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!((msg_count, note_count, review_count), (0, 0, 0));
        assert!(db.get_session(&a.id).unwrap().is_none());
        assert_eq!(db.list_sessions(None).unwrap().len(), 2);
    }

    #[test]
    fn clear_history_keeps_stories_and_bank_and_resets_stats() {
        let (_path, db) = open("clear");
        let s = db.create_session("mock", "Mock", "", "").unwrap();
        db.add_message(&s.id, "user", "answer", "").unwrap();
        db.add_note(&s.id, "note").unwrap();
        db.save_story(
            None,
            "My story",
            &["tag".into()],
            "s",
            "t",
            "a",
            "r",
            "draft",
        )
        .unwrap();
        let before = db.stats().unwrap();
        assert_eq!(before.sessions, 1);
        assert_eq!(before.questions, 1);
        assert_eq!(before.stories, 1);

        db.clear_history().unwrap();
        assert!(db.list_sessions(None).unwrap().is_empty());
        let stats = db.stats().unwrap();
        assert_eq!(stats.sessions, 0);
        assert_eq!(stats.questions, 0);
        // Stories table and story count stay.
        assert_eq!(stats.stories, 1);
        assert_eq!(db.list_stories("", None).unwrap().len(), 1);
        assert_eq!(db.question_count().unwrap(), SEED_QUESTIONS.len() as i64);
    }

    #[test]
    fn autosave_survives_reopen_without_clean_close() {
        // Simulate a crash: write messages, then forget the connection without
        // an explicit close or checkpoint and reopen.
        let path = temp_db("crash");
        let session_id;
        {
            let db = Database::open(&path, KEY).unwrap();
            let s = db.create_session("coach", "Crash test", "", "").unwrap();
            session_id = s.id.clone();
            for i in 0..5 {
                db.add_message(&s.id, "user", &format!("message {i}"), "")
                    .unwrap();
            }
            // No close. Connection drops at the end of the block.
        }
        let db = Database::open(&path, KEY).unwrap();
        let detail = db.get_session(&session_id).unwrap().unwrap();
        assert_eq!(detail.messages.len(), 5);
        assert_eq!(detail.messages[4].content, "message 4");
    }

    #[test]
    fn seed_bank_has_150_plus_and_queries_work() {
        let (_path, db) = open("bank");
        let count = db.question_count().unwrap();
        assert!(count >= 150, "bank has {count}");
        assert_eq!(count, SEED_QUESTIONS.len() as i64);

        let all = db.all_questions().unwrap();
        let first = &all[0];
        assert!(first.id.starts_with("seed-"));
        assert!(!first.custom);
        // Favorite toggle persists.
        assert!(db.toggle_favorite(&first.id).unwrap());
        assert!(db.get_question(&first.id).unwrap().unwrap().favorite);
        assert!(!db.toggle_favorite(&first.id).unwrap());
        // Mark as used.
        db.mark_question_used(&first.id).unwrap();
        db.mark_question_used(&first.id).unwrap();
        assert_eq!(db.get_question(&first.id).unwrap().unwrap().used_count, 2);

        // Custom question.
        let custom = db
            .add_custom_question(
                "How do you run a remote design review?",
                "situational",
                "Design",
                "medium",
            )
            .unwrap();
        assert!(custom.custom);
        assert_eq!(db.question_count().unwrap(), count + 1);
        assert!(db
            .add_custom_question("  ", "technical", "General", "easy")
            .is_err());

        // Search and filters.
        let favorites = db
            .list_questions(&QuestionFilter {
                favorites_only: true,
                ..Default::default()
            })
            .unwrap();
        assert!(favorites.is_empty());
        let design_situational = db
            .list_questions(&QuestionFilter {
                category: Some("situational".into()),
                role_group: Some("Design".into()),
                ..Default::default()
            })
            .unwrap();
        assert!(design_situational.len() >= 2);
        assert!(design_situational
            .iter()
            .all(|q| q.category == "situational"));
        assert!(design_situational.iter().all(|q| q.role_group == "Design"));
        let search = db
            .list_questions(&QuestionFilter {
                search: "remote design".into(),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(search.len(), 1);
        assert_eq!(search[0].id, custom.id);
        let technical_hard = db
            .list_questions(&QuestionFilter {
                category: Some("technical".into()),
                difficulty: Some("hard".into()),
                ..Default::default()
            })
            .unwrap();
        assert!(!technical_hard.is_empty());
        assert!(technical_hard.iter().all(|q| q.difficulty == "hard"));
    }

    #[test]
    fn stories_crud_search_tags_edit_delete() {
        let (_path, db) = open("stories");
        let story = db
            .save_story(
                None,
                "Release conflict",
                &["conflict".into(), "Teamwork".into(), "conflict".into()],
                "Two teams, one slot.",
                "Find a fair plan.",
                "Split the release.",
                "Both shipped on time.",
                "Final draft story.",
            )
            .unwrap();
        assert_eq!(
            story.tags,
            vec!["conflict".to_string(), "Teamwork".to_string()]
        );
        assert_eq!(db.stats().unwrap().stories, 1);

        // Search by tag and text.
        assert_eq!(db.list_stories("", Some("teamwork")).unwrap().len(), 1);
        assert!(db.list_stories("", Some("leadership")).unwrap().is_empty());
        assert_eq!(db.list_stories("shipped", None).unwrap().len(), 1);
        assert!(db.list_stories("nothing-here", None).unwrap().is_empty());
        assert_eq!(
            db.story_tags().unwrap(),
            vec!["conflict".to_string(), "Teamwork".to_string()]
        );

        // Edit before save / update existing.
        let updated = db
            .save_story(
                Some(&story.id),
                "Release conflict v2",
                &["conflict".into()],
                "S",
                "T",
                "A",
                "R",
                "Edited draft.",
            )
            .unwrap();
        assert_eq!(updated.id, story.id);
        assert_eq!(updated.created_at, story.created_at);
        assert_eq!(updated.title, "Release conflict v2");
        assert_eq!(updated.tags, vec!["conflict".to_string()]);
        assert_eq!(db.list_stories("", None).unwrap()[0].draft, "Edited draft.");
        assert_eq!(db.stats().unwrap().stories, 1);

        // Missing story id.
        assert!(matches!(
            db.save_story(Some("st_missing"), "t", &[], "s", "t", "a", "r", "d"),
            Err(DbError::NotFound)
        ));

        assert!(db.delete_story(&story.id).unwrap());
        assert!(!db.delete_story(&story.id).unwrap());
        assert!(db.list_stories("", None).unwrap().is_empty());
        assert_eq!(db.stats().unwrap().stories, 0);
    }

    #[test]
    fn prep_documents_save_replace_and_clear() {
        let (_path, db) = open("prep");
        assert!(db.get_prep_document("resume").unwrap().is_none());
        let doc = db
            .save_prep_document("resume", "Rust developer with 5 years of experience.")
            .unwrap();
        assert_eq!(doc.kind, "resume");
        let jd = db
            .save_prep_document("job_description", "Backend engineer, Rust and SQL.")
            .unwrap();
        assert_eq!(jd.kind, "job_description");
        // Saving again replaces the old document of that kind.
        db.save_prep_document("resume", "Updated resume text.")
            .unwrap();
        assert_eq!(
            db.get_prep_document("resume").unwrap().unwrap().body,
            "Updated resume text."
        );
        assert_eq!(db.list_prep_documents().unwrap().len(), 2);
        // Long text is capped.
        let long = "x".repeat(crate::prep::MAX_DOC_CHARS + 100);
        let capped = db.save_prep_document("resume", &long).unwrap();
        assert_eq!(capped.body.chars().count(), crate::prep::MAX_DOC_CHARS);
        // Clear one kind, then all.
        assert!(db.clear_prep_document("resume").unwrap());
        assert!(!db.clear_prep_document("resume").unwrap());
        assert!(db.get_prep_document("resume").unwrap().is_none());
        assert!(db.get_prep_document("job_description").unwrap().is_some());
        db.clear_prep_documents().unwrap();
        assert!(db.list_prep_documents().unwrap().is_empty());
        assert!(db.save_prep_document("other", "x").is_err());
    }

    #[test]
    fn answer_library_save_tag_search_favorite_delete() {
        let (_path, db) = open("answers");
        let a = db
            .save_answer(
                "I solved the release conflict by splitting the work.",
                &["conflict".into(), "Teamwork".into(), "conflict".into()],
                false,
                Some("s_123"),
            )
            .unwrap();
        assert_eq!(a.tags, vec!["conflict".to_string(), "Teamwork".to_string()]);
        assert!(!a.favorite);
        let b = db
            .save_answer(
                "My top strength is clear writing.",
                &["strengths".into()],
                true,
                None,
            )
            .unwrap();
        assert!(db.save_answer("   ", &[], false, None).is_err());

        assert_eq!(db.list_answers("", false).unwrap().len(), 2);
        assert_eq!(db.list_answers("", true).unwrap().len(), 1);
        assert_eq!(db.list_answers("", true).unwrap()[0].id, b.id);
        assert_eq!(db.list_answers("release", false).unwrap()[0].id, a.id);
        assert_eq!(db.list_answers("teamwork", false).unwrap().len(), 1);
        assert!(db.list_answers("missing", false).unwrap().is_empty());

        assert!(db.toggle_answer_favorite(&a.id).unwrap());
        assert_eq!(db.list_answers("", true).unwrap().len(), 2);
        assert!(!db.toggle_answer_favorite(&a.id).unwrap());
        assert!(db.delete_answer(&a.id).unwrap());
        assert!(!db.delete_answer(&a.id).unwrap());
        assert_eq!(db.list_answers("", false).unwrap().len(), 1);
    }

    #[test]
    fn wipe_all_removes_data_folder() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let app_dir = std::env::temp_dir().join(format!("greenroom-wipe-{nanos}"));
        let paths = AppPaths::new(app_dir.clone());
        paths.ensure().unwrap();
        let db = Database::open(&paths.db_file, KEY).unwrap();
        db.create_session("coach", "x", "", "").unwrap();
        drop(db);
        fs::write(&paths.config_file, "{}").unwrap();
        fs::write(&paths.secrets_file, "secret").unwrap();
        fs::write(&paths.templates_file, "[]").unwrap();
        fs::write(paths.exports_dir.join("out.md"), "x").unwrap();
        assert!(paths.data_dir.exists());
        wipe_all_data(&paths).unwrap();
        assert!(!paths.data_dir.exists());
        assert!(app_dir.exists());
        // Safe to call again.
        wipe_all_data(&paths).unwrap();
    }

    #[test]
    fn all_notes_and_reset_stats() {
        let (_path, db) = open("notesstats");
        let s1 = db.create_session("coach", "One", "", "").unwrap();
        let s2 = db.create_session("mock", "Two", "", "").unwrap();
        db.add_note(&s1.id, "first note").unwrap();
        db.add_note(&s2.id, "second note").unwrap();
        db.add_message(&s1.id, "user", "hello", "{}").unwrap();
        db.save_story(None, "Story", &[], "s", "t", "a", "r", "d")
            .unwrap();
        let notes = db.all_notes().unwrap();
        assert_eq!(notes.len(), 2);
        assert_eq!(notes[0].body, "first note");
        assert_eq!(notes[1].session_id, s2.id);
        let stats = db.stats().unwrap();
        assert_eq!(stats.sessions, 2);
        assert_eq!(stats.questions, 1);
        assert_eq!(stats.stories, 1);
        db.reset_stats().unwrap();
        let stats = db.stats().unwrap();
        assert_eq!(stats.sessions, 0);
        assert_eq!(stats.questions, 0);
        assert_eq!(stats.stories, 0);
        // Data is kept after a stats reset.
        assert_eq!(db.list_sessions(None).unwrap().len(), 2);
        assert_eq!(db.list_stories("", None).unwrap().len(), 1);
        assert_eq!(db.all_notes().unwrap().len(), 2);
    }
}
