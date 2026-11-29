//! Glue between engine and store: turns device lines into effects, carries
//! them out against the database and builds the next `state` line. The app
//! only moves bytes, runs processes and calls these methods; everything here
//! is testable with an in-memory database.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::buttons::{self, Button, Light, Preset};
use crate::engine::{Effect, Engine, MODELS, Snapshot, Totals};
use crate::protocol::{Event, parse_event};
use crate::store::{Entry, Error, Project, Store};
use crate::time::{day_start, week_start};

const KEY_ACTIVE: &str = "active_project";
const KEY_MODEL: &str = "model";
const KEY_DEVICE: &str = "device";

/// A wall-clock jump this big between two ticks means the Mac slept (the
/// app ticks every second).
pub const SLEEP_GAP: i64 = 60;

/// What the window and the menu bar show.
#[derive(Debug, Clone, Serialize)]
pub struct Overview {
    pub projects: Vec<ProjectRow>,
    pub active: Option<i64>,
    pub running: bool,
    pub session: i64,
    pub model: String,
    pub device: Option<String>,
    /// The timer stopped because the Mac slept; the window asks what to do.
    pub slept: Option<SleepPause>,
}

/// The Mac slept while a timer ran. The entry ended when it fell asleep.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct SleepPause {
    #[serde(skip)]
    pub entry_id: i64,
    pub project_id: i64,
    /// fell asleep
    pub from: i64,
    /// woke up
    pub to: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProjectRow {
    #[serde(flatten)]
    pub project: Project,
    pub today: i64,
    pub week: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProjectDetail {
    #[serde(flatten)]
    pub project: Project,
    pub folders: Vec<String>,
    pub buttons: Vec<Button>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Calendar {
    /// Archived projects included, so old entries keep name and colour.
    pub projects: Vec<Project>,
    pub entries: Vec<Entry>,
}

/// Device settings from the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceSettings {
    /// Display backlight, percent
    pub display: u8,
    /// LEDs, percent of the firmware cap (100 % here is 70 % of full power)
    pub leds: u8,
    pub sound: bool,
}

impl Default for DeviceSettings {
    fn default() -> Self {
        Self { display: 60, leds: 100, sound: true }
    }
}

/// A project key was pressed; the app runs it and reports back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionRequest {
    pub project_id: i64,
    pub button: Button,
    pub folder: Option<String>,
}

pub struct Controller {
    store: Store,
    engine: Engine,
    active: Option<i64>,
    model: usize,
    device: Option<String>,
    device_settings: DeviceSettings,
    open_window: bool,
    lights: HashMap<(i64, u8), Light>,
    actions: Vec<ActionRequest>,
    device_lines: Vec<String>,
    slept: Option<SleepPause>,
}

impl Controller {
    pub fn new(store: Store) -> Result<Self, Error> {
        let fresh = store.seed_examples_if_empty()?;
        if fresh {
            // Examples already got their buttons; nothing to migrate
            store.set_setting("migrated_buttons", "1")?;
        }
        store.migrate_default_buttons()?;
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
        let device_settings =
            store.setting(KEY_DEVICE)?.and_then(|v| serde_json::from_str(&v).ok()).unwrap_or_default();
        Ok(Self {
            store,
            engine: Engine::new(),
            active,
            model,
            device: None,
            device_settings,
            open_window: false,
            lights: HashMap::new(),
            actions: Vec::new(),
            device_lines: Vec::new(),
            slept: None,
        })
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

    fn slot_leds(&self, projects: &[Project], now_ms: u64) -> Result<Vec<Value>, Error> {
        let Some(project) = projects.iter().find(|p| Some(p.id) == self.active) else {
            return Ok(vec![]);
        };
        let buttons = self.store.buttons(project.id)?;
        Ok((1..=6u8)
            .map(|slot| {
                let light = buttons
                    .iter()
                    .any(|b| b.slot == slot)
                    .then(|| self.lights.get(&(project.id, slot)).copied().unwrap_or(Light::Idle));
                buttons::led(light, &project.color, now_ms)
            })
            .collect())
    }

    /// Handles one line from the device.
    pub fn on_line(&mut self, line: &str, now: i64, now_ms: u64) -> Result<(), Error> {
        let Some(event) = parse_event(line) else { return Ok(()) };
        if let Event::Hello { firmware, protocol } = &event {
            self.device = Some(format!("Firmware {firmware}, Protokoll {protocol}"));
            // A fresh device knows nothing about brightness and sound
            self.queue_device_settings();
        }
        let projects = self.store.projects()?;
        let totals = self.totals(&projects, now)?;
        let running_since = self.running_since()?;
        let effects = {
            let snap = Snapshot {
                projects: &projects,
                active: self.active,
                running_since,
                totals: &totals,
                model: self.model,
                now,
                slot_leds: &[],
            };
            self.engine.handle(&event, &snap, now_ms)
        };
        for effect in effects {
            if matches!(effect, Effect::Start(_) | Effect::Stop | Effect::Switch(_)) {
                self.slept = None;
            }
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
                Effect::Beep(pattern) => self.device_lines.push(json!({"cmd": "beep", "pattern": pattern}).to_string()),
                Effect::OpenWindow => self.open_window = true,
                Effect::Button(slot) => self.press_button(slot, now_ms)?,
            }
        }
        Ok(())
    }

