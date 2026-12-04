//! What the knob and keys do, and what the device shows (docs/FIRMWARE.md,
//! sections 7 and 8). Pure: gets events, the time and a snapshot of the data,
//! returns effects for the app to carry out and the next `state` line.

use std::collections::HashMap;

use serde_json::{Value, json};

use crate::assist::{AgentState, AssistAction, agent_label, ascii};
use crate::colors::Colors;
use crate::protocol::{Event, Key, Press};
use crate::store::{AGENTS, Agent, Project, SLOTS};
use crate::time::{clock, hours};

/// A1..A3 are Claude Code sessions, A4 is the reviewer: a second model
/// (Gemini in Antigravity) checks what Claude wrote before it reaches main.
pub const REVIEWER: u8 = AGENTS;
/// Back from the project list when the knob rests this long.
pub const PREVIEW_TIMEOUT_MS: u64 = 3000;

const STOPPED_COLOR: &str = "#eab308";
/// Turquoise, like the Freigabe in the footer (the firmware's colour there)
const RELEASE_COLOR: &str = "#14b8a6";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Main,
    Preview,
    /// Long press on a project key: add a window or end the project
    Close,
    /// Long press on Bestätigen: open a Freigabe-Fenster (SSH for 15 or 30
    /// minutes, docs/COMPANION.md) or close it
    Release,
}

/// Choices in the close view, in this order on the display.
pub const CLOSE_CHOICES: [&str; 4] =
    ["Vorderes Fenster dazu", "Projekt beenden", "Beenden + Programme zu", "Abbrechen"];

/// Choices in the Freigabe view: label, minutes, targets of `freigabe`.
/// Opening always needs a YubiKey touch on the Mac, so a key press on the
/// device alone opens nothing.
pub const RELEASE_CHOICES: [(&str, u8, &str); 4] = [
    ("15 min GitHub", 15, "github"),
    ("30 min GitHub", 30, "github"),
    ("15 min GitHub + Pi", 15, "github pi"),
    ("30 min GitHub + Pi", 30, "github pi"),
];

