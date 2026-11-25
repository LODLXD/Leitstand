//! SQLite storage: projects, time entries and a few settings.
//!
//! A running entry carries `running = 1` and an `end` that the app moves
//! forward every few seconds (heartbeat). If the app or the Mac dies, the
//! entry ends at the last heartbeat instead of counting the downtime.

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

pub use rusqlite::Error;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Project {
    pub id: i64,
    pub name: String,
    pub color: String,
}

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
";

/// Example projects for the first start, so the device shows something
/// right away. They are ordinary projects and can be renamed or archived.
pub const EXAMPLES: [(&str, &str); 4] = [
    ("Kliqtape Branding", "#22c55e"),
    ("Libsignal", "#06b6d4"),
    ("SQL Datenbank", "#f97316"),
    ("Hetzner Server", "#ec4899"),
];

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
        Ok(Self { conn })
    }

    /// Adds the example projects if there are no projects at all.
    pub fn seed_examples_if_empty(&self) -> Result<bool, Error> {
        let count: i64 = self.conn.query_row("SELECT COUNT(*) FROM projects", [], |r| r.get(0))?;
        if count > 0 {
            return Ok(false);
        }
        for (name, color) in EXAMPLES {
            self.add_project(name, color)?;
        }
        Ok(true)
    }

    // --- projects ---

    pub fn projects(&self) -> Result<Vec<Project>, Error> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, name, color FROM projects WHERE archived = 0 ORDER BY position, id")?;
        let rows = stmt.query_map([], |r| Ok(Project { id: r.get(0)?, name: r.get(1)?, color: r.get(2)? }))?;
        rows.collect()
    }

    pub fn add_project(&self, name: &str, color: &str) -> Result<i64, Error> {
        let position: i64 =
            self.conn.query_row("SELECT COALESCE(MAX(position), -1) + 1 FROM projects", [], |r| r.get(0))?;
        self.conn.execute(
            "INSERT INTO projects (name, color, position) VALUES (?1, ?2, ?3)",
            params![name, color, position],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn update_project(&self, id: i64, name: &str, color: &str) -> Result<(), Error> {
        self.conn.execute("UPDATE projects SET name = ?2, color = ?3 WHERE id = ?1", params![id, name, color])?;
        Ok(())
    }

    /// Archived projects keep their time entries, they only leave the lists.
    pub fn archive_project(&self, id: i64) -> Result<(), Error> {
        self.conn.execute("UPDATE projects SET archived = 1 WHERE id = ?1", params![id])?;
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
        self.conn
            .query_row("SELECT project_id, start FROM entries WHERE running = 1", [], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()
    }

    /// Seconds a project was tracked between `from` and `to`. A running entry
    /// counts up to `to`, not only to its last heartbeat.
    pub fn seconds(&self, project_id: i64, from: i64, to: i64) -> Result<i64, Error> {
        self.conn.query_row(
            "SELECT COALESCE(SUM(MAX(0, MIN(CASE WHEN running = 1 THEN ?3 ELSE end END, ?3) - MAX(start, ?2))), 0)
             FROM entries WHERE project_id = ?1 AND start < ?3",
            params![project_id, from, to],
            |r| r.get(0),
        )
    }

    // --- settings ---

    pub fn setting(&self, key: &str) -> Result<Option<String>, Error> {
        self.conn.query_row("SELECT value FROM settings WHERE key = ?1", params![key], |r| r.get(0)).optional()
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
    fn archived_projects_leave_the_list() {
        let s = store();
        let a = s.add_project("A", "#111111").unwrap();
        s.add_project("B", "#222222").unwrap();
        s.archive_project(a).unwrap();
        assert_eq!(s.projects().unwrap().len(), 1);
        s.update_project(a, "A2", "#333333").unwrap();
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
        // app gone for an hour, then restarted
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
}
