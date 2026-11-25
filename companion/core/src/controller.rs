//! Glue between engine and store: turns device lines into effects, carries
//! them out against the database and builds the next `state` line. The app
//! only moves bytes and calls these methods; everything here is testable
//! with an in-memory database.

use std::collections::HashMap;

use serde::Serialize;
use serde_json::json;

use crate::engine::{Effect, Engine, MODELS, Snapshot, Totals};
use crate::protocol::{Event, parse_event};
use crate::store::{Error, Project, Store};
use crate::time::{day_start, week_start};

const KEY_ACTIVE: &str = "active_project";
const KEY_MODEL: &str = "model";

/// What the window and the menu bar show.
#[derive(Debug, Clone, Serialize)]
pub struct Overview {
    pub projects: Vec<ProjectRow>,
    pub active: Option<i64>,
    pub running: bool,
    pub session: i64,
    pub model: String,
    pub device: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProjectRow {
    #[serde(flatten)]
    pub project: Project,
    pub today: i64,
    pub week: i64,
}

pub struct Controller {
    store: Store,
    engine: Engine,
    active: Option<i64>,
    model: usize,
    device: Option<String>,
    open_window: bool,
}

impl Controller {
    pub fn new(store: Store) -> Result<Self, Error> {
        store.seed_examples_if_empty()?;
        // A timer that was running when the app stopped ends at its last
        // heartbeat; after a restart the timer is stopped, never resumed.
        let was_running = store.close_dangling()?;
        let projects = store.projects()?;
        let saved = store.setting(KEY_ACTIVE)?.and_then(|v| v.parse::<i64>().ok());
        let active = saved
            .or(was_running)
            .filter(|id| projects.iter().any(|p| p.id == *id))
            .or_else(|| projects.first().map(|p| p.id));
        let model = store.setting(KEY_MODEL)?.and_then(|v| v.parse().ok()).unwrap_or(2).min(MODELS.len() - 1);
        Ok(Self { store, engine: Engine::new(), active, model, device: None, open_window: false })
    }

    fn totals(&self, projects: &[Project], now: i64) -> Result<HashMap<i64, Totals>, Error> {
        let (day, week) = (day_start(now), week_start(now));
        let mut out = HashMap::new();
        for p in projects {
            out.insert(p.id, Totals { today: self.store.seconds(p.id, day, now)?, week: self.store.seconds(p.id, week, now)? });
        }
        Ok(out)
    }

    fn running_since(&self) -> Result<Option<i64>, Error> {
        Ok(self.store.running()?.filter(|(p, _)| Some(*p) == self.active).map(|(_, s)| s))
    }

    /// Handles one line from the device. Returns lines to send back (beeps).
    pub fn on_line(&mut self, line: &str, now: i64, now_ms: u64) -> Result<Vec<String>, Error> {
        let Some(event) = parse_event(line) else { return Ok(vec![]) };
        if let Event::Hello { firmware, protocol } = &event {
            self.device = Some(format!("Firmware {firmware}, Protokoll {protocol}"));
        }
        let projects = self.store.projects()?;
        let totals = self.totals(&projects, now)?;
        let running_since = self.running_since()?;
        let effects = {
            let snap = Snapshot { projects: &projects, active: self.active, running_since, totals: &totals, model: self.model, now };
            self.engine.handle(&event, &snap, now_ms)
        };
        let mut out = Vec::new();
        for effect in effects {
            match effect {
                Effect::Start(id) => self.store.start_entry(id, now)?,
                Effect::Stop => self.store.stop_entry(now)?,
                Effect::Switch(id) => {
                    self.set_active(id)?;
                    self.store.start_entry(id, now)?;
                }
                Effect::SetModel(i) => {
                    self.model = i;
                    self.store.set_setting(KEY_MODEL, &i.to_string())?;
                }
                Effect::Beep(pattern) => out.push(json!({"cmd": "beep", "pattern": pattern}).to_string()),
                Effect::OpenWindow => self.open_window = true,
            }
        }
        Ok(out)
    }

    fn set_active(&mut self, id: i64) -> Result<(), Error> {
        self.active = Some(id);
        self.store.set_setting(KEY_ACTIVE, &id.to_string())
    }

    /// Timeouts in the views (e.g. back from the project list). Cheap, call
    /// it often.
    pub fn tick(&mut self, now_ms: u64) {
        self.engine.tick(now_ms);
    }

    /// Moves the end of the running entry forward. Every few seconds is
    /// enough: a crash loses at most that much.
    pub fn heartbeat(&self, now: i64) -> Result<(), Error> {
        self.store.heartbeat(now)
    }

    pub fn state_line(&self, now: i64) -> Result<String, Error> {
        let projects = self.store.projects()?;
        let totals = self.totals(&projects, now)?;
        let snap = Snapshot {
            projects: &projects,
            active: self.active,
            running_since: self.running_since()?,
            totals: &totals,
            model: self.model,
            now,
        };
        Ok(self.engine.state(&snap).to_string())
    }

    /// True once after a long press asked for the window.
    pub fn take_open_window(&mut self) -> bool {
        std::mem::take(&mut self.open_window)
    }

    pub fn device_lost(&mut self) {
        self.device = None;
    }

    // --- for the window and the menu bar ---