    fn press_button(&mut self, slot: u8, now_ms: u64) -> Result<(), Error> {
        let Some(project_id) = self.active else { return Ok(()) };
        let Some(button) = self.store.button(project_id, slot)? else { return Ok(()) };
        let folder = self.store.folders(project_id)?.into_iter().next();
        if button.needs_folder() && folder.is_none() {
            // Nothing to run in: show it as failed instead of guessing a folder
            self.lights.insert((project_id, slot), Light::Failed { until_ms: now_ms + buttons::RESULT_MS });
            return Ok(());
        }
        self.actions.push(ActionRequest { project_id, button, folder });
        Ok(())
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

    /// Call once per tick with the wall clock of the previous tick. A big
    /// jump means the Mac slept: the running entry ends where the sleep
    /// began, so a closed lid never counts as work.
    pub fn check_sleep(&mut self, last_tick: i64, now: i64) -> Result<bool, Error> {
        if now - last_tick < SLEEP_GAP {
            return Ok(false);
        }
        let Some((entry_id, project_id)) = self.store.running_entry()? else { return Ok(false) };
        self.store.stop_entry(last_tick)?;
        self.slept = Some(SleepPause { entry_id, project_id, from: last_tick, to: now });
        Ok(true)
    }

    /// After a sleep: `keep` counts the sleep as work after all (e.g. a
    /// meeting with the lid closed), otherwise a new entry starts now.
    pub fn resume_after_sleep(&mut self, keep: bool, now: i64) -> Result<(), Error> {
        let Some(pause) = self.slept.take() else { return Ok(()) };
        self.set_active(pause.project_id)?;
        if keep {
            self.store.reopen_entry(pause.entry_id, now)
        } else {
            self.store.start_entry(pause.project_id, now)
        }
    }

    /// Leave the timer stopped and hide the question.
    pub fn dismiss_sleep(&mut self) {
        self.slept = None;
    }

    pub fn state_line(&self, now: i64, now_ms: u64) -> Result<String, Error> {
        let projects = self.store.projects()?;
        let totals = self.totals(&projects, now)?;
        let slot_leds = self.slot_leds(&projects, now_ms)?;
        let snap = Snapshot {
            projects: &projects,
            active: self.active,
            running_since: self.running_since()?,
            totals: &totals,
            model: self.model,
            now,
            slot_leds: &slot_leds,
        };
        let mut st = self.engine.state(&snap);
        if self.slept.is_some() && st["view"] == "main" {
            st["footer"] = json!("Ruhezustand: gestoppt - Druecken: weiter");
        }
        Ok(st.to_string())
    }

    /// Lines for the device besides `state` (beeps, brightness, sound).
    pub fn take_device_lines(&mut self) -> Vec<String> {
        std::mem::take(&mut self.device_lines)
    }

    /// Key presses the app has to carry out.
    pub fn take_actions(&mut self) -> Vec<ActionRequest> {
        std::mem::take(&mut self.actions)
    }

    /// The app reports what a key's action is doing.
    pub fn set_light(&mut self, project_id: i64, slot: u8, light: Light) {
        self.lights.insert((project_id, slot), light);
    }

    /// Status keys of all projects, for the app to check periodically.
    pub fn status_buttons(&self) -> Result<Vec<ActionRequest>, Error> {
        let mut out = Vec::new();
        for p in self.store.projects()? {
            let folder = self.store.folders(p.id)?.into_iter().next();
            for button in self.store.buttons(p.id)? {
                if matches!(button.action, buttons::Action::Status { .. }) && folder.is_some() {
                    out.push(ActionRequest { project_id: p.id, button, folder: folder.clone() });
                }
            }
        }
        Ok(out)
    }

    /// True once after a long press asked for the window.
    pub fn take_open_window(&mut self) -> bool {
        std::mem::take(&mut self.open_window)
    }

    pub fn device_lost(&mut self) {
        self.device = None;
    }

    fn queue_device_settings(&mut self) {
        let s = self.device_settings;
        self.device_lines.push(json!({"cmd": "brightness", "display": s.display, "leds": s.leds}).to_string());
        self.device_lines.push(json!({"cmd": "sound", "on": s.sound}).to_string());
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
            slept: self.slept,
        })
    }

    pub fn start(&mut self, id: i64, now: i64) -> Result<(), Error> {
        self.slept = None;
        self.set_active(id)?;
        self.store.start_entry(id, now)
    }

    pub fn stop(&mut self, now: i64) -> Result<(), Error> {
        self.slept = None;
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
        let name = name.trim();
        if name.is_empty() {
            return Err(Error::Invalid("Der Name darf nicht leer sein.".into()));
        }
        self.store.update_project(id, name, color)
    }

    pub fn archived_projects(&self) -> Result<Vec<Project>, Error> {
        self.store.archived_projects()
    }

    pub fn restore_project(&mut self, id: i64) -> Result<(), Error> {
        self.store.restore_project(id)?;
        if self.active.is_none() {
            self.set_active(id)?;
        }
        Ok(())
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

    pub fn project_detail(&self, id: i64) -> Result<ProjectDetail, Error> {
        let project = self
            .store
            .all_projects()?
            .into_iter()
            .find(|p| p.id == id)
            .ok_or_else(|| Error::Invalid("Das Projekt gibt es nicht mehr.".into()))?;
        Ok(ProjectDetail { folders: self.store.folders(id)?, buttons: self.store.buttons(id)?, project })
    }

    pub fn add_folder(&mut self, project_id: i64, path: &str) -> Result<(), Error> {
        self.store.add_folder(project_id, path)
    }

    pub fn remove_folder(&mut self, project_id: i64, path: &str) -> Result<(), Error> {
        self.store.remove_folder(project_id, path)
    }

    pub fn set_button(&mut self, project_id: i64, button: &Button) -> Result<(), Error> {
        self.lights.remove(&(project_id, button.slot));
        self.store.set_button(project_id, button)
    }

    pub fn clear_button(&mut self, project_id: i64, slot: u8) -> Result<(), Error> {
        self.lights.remove(&(project_id, slot));
        self.store.clear_button(project_id, slot)
    }

    pub fn presets(&self) -> Vec<Preset> {
        buttons::presets()
    }

    pub fn calendar(&self, from: i64, to: i64, now: i64) -> Result<Calendar, Error> {
        Ok(Calendar { projects: self.store.all_projects()?, entries: self.store.entries(from, to, now)? })
    }

    pub fn add_entry(&mut self, project_id: i64, start: i64, end: i64, now: i64) -> Result<i64, Error> {
        self.store.add_entry(project_id, start, end, now)
    }

    pub fn update_entry(&mut self, id: i64, project_id: i64, start: i64, end: i64, now: i64) -> Result<(), Error> {
        self.store.update_entry(id, project_id, start, end, now)
    }

    pub fn delete_entry(&mut self, id: i64) -> Result<(), Error> {
        self.store.delete_entry(id)
    }

    pub fn device_settings(&self) -> DeviceSettings {
        self.device_settings
    }

    pub fn set_device_settings(&mut self, s: DeviceSettings) -> Result<(), Error> {
        let s = DeviceSettings { display: s.display.min(100), leds: s.leds.min(100), sound: s.sound };
        self.device_settings = s;
        self.store.set_setting(KEY_DEVICE, &serde_json::to_string(&s).expect("settings serialize"))?;
        self.queue_device_settings();
        Ok(())
    }

    pub fn models(&self) -> Vec<&'static str> {
        MODELS.to_vec()
    }

    pub fn set_model(&mut self, index: usize) -> Result<(), Error> {
        if index >= MODELS.len() {
            return Err(Error::Invalid("Dieses Modell gibt es nicht.".into()));
        }
        self.model = index;
        self.store.set_setting(KEY_MODEL, &index.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::buttons::Action;

    const NOW: i64 = 1_795_624_200; // Wed 2026-11-25 17:30 CET

    fn controller() -> Controller {
        Controller::new(Store::open_in_memory().unwrap()).unwrap()
    }

    fn state(c: &Controller, now: i64, now_ms: u64) -> Value {
        serde_json::from_str(&c.state_line(now, now_ms).unwrap()).unwrap()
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
        c.on_line(r#"{"evt":"knob","press":"short"}"#, NOW, 0).unwrap();
        assert_eq!(c.take_device_lines(), [r#"{"cmd":"beep","pattern":"click"}"#]);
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
        assert_eq!(state(&c, NOW + 100, 52_000)["header"]["title"], "Libsignal");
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
    fn hello_sends_settings_and_long_press_asks_for_the_window() {
        let mut c = controller();
        c.set_device_settings(DeviceSettings { display: 40, leds: 50, sound: false }).unwrap();
        c.take_device_lines();
        c.on_line(r#"{"evt":"hello","fw":"0.4.0","proto":2}"#, NOW, 0).unwrap();
        assert_eq!(c.overview(NOW).unwrap().device.as_deref(), Some("Firmware 0.4.0, Protokoll 2"));
        assert_eq!(
            c.take_device_lines(),
            [r#"{"cmd":"brightness","display":40,"leds":50}"#, r#"{"cmd":"sound","on":false}"#]
        );
        c.on_line(r#"{"evt":"knob","press":"long"}"#, NOW, 0).unwrap();
        assert!(c.take_open_window());
        assert!(!c.take_open_window());
    }

    #[test]
    fn project_key_without_folder_fails_visibly() {
        let mut c = controller();
        c.on_line(r#"{"evt":"key","key":"slot","n":1,"press":"short"}"#, NOW, 1000).unwrap();
        assert!(c.take_actions().is_empty());
        let leds = &state(&c, NOW, 2000)["slots"];
        assert_eq!(leds[0]["mode"], "blink"); // failed: red
        assert_eq!(leds[1]["mode"], "dim"); // assigned, idle
        assert_eq!(leds[2]["mode"], "off"); // not assigned
        assert_eq!(state(&c, NOW, 20_000)["slots"][0]["mode"], "dim");
    }

    #[test]
    fn project_key_with_folder_asks_the_app_to_run_it() {
        let mut c = controller();
        let id = c.overview(NOW).unwrap().active.unwrap();
        c.add_folder(id, "/Users/x/Developer/kliqtape").unwrap();
        c.on_line(r#"{"evt":"key","key":"slot","n":1,"press":"short"}"#, NOW, 0).unwrap();
        let actions = c.take_actions();
        assert_eq!(actions.len(), 1);
        assert_eq!(actions[0].folder.as_deref(), Some("/Users/x/Developer/kliqtape"));
        assert_eq!(actions[0].button.label, "VS Code");
        c.set_light(id, 1, Light::Running);
        assert_eq!(state(&c, NOW, 0)["slots"][0]["mode"], "pulse");
        // empty key: nothing happens
        c.on_line(r#"{"evt":"key","key":"slot","n":4,"press":"short"}"#, NOW, 0).unwrap();
        assert!(c.take_actions().is_empty());
    }

    #[test]
    fn status_buttons_need_a_folder() {
        let mut c = controller();
        let id = c.overview(NOW).unwrap().active.unwrap();
        let ci = Button { slot: 5, label: "CI".into(), action: Action::Status { command: "gh pr checks".into(), every: 60 } };
        c.set_button(id, &ci).unwrap();
        assert!(c.status_buttons().unwrap().is_empty());
        c.add_folder(id, "/tmp/x").unwrap();
        assert_eq!(c.status_buttons().unwrap()[0].button, ci);
    }

    #[test]
    fn calendar_includes_archived_projects() {
        let mut c = controller();
        let id = c.overview(NOW).unwrap().projects[0].project.id;
        c.add_entry(id, NOW - 7200, NOW - 3600, NOW).unwrap();
        c.archive_project(id, NOW).unwrap();
        let cal = c.calendar(NOW - 86_400, NOW, NOW).unwrap();
        assert_eq!(cal.entries.len(), 1);
        assert!(cal.projects.iter().any(|p| p.id == id));
    }

    #[test]
    fn model_from_the_window() {
        let mut c = controller();
        c.set_model(0).unwrap();
        assert_eq!(c.overview(NOW).unwrap().model, "Haiku 5.5");
        assert!(c.set_model(9).is_err());
    }

    #[test]
    fn sleep_stops_the_timer_where_the_mac_fell_asleep() {
        let mut c = controller();
        let id = c.overview(NOW).unwrap().projects[0].project.id;
        c.start(id, NOW).unwrap();
        assert!(!c.check_sleep(NOW + 600, NOW + 601).unwrap()); // normal tick
        // Lid closed at +10 min, opened an hour later
        assert!(c.check_sleep(NOW + 601, NOW + 4200).unwrap());
        let o = c.overview(NOW + 4200).unwrap();
        assert!(!o.running);
        assert_eq!(o.projects[0].today, 601);
        assert_eq!(o.slept.unwrap().from, NOW + 601);
        assert_eq!(state(&c, NOW + 4200, 0)["footer"], "Ruhezustand: gestoppt - Druecken: weiter");

        // Not work: a new entry starts, the hour stays out
        c.resume_after_sleep(false, NOW + 4300).unwrap();
        let o = c.overview(NOW + 4400).unwrap();
        assert!(o.running && o.slept.is_none());
        assert_eq!(o.projects[0].today, 601 + 100);
    }

    #[test]
    fn sleep_can_count_after_all() {
        let mut c = controller();
        let id = c.overview(NOW).unwrap().projects[0].project.id;
        c.start(id, NOW).unwrap();
        c.check_sleep(NOW + 600, NOW + 4200).unwrap();
        c.resume_after_sleep(true, NOW + 4300).unwrap();
        let o = c.overview(NOW + 4300).unwrap();
        assert!(o.running);
        assert_eq!(o.projects[0].today, 4300);
    }

    #[test]
    fn sleep_without_a_timer_changes_nothing() {
        let mut c = controller();
        assert!(!c.check_sleep(NOW, NOW + 4000).unwrap());
        assert!(c.overview(NOW).unwrap().slept.is_none());
    }

    #[test]
    fn rename_needs_a_name_and_archive_can_be_undone() {
        let mut c = controller();
        let id = c.overview(NOW).unwrap().projects[0].project.id;
        assert!(c.update_project(id, "  ", "#22c55e").is_err());
        c.update_project(id, " Neu ", "#22c55e").unwrap();
        assert_eq!(c.overview(NOW).unwrap().projects[0].project.name, "Neu");
        c.archive_project(id, NOW).unwrap();
        assert_eq!(c.archived_projects().unwrap().len(), 1);
        c.restore_project(id).unwrap();
        assert!(c.archived_projects().unwrap().is_empty());
    }
}
