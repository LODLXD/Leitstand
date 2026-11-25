//! SQLite storage: projects, their folders and buttons, time entries and a
//! few settings.
//!
//! A running entry carries `running = 1` and an `end` that the app moves
//! forward every few seconds (heartbeat). If the app or the Mac dies, the
//! entry ends at the last heartbeat instead of counting the downtime.

use std::fmt;

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use crate::buttons::{Button, default_buttons};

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
CREATE TABLE IF NOT EXISTS buttons (
  project_id INTEGER NOT NULL REFERENCES projects(id),
  slot INTEGER NOT NULL CHECK (slot BETWEEN 1 AND 6),
  config TEXT NOT NULL,
  PRIMARY KEY (project_id, slot)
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

    /// One-time step for databases from before the keys existed: projects
    /// without any key get the default buttons. Runs once, so a project the
    /// user cleared on purpose stays empty afterwards.
    pub fn migrate_default_buttons(&self) -> Result<(), Error> {
        if self.setting("migrated_buttons")?.is_some() {
            return Ok(());
        }
        let mut stmt = self.conn.prepare(
            "SELECT id FROM projects WHERE NOT EXISTS (SELECT 1 FROM buttons b WHERE b.project_id = projects.id)",
        )?;
        let ids: Vec<i64> = stmt.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
        for id in ids {
            for button in default_buttons() {
                self.set_button(id, &button)?;
            }
        }
        self.set_setting("migrated_buttons", "1")
    }

    // --- projects ---

    pub fn projects(&self) -> Result<Vec<Project>, Error> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, name, color FROM projects WHERE archived = 0 ORDER BY position, id")?;
        let rows = stmt.query_map([], |r| Ok(Project { id: r.get(0)?, name: r.get(1)?, color: r.get(2)? }))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// New projects start with the default buttons (docs/COMPANION.md).
    pub fn add_project(&self, name: &str, color: &str) -> Result<i64, Error> {
        let position: i64 =
            self.conn.query_row("SELECT COALESCE(MAX(position), -1) + 1 FROM projects", [], |r| r.get(0))?;
        self.conn.execute(
            "INSERT INTO projects (name, color, position) VALUES (?1, ?2, ?3)",
            params![name, color, position],
        )?;
        let id = self.conn.last_insert_rowid();
        for button in default_buttons() {
            self.set_button(id, &button)?;
        }
        Ok(id)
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

    pub fn archived_projects(&self) -> Result<Vec<Project>, Error> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, name, color FROM projects WHERE archived = 1 ORDER BY name COLLATE NOCASE")?;
        let rows = stmt.query_map([], |r| Ok(Project { id: r.get(0)?, name: r.get(1)?, color: r.get(2)? }))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Back into the lists, at the end, with its entries, folders and keys.
    pub fn restore_project(&self, id: i64) -> Result<(), Error> {
        self.conn.execute(
            "UPDATE projects SET archived = 0,
               position = (SELECT COALESCE(MAX(position), -1) + 1 FROM projects WHERE archived = 0)
             WHERE id = ?1 AND archived = 1",
            params![id],
        )?;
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

    // --- buttons ---

    pub fn buttons(&self, project_id: i64) -> Result<Vec<Button>, Error> {
        let mut stmt = self.conn.prepare("SELECT config FROM buttons WHERE project_id = ?1 ORDER BY slot")?;
        let rows = stmt.query_map(params![project_id], |r| r.get::<_, String>(0))?;
        let mut out = Vec::new();
        for row in rows {
            // A config written by a newer app version is skipped, not fatal
            if let Ok(button) = serde_json::from_str::<Button>(&row?) {
                out.push(button);
            }
        }
        Ok(out)
    }

    pub fn button(&self, project_id: i64, slot: u8) -> Result<Option<Button>, Error> {
        Ok(self.buttons(project_id)?.into_iter().find(|b| b.slot == slot))
    }

    pub fn set_button(&self, project_id: i64, button: &Button) -> Result<(), Error> {
        button.validate().map_err(Error::Invalid)?;
        let config = serde_json::to_string(button).expect("button serializes");
        self.conn.execute(
            "INSERT INTO buttons (project_id, slot, config) VALUES (?1, ?2, ?3)
             ON CONFLICT(project_id, slot) DO UPDATE SET config = excluded.config",
            params![project_id, button.slot, config],
        )?;
        Ok(())
    }

    pub fn clear_button(&self, project_id: i64, slot: u8) -> Result<(), Error> {
        self.conn.execute("DELETE FROM buttons WHERE project_id = ?1 AND slot = ?2", params![project_id, slot])?;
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
    use crate::buttons::Action;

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
    fn old_projects_get_buttons_once() {
        let s = store();
        let p = s.add_project("A", "#111111").unwrap();
        for b in s.buttons(p).unwrap() {
            s.clear_button(p, b.slot).unwrap();
        }
        s.migrate_default_buttons().unwrap();
        assert_eq!(s.buttons(p).unwrap().len(), default_buttons().len());
        for b in s.buttons(p).unwrap() {
            s.clear_button(p, b.slot).unwrap();
        }
        s.migrate_default_buttons().unwrap();
        assert!(s.buttons(p).unwrap().is_empty(), "runs only once");
    }

    #[test]
    fn new_projects_get_the_default_buttons() {
        let s = store();
        let p = s.add_project("A", "#111111").unwrap();
        let buttons = s.buttons(p).unwrap();
        assert_eq!(buttons.len(), default_buttons().len());
        let custom = Button {
            slot: 4,
            label: "Seite".into(),
            action: Action::Open { target: "http://localhost:8095".into(), app: String::new() },
        };
        s.set_button(p, &custom).unwrap();
        assert_eq!(s.button(p, 4).unwrap(), Some(custom));
        s.clear_button(p, 4).unwrap();
        assert_eq!(s.button(p, 4).unwrap(), None);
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
