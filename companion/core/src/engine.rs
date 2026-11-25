//! What the knob and keys do, and what the device shows (docs/FIRMWARE.md,
//! sections 7 and 8). Pure: gets events, the time and a snapshot of the data,
//! returns effects for the app to carry out and the next `state` line.

use std::collections::HashMap;

use serde_json::{Value, json};

use crate::protocol::{Event, Key, Press};
use crate::store::Project;
use crate::time::{clock, hours};

pub const MODELS: [&str; 4] = ["Haiku 5.5", "Sonnet 5.5", "Opus 5.5", "Fable 5.2"];
/// Back from the project list when the knob rests this long.
pub const PREVIEW_TIMEOUT_MS: u64 = 3000;

const STOPPED_COLOR: &str = "#eab308";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Main,
    Preview,
    Mode,
}

/// What the app has to do after an event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    /// Start the timer of this project (stops any other).
    Start(i64),
    Stop,
    /// Make this project active and start its timer.
    Switch(i64),
    SetModel(usize),
    Beep(&'static str),
    OpenWindow,
    /// A project key (1 to 6) was pressed in the main view.
    Button(u8),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Totals {
    pub today: i64,
    pub week: i64,
}

/// The data the engine looks at, built fresh by the app for each call.
pub struct Snapshot<'a> {
    pub projects: &'a [Project],
    pub active: Option<i64>,
    /// Start of the running entry, if the active project's timer runs.
    pub running_since: Option<i64>,
    pub totals: &'a HashMap<i64, Totals>,
    pub model: usize,
    /// unix seconds
    pub now: i64,
    /// LEDs of the six project keys, already worked out by the controller.
    pub slot_leds: &'a [Value],
}

impl Snapshot<'_> {
    fn active_index(&self) -> Option<usize> {
        let id = self.active?;
        self.projects.iter().position(|p| p.id == id)
    }

    fn totals(&self, id: i64) -> Totals {
        self.totals.get(&id).copied().unwrap_or_default()
    }
}

pub struct Engine {
    view: View,
    sel: usize,
    last_turn_ms: u64,
    model_sel: usize,
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}

impl Engine {
    pub fn new() -> Self {
        Self { view: View::Main, sel: 0, last_turn_ms: 0, model_sel: 0 }
    }

    pub fn view(&self) -> View {
        self.view
    }

    pub fn handle(&mut self, event: &Event, snap: &Snapshot, now_ms: u64) -> Vec<Effect> {
        let n = snap.projects.len();
        let mut out = Vec::new();
        match (self.view, event) {
            (_, Event::Hello { .. }) => {}

            // --- main ---
            (View::Main, Event::Knob(d)) if n > 0 => {
                let from = snap.active_index().unwrap_or(0) as i64;
                self.sel = (from + *d as i64).rem_euclid(n as i64) as usize;
                self.view = View::Preview;
                self.last_turn_ms = now_ms;
            }
            (View::Main, Event::KnobPress(Press::Short)) | (View::Main, Event::Key(Key::Pause, Press::Short)) => {
                if let Some(id) = snap.active {
                    out.push(if snap.running_since.is_some() { Effect::Stop } else { Effect::Start(id) });
                    out.push(Effect::Beep("click"));
                }
            }
            (View::Main, Event::KnobPress(Press::Long)) => out.push(Effect::OpenWindow),
            (View::Main, Event::Key(Key::Slot(n), Press::Short)) => out.push(Effect::Button(*n)),
            (View::Main, Event::Key(Key::Slot(_), Press::Long)) => out.push(Effect::OpenWindow),
            (View::Main, Event::Key(Key::Model, Press::Short)) => {
                self.view = View::Mode;
                self.model_sel = snap.model.min(MODELS.len() - 1);
            }

            // --- project list ---
            (View::Preview, Event::Knob(d)) if n > 0 => {
                self.sel = (self.sel as i64 + *d as i64).rem_euclid(n as i64) as usize;
                self.last_turn_ms = now_ms;
            }
            (View::Preview, Event::KnobPress(Press::Short)) => {
                if let Some(p) = snap.projects.get(self.sel)
                    && (Some(p.id) != snap.active || snap.running_since.is_none()) {
                        out.push(Effect::Switch(p.id));
                        out.push(Effect::Beep("click"));
                    }
                self.view = View::Main;
            }
            (View::Preview, Event::KnobPress(Press::Long)) | (View::Preview, Event::Key(Key::Cancel, _)) => {
                self.view = View::Main;
            }

            // --- model ---
            (View::Mode, Event::Knob(d)) => {
                self.model_sel = (self.model_sel as i64 + *d as i64).rem_euclid(MODELS.len() as i64) as usize;
            }
            (View::Mode, Event::KnobPress(Press::Short)) => {
                out.push(Effect::SetModel(self.model_sel));
                out.push(Effect::Beep("click"));
                self.view = View::Main;
            }
            (View::Mode, Event::KnobPress(Press::Long))
            | (View::Mode, Event::Key(Key::Model, _))
            | (View::Mode, Event::Key(Key::Cancel, _)) => self.view = View::Main,

            _ => {}
        }
        out
    }