/// What the app has to do after an event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    /// Start the timer of this project (stops any other).
    Start(i64),
    Stop,
    /// Make this project active and start its timer.
    Switch(i64),
    Beep(&'static str),
    OpenWindow,
    /// Long press on a free project key: the frontmost window becomes a new
    /// project on this key.
    NewProject(u8),
    /// Add the frontmost window to this project.
    AddWindow(i64),
    /// Stop its timer, free its key, forget its windows and agents; with
    /// `close` also close those windows.
    EndProject { id: i64, close: bool },
    /// Long press on an agent key with a window: let go of it.
    ClearAgent(u8),
    /// Model key: a new Claude chat in the active project's window (a new
    /// window in its folder when none is open).
    NewWindow,
    /// Long press on the model key: a new empty VS Code window in the
    /// default profile, for something outside the projects.
    EmptyWindow,
    /// Agent key: bring its VS Code window to the front.
    FocusAgent(u8),
    /// Long press on an agent key: give it the frontmost VS Code window.
    AssignAgent(u8),
    /// Bring all agent windows of this project to the front.
    FocusProject(i64),
    /// Short press on the free reviewer key: a new Gemini chat in the
    /// project's window that checks the branch (docs/COMPANION.md).
    Review,
    /// Bestätigen or Abbrechen while Claude Code asks for permission.
    Answer(bool),
    /// Bestätigen, Abbrechen (short and long) with nothing asked: in the
    /// VS Code window in front.
    Assist(AssistAction),
    /// Open a Freigabe-Fenster: `freigabe <minutes>m <targets>`
    OpenRelease { minutes: u8, targets: &'static str },
    /// Close every Freigabe now: `freigabe zu`
    CloseRelease,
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
    /// unix seconds
    pub now: i64,
    /// Project per key P1..P6
    pub slots: &'a [Option<i64>; SLOTS as usize],
    /// VS Code window per key A1..A4 of the active project
    pub agents: &'a [Option<Agent>; AGENTS as usize],
    pub colors: &'a Colors,
    /// Short feedback for the footer, e.g. after assigning an agent
    pub notice: Option<&'a str>,
    /// What Claude Code does in the sessions of A1..A4
    pub states: [Option<AgentState>; AGENTS as usize],
    /// A permission request waits for Bestätigen or Abbrechen
    pub asking: bool,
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
    /// Project the close view is about, and the highlighted choice
    close_id: i64,
    close_sel: usize,
    release_sel: usize,
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}

impl Engine {
    pub fn new() -> Self {
        Self { view: View::Main, sel: 0, last_turn_ms: 0, close_id: 0, close_sel: 0, release_sel: 0 }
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
            (View::Main, Event::Key(Key::Confirm, Press::Short)) if snap.asking => out.push(Effect::Answer(true)),
            (View::Main, Event::Key(Key::Cancel, Press::Short)) if snap.asking => out.push(Effect::Answer(false)),
            (View::Main, Event::Key(Key::Confirm, Press::Short)) => out.push(Effect::Assist(AssistAction::Accept)),
            (View::Main, Event::Key(Key::Cancel, Press::Short)) => out.push(Effect::Assist(AssistAction::Reject)),
            (View::Main, Event::Key(Key::Cancel, Press::Long)) => out.push(Effect::Assist(AssistAction::Interrupt)),
            (View::Main, Event::Key(Key::Confirm, Press::Long)) => {
                self.view = View::Release;
                self.release_sel = 0;
            }
            (View::Main, Event::Key(Key::Model, Press::Short)) => {
                out.push(Effect::NewWindow);
                out.push(Effect::Beep("click"));
            }
            (View::Main, Event::Key(Key::Model, Press::Long)) => {
                out.push(Effect::EmptyWindow);
                out.push(Effect::Beep("click"));
            }

            // --- project and agent keys, also while the list is open ---
            (View::Main | View::Preview, Event::Key(Key::Slot(n), press)) => {
                self.view = View::Main;
                let project = snap.slots.get(*n as usize - 1).copied().flatten();
                match (project, press) {
                    (Some(id), Press::Short) if Some(id) == snap.active => {
                        out.push(if snap.running_since.is_some() { Effect::Stop } else { Effect::Start(id) });
                        out.push(Effect::Beep("click"));
                        out.push(Effect::FocusProject(id));
                    }
                    (Some(id), Press::Short) => {
                        out.push(Effect::Switch(id));
                        out.push(Effect::Beep("click"));
                        out.push(Effect::FocusProject(id));
                    }
                    (Some(id), Press::Long) => {
                        self.view = View::Close;
                        self.close_id = id;
                        self.close_sel = 0;
                    }
                    (None, Press::Short) => out.push(Effect::Beep("double")),
                    (None, Press::Long) => out.push(Effect::NewProject(*n)),
                }
            }
            (View::Main | View::Preview, Event::Key(Key::Agent(n), press)) => {
                self.view = View::Main;
                let assigned = snap.agents.get(*n as usize - 1).is_some_and(Option::is_some);
                match (assigned, press) {
                    (true, Press::Short) => out.push(Effect::FocusAgent(*n)),
                    (false, Press::Short) if *n == REVIEWER => {
                        out.push(Effect::Review);
                        out.push(Effect::Beep("click"));
                    }
                    (false, Press::Short) => out.push(Effect::Beep("double")),
                    (true, Press::Long) => out.push(Effect::ClearAgent(*n)),
                    (false, Press::Long) => out.push(Effect::AssignAgent(*n)),
                }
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

            // --- end a project ---
            (View::Close, Event::Knob(d)) => {
                self.close_sel = (self.close_sel as i64 + *d as i64).rem_euclid(CLOSE_CHOICES.len() as i64) as usize;
            }
            (View::Close, Event::KnobPress(Press::Short)) | (View::Close, Event::Key(Key::Confirm, Press::Short)) => {
                let id = self.close_id;
                match self.close_sel {
                    0 => out.push(Effect::AddWindow(id)),
                    1 => out.push(Effect::EndProject { id, close: false }),
                    2 => out.push(Effect::EndProject { id, close: true }),
                    _ => {}
                }
                if self.close_sel < 3 {
                    out.push(Effect::Beep("click"));
                }
                self.view = View::Main;
            }
            (View::Close, Event::KnobPress(Press::Long)) | (View::Close, Event::Key(Key::Cancel, _)) => {
                self.view = View::Main;
            }

            // --- Freigabe-Fenster ---
            (View::Release, Event::Knob(d)) => {
                self.release_sel =
                    (self.release_sel as i64 + *d as i64).rem_euclid(RELEASE_CHOICES.len() as i64) as usize;
            }
            (View::Release, Event::KnobPress(Press::Short)) | (View::Release, Event::Key(Key::Confirm, Press::Short)) => {
                let (_, minutes, targets) = RELEASE_CHOICES[self.release_sel];
                out.push(Effect::OpenRelease { minutes, targets });
                out.push(Effect::Beep("click"));
                self.view = View::Main;
            }
            // X closes everything that is open, not just this view
            (View::Release, Event::Key(Key::Cancel, Press::Short)) => {
                out.push(Effect::CloseRelease);
                out.push(Effect::Beep("click"));
                self.view = View::Main;
            }
            // Only back: a long X also comes while pairing (both keys held)
            (View::Release, Event::KnobPress(Press::Long)) | (View::Release, Event::Key(Key::Cancel, Press::Long)) => {
                self.view = View::Main;
            }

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
        let mut st = self.view_state(snap);
        if let Some(text) = snap.notice
            && st["view"] != "mode"
        {
            st["footer"] = json!(text);
            if let Some(o) = st.as_object_mut() {
                o.remove("notice");
            }
        }
        st
    }

    fn view_state(&self, snap: &Snapshot) -> Value {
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
                "fkeys": {
                    "confirm": snap.colors.confirm,
                    "pause": snap.colors.pause,
                    "cancel": snap.colors.cancel,
                    "model": snap.colors.model,
                },
                "slots": slot_leds(snap),
                "agents": agent_leds(snap),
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
                ]);
                st["lines"] = agent_lines(snap);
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
            View::Close => {
                // The list layout the firmware calls "mode"
                let mut st = base("mode");
                let p = snap.projects.iter().find(|p| p.id == self.close_id);
                st["header"] = json!({
                    "title": p.map(|p| p.name.as_str()).unwrap_or("Projekt"),
                    "color": p.map(|p| p.color.as_str()).unwrap_or("#6b7178"),
                });
                st["lines"] = Value::Array(
                    CLOSE_CHOICES
                        .iter()
                        .enumerate()
                        .map(|(i, c)| json!({"text": c, "style": if i == self.close_sel { "active" } else { "normal" }}))
                        .collect(),
                );
                st["footer"] = json!("Rad: waehlen - Druecken: ok - Abbrechen");
                st
            }
            View::Release => {
                let mut st = base("mode");
                st["header"] = json!({"title": "Freigabe SSH", "color": RELEASE_COLOR});
                st["lines"] = Value::Array(
                    RELEASE_CHOICES
                        .iter()
                        .enumerate()
                        .map(|(i, (c, _, _))| {
                            json!({"text": c, "style": if i == self.release_sel { "active" } else { "normal" }})
                        })
                        .collect(),
                );
                st["footer"] = json!("Rad: waehlen - Gruen: Stick beruehren - X: alles zu");
                st
            }
        }
    }
}