    pub fn overview(&self, now: i64) -> Result<Overview, Error> {
        let projects = self.store.projects()?;
        let totals = self.totals(&projects, now)?;
        let since = self.running_since()?;
        Ok(Overview {
            projects: projects
                .into_iter()
                .map(|p| {
                    let t = totals.get(&p.id).copied().unwrap_or_default();
                    ProjectRow { project: p, today: t.today, week: t.week }
                })
                .collect(),
            active: self.active,
            running: since.is_some(),
            session: since.map(|s| now - s).unwrap_or(0),
            model: MODELS[self.model].to_string(),
            device: self.device.clone(),
        })
    }

    pub fn start(&mut self, id: i64, now: i64) -> Result<(), Error> {
        self.set_active(id)?;
        self.store.start_entry(id, now)
    }

    pub fn stop(&mut self, now: i64) -> Result<(), Error> {
        self.store.stop_entry(now)
    }

    pub fn add_project(&mut self, name: &str, color: &str) -> Result<i64, Error> {
        let id = self.store.add_project(name, color)?;
        if self.active.is_none() {
            self.set_active(id)?;
        }
        Ok(id)
    }

    pub fn update_project(&mut self, id: i64, name: &str, color: &str) -> Result<(), Error> {
        self.store.update_project(id, name, color)
    }

    pub fn archive_project(&mut self, id: i64, now: i64) -> Result<(), Error> {
        if self.active == Some(id) {
            self.store.stop_entry(now)?;
        }
        self.store.archive_project(id)?;
        if self.active == Some(id) {
            self.active = self.store.projects()?.first().map(|p| p.id);
            if let Some(next) = self.active {
                self.store.set_setting(KEY_ACTIVE, &next.to_string())?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_795_624_200; // Wed 2026-11-25 17:30 CET

    fn controller() -> Controller {
        Controller::new(Store::open_in_memory().unwrap()).unwrap()
    }

    #[test]
    fn first_start_has_examples_and_a_stopped_timer() {
        let c = controller();
        let o = c.overview(NOW).unwrap();
        assert_eq!(o.projects.len(), 4);
        assert_eq!(o.active, Some(o.projects[0].project.id));
        assert!(!o.running);
    }

    #[test]
    fn knob_press_starts_and_time_adds_up() {
        let mut c = controller();
        let beeps = c.on_line(r#"{"evt":"knob","press":"short"}"#, NOW, 0).unwrap();
        assert_eq!(beeps, [r#"{"cmd":"beep","pattern":"click"}"#]);
        c.heartbeat(NOW + 30).unwrap();
        let o = c.overview(NOW + 90).unwrap();
        assert!(o.running);
        assert_eq!(o.session, 90);
        assert_eq!(o.projects[0].today, 90);
        c.on_line(r#"{"evt":"knob","press":"short"}"#, NOW + 100, 100_000).unwrap();
        assert_eq!(c.overview(NOW + 500).unwrap().projects[0].today, 100);
    }

    #[test]
    fn switching_by_knob_moves_the_timer() {
        let mut c = controller();
        c.on_line(r#"{"evt":"knob","press":"short"}"#, NOW, 0).unwrap();
        c.on_line(r#"{"evt":"knob","delta":1}"#, NOW + 50, 50_000).unwrap();
        c.on_line(r#"{"evt":"knob","press":"short"}"#, NOW + 60, 51_000).unwrap();
        let o = c.overview(NOW + 100).unwrap();
        assert_eq!(o.active, Some(o.projects[1].project.id));
        assert_eq!(o.projects[0].today, 60);
        assert_eq!(o.projects[1].today, 40);
        let state: serde_json::Value = serde_json::from_str(&c.state_line(NOW + 100).unwrap()).unwrap();
        assert_eq!(state["header"]["title"], "Libsignal");
    }

    #[test]
    fn restart_keeps_project_but_stops_the_timer() {
        let path = std::env::temp_dir().join(format!("leitstand-test-{}.sqlite", std::process::id()));
        let _ = std::fs::remove_file(&path);
        {
            let mut c = Controller::new(Store::open(&path).unwrap()).unwrap();
            let id = c.overview(NOW).unwrap().projects[2].project.id;
            c.start(id, NOW).unwrap();
            c.heartbeat(NOW + 45).unwrap();
        }
        let c = Controller::new(Store::open(&path).unwrap()).unwrap();
        let o = c.overview(NOW + 3600).unwrap();
        assert_eq!(o.active, Some(o.projects[2].project.id));
        assert!(!o.running);
        assert_eq!(o.projects[2].today, 45);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn archiving_the_active_project_picks_the_next() {
        let mut c = controller();
        let first = c.overview(NOW).unwrap().projects[0].project.id;
        c.start(first, NOW).unwrap();
        c.archive_project(first, NOW + 10).unwrap();
        let o = c.overview(NOW + 20).unwrap();
        assert_eq!(o.projects.len(), 3);
        assert_eq!(o.active, Some(o.projects[0].project.id));
        assert!(!o.running);
    }

    #[test]
    fn hello_is_remembered_and_long_press_asks_for_the_window() {
        let mut c = controller();
        c.on_line(r#"{"evt":"hello","fw":"0.4.0","proto":2}"#, NOW, 0).unwrap();
        assert_eq!(c.overview(NOW).unwrap().device.as_deref(), Some("Firmware 0.4.0, Protokoll 2"));
        c.on_line(r#"{"evt":"knob","press":"long"}"#, NOW, 0).unwrap();
        assert!(c.take_open_window());
        assert!(!c.take_open_window());
    }
}
