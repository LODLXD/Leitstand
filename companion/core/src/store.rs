//! SQLite storage: projects, their folders and key slots, the agent
//! windows, time entries and a few settings.
//!
//! A running entry carries `running = 1` and an `end` that the app moves
//! forward every few seconds (heartbeat). If the app or the Mac dies, the
//! entry ends at the last heartbeat instead of counting the downtime.

use std::fmt;

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};


#[derive(Debug)]
pub enum Error {
    Db(rusqlite::Error),
    /// Input the user can fix; the message is shown as is.
    Invalid(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Db(e) => write!(f, "Datenbankfehler: {e}"),
            Error::Invalid(msg) => f.write_str(msg),
        }
    }
}

impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        Error::Db(e)
    }
}

fn invalid<T>(msg: &str) -> Result<T, Error> {
    Err(Error::Invalid(msg.to_string()))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Project {
    pub id: i64,
    pub name: String,
    pub color: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Entry {
    pub id: i64,
    pub project_id: i64,
    pub start: i64,
    pub end: i64,
    pub running: bool,
}

/// A VS Code window given to an agent key of a project (docs/COMPANION.md,
/// "Agents"). Every project has its own A1..A4.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Agent {
    pub n: u8,
    /// Bundle id of the app, e.g. com.microsoft.VSCode
    pub app: String,
    /// Window title when it was assigned; finds the window again
    pub title: String,
    /// Folder name from a VS Code title (else the title); finds the window
    /// when its title changed, e.g. because another file is in front
    pub workspace: String,
    pub assigned_at: i64,
}

/// A window of any app, as the Mac reports the frontmost one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppWindow {
    /// Bundle id, e.g. com.figma.Desktop
    pub app: String,
    /// Shown name of the app, e.g. Figma
    pub app_name: String,
    pub title: String,
}

pub const VSCODE: &str = "com.microsoft.VSCode";

/// Six project keys on the device (P1..P6).
pub const SLOTS: u8 = 6;
/// Four agent keys (A1..A4).
pub const AGENTS: u8 = 4;