/// P1..P6 in their project's colour: bright for the active project (pulsing
/// while its timer is stopped), dimmed for the others, off when free.
fn slot_leds(snap: &Snapshot) -> Value {
    let running = snap.running_since.is_some();
    snap.slots
        .iter()
        .map(|slot| match slot.and_then(|id| snap.projects.iter().find(|p| p.id == id)) {
            Some(p) if Some(p.id) == snap.active => {
                json!({"color": p.color, "mode": if running { "on" } else { "pulse" }})
            }
            Some(p) => json!({"color": p.color, "mode": "dim"}),
            None => json!({"color": "#000000", "mode": "off"}),
        })
        .collect()
}

/// A1..A4 in their colour while they have a window, off without one, like
/// free project keys. States from Claude Code follow with C4.
fn agent_leds(snap: &Snapshot) -> Value {
    snap.agents
        .iter()
        .zip(&snap.colors.agents)
        .zip(&snap.states)
        .map(|((agent, color), state)| match agent {
            Some(_) => json!({"color": color, "mode": AgentState::led_mode(*state)}),
            None => json!({"color": "#000000", "mode": "off"}),
        })
        .collect()
}

/// Right column of the main view: the agents with their windows.
fn agent_lines(snap: &Snapshot) -> Value {
    let rows: Vec<Value> = snap
        .agents
        .iter()
        .zip(&snap.colors.agents)
        .enumerate()
        .filter_map(|(i, (agent, color))| {
            agent.as_ref().map(|a| {
                let label = ascii(&agent_label(&a.title, &a.workspace));
                json!({"text": format!("A{} {label}", i + 1), "style": "normal", "color": color})
            })
        })
        .collect();
    if rows.is_empty() {
        json!([{"text": "Lang auf A1-A4: Fenster", "style": "muted", "color": "#3a4048"},
               {"text": "aus VS Code zuweisen", "style": "muted", "color": "#3a4048"}])
    } else {
        Value::Array(rows)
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
        slots: [Option<i64>; 6],
        agents: [Option<Agent>; 4],
        colors: Colors,
        notice: Option<String>,
        states: [Option<AgentState>; 4],
        asking: bool,
    }

    impl Fixture {
        fn new() -> Self {
            let mut totals = HashMap::new();
            totals.insert(1, Totals { today: 6127, week: 67_200 });
            Self {
                projects: projects(),
                totals,
                active: Some(1),
                running_since: Some(1000),
                slots: [Some(1), Some(2), Some(3), None, None, None],
                agents: [Some(Agent {
                    n: 1,
                    app: "com.microsoft.VSCode".into(),
                    title: "Offene Sicherheitschecks\u{2026} \u{2014} leitstand \u{2014} Visual Studio Code".into(),
                    workspace: "leitstand".into(),
                    assigned_at: 0,
                }), None, None, None],
                colors: Colors::default(),
                notice: None,
                states: [None; 4],
                asking: false,
            }
        }
        fn snap(&self) -> Snapshot<'_> {
            Snapshot {
                projects: &self.projects,
                active: self.active,
                running_since: self.running_since,
                totals: &self.totals,
                now: 1600,
                slots: &self.slots,
                agents: &self.agents,
                colors: &self.colors,
                notice: self.notice.as_deref(),
                states: self.states,
                asking: self.asking,
            }
        }
    }

    #[test]
    fn confirm_and_cancel_answer_claude_or_act_in_vs_code() {
        let mut f = Fixture::new();
        let mut e = Engine::new();
        let key = |k| Event::Key(k, Press::Short);
        assert_eq!(e.handle(&key(Key::Confirm), &f.snap(), 0), [Effect::Assist(AssistAction::Accept)]);
        assert_eq!(e.handle(&key(Key::Cancel), &f.snap(), 0), [Effect::Assist(AssistAction::Reject)]);
        assert_eq!(
            e.handle(&Event::Key(Key::Cancel, Press::Long), &f.snap(), 0),
            [Effect::Assist(AssistAction::Interrupt)]
        );
        f.asking = true;
        assert_eq!(e.handle(&key(Key::Confirm), &f.snap(), 0), [Effect::Answer(true)]);
        assert_eq!(e.handle(&key(Key::Cancel), &f.snap(), 0), [Effect::Answer(false)]);
    }

    #[test]
    fn agent_leds_follow_claude_code() {
        let mut f = Fixture::new();
        let e = Engine::new();
        assert_eq!(e.state(&f.snap())["agents"][0]["mode"], "on");
        f.states[0] = Some(AgentState::NeedsMe);
        assert_eq!(e.state(&f.snap())["agents"][0]["mode"], "pulse");
        f.states[0] = Some(AgentState::Done);
        assert_eq!(e.state(&f.snap())["agents"][0]["mode"], "dim");
        f.states[1] = Some(AgentState::Working);
        assert_eq!(e.state(&f.snap())["agents"][1]["mode"], "off", "no window, no light");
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
    fn model_key_opens_chat_or_empty_window() {
        let f = Fixture::new();
        let mut e = Engine::new();
        // short: a Claude chat in the project, long: an empty window, no list
        assert_eq!(e.handle(&Event::Key(Key::Model, Press::Short), &f.snap(), 0), [Effect::NewWindow, Effect::Beep("click")]);
        assert_eq!(e.handle(&Event::Key(Key::Model, Press::Long), &f.snap(), 0), [Effect::EmptyWindow, Effect::Beep("click")]);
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
        assert_eq!(st["side"].as_array().unwrap().len(), 2, "no model any more");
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
    fn project_keys_switch_toggle_and_open_the_app() {
        let mut f = Fixture::new();
        let mut e = Engine::new();
        // P2 is another project: switch to it, its timer starts, its windows come up
        assert_eq!(
            e.handle(&Event::Key(Key::Slot(2), Press::Short), &f.snap(), 0),
            [Effect::Switch(2), Effect::Beep("click"), Effect::FocusProject(2)]
        );
        // P1 is the active, running project: stop, then start again
        assert_eq!(e.handle(&Event::Key(Key::Slot(1), Press::Short), &f.snap(), 0)[0], Effect::Stop);
        f.running_since = None;
        assert_eq!(e.handle(&Event::Key(Key::Slot(1), Press::Short), &f.snap(), 0)[0], Effect::Start(1));
        // free key: beep, long makes the front window a project
        assert_eq!(e.handle(&Event::Key(Key::Slot(5), Press::Short), &f.snap(), 0), [Effect::Beep("double")]);
        assert_eq!(e.handle(&Event::Key(Key::Slot(5), Press::Long), &f.snap(), 0), [Effect::NewProject(5)]);
        // also while the list is open, which then closes
        e.handle(&Event::Knob(1), &f.snap(), 0);
        assert_eq!(e.handle(&Event::Key(Key::Slot(2), Press::Short), &f.snap(), 0)[0], Effect::Switch(2));
        assert_eq!(e.view(), View::Main);
    }

    #[test]
    fn long_press_on_a_project_offers_window_end_and_close() {
        let f = Fixture::new();
        let mut e = Engine::new();
        assert!(e.handle(&Event::Key(Key::Slot(3), Press::Long), &f.snap(), 0).is_empty());
        let st = e.state(&f.snap());
        assert_eq!((st["view"].as_str(), st["header"]["title"].as_str()), (Some("mode"), Some("SQL Datenbank")));
        assert_eq!(st["lines"][0]["style"], "active");
        // first choice: add the front window
        assert_eq!(e.handle(&Event::KnobPress(Press::Short), &f.snap(), 0), [Effect::AddWindow(3), Effect::Beep("click")]);
        assert_eq!(e.view(), View::Main);
        // two steps on: end and close the programs
        e.handle(&Event::Key(Key::Slot(3), Press::Long), &f.snap(), 0);
        e.handle(&Event::Knob(2), &f.snap(), 0);
        assert_eq!(e.handle(&Event::KnobPress(Press::Short), &f.snap(), 0)[0], Effect::EndProject { id: 3, close: true });
        // cancel: nothing happens
        e.handle(&Event::Key(Key::Slot(3), Press::Long), &f.snap(), 0);
        e.handle(&Event::Knob(-1), &f.snap(), 0);
        assert!(e.handle(&Event::KnobPress(Press::Short), &f.snap(), 0).is_empty(), "last choice is Abbrechen");
        e.handle(&Event::Key(Key::Slot(3), Press::Long), &f.snap(), 0);
        assert!(e.handle(&Event::Key(Key::Cancel, Press::Short), &f.snap(), 0).is_empty());
        assert_eq!(e.view(), View::Main);
    }

    #[test]
    fn long_confirm_opens_the_freigabe_and_x_closes_it() {
        let f = Fixture::new();
        let mut e = Engine::new();
        assert!(e.handle(&Event::Key(Key::Confirm, Press::Long), &f.snap(), 0).is_empty(), "the view alone opens nothing");
        let st = e.state(&f.snap());
        assert_eq!((st["view"].as_str(), st["header"]["title"].as_str()), (Some("mode"), Some("Freigabe SSH")));
        assert_eq!(st["lines"][0]["text"], "15 min GitHub");
        // two steps on, short Bestätigen: 15 min for GitHub and the Pi
        e.handle(&Event::Knob(2), &f.snap(), 0);
        assert_eq!(e.state(&f.snap())["lines"][2]["style"], "active");
        assert_eq!(
            e.handle(&Event::Key(Key::Confirm, Press::Short), &f.snap(), 0),
            [Effect::OpenRelease { minutes: 15, targets: "github pi" }, Effect::Beep("click")]
        );
        assert_eq!(e.view(), View::Main);
        // X in the view closes everything
        e.handle(&Event::Key(Key::Confirm, Press::Long), &f.snap(), 0);
        assert_eq!(e.handle(&Event::Key(Key::Cancel, Press::Short), &f.snap(), 0), [Effect::CloseRelease, Effect::Beep("click")]);
        assert_eq!(e.view(), View::Main);
        // a long X (also part of pairing) only goes back
        e.handle(&Event::Key(Key::Confirm, Press::Long), &f.snap(), 0);
        assert!(e.handle(&Event::Key(Key::Cancel, Press::Long), &f.snap(), 0).is_empty());
        assert_eq!(e.view(), View::Main);
        // X outside the view keeps its old job
        assert_eq!(e.handle(&Event::Key(Key::Cancel, Press::Short), &f.snap(), 0), [Effect::Assist(AssistAction::Reject)]);
    }

    #[test]
    fn agent_keys_focus_and_assign_windows() {
        let f = Fixture::new();
        let mut e = Engine::new();
        assert_eq!(e.handle(&Event::Key(Key::Agent(1), Press::Short), &f.snap(), 0), [Effect::FocusAgent(1)]);
        assert_eq!(e.handle(&Event::Key(Key::Agent(2), Press::Short), &f.snap(), 0), [Effect::Beep("double")]);
        assert_eq!(e.handle(&Event::Key(Key::Agent(2), Press::Long), &f.snap(), 0), [Effect::AssignAgent(2)]);
        // long on an agent with a window lets go of it
        assert_eq!(e.handle(&Event::Key(Key::Agent(1), Press::Long), &f.snap(), 0), [Effect::ClearAgent(1)]);
        // A4 free: short starts a review, long still takes the front window
        assert_eq!(
            e.handle(&Event::Key(Key::Agent(4), Press::Short), &f.snap(), 0),
            [Effect::Review, Effect::Beep("click")]
        );
        assert_eq!(e.handle(&Event::Key(Key::Agent(4), Press::Long), &f.snap(), 0), [Effect::AssignAgent(4)]);
    }

    #[test]
    fn key_leds_show_projects_agents_and_colours() {
        let mut f = Fixture::new();
        let st = Engine::new().state(&f.snap());
        assert_eq!(st["slots"][0], json!({"color": "#22c55e", "mode": "on"}), "active project");
        assert_eq!(st["slots"][1]["mode"], "dim");
        assert_eq!(st["slots"][3]["mode"], "off", "free key");
        assert_eq!(st["agents"][0], json!({"color": "#00d5ff", "mode": "on"}));
        assert_eq!(st["agents"][1]["mode"], "off", "no window: dark like a free project key");
        assert_eq!(st["fkeys"]["pause"], "#ffa000");
        assert_eq!(st["lines"][0]["text"], "A1 Offene Sicherheitschecks..", "named after its chat tab");
        f.running_since = None;
        assert_eq!(Engine::new().state(&f.snap())["slots"][0]["mode"], "pulse", "stopped timer");
        f.notice = Some("A2 zugewiesen".into());
        assert_eq!(Engine::new().state(&f.snap())["footer"], "A2 zugewiesen");
    }

    #[test]
    fn without_projects_nothing_breaks() {
        let f = Fixture {
            projects: vec![],
            totals: HashMap::new(),
            active: None,
            running_since: None,
            slots: [None; 6],
            agents: Default::default(),
            colors: Colors::default(),
            notice: None,
            states: [None; 4],
            asking: false,
        };
        let mut e = Engine::new();
        assert!(e.handle(&Event::Knob(1), &f.snap(), 0).is_empty());
        assert!(e.handle(&Event::KnobPress(Press::Short), &f.snap(), 0).is_empty());
        assert_eq!(e.state(&f.snap())["header"]["title"], "Kein Projekt");
    }
}