    pub fn tick(&mut self, now_ms: u64) {
        if self.view == View::Preview && now_ms.saturating_sub(self.last_turn_ms) >= PREVIEW_TIMEOUT_MS {
            self.view = View::Main;
        }
    }

    /// The next `state` line for the device.
    pub fn state(&self, snap: &Snapshot) -> Value {
        let running = snap.running_since.is_some();
        let active = snap.active_index().map(|i| &snap.projects[i]);
        let base = |view: &str| {
            json!({
                "cmd": "state",
                "view": view,
                "ring": match (active, running) {
                    (Some(p), true) => json!({"color": p.color, "mode": "solid"}),
                    (Some(_), false) => json!({"color": STOPPED_COLOR, "mode": "pulse"}),
                    _ => json!({"color": "#000000", "mode": "off"}),
                },
                "fkeys": "on",
                "slots": snap.slot_leds,
            })
        };

        match self.view {
            View::Main => {
                let mut st = base("main");
                let (title, color, today, week) = match active {
                    Some(p) => {
                        let t = snap.totals(p.id);
                        (p.name.as_str(), p.color.as_str(), t.today, t.week)
                    }
                    None => ("Kein Projekt", "#6b7178", 0, 0),
                };
                let session = snap.running_since.map(|s| snap.now - s).unwrap_or(0);
                st["header"] = json!({"title": title, "color": color, "time": clock(today)});
                st["side"] = json!([
                    {"text": "Sitzung", "right": if running { hours(session) } else { "-".into() }},
                    {"text": "Woche", "right": hours(week)},
                    {"text": "Modell", "right": MODELS[snap.model.min(MODELS.len() - 1)]},
                ]);
                // Agents follow with C4; until then the column says so
                st["lines"] = json!([{"text": "Keine Agents verbunden", "style": "muted", "color": "#3a4048"}]);
                st["footer"] = json!(if active.is_none() {
                    "Drehen: Projekt waehlen"
                } else if running {
                    ""
                } else {
                    "Timer gestoppt - Druecken: starten"
                });
                st
            }
            View::Preview => {
                let mut st = base("preview");
                let n = snap.projects.len();
                let shown = &snap.projects[self.sel.min(n.saturating_sub(1))];
                let t = snap.totals(shown.id);
                let is_running = |p: &Project| running && Some(p.id) == snap.active;
                st["header"] = json!({"title": shown.name, "color": shown.color, "time": clock(t.today)});
                st["side"] = json!([
                    {"text": "heute", "right": hours(t.today)},
                    {"text": "Woche", "right": hours(t.week)},
                    {"text": "Status", "right": if is_running(shown) { "laeuft" } else { "gestoppt" }},
                ]);
                // Four rows at a time, scrolled so the selection stays visible
                let first = self.sel.saturating_sub(3).min(n.saturating_sub(4));
                let rows: Vec<Value> = snap.projects[first..(first + 4).min(n)]
                    .iter()
                    .enumerate()
                    .map(|(i, p)| {
                        json!({
                            "text": p.name,
                            "right": hours(snap.totals(p.id).today),
                            "color": p.color,
                            "note": if is_running(p) { "laeuft" } else { "" },
                            "style": if first + i == self.sel { "active" } else { "normal" },
                        })
                    })
                    .collect();
                st["lines"] = Value::Array(rows);
                st["footer"] = json!(match active {
                    Some(p) if running => format!("{} laeuft weiter - Druecken: wechseln", p.name),
                    _ => "Druecken: starten".to_string(),
                });
                st
            }
            View::Mode => {
                let mut st = base("mode");
                st["header"] = json!({"title": "Modell waehlen", "color": "#3b82f6"});
                st["lines"] = Value::Array(
                    MODELS
                        .iter()
                        .enumerate()
                        .map(|(i, m)| json!({"text": m, "style": if i == self.model_sel { "active" } else { "normal" }}))
                        .collect(),
                );
                st["footer"] = json!("Rad: waehlen - Druecken: uebernehmen - Modell: abbrechen");
                st
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn projects() -> Vec<Project> {
        ["Kliqtape Branding", "Libsignal", "SQL Datenbank", "Hetzner Server", "Fuenftes"]
            .iter()
            .enumerate()
            .map(|(i, n)| Project { id: i as i64 + 1, name: n.to_string(), color: "#22c55e".into() })
            .collect()
    }

    struct Fixture {
        projects: Vec<Project>,
        totals: HashMap<i64, Totals>,
        active: Option<i64>,
        running_since: Option<i64>,
    }

    impl Fixture {
        fn new() -> Self {
            let mut totals = HashMap::new();
            totals.insert(1, Totals { today: 6127, week: 67_200 });
            Self { projects: projects(), totals, active: Some(1), running_since: Some(1000) }
        }
        fn snap(&self) -> Snapshot<'_> {
            Snapshot {
                projects: &self.projects,
                active: self.active,
                running_since: self.running_since,
                totals: &self.totals,
                model: 2,
                now: 1600,
                slot_leds: &[],
            }
        }
    }

    #[test]
    fn short_press_stops_and_starts_the_timer() {
        let mut f = Fixture::new();
        let mut e = Engine::new();
        assert_eq!(e.handle(&Event::KnobPress(Press::Short), &f.snap(), 0), [Effect::Stop, Effect::Beep("click")]);
        f.running_since = None;
        assert_eq!(e.handle(&Event::KnobPress(Press::Short), &f.snap(), 0), [Effect::Start(1), Effect::Beep("click")]);
        // the pause key does the same
        assert_eq!(e.handle(&Event::Key(Key::Pause, Press::Short), &f.snap(), 0)[0], Effect::Start(1));
    }

    #[test]
    fn turning_opens_the_list_and_press_switches() {
        let f = Fixture::new();
        let mut e = Engine::new();
        assert!(e.handle(&Event::Knob(1), &f.snap(), 100).is_empty());
        assert_eq!(e.view(), View::Preview);
        e.handle(&Event::Knob(1), &f.snap(), 200);
        assert_eq!(e.handle(&Event::KnobPress(Press::Short), &f.snap(), 300), [Effect::Switch(3), Effect::Beep("click")]);
        assert_eq!(e.view(), View::Main);
    }

    #[test]
    fn list_wraps_and_times_out() {
        let f = Fixture::new();
        let mut e = Engine::new();
        e.handle(&Event::Knob(-1), &f.snap(), 1000);
        let st = e.state(&f.snap());
        assert_eq!(st["header"]["title"], "Fuenftes");
        e.tick(3999);
        assert_eq!(e.view(), View::Preview);
        e.tick(4000);
        assert_eq!(e.view(), View::Main);
    }

    #[test]
    fn pressing_on_the_running_project_changes_nothing() {
        let f = Fixture::new();
        let mut e = Engine::new();
        e.handle(&Event::Knob(1), &f.snap(), 0);
        e.handle(&Event::Knob(-1), &f.snap(), 0);
        assert!(e.handle(&Event::KnobPress(Press::Short), &f.snap(), 0).is_empty());
    }

    #[test]
    fn long_press_and_cancel_leave_the_list() {
        let f = Fixture::new();
        let mut e = Engine::new();
        e.handle(&Event::Knob(1), &f.snap(), 0);
        assert!(e.handle(&Event::KnobPress(Press::Long), &f.snap(), 0).is_empty());
        assert_eq!(e.view(), View::Main);
        e.handle(&Event::Knob(1), &f.snap(), 0);
        e.handle(&Event::Key(Key::Cancel, Press::Short), &f.snap(), 0);
        assert_eq!(e.view(), View::Main);
        // long press in main opens the app window
        assert_eq!(e.handle(&Event::KnobPress(Press::Long), &f.snap(), 0), [Effect::OpenWindow]);
    }

    #[test]
    fn model_selection() {
        let f = Fixture::new();
        let mut e = Engine::new();
        e.handle(&Event::Key(Key::Model, Press::Short), &f.snap(), 0);
        assert_eq!(e.view(), View::Mode);
        e.handle(&Event::Knob(1), &f.snap(), 0);
        assert_eq!(e.state(&f.snap())["lines"][3]["style"], "active");
        assert_eq!(e.handle(&Event::KnobPress(Press::Short), &f.snap(), 0)[0], Effect::SetModel(3));
        // pressing the model key again cancels
        e.handle(&Event::Key(Key::Model, Press::Short), &f.snap(), 0);
        e.handle(&Event::Key(Key::Model, Press::Short), &f.snap(), 0);
        assert_eq!(e.view(), View::Main);
    }

    #[test]
    fn main_state_shows_project_and_times() {
        let f = Fixture::new();
        let st = Engine::new().state(&f.snap());
        assert_eq!(st["view"], "main");
        assert_eq!(st["header"]["title"], "Kliqtape Branding");
        assert_eq!(st["header"]["time"], "1:42:07");
        assert_eq!(st["side"][0]["right"], "0:10h"); // session 600 s
        assert_eq!(st["side"][1]["right"], "18:40h");
        assert_eq!(st["side"][2]["right"], "Opus 5.5");
        assert_eq!(st["ring"]["mode"], "solid");
        assert!(st.to_string().len() < 2048, "state must fit the device's line buffer");
    }

    #[test]
    fn stopped_timer_pulses_yellow() {
        let mut f = Fixture::new();
        f.running_since = None;
        let st = Engine::new().state(&f.snap());
        assert_eq!(st["ring"], json!({"color": STOPPED_COLOR, "mode": "pulse"}));
        assert_eq!(st["footer"], "Timer gestoppt - Druecken: starten");
    }

    #[test]
    fn list_scrolls_with_more_than_four_projects() {
        let f = Fixture::new();
        let mut e = Engine::new();
        e.handle(&Event::Knob(4), &f.snap(), 0); // from project 1 to 5
        let st = e.state(&f.snap());
        let lines = st["lines"].as_array().unwrap();
        assert_eq!(lines.len(), 4);
        assert_eq!(lines[3]["text"], "Fuenftes");
        assert_eq!(lines[3]["style"], "active");
    }

    #[test]
    fn project_keys_only_act_in_the_main_view() {
        let f = Fixture::new();
        let mut e = Engine::new();
        assert_eq!(e.handle(&Event::Key(Key::Slot(3), Press::Short), &f.snap(), 0), [Effect::Button(3)]);
        assert_eq!(e.handle(&Event::Key(Key::Slot(3), Press::Long), &f.snap(), 0), [Effect::OpenWindow]);
        e.handle(&Event::Knob(1), &f.snap(), 0);
        assert!(e.handle(&Event::Key(Key::Slot(3), Press::Short), &f.snap(), 0).is_empty());
    }

    #[test]
    fn without_projects_nothing_breaks() {
        let f = Fixture { projects: vec![], totals: HashMap::new(), active: None, running_since: None };
        let mut e = Engine::new();
        assert!(e.handle(&Event::Knob(1), &f.snap(), 0).is_empty());
        assert!(e.handle(&Event::KnobPress(Press::Short), &f.snap(), 0).is_empty());
        assert_eq!(e.state(&f.snap())["header"]["title"], "Kein Projekt");
    }
}