pub struct Store {
    conn: Connection,
}

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS projects (
  id INTEGER PRIMARY KEY,
  name TEXT NOT NULL,
  color TEXT NOT NULL,
  position INTEGER NOT NULL DEFAULT 0,
  archived INTEGER NOT NULL DEFAULT 0,
  created_at INTEGER NOT NULL DEFAULT (unixepoch())
);
CREATE TABLE IF NOT EXISTS entries (
  id INTEGER PRIMARY KEY,
  project_id INTEGER NOT NULL REFERENCES projects(id),
  start INTEGER NOT NULL,
  end INTEGER NOT NULL,
  running INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS entries_project_start ON entries(project_id, start);
CREATE TABLE IF NOT EXISTS settings (
  key TEXT PRIMARY KEY,
  value TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS project_folders (
  project_id INTEGER NOT NULL REFERENCES projects(id),
  path TEXT NOT NULL,
  PRIMARY KEY (project_id, path)
);
-- P1..P6: which project a key switches to. Old databases may still have the
-- table buttons from the action keys (until 0.1.0); it is no longer read.
CREATE TABLE IF NOT EXISTS key_slots (
  slot INTEGER PRIMARY KEY CHECK (slot BETWEEN 1 AND 6),
  project_id INTEGER NOT NULL UNIQUE REFERENCES projects(id)
);
-- A1..A4 per project. Replaces the table agents of a test build (29.11.2026)
-- that had one set for all projects.
DROP TABLE IF EXISTS agents;
CREATE TABLE IF NOT EXISTS project_agents (
  project_id INTEGER NOT NULL REFERENCES projects(id),
  n INTEGER NOT NULL CHECK (n BETWEEN 1 AND 4),
  title TEXT NOT NULL,
  workspace TEXT NOT NULL,
  assigned_at INTEGER NOT NULL,
  PRIMARY KEY (project_id, n)
);
-- Windows of any app that belong to a project; its key brings them up
CREATE TABLE IF NOT EXISTS project_windows (
  project_id INTEGER NOT NULL REFERENCES projects(id),
  app TEXT NOT NULL,
  app_name TEXT NOT NULL,
  title TEXT NOT NULL,
  assigned_at INTEGER NOT NULL,
  PRIMARY KEY (project_id, app, title)
);
";

/// Example projects for the first start, so the device shows something
/// right away. They are ordinary projects and can be renamed or archived.
const KEY_SEEDED: &str = "examples_seeded";

pub const EXAMPLES: [(&str, &str); 4] = [
    ("Kliqtape Branding", "#22c55e"),
    ("Libsignal", "#06b6d4"),
    ("SQL Datenbank", "#f97316"),
    ("Hetzner Server", "#ec4899"),
];

/// Folders are stored without a trailing slash, so `/a/b` and `/a/b/` are the
/// same folder and prefix matching stays simple.
fn normalize_folder(path: &str) -> Result<String, Error> {
    let p = path.trim();
    if !p.starts_with('/') {
        return invalid("Der Ordner muss ein vollständiger Pfad sein, z. B. /Users/du/Developer/projekt.");
    }
    let p = p.trim_end_matches('/');
    Ok(if p.is_empty() { "/".to_string() } else { p.to_string() })
}

/// Additive migration: old databases grow the column on start.
fn add_column_if_missing(conn: &Connection, table: &str, column: &str, definition: &str) -> Result<(), Error> {
    let exists: bool = conn.query_row(
        &format!("SELECT COUNT(*) > 0 FROM pragma_table_info('{table}') WHERE name = ?1"),
        params![column],
        |r| r.get(0),
    )?;
    if !exists {
        conn.execute_batch(&format!("ALTER TABLE {table} ADD COLUMN {column} {definition}"))?;
    }
    Ok(())
}

impl Store {
    pub fn open(path: &std::path::Path) -> Result<Self, Error> {
        let conn = Connection::open(path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        Self::init(conn)
    }

    pub fn open_in_memory() -> Result<Self, Error> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> Result<Self, Error> {
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.execute_batch(SCHEMA)?;
        // Agents of the first test build were VS Code only (29.11.2026)
        add_column_if_missing(&conn, "project_agents", "app", "TEXT NOT NULL DEFAULT 'com.microsoft.VSCode'")?;
        Ok(Self { conn })
    }

    /// Adds the example projects if there are no projects at all.
    /// Only on the very first start: someone who deleted all projects wants
    /// an empty list, not the examples back. Older databases already have
    /// projects and get the mark on their next start.
    pub fn seed_examples_if_empty(&self) -> Result<bool, Error> {
        let seeded = self.setting(KEY_SEEDED)?.is_some();
        let count: i64 = self.conn.query_row("SELECT COUNT(*) FROM projects", [], |r| r.get(0))?;
        if !seeded {
            self.set_setting(KEY_SEEDED, "1")?;
        }
        if seeded || count > 0 {
            return Ok(false);
        }
        for (name, color) in EXAMPLES {
            self.add_project(name, color)?;
        }
        Ok(true)
    }

    /// One-time step for databases from before the project keys: the first
    /// six projects get P1..P6 in their list order. Runs once, so a key the
    /// user cleared on purpose stays empty afterwards.
    pub fn migrate_key_slots(&self) -> Result<(), Error> {
        if self.setting("migrated_slots")?.is_some() {
            return Ok(());
        }
        for p in self.projects()? {
            if self.slot_of(p.id)?.is_none() {
                let Some(slot) = self.free_slot()? else { break };
                self.set_slot(slot, Some(p.id))?;
            }
        }
        self.set_setting("migrated_slots", "1")
    }

    // --- projects ---

    pub fn projects(&self) -> Result<Vec<Project>, Error> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, name, color FROM projects WHERE archived = 0 ORDER BY position, id")?;
        let rows = stmt.query_map([], |r| Ok(Project { id: r.get(0)?, name: r.get(1)?, color: r.get(2)? }))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// New projects take the first free key, if there is one.
    pub fn add_project(&self, name: &str, color: &str) -> Result<i64, Error> {
        let position: i64 =
            self.conn.query_row("SELECT COALESCE(MAX(position), -1) + 1 FROM projects", [], |r| r.get(0))?;
        self.conn.execute(
            "INSERT INTO projects (name, color, position) VALUES (?1, ?2, ?3)",
            params![name, color, position],
        )?;
        let id = self.conn.last_insert_rowid();
        if let Some(slot) = self.free_slot()? {
            self.set_slot(slot, Some(id))?;
        }
        Ok(id)
    }

    pub fn update_project(&self, id: i64, name: &str, color: &str) -> Result<(), Error> {
        self.conn.execute("UPDATE projects SET name = ?2, color = ?3 WHERE id = ?1", params![id, name, color])?;
        Ok(())
    }

    /// Archived projects keep their time entries, they only leave the lists.
    /// Its key becomes free for another project.
    pub fn archive_project(&self, id: i64) -> Result<(), Error> {
        self.conn.execute("UPDATE projects SET archived = 1 WHERE id = ?1", params![id])?;
        self.conn.execute("DELETE FROM key_slots WHERE project_id = ?1", params![id])?;
        Ok(())
    }

    pub fn archived_projects(&self) -> Result<Vec<Project>, Error> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, name, color FROM projects WHERE archived = 1 ORDER BY name COLLATE NOCASE")?;
        let rows = stmt.query_map([], |r| Ok(Project { id: r.get(0)?, name: r.get(1)?, color: r.get(2)? }))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Back into the lists, at the end, with its entries and folders. Its old
    /// key may belong to another project by now, so it gets a free one.
    /// Removes an archived project for good, with its times, folders,
    /// windows and agents. Only archived ones: archiving first is the
    /// safety step, and it already stopped a running timer.
    pub fn delete_project(&self, id: i64) -> Result<(), Error> {
        let archived: Option<bool> =
            self.conn.query_row("SELECT archived FROM projects WHERE id = ?1", params![id], |r| r.get(0)).optional()?;
        if archived != Some(true) {
            return invalid("Nur archivierte Projekte lassen sich löschen.");
        }
        let tx = self.conn.unchecked_transaction()?;
        for table in ["entries", "project_folders", "key_slots", "project_agents", "project_windows"] {
            tx.execute(&format!("DELETE FROM {table} WHERE project_id = ?1"), params![id])?;
        }
        tx.execute("DELETE FROM projects WHERE id = ?1", params![id])?;
        tx.commit()?;
        Ok(())
    }

    pub fn restore_project(&self, id: i64) -> Result<(), Error> {
        self.conn.execute(
            "UPDATE projects SET archived = 0,
               position = (SELECT COALESCE(MAX(position), -1) + 1 FROM projects WHERE archived = 0)
             WHERE id = ?1 AND archived = 1",
            params![id],
        )?;
        if self.slot_of(id)?.is_none()
            && let Some(slot) = self.free_slot()?
        {
            self.set_slot(slot, Some(id))?;
        }
        Ok(())
    }

    /// Name and colour of any project, archived ones included (for old
    /// entries in the calendar).
    pub fn all_projects(&self) -> Result<Vec<Project>, Error> {
        let mut stmt = self.conn.prepare("SELECT id, name, color FROM projects ORDER BY position, id")?;
        let rows = stmt.query_map([], |r| Ok(Project { id: r.get(0)?, name: r.get(1)?, color: r.get(2)? }))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    // --- folders ---

    pub fn folders(&self, project_id: i64) -> Result<Vec<String>, Error> {
        let mut stmt = self.conn.prepare("SELECT path FROM project_folders WHERE project_id = ?1 ORDER BY rowid")?;
        let rows = stmt.query_map(params![project_id], |r| r.get(0))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn add_folder(&self, project_id: i64, path: &str) -> Result<(), Error> {
        let path = normalize_folder(path)?;
        let owner: Option<String> = self
            .conn
            .query_row(
                "SELECT p.name FROM project_folders f JOIN projects p ON p.id = f.project_id
                 WHERE f.path = ?1 AND f.project_id != ?2 AND p.archived = 0",
                params![path, project_id],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(name) = owner {
            return Err(Error::Invalid(format!("Der Ordner gehört schon zu „{name}“.")));
        }
        self.conn.execute(
            "INSERT OR IGNORE INTO project_folders (project_id, path) VALUES (?1, ?2)",
            params![project_id, path],
        )?;
        Ok(())
    }

    pub fn remove_folder(&self, project_id: i64, path: &str) -> Result<(), Error> {
        self.conn.execute(
            "DELETE FROM project_folders WHERE project_id = ?1 AND path = ?2",
            params![project_id, normalize_folder(path)?],
        )?;
        Ok(())
    }

    /// The project whose folder contains `path`; the deepest folder wins, so
    /// a sub-project inside a bigger repo can have its own project.
    pub fn project_for_path(&self, path: &str) -> Result<Option<i64>, Error> {
        let path = normalize_folder(path)?;
        let mut stmt = self.conn.prepare(
            "SELECT f.project_id, f.path FROM project_folders f JOIN projects p ON p.id = f.project_id
             WHERE p.archived = 0",
        )?;
        let mut best: Option<(i64, usize)> = None;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?;
        for row in rows {
            let (id, folder) = row?;
            let inside = path == folder || path.starts_with(&format!("{}/", folder.trim_end_matches('/')));
            if inside && best.is_none_or(|(_, len)| folder.len() > len) {
                best = Some((id, folder.len()));
            }
        }
        Ok(best.map(|(id, _)| id))
    }

    // --- project keys P1..P6 ---

    /// Project per key, index 0 is P1.
    pub fn slots(&self) -> Result<[Option<i64>; SLOTS as usize], Error> {
        let mut out = [None; SLOTS as usize];
        let mut stmt = self.conn.prepare("SELECT slot, project_id FROM key_slots")?;
        for row in stmt.query_map([], |r| Ok((r.get::<_, u8>(0)?, r.get::<_, i64>(1)?)))? {
            let (slot, project) = row?;
            if (1..=SLOTS).contains(&slot) {
                out[slot as usize - 1] = Some(project);
            }
        }
        Ok(out)
    }

    pub fn slot_of(&self, project_id: i64) -> Result<Option<u8>, Error> {
        Ok(self
            .conn
            .query_row("SELECT slot FROM key_slots WHERE project_id = ?1", params![project_id], |r| r.get(0))
            .optional()?)
    }

    pub fn free_slot(&self) -> Result<Option<u8>, Error> {
        Ok(self.slots()?.iter().position(Option::is_none).map(|i| i as u8 + 1))
    }

    /// Puts a project on a key (or clears the key). A project has at most one
    /// key, so it leaves its old one; whatever was on the new key loses it.
    pub fn set_slot(&self, slot: u8, project_id: Option<i64>) -> Result<(), Error> {
        if !(1..=SLOTS).contains(&slot) {
            return invalid("Es gibt nur die Tasten P1 bis P6.");
        }
        self.conn.execute("DELETE FROM key_slots WHERE slot = ?1", params![slot])?;
        if let Some(id) = project_id {
            let archived: Option<bool> = self
                .conn
                .query_row("SELECT archived FROM projects WHERE id = ?1", params![id], |r| r.get(0))
                .optional()?;
            if archived != Some(false) {
                return invalid("Das Projekt gibt es nicht oder es ist archiviert.");
            }
            self.conn.execute("DELETE FROM key_slots WHERE project_id = ?1", params![id])?;
            self.conn.execute("INSERT INTO key_slots (slot, project_id) VALUES (?1, ?2)", params![slot, id])?;
        }
        Ok(())
    }

    // --- agents A1..A4 ---

    /// Agents of a project per key, index 0 is A1.
    pub fn agents(&self, project_id: i64) -> Result<[Option<Agent>; AGENTS as usize], Error> {
        let mut out: [Option<Agent>; AGENTS as usize] = Default::default();
        let mut stmt =
            self.conn.prepare("SELECT n, app, title, workspace, assigned_at FROM project_agents WHERE project_id = ?1")?;
        let rows = stmt.query_map(params![project_id], |r| {
            Ok(Agent { n: r.get(0)?, app: r.get(1)?, title: r.get(2)?, workspace: r.get(3)?, assigned_at: r.get(4)? })
        })?;
        for row in rows {
            let agent = row?;
            if (1..=AGENTS).contains(&agent.n) {
                let i = agent.n as usize - 1;
                out[i] = Some(agent);
            }
        }
        Ok(out)
    }

    pub fn set_agent(&self, project_id: i64, n: u8, app: &str, title: &str, workspace: &str, at: i64) -> Result<(), Error> {
        if !(1..=AGENTS).contains(&n) {
            return invalid("Es gibt nur die Agents A1 bis A4.");
        }
        if workspace.trim().is_empty() {
            return invalid("Das Fenster hat keinen Ordner im Titel.");
        }
        self.conn.execute(
            "INSERT INTO project_agents (project_id, n, app, title, workspace, assigned_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(project_id, n) DO UPDATE SET app = excluded.app, title = excluded.title,
               workspace = excluded.workspace, assigned_at = excluded.assigned_at",
            params![project_id, n, app, title, workspace.trim(), at],
        )?;
        Ok(())
    }

    pub fn clear_agent(&self, project_id: i64, n: u8) -> Result<(), Error> {
        self.conn.execute("DELETE FROM project_agents WHERE project_id = ?1 AND n = ?2", params![project_id, n])?;
        Ok(())
    }

    // --- windows of a project ---

    pub fn windows(&self, project_id: i64) -> Result<Vec<AppWindow>, Error> {
        let mut stmt = self.conn.prepare(
            "SELECT app, app_name, title FROM project_windows WHERE project_id = ?1 ORDER BY assigned_at, rowid",
        )?;
        let rows = stmt.query_map(params![project_id], |r| {
            Ok(AppWindow { app: r.get(0)?, app_name: r.get(1)?, title: r.get(2)? })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn add_window(&self, project_id: i64, w: &AppWindow, at: i64) -> Result<(), Error> {
        if w.app.trim().is_empty() {
            return invalid("Das Fenster gehört zu keiner App.");
        }
        self.conn.execute(
            "INSERT INTO project_windows (project_id, app, app_name, title, assigned_at) VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(project_id, app, title) DO UPDATE SET app_name = excluded.app_name",
            params![project_id, w.app, w.app_name, w.title, at],
        )?;
        Ok(())
    }

    pub fn remove_window(&self, project_id: i64, app: &str, title: &str) -> Result<(), Error> {
        self.conn.execute(
            "DELETE FROM project_windows WHERE project_id = ?1 AND app = ?2 AND title = ?3",
            params![project_id, app, title],
        )?;
        Ok(())
    }

    /// Ends a project on the device: frees its key and forgets its windows
    /// and agents. The project, its folders and its times stay.
    pub fn end_project(&self, project_id: i64) -> Result<(), Error> {
        self.conn.execute("DELETE FROM key_slots WHERE project_id = ?1", params![project_id])?;
        self.conn.execute("DELETE FROM project_windows WHERE project_id = ?1", params![project_id])?;
        self.conn.execute("DELETE FROM project_agents WHERE project_id = ?1", params![project_id])?;
        Ok(())
    }

    // --- time entries ---

    pub fn start_entry(&self, project_id: i64, at: i64) -> Result<(), Error> {
        self.stop_entry(at)?;
        self.conn.execute(
            "INSERT INTO entries (project_id, start, end, running) VALUES (?1, ?2, ?2, 1)",
            params![project_id, at],
        )?;
        Ok(())
    }

    pub fn stop_entry(&self, at: i64) -> Result<(), Error> {
        self.conn.execute("UPDATE entries SET end = MAX(start, ?1), running = 0 WHERE running = 1", params![at])?;
        Ok(())
    }

    /// The running entry: id and project.
    pub fn running_entry(&self) -> Result<Option<(i64, i64)>, Error> {
        Ok(self
            .conn
            .query_row("SELECT id, project_id FROM entries WHERE running = 1", [], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()?)
    }

    /// Lets a stopped entry run on as if it had never stopped (the time in
    /// between counts). Only when nothing else runs.
    pub fn reopen_entry(&self, id: i64, at: i64) -> Result<(), Error> {
        if self.running_entry()?.is_some() {
            return Err(Error::Invalid("Es läuft schon ein Timer.".into()));
        }
        self.conn.execute("UPDATE entries SET running = 1, end = MAX(end, ?2) WHERE id = ?1", params![id, at])?;
        Ok(())
    }

    pub fn heartbeat(&self, at: i64) -> Result<(), Error> {
        self.conn.execute("UPDATE entries SET end = MAX(end, ?1) WHERE running = 1", params![at])?;
        Ok(())
    }

    /// After a crash or restart: the running entry ends at its last
    /// heartbeat. Returns the project that was running, if any.
    pub fn close_dangling(&self) -> Result<Option<i64>, Error> {
        let project = self
            .conn
            .query_row("SELECT project_id FROM entries WHERE running = 1", [], |r| r.get(0))
            .optional()?;
        self.conn.execute("UPDATE entries SET running = 0 WHERE running = 1", [])?;
        Ok(project)
    }

    /// (project, start) of the running entry.
    pub fn running(&self) -> Result<Option<(i64, i64)>, Error> {
        Ok(self
            .conn
            .query_row("SELECT project_id, start FROM entries WHERE running = 1", [], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()?)
    }

    /// Seconds a project was tracked between `from` and `to`. A running entry
    /// counts up to `to`, not only to its last heartbeat.
    pub fn seconds(&self, project_id: i64, from: i64, to: i64) -> Result<i64, Error> {
        Ok(self.conn.query_row(
            "SELECT COALESCE(SUM(MAX(0, MIN(CASE WHEN running = 1 THEN ?3 ELSE end END, ?3) - MAX(start, ?2))), 0)
             FROM entries WHERE project_id = ?1 AND start < ?3",
            params![project_id, from, to],
            |r| r.get(0),
        )?)
    }

    /// Entries overlapping `from..to`. A running entry ends at `now`.
    pub fn entries(&self, from: i64, to: i64, now: i64) -> Result<Vec<Entry>, Error> {
        let mut stmt = self.conn.prepare(
            "SELECT id, project_id, start, CASE WHEN running = 1 THEN MAX(end, ?3) ELSE end END, running
             FROM entries WHERE start < ?2 AND (CASE WHEN running = 1 THEN MAX(end, ?3) ELSE end END) > ?1
             ORDER BY start",
        )?;
        let rows = stmt.query_map(params![from, to, now], |r| {
            Ok(Entry { id: r.get(0)?, project_id: r.get(1)?, start: r.get(2)?, end: r.get(3)?, running: r.get(4)? })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    fn check_range(&self, id: Option<i64>, start: i64, end: i64, now: i64) -> Result<(), Error> {
        if end <= start {
            return invalid("Das Ende muss nach dem Anfang liegen.");
        }
        if end > now + 60 {
            return invalid("Einträge in der Zukunft gehen nicht.");
        }
        let clash: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM entries WHERE id != ?1 AND start < ?3
             AND (CASE WHEN running = 1 THEN MAX(end, ?4) ELSE end END) > ?2",
            params![id.unwrap_or(-1), start, end, now],
            |r| r.get(0),
        )?;
        if clash > 0 {
            return invalid("Der Eintrag überschneidet sich mit einem anderen.");
        }
        Ok(())
    }

    /// A forgotten block of work, added afterwards.
    pub fn add_entry(&self, project_id: i64, start: i64, end: i64, now: i64) -> Result<i64, Error> {
        self.check_range(None, start, end, now)?;
        self.conn.execute(
            "INSERT INTO entries (project_id, start, end, running) VALUES (?1, ?2, ?3, 0)",
            params![project_id, start, end],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Changes project and times. The running entry keeps running: only its
    /// project and start can change.
    pub fn update_entry(&self, id: i64, project_id: i64, start: i64, end: i64, now: i64) -> Result<(), Error> {
        let running: bool = self
            .conn
            .query_row("SELECT running FROM entries WHERE id = ?1", params![id], |r| r.get(0))
            .optional()?
            .ok_or_else(|| Error::Invalid("Den Eintrag gibt es nicht mehr.".into()))?;
        let end = if running { now } else { end };
        self.check_range(Some(id), start, end, now)?;
        if running {
            self.conn
                .execute("UPDATE entries SET project_id = ?2, start = ?3 WHERE id = ?1", params![id, project_id, start])?;
        } else {
            self.conn.execute(
                "UPDATE entries SET project_id = ?2, start = ?3, end = ?4 WHERE id = ?1",
                params![id, project_id, start, end],
            )?;
        }
        Ok(())
    }

    pub fn delete_entry(&self, id: i64) -> Result<(), Error> {
        let deleted = self.conn.execute("DELETE FROM entries WHERE id = ?1 AND running = 0", params![id])?;
        if deleted == 0 {
            return invalid("Der laufende Eintrag lässt sich nicht löschen. Erst den Timer stoppen.");
        }
        Ok(())
    }

    // --- settings ---

    pub fn setting(&self, key: &str) -> Result<Option<String>, Error> {
        Ok(self.conn.query_row("SELECT value FROM settings WHERE key = ?1", params![key], |r| r.get(0)).optional()?)
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<(), Error> {
        self.conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> Store {
        Store::open_in_memory().unwrap()
    }

    #[test]
    fn examples_only_on_first_start() {
        let s = store();
        assert!(s.seed_examples_if_empty().unwrap());
        assert!(!s.seed_examples_if_empty().unwrap());
        let names: Vec<_> = s.projects().unwrap().into_iter().map(|p| p.name).collect();
        assert_eq!(names, ["Kliqtape Branding", "Libsignal", "SQL Datenbank", "Hetzner Server"]);
    }

    #[test]
    fn deleting_takes_only_archived_projects_and_all_they_had() {
        let s = store();
        s.seed_examples_if_empty().unwrap();
        let p = s.projects().unwrap()[0].id;
        s.add_folder(p, "/Users/x/Developer/repo").unwrap();
        s.start_entry(p, 100).unwrap();
        s.stop_entry(200).unwrap();
        assert!(s.delete_project(p).is_err(), "not archived yet");
        s.archive_project(p).unwrap();
        s.delete_project(p).unwrap();
        assert!(s.all_projects().unwrap().iter().all(|x| x.id != p));
        let left: i64 = s.conn.query_row("SELECT COUNT(*) FROM entries WHERE project_id = ?1", params![p], |r| r.get(0)).unwrap();
        assert_eq!(left, 0);
        assert_eq!(s.project_for_path("/Users/x/Developer/repo").unwrap(), None);
        // all gone: the examples do not come back
        for x in s.projects().unwrap() {
            s.archive_project(x.id).unwrap();
            s.delete_project(x.id).unwrap();
        }
        assert!(!s.seed_examples_if_empty().unwrap());
        assert!(s.projects().unwrap().is_empty());
    }

    #[test]
    fn archived_projects_leave_the_list() {
        let s = store();
        let a = s.add_project("A", "#111111").unwrap();
        s.add_project("B", "#222222").unwrap();
        s.archive_project(a).unwrap();
        assert_eq!(s.projects().unwrap().len(), 1);
        assert_eq!(s.all_projects().unwrap().len(), 2);
        assert_eq!(s.archived_projects().unwrap()[0].name, "A");
        s.restore_project(a).unwrap();
        let names: Vec<_> = s.projects().unwrap().into_iter().map(|p| p.name).collect();
        assert_eq!(names, ["B", "A"]); // back at the end
        assert!(s.archived_projects().unwrap().is_empty());
    }

    #[test]
    fn reopened_entry_counts_the_gap() {
        let s = store();
        let p = s.add_project("A", "#111111").unwrap();
        s.start_entry(p, 1000).unwrap();
        let (id, _) = s.running_entry().unwrap().unwrap();
        s.stop_entry(1100).unwrap();
        s.reopen_entry(id, 2000).unwrap();
        assert_eq!(s.seconds(p, 0, 2000).unwrap(), 1000);
        assert!(s.reopen_entry(id, 2000).is_err()); // already running
    }

    #[test]
    fn running_entry_counts_up_to_now() {
        let s = store();
        let p = s.add_project("A", "#111111").unwrap();
        s.start_entry(p, 1000).unwrap();
        s.heartbeat(1030).unwrap();
        assert_eq!(s.seconds(p, 0, 1100).unwrap(), 100);
        assert_eq!(s.running().unwrap(), Some((p, 1000)));
        s.stop_entry(1200).unwrap();
        assert_eq!(s.seconds(p, 0, 5000).unwrap(), 200);
        assert_eq!(s.running().unwrap(), None);
    }

    #[test]
    fn only_the_window_counts() {
        let s = store();
        let p = s.add_project("A", "#111111").unwrap();
        s.start_entry(p, 1000).unwrap();
        s.stop_entry(2000).unwrap();
        assert_eq!(s.seconds(p, 1500, 3000).unwrap(), 500);
        assert_eq!(s.seconds(p, 0, 1200).unwrap(), 200);
        assert_eq!(s.seconds(p, 2500, 3000).unwrap(), 0);
    }

    #[test]
    fn starting_another_project_stops_the_first() {
        let s = store();
        let a = s.add_project("A", "#111111").unwrap();
        let b = s.add_project("B", "#222222").unwrap();
        s.start_entry(a, 1000).unwrap();
        s.start_entry(b, 1300).unwrap();
        assert_eq!(s.seconds(a, 0, 2000).unwrap(), 300);
        assert_eq!(s.seconds(b, 0, 2000).unwrap(), 700);
    }

    #[test]
    fn crash_ends_at_the_last_heartbeat() {
        let s = store();
        let p = s.add_project("A", "#111111").unwrap();
        s.start_entry(p, 1000).unwrap();
        s.heartbeat(1060).unwrap();
        assert_eq!(s.close_dangling().unwrap(), Some(p));
        assert_eq!(s.seconds(p, 0, 10_000).unwrap(), 60);
        assert_eq!(s.running().unwrap(), None);
    }

    #[test]
    fn settings_round_trip() {
        let s = store();
        assert_eq!(s.setting("model").unwrap(), None);
        s.set_setting("model", "2").unwrap();
        s.set_setting("model", "3").unwrap();
        assert_eq!(s.setting("model").unwrap().as_deref(), Some("3"));
    }

    #[test]
    fn folders_and_the_deepest_match() {
        let s = store();
        let repo = s.add_project("Repo", "#111111").unwrap();
        let sub = s.add_project("Teil", "#222222").unwrap();
        s.add_folder(repo, "/Users/x/Developer/repo/").unwrap();
        s.add_folder(sub, "/Users/x/Developer/repo/apps/web").unwrap();
        assert_eq!(s.folders(repo).unwrap(), ["/Users/x/Developer/repo"]);
        assert_eq!(s.project_for_path("/Users/x/Developer/repo").unwrap(), Some(repo));
        assert_eq!(s.project_for_path("/Users/x/Developer/repo/src").unwrap(), Some(repo));
        assert_eq!(s.project_for_path("/Users/x/Developer/repo/apps/web/src").unwrap(), Some(sub));
        // a sibling with the same prefix is not inside
        assert_eq!(s.project_for_path("/Users/x/Developer/repo-old").unwrap(), None);
        assert!(matches!(s.add_folder(sub, "/Users/x/Developer/repo"), Err(Error::Invalid(_))));
        assert!(matches!(s.add_folder(sub, "relativ/pfad"), Err(Error::Invalid(_))));
        s.remove_folder(repo, "/Users/x/Developer/repo").unwrap();
        assert!(s.folders(repo).unwrap().is_empty());
    }

    #[test]
    fn new_projects_take_free_keys_and_archiving_frees_them() {
        let s = store();
        let ids: Vec<i64> = (0..7).map(|i| s.add_project(&format!("P{i}"), "#111111").unwrap()).collect();
        let slots = s.slots().unwrap();
        assert_eq!(slots, [Some(ids[0]), Some(ids[1]), Some(ids[2]), Some(ids[3]), Some(ids[4]), Some(ids[5])]);
        assert_eq!(s.slot_of(ids[6]).unwrap(), None, "a seventh project has no key");
        s.archive_project(ids[2]).unwrap();
        assert_eq!(s.free_slot().unwrap(), Some(3));
        s.restore_project(ids[2]).unwrap();
        assert_eq!(s.slot_of(ids[2]).unwrap(), Some(3));
    }

    #[test]
    fn a_project_moves_to_its_new_key() {
        let s = store();
        let a = s.add_project("A", "#111111").unwrap();
        let b = s.add_project("B", "#222222").unwrap();
        s.set_slot(2, Some(a)).unwrap();
        assert_eq!(s.slots().unwrap()[..2], [None, Some(a)], "A left P1, B lost P2");
        assert_eq!(s.slot_of(b).unwrap(), None);
        s.set_slot(2, None).unwrap();
        assert_eq!(s.slot_of(a).unwrap(), None);
        assert!(matches!(s.set_slot(7, Some(a)), Err(Error::Invalid(_))));
        s.archive_project(b).unwrap();
        assert!(matches!(s.set_slot(1, Some(b)), Err(Error::Invalid(_))), "archived");
    }

    #[test]
    fn old_databases_get_keys_once() {
        let s = store();
        let a = s.add_project("A", "#111111").unwrap();
        let b = s.add_project("B", "#222222").unwrap();
        s.conn.execute("DELETE FROM key_slots", []).unwrap();
        s.migrate_key_slots().unwrap();
        assert_eq!(s.slots().unwrap()[..2], [Some(a), Some(b)]);
        s.set_slot(1, None).unwrap();
        s.migrate_key_slots().unwrap();
        assert_eq!(s.slot_of(a).unwrap(), None, "runs only once");
    }

    #[test]
    fn agents_belong_to_a_project() {
        let s = store();
        let a = s.add_project("A", "#111111").unwrap();
        let b = s.add_project("B", "#222222").unwrap();
        s.set_agent(a, 2, VSCODE, "main.rs — leitstand", "leitstand", 100).unwrap();
        assert!(s.agents(a).unwrap()[0].is_none());
        assert_eq!(s.agents(a).unwrap()[1].as_ref().unwrap().workspace, "leitstand");
        assert!(s.agents(b).unwrap().iter().all(Option::is_none), "B has its own A1..A4");
        s.set_agent(a, 2, VSCODE, "README.md — kliqtape", "kliqtape", 200).unwrap();
        assert_eq!(s.agents(a).unwrap()[1].as_ref().unwrap().assigned_at, 200);
        assert!(matches!(s.set_agent(a, 5, VSCODE, "x", "y", 0), Err(Error::Invalid(_))));
        assert!(matches!(s.set_agent(a, 1, VSCODE, "x", " ", 0), Err(Error::Invalid(_))));
        s.clear_agent(a, 2).unwrap();
        assert!(s.agents(a).unwrap()[1].is_none());
    }

    #[test]
    fn windows_belong_to_a_project_and_ending_it_frees_everything() {
        let s = store();
        let a = s.add_project("A", "#111111").unwrap();
        let figma = AppWindow { app: "com.figma.Desktop".into(), app_name: "Figma".into(), title: "Logo".into() };
        s.add_window(a, &figma, 10).unwrap();
        s.add_window(a, &figma, 20).unwrap();
        assert_eq!(s.windows(a).unwrap(), std::slice::from_ref(&figma), "the same window only once");
        s.set_agent(a, 1, VSCODE, "x", "x", 0).unwrap();
        s.end_project(a).unwrap();
        assert!(s.windows(a).unwrap().is_empty());
        assert!(s.agents(a).unwrap()[0].is_none());
        assert_eq!(s.slot_of(a).unwrap(), None);
        assert_eq!(s.projects().unwrap().len(), 1, "the project itself stays");
    }

    #[test]
    fn old_agent_tables_get_the_app_column() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE project_agents (project_id INTEGER, n INTEGER, title TEXT, workspace TEXT, assigned_at INTEGER,
               PRIMARY KEY (project_id, n));
             INSERT INTO project_agents VALUES (1, 1, 't', 'w', 0);",
        )
        .unwrap();
        let s = Store::init(conn).unwrap();
        assert_eq!(s.agents(1).unwrap()[0].as_ref().unwrap().app, VSCODE);
    }

    #[test]
    fn entries_can_be_added_edited_and_deleted() {
        let s = store();
        let a = s.add_project("A", "#111111").unwrap();
        let b = s.add_project("B", "#222222").unwrap();
        let id = s.add_entry(a, 1000, 2000, 10_000).unwrap();
        assert!(matches!(s.add_entry(a, 1500, 2500, 10_000), Err(Error::Invalid(_))), "overlap");
        assert!(matches!(s.add_entry(a, 3000, 2900, 10_000), Err(Error::Invalid(_))), "end before start");
        assert!(matches!(s.add_entry(a, 9000, 20_000, 10_000), Err(Error::Invalid(_))), "future");
        s.update_entry(id, b, 1200, 1800, 10_000).unwrap();
        let e = &s.entries(0, 10_000, 10_000).unwrap()[0];
        assert_eq!((e.project_id, e.start, e.end), (b, 1200, 1800));
        s.delete_entry(id).unwrap();
        assert!(s.entries(0, 10_000, 10_000).unwrap().is_empty());
    }

    #[test]
    fn running_entry_can_move_its_start_but_not_be_deleted() {
        let s = store();
        let a = s.add_project("A", "#111111").unwrap();
        s.start_entry(a, 5000).unwrap();
        let id = s.entries(0, 9000, 6000).unwrap()[0].id;
        s.update_entry(id, a, 4000, 0, 6000).unwrap();
        assert_eq!(s.running().unwrap(), Some((a, 4000)));
        assert!(matches!(s.delete_entry(id), Err(Error::Invalid(_))));
        let listed = &s.entries(0, 9000, 6500).unwrap()[0];
        assert!(listed.running);
        assert_eq!(listed.end, 6500);
    }
}
