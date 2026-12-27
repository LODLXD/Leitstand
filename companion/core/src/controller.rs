//! Glue between engine and store: turns device lines into effects, carries
//! them out against the database and builds the next `state` line. The app
//! only moves bytes, runs processes and calls these methods; everything here
//! is testable with an in-memory database.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::approval::is_critical;
use crate::assist::{
    ASK_WAIT_MS, AgentState, Ask, AssistAction, Assistant, HookInput, REVIEW_TAB, agent_label, ascii, ask_text, folder_name, tab_label,
};
use crate::colors::{Colors, led_color};
use crate::engine::{Effect, Engine, REVIEWER, Snapshot, Totals};
use crate::pairing::{self, NONCE_LEN, Verifier};
use crate::project_manager::Listed;
use crate::protocol::{Event, parse_event};
use crate::store::{AGENTS, Agent, AppWindow, Entry, Error, Project, SLOTS, Store, VSCODE};
use crate::time::{day_start, week_start};

const KEY_ACTIVE: &str = "active_project";
const KEY_DEVICE: &str = "device";
const KEY_COLORS: &str = "colors";
const KEY_APPROVALS: &str = "approvals";
/// How long a short message stays in the device footer.
pub const NOTICE_MS: u64 = 3000;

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
    pub device: Option<String>,
    /// The timer stopped because the Mac slept; the window asks what to do.
    pub slept: Option<SleepPause>,
    /// Project per key P1..P6
    pub slots: [Option<i64>; SLOTS as usize],
    /// VS Code window per key A1..A4 of the active project
    pub agents: [Option<Agent>; AGENTS as usize],
    /// What Claude Code does in A1..A4 (from its hooks)
    pub states: [Option<AgentState>; AGENTS as usize],
    pub colors: Colors,
    /// Permission requests show on the device
    pub approvals: bool,
    pub pairing: Pairing,
}

/// Pairing with the device (docs/SECURITY.md).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Pairing {
    /// This Mac has a key: it only takes signed key presses
    pub paired: bool,
    /// The connected device says it has a key
    pub device_paired: bool,
    /// The six digits while a pairing request waits on the device
    pub code: Option<String>,
    /// The key is still being read from the keychain, which may wait for
    /// the user to allow it after an update of the app
    pub loading: bool,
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
    /// P1..P6, if the project has a key
    pub slot: Option<u8>,
    /// Windows its key brings to the front (besides its agents)
    pub windows: Vec<AppWindow>,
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

/// A window to find again: by its exact title, else by `workspace` (the
/// folder of a VS Code window, else the title).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowRef {
    pub app: String,
    pub title: String,
    pub workspace: String,
    /// An agent's tab (closed alone) rather than a whole project window
    pub tab: bool,
}

impl From<&Agent> for WindowRef {
    fn from(a: &Agent) -> Self {
        Self { app: a.app.clone(), title: a.title.clone(), workspace: a.workspace.clone(), tab: true }
    }
}

impl From<&AppWindow> for WindowRef {
    fn from(w: &AppWindow) -> Self {
        Self { app: w.app.clone(), title: w.title.clone(), workspace: workspace_of(&w.app, &w.title), tab: false }
    }
}

/// Something the app does on the Mac for a key (docs/COMPANION.md). Those
/// that read the frontmost window report back through the controller.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MacRequest {
    /// A new chat of `assistant` in the project's VS Code window; a new
    /// window (in this folder if the project has one) when none is open
    NewWindow { folder: Option<String>, assistant: Assistant },
    /// A new empty VS Code window in the default profile
    EmptyWindow,
    /// A4: a Gemini chat with the review request in the window of `folder`,
    /// then A4 of `project` takes it (the project of the key press, even if
    /// another one is active by then)
    Review { project: i64, folder: String },
    /// Bestätigen or Abbrechen in the VS Code window in front
    Assist(AssistAction),
    /// Bring agent `n`'s window to the front
    Focus { n: u8, window: WindowRef },
    /// Bring several windows to the front, the first ends on top
    FocusAll { windows: Vec<WindowRef> },
    /// Close these windows (ending a project with its programs)
    CloseAll { windows: Vec<WindowRef> },
    /// Frontmost window: give it to agent `n` of the active project
    Assign { n: u8 },
    /// Frontmost window: a new project on key `slot`
    NewProject { slot: u8 },
    /// Frontmost window: add it to this project
    AddWindow { project: i64 },
    /// `freigabe <minutes>m <targets>`: SSH without a touch per connection
    /// for that long, after one YubiKey touch per target
    OpenRelease { minutes: u8, targets: String },
    /// `freigabe zu`
    CloseRelease,
}

/// An open Freigabe-Fenster, from the status file of `freigabe`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub label: String,
    /// unix seconds
    pub until: i64,
}

/// Where `freigabe` keeps its status, relative to the home folder. The file
/// exists only while a window is open.
pub const RELEASE_FILE: &str = ".config/stick/freigabe.json";

/// Reads `{"until": 1764860000, "label": "GitHub, Pi"}`; anything else
/// counts as closed.
pub fn parse_release(text: &str) -> Option<Release> {
    let v: Value = serde_json::from_str(text).ok()?;
    let label = v["label"].as_str().filter(|l| !l.trim().is_empty())?.to_string();
    Some(Release { label, until: v["until"].as_i64()? })
}

/// The `window` field for the footer: label and minutes left, rounded up so
/// "1 min" is never shown for a window that is still almost a minute long.
fn release_field(r: &Release, now: i64) -> Option<Value> {
    let left = r.until - now;
    if left <= 0 {
        return None;
    }
    let label: String = format!("SSH {}", ascii(&r.label)).chars().take(24).collect();
    let remaining = if left < 60 { "<1 min".to_string() } else { format!("{} min", (left + 59) / 60) };
    Some(json!({"label": label, "remaining": remaining}))
}

/// What the window shows when the device asks for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum WindowRequest {
    Main,
    /// The project's page, after its key was pressed
    Project { id: i64 },
}

/// Colours for projects made from a window, the same as in the app.
const PROJECT_COLORS: [&str; 8] = ["#22c55e", "#06b6d4", "#3b82f6", "#a855f7", "#ec4899", "#f97316", "#eab308", "#64748b"];

/// What finds a window again when its exact title is gone.
fn workspace_of(app: &str, title: &str) -> String {
    if app == VSCODE { workspace_from_title(title).unwrap_or_else(|| title.to_string()) } else { title.to_string() }
}

/// The folder part of a VS Code window title, e.g. "main.rs \u{2014} leitstand"
/// gives "leitstand". VS Code puts the folder last, before its own name; a
/// title with only the folder (no file open) works too. The dirty marker of
/// an unsaved file is dropped.
pub fn workspace_from_title(title: &str) -> Option<String> {
    title
        .split(" \u{2014} ")
        .map(|part| part.trim().trim_start_matches('\u{25cf}').trim())
        .filter(|part| !part.is_empty() && *part != "Visual Studio Code" && !part.starts_with('['))
        .last()
        .map(str::to_string)
}

fn store_flag(store: &Store, key: &str) -> Result<Option<bool>, Error> {
    Ok(store.setting(key)?.map(|v| v == "1"))
}

pub struct Controller {
    store: Store,
    engine: Engine,
    active: Option<i64>,
    device: Option<String>,
    device_settings: DeviceSettings,
    colors: Colors,
    window: Option<WindowRequest>,
    mac: Vec<MacRequest>,
    device_lines: Vec<String>,
    slept: Option<SleepPause>,
    notice: Option<(String, u64)>,
    /// Claude Code session id to agent key (project, n), learned from hooks
    sessions: HashMap<String, (i64, u8)>,
    states: HashMap<(i64, u8), AgentState>,
    asks: Vec<Ask>,
    next_ask: u64,
    answers: Vec<(u64, bool)>,
    /// Permission requests may wait for the device keys
    approvals: bool,
    /// Pairing key (from the keychain); with it only signed events count
    pair_key: Option<pairing::Key>,
    /// Nonce of the current connection, sent to the device on hello
    nonce: Option<[u8; NONCE_LEN]>,
    /// Checks the events of this connection (paired only)
    verifier: Option<Verifier>,
    device_paired: bool,
    /// Key offered to the device, waiting for both keys there
    pending_pair: Option<pairing::Key>,
    /// Accepted by the device, for the app to keep in the keychain
    new_key: Option<pairing::Key>,
    /// The app is still reading the key from the keychain
    key_loading: bool,
    /// Open Freigabe-Fenster, read by the app from `RELEASE_FILE`
    release: Option<Release>,
}

impl Controller {
    pub fn new(store: Store) -> Result<Self, Error> {
        store.seed_examples_if_empty()?;
        store.migrate_key_slots()?;
        // A timer that was running when the app stopped ends at its last
        // heartbeat; after a restart the timer is stopped, never resumed.
        let was_running = store.close_dangling()?;
        let projects = store.projects()?;
        let saved = store.setting(KEY_ACTIVE)?.and_then(|v| v.parse::<i64>().ok());
        let active = saved
            .or(was_running)
            .filter(|id| projects.iter().any(|p| p.id == *id))
            .or_else(|| projects.first().map(|p| p.id));
        let device_settings =
            store.setting(KEY_DEVICE)?.and_then(|v| serde_json::from_str(&v).ok()).unwrap_or_default();
        let colors = store
            .setting(KEY_COLORS)?
            .and_then(|v| serde_json::from_str::<Colors>(&v).ok())
            .filter(|c| c.validate().is_ok())
            .unwrap_or_default();
        Ok(Self {
            engine: Engine::new(),
            active,
            device: None,
            device_settings,
            colors,
            window: None,
            mac: Vec::new(),
            device_lines: Vec::new(),
            slept: None,
            notice: None,
            sessions: HashMap::new(),
            states: HashMap::new(),
            asks: Vec::new(),
            next_ask: 1,
            answers: Vec::new(),
            approvals: store_flag(&store, KEY_APPROVALS)?.unwrap_or(true),
            pair_key: None,
            nonce: None,
            verifier: None,
            device_paired: false,
            pending_pair: None,
            new_key: None,
            key_loading: false,
            release: None,
            store,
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

    /// Handles one line from the device.
    pub fn on_line(&mut self, line: &str, now: i64, now_ms: u64) -> Result<(), Error> {
        if !self.signed_line_ok(line, now_ms) {
            return Ok(());
        }
        let Some(event) = parse_event(line) else { return Ok(()) };
        if let Event::Hello { firmware, protocol } = &event {
            self.device = Some(format!("Firmware {firmware}, Protokoll {protocol}"));
            // A fresh device knows nothing about brightness and sound
            self.queue_device_settings();
        }
        let projects = self.store.projects()?;
        let totals = self.totals(&projects, now)?;
        let running_since = self.running_since()?;
        let slots = self.store.slots()?;
        let agents = self.agents_of_active()?;
        let effects = {
            let snap = Snapshot {
                projects: &projects,
                active: self.active,
                running_since,
                totals: &totals,
                now,
                slots: &slots,
                agents: &agents,
                colors: &self.colors,
                notice: None,
                states: self.states_of_active(),
                asking: !self.asks.is_empty(),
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
                Effect::Beep(pattern) => self.device_lines.push(json!({"cmd": "beep", "pattern": pattern}).to_string()),
                Effect::OpenWindow => self.window = Some(WindowRequest::Main),
                Effect::NewProject(slot) => self.mac.push(MacRequest::NewProject { slot }),
                Effect::AddWindow(project) => self.mac.push(MacRequest::AddWindow { project }),
                Effect::EndProject { id, close } => {
                    if close {
                        let windows = self.windows_of(id)?;
                        if !windows.is_empty() {
                            self.mac.push(MacRequest::CloseAll { windows });
                        }
                    }
                    self.end_project(id, now)?;
                    self.notify(if close { "Projekt beendet, Programme zu" } else { "Projekt beendet" }, now_ms);
                }
                Effect::ClearAgent(n) => {
                    self.clear_agent(n)?;
                    self.notify(&format!("A{n} entkoppelt"), now_ms);
                    self.device_lines.push(json!({"cmd": "beep", "pattern": "click"}).to_string());
                }
                Effect::NewWindow => {
                    let folder = match self.active {
                        Some(id) => self.store.folders(id)?.into_iter().next(),
                        None => None,
                    };
                    self.mac.push(MacRequest::NewWindow { folder, assistant: Assistant::Claude });
                }
                Effect::EmptyWindow => {
                    self.mac.push(MacRequest::EmptyWindow);
                }
                Effect::Review => match self.active {
                    Some(project) => match self.store.folders(project)?.into_iter().next() {
                        Some(folder) => self.mac.push(MacRequest::Review { project, folder }),
                        // Without a folder there is no repo to review
                        None => self.notify("A4: Projekt hat keinen Ordner", now_ms),
                    },
                    None => self.notify("Erst ein Projekt waehlen", now_ms),
                },
                // Unsigned or beyond the device's rules: only the Mac approves
                Effect::Answer(true) if self.asks.first().is_some_and(|a| a.critical) => {
                    self.notify("Freigeben nur am Mac", now_ms);
                    self.device_lines.push(json!({"cmd": "beep", "pattern": "double"}).to_string());
                }
                Effect::Answer(allow) => {
                    if !self.asks.is_empty() {
                        let ask = self.asks.remove(0);
                        self.answers.push((ask.id, allow));
                        if let Some(key) = ask.agent {
                            self.states.insert(key, AgentState::Working);
                        }
                        self.ok_beep(if allow { "Freigegeben" } else { "Abgelehnt" }, now_ms);
                    }
                }
                Effect::Assist(action) => self.mac.push(MacRequest::Assist(action)),
                Effect::OpenRelease { minutes, targets } => {
                    self.mac.push(MacRequest::OpenRelease { minutes, targets: targets.to_string() });
                    self.notify("Stick beruehren (Mac)", now_ms);
                }
                Effect::CloseRelease => self.mac.push(MacRequest::CloseRelease),
                Effect::FocusAgent(n) => {
                    if let Some(a) = &agents[n as usize - 1] {
                        self.mac.push(MacRequest::Focus { n, window: a.into() });
                    }
                }
                Effect::AssignAgent(n) => {
                    if self.active.is_some() {
                        self.mac.push(MacRequest::Assign { n });
                    } else {
                        self.notify("Erst ein Projekt waehlen", now_ms);
                    }
                }
                Effect::FocusProject(id) => {
                    self.window = Some(WindowRequest::Project { id });
                    let windows = self.windows_of(id)?;
                    if !windows.is_empty() {
                        self.mac.push(MacRequest::FocusAll { windows });
                    }
                }
            }
        }
        Ok(())
    }

    /// Everything a project key brings up: agents first (A1 on top), then
    /// the other windows of the project.
    fn windows_of(&self, id: i64) -> Result<Vec<WindowRef>, Error> {
        let mut out: Vec<WindowRef> = self.store.agents(id)?.iter().flatten().map(WindowRef::from).collect();
        out.extend(self.store.windows(id)?.iter().map(WindowRef::from));
        Ok(out)
    }

    fn end_project(&mut self, id: i64, now: i64) -> Result<(), Error> {
        if self.store.running()?.is_some_and(|(p, _)| p == id) {
            self.store.stop_entry(now)?;
        }
        self.store.end_project(id)?;
        self.states.retain(|(p, _), _| *p != id);
        self.sessions.retain(|_, (p, _)| *p != id);
        if self.active == Some(id) {
            // Another project with a key takes over, its timer stays stopped
            if let Some(next) = self.store.slots()?.into_iter().flatten().next() {
                self.set_active(next)?;
            }
        }
        Ok(())
    }

    fn agents_of_active(&self) -> Result<[Option<Agent>; AGENTS as usize], Error> {
        match self.active {
            Some(id) => self.store.agents(id),
            None => Ok(Default::default()),
        }
    }

    fn set_active(&mut self, id: i64) -> Result<(), Error> {
        self.active = Some(id);
        self.store.set_setting(KEY_ACTIVE, &id.to_string())
    }

    /// Timeouts in the views (e.g. back from the project list). Cheap, call
    /// it often.
    pub fn tick(&mut self, now_ms: u64) {
        self.engine.tick(now_ms);
        // The hook has given up by now (a lost connection also drops it)
        self.asks.retain(|a| now_ms.saturating_sub(a.since_ms) < ASK_WAIT_MS + 5000);
    }

    fn states_of_active(&self) -> [Option<AgentState>; AGENTS as usize] {
        let mut out = [None; AGENTS as usize];
        if let Some(p) = self.active {
            for (i, slot) in out.iter_mut().enumerate() {
                *slot = self.states.get(&(p, i as u8 + 1)).copied();
            }
        }
        out
    }

    /// Forgets what hooks said about an agent key that changed.
    fn forget_agent(&mut self, key: (i64, u8)) {
        self.states.remove(&key);
        self.sessions.retain(|_, k| *k != key);
    }

    /// The agent key a Claude Code session belongs to. Known after the first
    /// prompt: then its tab is in front, so the window title tells which
    /// agent it is. With one agent on the folder and no window to compare,
    /// that one.
    fn agent_for(&mut self, h: &HookInput, front: Option<&AppWindow>) -> Result<Option<(i64, u8)>, Error> {
        if let Some(key) = self.sessions.get(&h.session_id) {
            return Ok(Some(*key));
        }
        if h.session_id.is_empty() {
            return Ok(None);
        }
        let folder = folder_name(&h.cwd);
        // (key, title, same folder)
        let mut all: Vec<((i64, u8), String, bool)> = Vec::new();
        for p in self.store.projects()? {
            for a in self.store.agents(p.id)?.into_iter().flatten() {
                if a.app == VSCODE {
                    let here = !folder.is_empty() && a.workspace == folder;
                    all.push(((p.id, a.n), a.title, here));
                }
            }
        }
        // A window without a folder shows only the tab: compare whole titles too
        let label = |t: &str| tab_label(t).unwrap_or_else(|| t.to_string());
        let front = front.filter(|w| w.app == VSCODE);
        let in_folder: Vec<_> = all.iter().filter(|(_, _, here)| *here).collect();
        let pick = match (&h.session_title, front) {
            (Some(title), _) if all.iter().any(|(_, t, _)| label(t) == *title) => {
                all.iter().find(|(_, t, _)| label(t) == *title)
            }
            (_, Some(w)) => all.iter().find(|(_, t, _)| *t == w.title || label(t) == label(&w.title)),
            (_, None) if in_folder.len() == 1 => in_folder.first().copied(),
            _ => None,
        }
        .map(|(k, _, _)| *k);
        if let Some(key) = pick {
            self.sessions.insert(h.session_id.clone(), key);
        }
        Ok(pick)
    }

    /// One Claude Code hook event. `front` is the window in front when the
    /// prompt was sent. Returns the id to wait for when the request should
    /// wait for the device keys (`answer_for`).
    pub fn on_hook(&mut self, h: &HookInput, front: Option<&AppWindow>, now_ms: u64) -> Result<Option<u64>, Error> {
        if h.hook_event_name == "SessionEnd" {
            if let Some(key) = self.sessions.remove(&h.session_id) {
                self.states.remove(&key);
            }
            self.asks.retain(|a| a.session != h.session_id);
            return Ok(None);
        }
        let agent = self.agent_for(h, front)?;
        if let (Some(key), Some(state)) = (agent, AgentState::after(h)) {
            self.states.insert(key, state);
        }
        // Answered in VS Code: the session went on without the device
        if matches!(h.hook_event_name.as_str(), "PostToolUse" | "UserPromptSubmit" | "Stop") {
            self.asks.retain(|a| a.session != h.session_id);
        }
        if h.hook_event_name != "PermissionRequest" || !self.approvals || self.device.is_none() {
            return Ok(None);
        }
        let id = self.next_ask;
        self.next_ask += 1;
        // Only signed key presses of a paired device can approve anything
        let critical = !self.signed() || is_critical(h);
        self.asks.push(Ask { id, session: h.session_id.clone(), agent, text: ask_text(h), since_ms: now_ms, critical });
        self.device_lines.push(json!({"cmd": "beep", "pattern": "double"}).to_string());
        Ok(Some(id))
    }

    /// The device answered request `id`: `Some(true)` allow, `Some(false)`
    /// deny. Taken once.
    pub fn answer_for(&mut self, id: u64) -> Option<bool> {
        let i = self.answers.iter().position(|(a, _)| *a == id)?;
        Some(self.answers.remove(i).1)
    }

    /// The hook gave up or its session went on.
    pub fn drop_ask(&mut self, id: u64) {
        self.asks.retain(|a| a.id != id);
    }

    pub fn is_asking(&self, id: u64) -> bool {
        self.asks.iter().any(|a| a.id == id)
    }

    pub fn approvals(&self) -> bool {
        self.approvals
    }

    pub fn set_approvals(&mut self, on: bool) -> Result<(), Error> {
        self.store.set_setting(KEY_APPROVALS, if on { "1" } else { "0" })?;
        self.approvals = on;
        if !on {
            self.asks.clear();
        }
        Ok(())
    }

    /// States of A1..A4 of the active project, for the window.
    pub fn agent_states(&self) -> [Option<AgentState>; AGENTS as usize] {
        self.states_of_active()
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
        let slots = self.store.slots()?;
        let agents = self.agents_of_active()?;
        let notice = self.notice.as_ref().filter(|(_, until)| now_ms < *until).map(|(text, _)| text.as_str());
        let snap = Snapshot {
            projects: &projects,
            active: self.active,
            running_since: self.running_since()?,
            totals: &totals,
            now,
            slots: &slots,
            agents: &agents,
            colors: &self.colors,
            notice,
            states: self.states_of_active(),
            asking: !self.asks.is_empty(),
        };
        let mut st = self.engine.state(&snap);
        if self.slept.is_some() && st["view"] == "main" {
            st["footer"] = json!("Ruhezustand: gestoppt - Druecken: weiter");
        }
        if let Some(ask) = self.asks.first()
            && st["view"] == "main"
            && notice.is_none()
        {
            let who = ask.agent.filter(|(p, _)| Some(*p) == self.active).map(|(_, n)| format!("A{n} ")).unwrap_or_default();
            let keys = if ask.critical { "! Mac / X" } else { "OK? / X" };
            st["footer"] = json!(format!("{who}{}  {keys}", ask.text));
        }
        if let Some(w) = self.release.as_ref().and_then(|r| release_field(r, now)) {
            st["window"] = w;
        }
        Ok(st.to_string())
    }

    /// Lines for the device besides `state` (beeps, brightness, sound).
    pub fn take_device_lines(&mut self) -> Vec<String> {
        std::mem::take(&mut self.device_lines)
    }

    /// What the app has to do on the Mac for the keys.
    pub fn take_mac_requests(&mut self) -> Vec<MacRequest> {
        std::mem::take(&mut self.mac)
    }

    /// Once after a key asked for the window, with what it should show.
    pub fn take_window_request(&mut self) -> Option<WindowRequest> {
        self.window.take()
    }

    /// The app read the status file of `freigabe` (`None`: no file).
    pub fn set_release(&mut self, release: Option<Release>) {
        self.release = release;
    }

    /// A short message in the device footer, e.g. the result of a key.
    pub fn notify(&mut self, text: &str, now_ms: u64) {
        self.notice = Some((text.to_string(), now_ms + NOTICE_MS));
    }

    fn front_missing(&mut self, now_ms: u64) {
        self.notify("Kein Fenster vorne", now_ms);
        self.device_lines.push(json!({"cmd": "beep", "pattern": "double"}).to_string());
    }

    fn ok_beep(&mut self, text: &str, now_ms: u64) {
        self.notify(text, now_ms);
        self.device_lines.push(json!({"cmd": "beep", "pattern": "click"}).to_string());
    }

    /// The app read the frontmost window for agent `n` of the active
    /// project; `None` if there was none (or only the Leitstand window).
    pub fn assign_agent(&mut self, n: u8, front: Option<&AppWindow>, now: i64, now_ms: u64) -> Result<(), Error> {
        let (Some(w), Some(project)) = (front, self.active) else {
            self.front_missing(now_ms);
            return Ok(());
        };
        let workspace = workspace_of(&w.app, &w.title);
        if workspace.trim().is_empty() {
            self.front_missing(now_ms);
            return Ok(());
        }
        self.store.set_agent(project, n, &w.app, &w.title, &workspace, now)?;
        self.forget_agent((project, n));
        self.ok_beep(&format!("A{n}: {}", ascii(&agent_label(&w.title, &workspace))), now_ms);
        Ok(())
    }

    /// A4 after its key started a review in the window `workspace`: the
    /// reviewer is that window's Gemini chat, so A4 takes it right away and
    /// needs no long press.
    pub fn review_started(&mut self, project: i64, workspace: &str, now: i64, now_ms: u64) -> Result<(), Error> {
        let title = format!("{REVIEW_TAB} \u{2014} {workspace}");
        self.store.set_agent(project, REVIEWER, VSCODE, &title, workspace, now)?;
        self.forget_agent((project, REVIEWER));
        self.notify(&format!("A{REVIEWER} Review: Cmd+V, Enter"), now_ms);
        Ok(())
    }

    /// Long press on a free project key: the frontmost window becomes a
    /// project there. A VS Code window that Project Manager knows (`listed`)
    /// takes its name, area colour and folder, and a project that already
    /// has that folder moves onto the key instead of a second one. Any other
    /// window is named after its title. Renaming is in the app.
    pub fn project_from_window(
        &mut self,
        slot: u8,
        front: Option<&AppWindow>,
        listed: Option<&Listed>,
        now: i64,
        now_ms: u64,
    ) -> Result<(), Error> {
        let Some(w) = front else {
            self.front_missing(now_ms);
            return Ok(());
        };
        let existing = match listed {
            Some(l) => self.store.project_for_path(&l.folder)?,
            None => None,
        };
        let (id, name) = if let Some(id) = existing {
            let name = self.store.projects()?.into_iter().find(|p| p.id == id).map(|p| p.name).unwrap_or_default();
            (id, name)
        } else {
            let base = match listed {
                Some(l) => l.name.trim(),
                None if w.title.trim().is_empty() => w.app_name.trim(),
                None => w.title.trim(),
            };
            let name: String = base.chars().take(32).collect();
            let name = if name.is_empty() { format!("Projekt P{slot}") } else { name };
            let used: Vec<String> = self.store.projects()?.into_iter().map(|p| p.color).collect();
            let free = PROJECT_COLORS.iter().find(|c| !used.iter().any(|u| u == *c)).unwrap_or(&PROJECT_COLORS[0]);
            let color = listed.and_then(|l| l.color.as_deref()).unwrap_or(free);
            let id = self.store.add_project(&name, color)?;
            if let Some(l) = listed {
                self.store.add_folder(id, &l.folder)?;
            }
            (id, name)
        };
        self.store.set_slot(slot, Some(id))?;
        self.store.add_window(id, w, now)?;
        self.set_active(id)?;
        self.ok_beep(&format!("P{slot}: {name}"), now_ms);
        Ok(())
    }

    /// From the close view: the frontmost window also belongs to `project`.
    pub fn add_window(&mut self, project: i64, front: Option<&AppWindow>, now: i64, now_ms: u64) -> Result<(), Error> {
        let Some(w) = front else {
            self.front_missing(now_ms);
            return Ok(());
        };
        self.store.add_window(project, w, now)?;
        self.ok_beep(&format!("Fenster dazu: {}", w.app_name), now_ms);
        Ok(())
    }

    pub fn remove_window(&mut self, project: i64, app: &str, title: &str) -> Result<(), Error> {
        self.store.remove_window(project, app, title)
    }

    /// The app could not find agent `n`'s window any more.
    pub fn window_missing(&mut self, n: u8, workspace: &str, now_ms: u64) {
        self.notify(&format!("A{n}: Fenster {workspace} nicht gefunden"), now_ms);
        self.device_lines.push(json!({"cmd": "beep", "pattern": "double"}).to_string());
    }

    /// Waiting requests go too: without the device nobody can answer them
    /// there, and Claude Code's own dialog takes over at once.
    pub fn device_lost(&mut self) {
        self.device = None;
        self.asks.clear();
        self.nonce = None;
        self.verifier = None;
        self.device_paired = false;
        self.pending_pair = None;
    }

    /// Whether the device greeted on this connection and got its session.
    /// A paired device sends no events without one, so a connection that
    /// stays without it (a hello lost while the Mac slept) has to be reopened.
    pub fn has_session(&self) -> bool {
        self.nonce.is_some()
    }

    // --- pairing (pairing.rs, docs/SECURITY.md) ---

    /// Signed events from a paired device, checked for this connection.
    fn signed(&self) -> bool {
        self.pair_key.is_some() && self.verifier.is_some() && self.device_paired
    }

    /// Whether `line` may be handled: hello starts a connection (and its
    /// nonce), "paired" finishes pairing, and once this Mac has a key every
    /// other event needs a valid signature.
    fn signed_line_ok(&mut self, line: &str, now_ms: u64) -> bool {
        let value: Option<serde_json::Value> = serde_json::from_str(line.trim()).ok();
        let evt = value.as_ref().and_then(|v| v.get("evt")).and_then(|e| e.as_str()).unwrap_or("");
        match evt {
            "hello" => {
                let mut nonce = [0u8; NONCE_LEN];
                if getrandom::fill(&mut nonce).is_err() {
                    // Without a nonce nothing can be checked: stay unsigned
                    self.nonce = None;
                    self.verifier = None;
                    return true;
                }
                self.device_paired = value.as_ref().and_then(|v| v.get("paired")).and_then(|p| p.as_bool()) == Some(true);
                self.nonce = Some(nonce);
                self.verifier = self.pair_key.map(|k| Verifier::new(k, &nonce));
                self.pending_pair = None;
                self.device_lines.push(json!({"cmd": "session", "nonce": pairing::to_hex(&nonce)}).to_string());
                if self.pair_key.is_some() && !self.device_paired {
                    self.notify("Leitstand nicht gekoppelt: in der App koppeln", now_ms);
                } else if self.key_loading && self.device_paired {
                    self.notify("Schluesselbund am Mac erlauben", now_ms);
                }
                true
            }
            "paired" => {
                if let (Some(key), Some(nonce)) = (self.pending_pair, self.nonce) {
                    let mut verifier = Verifier::new(key, &nonce);
                    if verifier.verify(line) {
                        self.pair_key = Some(key);
                        self.verifier = Some(verifier);
                        self.device_paired = true;
                        self.pending_pair = None;
                        self.new_key = Some(key);
                        // Newer than whatever the keychain may still give out
                        self.key_loading = false;
                        self.ok_beep("Gekoppelt", now_ms);
                    }
                }
                false
            }
            _ if self.pair_key.is_some() => {
                let ok = self.verifier.as_mut().is_some_and(|v| v.verify(line));
                if !ok && value.is_some() {
                    self.notify("Ungueltige Taste ignoriert", now_ms);
                }
                ok
            }
            _ => true,
        }
    }

    /// The key from the keychain at start, or `None` after unpairing.
    pub fn set_pair_key(&mut self, key: Option<pairing::Key>) {
        // Unpairing or a failed pairing decides: a key the keychain gives
        // out later must not come back
        self.key_loading = false;
        self.pair_key = key;
        self.verifier = match (key, self.nonce) {
            (Some(k), Some(n)) => Some(Verifier::new(k, &n)),
            _ => None,
        };
        // Waiting requests were decided under the old rules
        self.asks.iter_mut().for_each(|a| a.critical = true);
    }

    /// The app starts reading the key from the keychain. macOS may ask the
    /// user first (after every update without an Apple team ID), so the app
    /// does not wait: until the key is there, the device counts as unpaired
    /// and approves nothing (docs/DECISIONS.md, 5.12.2026).
    pub fn begin_key_load(&mut self) {
        self.key_loading = true;
    }

    /// The key from the keychain, once macOS gave it out. A pairing started
    /// in the meantime wins: its key is newer.
    pub fn key_loaded(&mut self, key: Option<pairing::Key>) {
        let waiting = std::mem::replace(&mut self.key_loading, false);
        if waiting && self.pair_key.is_none() && self.pending_pair.is_none() && self.new_key.is_none() {
            self.set_pair_key(key);
        }
    }

    /// Offers a new key to the connected device. It only takes it once both
    /// keys are held there; returns the code both sides show.
    pub fn start_pairing(&mut self) -> Result<String, String> {
        if self.device.is_none() || self.nonce.is_none() {
            return Err("Leitstand ist nicht verbunden".into());
        }
        let mut key = [0u8; pairing::KEY_LEN];
        getrandom::fill(&mut key).map_err(|e| e.to_string())?;
        self.pending_pair = Some(key);
        self.device_lines.push(json!({"cmd": "pair", "key": pairing::to_hex(&key)}).to_string());
        Ok(pairing::code(&key))
    }

    /// A key the device just accepted, to keep in the keychain. Taken once.
    pub fn take_new_key(&mut self) -> Option<pairing::Key> {
        self.new_key.take()
    }

    fn pairing_status(&self) -> Pairing {
        Pairing {
            paired: self.pair_key.is_some(),
            device_paired: self.device_paired,
            code: self.pending_pair.as_ref().map(pairing::code),
            loading: self.key_loading,
        }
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
            device: self.device.clone(),
            slept: self.slept,
            slots: self.store.slots()?,
            agents: self.agents_of_active()?,
            states: self.states_of_active(),
            colors: self.colors.clone(),
            approvals: self.approvals,
            pairing: self.pairing_status(),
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

    /// `slot` puts it on that key (from a long press on a free key);
    /// otherwise it takes the first free key, if any.
    pub fn add_project(&mut self, name: &str, color: &str, slot: Option<u8>) -> Result<i64, Error> {
        let id = self.store.add_project(name, color)?;
        if let Some(slot) = slot {
            self.store.set_slot(slot, Some(id))?;
        }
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

    /// For good, archived projects only (see `Store::delete_project`).
    pub fn delete_project(&mut self, id: i64) -> Result<(), Error> {
        self.store.delete_project(id)?;
        self.states.retain(|(p, _), _| *p != id);
        self.sessions.retain(|_, (p, _)| *p != id);
        if self.active == Some(id) {
            self.active = self.store.projects()?.first().map(|p| p.id);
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
        Ok(ProjectDetail {
            folders: self.store.folders(id)?,
            slot: self.store.slot_of(id)?,
            windows: self.store.windows(id)?,
            project,
        })
    }

    pub fn add_folder(&mut self, project_id: i64, path: &str) -> Result<(), Error> {
        self.store.add_folder(project_id, path)
    }

    pub fn remove_folder(&mut self, project_id: i64, path: &str) -> Result<(), Error> {
        self.store.remove_folder(project_id, path)
    }

    pub fn set_slot(&mut self, slot: u8, project_id: Option<i64>) -> Result<(), Error> {
        self.store.set_slot(slot, project_id)
    }

    /// Frees A`n` of the active project.
    pub fn clear_agent(&mut self, n: u8) -> Result<(), Error> {
        match self.active {
            Some(id) => {
                self.forget_agent((id, n));
                self.store.clear_agent(id, n)
            }
            None => Ok(()),
        }
    }

    /// A VS Code window on `folders` reported its profile colour: the
    /// projects of those folders take it, bright enough for the LEDs, so
    /// the key, the app and VS Code show the same colour. Returns whether
    /// anything changed.
    pub fn profile_color(&mut self, folders: &[String], profile: &str) -> Result<bool, Error> {
        let Some(color) = led_color(profile) else { return Ok(false) };
        let mut changed = false;
        for folder in folders {
            let Some(id) = self.store.project_for_path(folder)? else { continue };
            if let Some(p) = self.store.projects()?.into_iter().find(|p| p.id == id && p.color != color) {
                self.store.update_project(id, &p.name, &color)?;
                changed = true;
            }
        }
        Ok(changed)
    }

    pub fn set_colors(&mut self, colors: Colors) -> Result<(), Error> {
        colors.validate()?;
        self.store.set_setting(KEY_COLORS, &serde_json::to_string(&colors).expect("colors serialize"))?;
        self.colors = colors;
        Ok(())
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

}

#[cfg(test)]
mod tests {

    use super::*;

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
        let lines = c.take_device_lines();
        assert!(lines[0].starts_with(r#"{"cmd":"session","nonce":""#), "a fresh nonce per connection");
        assert_eq!(lines[1..], [r#"{"cmd":"brightness","display":40,"leds":50}"#, r#"{"cmd":"sound","on":false}"#]);
        c.on_line(r#"{"evt":"knob","press":"long"}"#, NOW, 0).unwrap();
        assert_eq!(c.take_window_request(), Some(WindowRequest::Main));
        assert_eq!(c.take_window_request(), None);
    }

    #[test]
    fn project_keys_switch_and_light_in_project_colours() {
        let mut c = controller();
        let o = c.overview(NOW).unwrap();
        let second = o.projects[1].project.id;
        assert_eq!(o.slots[1], Some(second), "examples are on P1..P4");
        c.on_line(r#"{"evt":"key","key":"slot","n":2,"press":"short"}"#, NOW, 0).unwrap();
        let o = c.overview(NOW).unwrap();
        assert_eq!((o.active, o.running), (Some(second), true));
        assert_eq!(c.take_window_request(), Some(WindowRequest::Project { id: second }), "the app shows its page");
        let st = state(&c, NOW, 0);
        assert_eq!(st["slots"][1]["mode"], "on");
        assert_eq!(st["slots"][1]["color"], o.projects[1].project.color);
        assert_eq!(st["slots"][0]["mode"], "dim");
        assert_eq!(st["slots"][5]["mode"], "off");
    }

    fn front(app: &str, title: &str) -> AppWindow {
        AppWindow { app: app.into(), app_name: "Figma".into(), title: title.into() }
    }

    #[test]
    fn long_press_on_a_free_key_makes_the_front_window_a_project() {
        let mut c = controller();
        c.on_line(r#"{"evt":"key","key":"slot","n":6,"press":"long"}"#, NOW, 0).unwrap();
        assert_eq!(c.take_mac_requests(), [MacRequest::NewProject { slot: 6 }]);
        c.project_from_window(6, Some(&front("com.figma.Desktop", "Logo Kliqtape")), None, NOW, 0).unwrap();
        let o = c.overview(NOW).unwrap();
        let id = o.slots[5].unwrap();
        let p = o.projects.iter().find(|p| p.project.id == id).unwrap();
        assert_eq!(p.project.name, "Logo Kliqtape");
        assert_eq!(o.active, Some(id));
        assert_eq!(c.project_detail(id).unwrap().windows[0].app, "com.figma.Desktop");
        // its key brings the window up
        c.on_line(r#"{"evt":"key","key":"slot","n":6,"press":"short"}"#, NOW, 0).unwrap();
        let focus = c.take_mac_requests();
        assert!(matches!(&focus[..], [MacRequest::FocusAll { windows }] if windows[0].title == "Logo Kliqtape"));
        // nothing in front: no project
        c.project_from_window(5, None, None, NOW, 0).unwrap();
        assert_eq!(c.overview(NOW).unwrap().slots[4], None);
    }

    #[test]
    fn a_window_project_manager_knows_takes_its_name_area_and_folder() {
        let mut c = controller();
        let listed = Listed {
            name: "Leitstand".into(),
            folder: "/Users/x/Developer/leitstand".into(),
            color: Some("#a855f7".into()),
        };
        let w = front(VSCODE, "Claude Code \u{2014} leitstand (Workspace)");
        c.project_from_window(6, Some(&w), Some(&listed), NOW, 0).unwrap();
        let o = c.overview(NOW).unwrap();
        let id = o.slots[5].unwrap();
        let p = &o.projects.iter().find(|p| p.project.id == id).unwrap().project;
        assert_eq!((p.name.as_str(), p.color.as_str()), ("Leitstand", "#a855f7"), "not the window title");
        assert_eq!(c.project_detail(id).unwrap().folders, ["/Users/x/Developer/leitstand"]);
        // the same repo on another key: the project moves there, no second one
        let count = o.projects.len();
        c.project_from_window(5, Some(&w), Some(&listed), NOW, 0).unwrap();
        let o = c.overview(NOW).unwrap();
        assert_eq!(o.projects.len(), count);
        assert_eq!((o.slots[4], o.slots[5]), (Some(id), None));
        assert_eq!(c.project_detail(id).unwrap().windows.len(), 1);
    }

    #[test]
    fn ending_a_project_frees_its_key_and_can_close_its_windows() {
        let mut c = controller();
        let first = c.overview(NOW).unwrap().projects[0].project.id;
        c.on_line(r#"{"evt":"knob","press":"short"}"#, NOW, 0).unwrap(); // timer of P1 runs
        c.assign_agent(1, Some(&front(VSCODE, "Claude \u{2014} leitstand")), NOW, 0).unwrap();
        c.add_window(first, Some(&front("com.figma.Desktop", "Logo")), NOW, 0).unwrap();
        // long on P1, two steps to "Beenden + Programme zu", press
        c.on_line(r#"{"evt":"key","key":"slot","n":1,"press":"long"}"#, NOW, 0).unwrap();
        c.on_line(r#"{"evt":"knob","delta":2}"#, NOW, 0).unwrap();
        c.on_line(r#"{"evt":"knob","press":"short"}"#, NOW + 60, 0).unwrap();
        let closing = c.take_mac_requests();
        assert!(matches!(&closing[..], [MacRequest::CloseAll { windows }] if windows.len() == 2 && windows[0].workspace == "leitstand"));
        let o = c.overview(NOW + 60).unwrap();
        assert_eq!(o.slots[0], None, "P1 is free");
        assert!(!o.running, "its timer stopped");
        assert_ne!(o.active, Some(first), "another project took over");
        assert!(c.project_detail(first).unwrap().windows.is_empty());
    }

    #[test]
    fn reviewer_key_starts_a_review_in_the_project_folder() {
        let mut c = controller();
        let id = c.overview(NOW).unwrap().active.unwrap();
        // no folder yet: nothing to review, the display says so
        c.on_line(r#"{"evt":"key","key":"agent","n":4,"press":"short"}"#, NOW, 0).unwrap();
        assert!(c.take_mac_requests().is_empty());
        assert_eq!(state(&c, NOW, 100)["footer"], "A4: Projekt hat keinen Ordner");
        c.add_folder(id, "/Users/x/Developer/kliqtape").unwrap();
        c.on_line(r#"{"evt":"key","key":"agent","n":4,"press":"short"}"#, NOW, 0).unwrap();
        let folder = "/Users/x/Developer/kliqtape".to_string();
        assert_eq!(c.take_mac_requests(), [MacRequest::Review { project: id, folder }]);
        // A1..A3 stay as they were: free and short is only a double beep
        c.on_line(r#"{"evt":"key","key":"agent","n":3,"press":"short"}"#, NOW, 0).unwrap();
        assert!(c.take_mac_requests().is_empty());
    }

    #[test]
    fn a_started_review_takes_a4_without_a_long_press() {
        let mut c = controller();
        let project = c.overview(NOW).unwrap().active.unwrap();
        c.review_started(project, "leitstand (Workspace)", NOW, 0).unwrap();
        let a4 = c.overview(NOW).unwrap().agents[3].clone().unwrap();
        assert_eq!(agent_label(&a4.title, &a4.workspace), REVIEW_TAB);
        assert_eq!(a4.workspace, "leitstand (Workspace)");
        assert_eq!(state(&c, NOW, 100)["footer"], "A4 Review: Cmd+V, Enter");
        // now short brings it back, long lets go
        c.on_line(r#"{"evt":"key","key":"agent","n":4,"press":"short"}"#, NOW, 0).unwrap();
        assert!(matches!(&c.take_mac_requests()[..], [MacRequest::Focus { n: 4, .. }]));
        c.on_line(r#"{"evt":"key","key":"agent","n":4,"press":"long"}"#, NOW, 0).unwrap();
        assert!(c.overview(NOW).unwrap().agents[3].is_none());
    }

    #[test]
    fn model_key_opens_vs_code_in_the_project_folder() {
        let mut c = controller();
        let id = c.overview(NOW).unwrap().active.unwrap();
        c.on_line(r#"{"evt":"key","key":"model","press":"short"}"#, NOW, 0).unwrap();
        let claude = Assistant::Claude;
        assert_eq!(c.take_mac_requests(), [MacRequest::NewWindow { folder: None, assistant: claude }]);
        c.add_folder(id, "/Users/x/Developer/kliqtape").unwrap();
        c.on_line(r#"{"evt":"key","key":"model","press":"short"}"#, NOW, 0).unwrap();
        let folder = Some("/Users/x/Developer/kliqtape".to_string());
        assert_eq!(c.take_mac_requests(), [MacRequest::NewWindow { folder, assistant: claude }]);
        // long: an empty window outside the projects
        c.on_line(r#"{"evt":"key","key":"model","press":"long"}"#, NOW, 0).unwrap();
        assert_eq!(c.take_mac_requests(), [MacRequest::EmptyWindow]);
    }

    fn hook(c: &mut Controller, v: Value, front: Option<&AppWindow>, ms: u64) -> Option<u64> {
        c.on_hook(&serde_json::from_value(v).unwrap(), front, ms).unwrap()
    }

    fn vscode(title: &str) -> AppWindow {
        AppWindow { app: VSCODE.into(), app_name: "Code".into(), title: title.into() }
    }

    #[test]
    fn claude_sessions_light_their_agent() {
        let mut c = controller();
        let dir = "/Users/x/Developer/leitstand";
        c.assign_agent(1, Some(&vscode("Fix LEDs \u{2014} leitstand")), NOW, 0).unwrap();
        c.assign_agent(2, Some(&vscode("Docs \u{2014} leitstand")), NOW, 0).unwrap();
        // Two agents on the folder: the tab in front at the prompt decides
        hook(&mut c, json!({"hook_event_name":"UserPromptSubmit","session_id":"s2","cwd":dir}), Some(&vscode("Docs \u{2014} leitstand")), 0);
        let st = state(&c, NOW, NOTICE_MS);
        assert_eq!((st["agents"][0]["mode"].as_str(), st["agents"][1]["mode"].as_str()), (Some("on"), Some("on")));
        hook(&mut c, json!({"hook_event_name":"Stop","session_id":"s2","cwd":dir}), None, 0);
        assert_eq!(state(&c, NOW, NOTICE_MS)["agents"][1]["mode"], "dim");
        assert_eq!(c.overview(NOW).unwrap().states[1], Some(AgentState::Done));
        // Unknown session on a shared folder: no guess
        hook(&mut c, json!({"hook_event_name":"Stop","session_id":"s9","cwd":dir}), None, 0);
        assert_eq!(c.overview(NOW).unwrap().states[0], None);
        // A window without a folder: the title is only the tab
        c.assign_agent(3, Some(&vscode("Firmware-Repo Leitstand")), NOW, 0).unwrap();
        hook(&mut c, json!({"hook_event_name":"UserPromptSubmit","session_id":"s3","cwd":"/Users/x"}), Some(&vscode("Firmware-Repo Leitstand")), 0);
        assert_eq!(c.overview(NOW).unwrap().states[2], Some(AgentState::Working));
        // Unlinking the agent forgets the session
        c.clear_agent(2).unwrap();
        assert_eq!(c.overview(NOW).unwrap().states[1], None);
    }

    #[test]
    fn the_device_shows_and_denies_permission_requests_but_never_approves() {
        let mut c = controller();
        let dir = "/Users/x/Developer/leitstand";
        c.assign_agent(1, Some(&vscode("Fix LEDs \u{2014} leitstand")), NOW, 0).unwrap();
        let ask = json!({"hook_event_name":"PermissionRequest","session_id":"s1","cwd":dir,
                         "tool_name":"Bash","tool_input":{"command":"git status"}});
        assert_eq!(hook(&mut c, ask.clone(), None, 0), None, "no device, no waiting");
        c.on_line(r#"{"evt":"hello","fw":"0.7.0","proto":1}"#, NOW, 0).unwrap();
        c.take_device_lines();
        let id = hook(&mut c, ask.clone(), None, 0).expect("waits");
        assert_eq!(c.take_device_lines(), [r#"{"cmd":"beep","pattern":"double"}"#]);
        let st = state(&c, NOW, NOTICE_MS);
        assert_eq!(st["footer"], "A1 Bash: git status  ! Mac / X");
        assert_eq!(st["agents"][0]["mode"], "pulse");
        // Key presses can be spoofed over USB: Bestaetigen approves nothing
        c.on_line(r#"{"evt":"key","key":"confirm","press":"short"}"#, NOW, 0).unwrap();
        assert_eq!(c.answer_for(id), None, "Bestaetigen does nothing");
        assert!(c.is_asking(id), "still open for the Mac");
        assert_eq!(state(&c, NOW, 100)["footer"], "Freigeben nur am Mac");
        c.on_line(r#"{"evt":"key","key":"cancel","press":"short"}"#, NOW, 0).unwrap();
        assert_eq!(c.answer_for(id), Some(false), "Abbrechen denies");
        assert_eq!(c.answer_for(id), None, "taken once");
        assert!(c.take_mac_requests().is_empty(), "the key answered, nothing in VS Code");
        // Answered in VS Code instead: the next event of the session clears it
        let id = hook(&mut c, ask.clone(), None, 0).unwrap();
        hook(&mut c, json!({"hook_event_name":"PostToolUse","session_id":"s1","cwd":dir}), None, 0);
        assert!(!c.is_asking(id));
        c.on_line(r#"{"evt":"key","key":"cancel","press":"short"}"#, NOW, 0).unwrap();
        assert_eq!(c.take_mac_requests(), [MacRequest::Assist(AssistAction::Reject)]);
        // Switched off in the app: Claude Code's own dialog only
        c.set_approvals(false).unwrap();
        assert_eq!(hook(&mut c, ask, None, 0), None);
        assert!(!c.overview(NOW).unwrap().approvals);
    }

    /// What the device does (firmware/src/pairing.cpp): sign over nonce and
    /// the line up to its counter.
    fn signed(key: &pairing::Key, nonce: &str, body: &str, ctr: u64) -> String {
        let signed = format!("{},\"ctr\":{ctr}", body.strip_suffix('}').unwrap());
        let sig = pairing::hmac_sha256(key, &[nonce.as_bytes(), signed.as_bytes()]);
        format!("{signed},\"sig\":\"{}\"}}", pairing::to_hex(&sig[..16]))
    }

    fn nonce_of(lines: &[String]) -> String {
        let line = lines.iter().find(|l| l.contains(r#""cmd":"session""#)).expect("session line");
        serde_json::from_str::<Value>(line).unwrap()["nonce"].as_str().unwrap().to_string()
    }

    #[test]
    fn pairing_takes_a_key_only_the_device_confirms() {
        let mut c = controller();
        assert!(c.start_pairing().is_err(), "no device");
        c.on_line(r#"{"evt":"hello","fw":"0.8.0","proto":3,"paired":false}"#, NOW, 0).unwrap();
        let nonce = nonce_of(&c.take_device_lines());
        let code = c.start_pairing().unwrap();
        let lines = c.take_device_lines();
        let key_hex = serde_json::from_str::<Value>(&lines[0]).unwrap()["key"].as_str().unwrap().to_string();
        let key: pairing::Key = pairing::from_hex(&key_hex).unwrap();
        assert_eq!(code, pairing::code(&key));
        assert_eq!(c.overview(NOW).unwrap().pairing.code, Some(code));

        // Not signed with the offered key: nothing changes
        c.on_line(&signed(&[9; 32], &nonce, r#"{"evt":"paired"}"#, 1), NOW, 0).unwrap();
        assert!(c.take_new_key().is_none());
        // The device held both keys and confirms with the new key
        c.on_line(&signed(&key, &nonce, r#"{"evt":"paired"}"#, 1), NOW, 0).unwrap();
        assert_eq!(c.take_new_key(), Some(key), "for the keychain");
        assert_eq!(c.take_new_key(), None);
        let p = c.overview(NOW).unwrap().pairing;
        assert!(p.paired && p.device_paired && p.code.is_none());

        // From now on only signed presses count, each once
        c.on_line(r#"{"evt":"key","key":"model","press":"long"}"#, NOW, 0).unwrap();
        assert!(c.take_mac_requests().is_empty(), "unsigned: ignored");
        assert_eq!(state(&c, NOW, 100)["footer"], "Ungueltige Taste ignoriert");
        let press = signed(&key, &nonce, r#"{"evt":"key","key":"model","press":"long"}"#, 2);
        c.on_line(&press, NOW, 0).unwrap();
        assert_eq!(c.take_mac_requests(), [MacRequest::EmptyWindow]);
        c.on_line(&press, NOW, 0).unwrap();
        assert!(c.take_mac_requests().is_empty(), "played again: ignored");

        // A new connection has a new nonce: old lines are worthless
        c.device_lost();
        c.on_line(&signed(&key, &nonce, r#"{"evt":"hello","fw":"0.8.0","proto":3,"paired":true}"#, 3), NOW, 0).unwrap();
        let fresh = nonce_of(&c.take_device_lines());
        assert_ne!(fresh, nonce);
        c.on_line(&signed(&key, &nonce, r#"{"evt":"key","key":"model","press":"long"}"#, 4), NOW, 0).unwrap();
        assert!(c.take_mac_requests().is_empty());
        c.on_line(&signed(&key, &fresh, r#"{"evt":"key","key":"model","press":"long"}"#, 1), NOW, 0).unwrap();
        assert_eq!(c.take_mac_requests(), [MacRequest::EmptyWindow]);
    }

    #[test]
    fn a_paired_device_approves_everyday_work_but_not_the_heavy_things() {
        let mut c = controller();
        let key: pairing::Key = [7; 32];
        c.set_pair_key(Some(key));
        c.on_line(r#"{"evt":"hello","fw":"0.8.0","proto":3,"paired":true}"#, NOW, 0).unwrap();
        let nonce = nonce_of(&c.take_device_lines());
        let dir = "/Users/x/Developer/leitstand";
        let ask = |command: &str| json!({"hook_event_name":"PermissionRequest","session_id":"s1","cwd":dir,
                                         "tool_name":"Bash","tool_input":{"command":command}});
        let confirm = |ctr| signed(&key, &nonce, r#"{"evt":"key","key":"confirm","press":"short"}"#, ctr);

        let id = hook(&mut c, ask("npm test"), None, 0).unwrap();
        assert!(state(&c, NOW, NOTICE_MS)["footer"].as_str().unwrap().ends_with("OK? / X"));
        c.on_line(&confirm(1), NOW, 0).unwrap();
        assert_eq!(c.answer_for(id), Some(true));

        let id = hook(&mut c, ask("git push origin main"), None, 0).unwrap();
        assert!(state(&c, NOW, NOTICE_MS)["footer"].as_str().unwrap().ends_with("! Mac / X"));
        c.on_line(&confirm(2), NOW, 0).unwrap();
        assert_eq!(c.answer_for(id), None, "push: only at the Mac");
        c.on_line(&signed(&key, &nonce, r#"{"evt":"key","key":"cancel","press":"short"}"#, 3), NOW, 0).unwrap();
        assert_eq!(c.answer_for(id), Some(false));

        // The Mac has a key, the device lost its own: nothing is signed
        c.device_lost();
        c.on_line(r#"{"evt":"hello","fw":"0.8.0","proto":3,"paired":false}"#, NOW, 0).unwrap();
        assert_eq!(state(&c, NOW, 100)["footer"], "Leitstand nicht gekoppelt: in der App koppeln");
        let id = hook(&mut c, ask("npm test"), None, 0).unwrap();
        c.on_line(r#"{"evt":"key","key":"confirm","press":"short"}"#, NOW, 0).unwrap();
        assert_eq!(c.answer_for(id), None);
        assert!(c.is_asking(id));

        // Unpaired on the Mac: unsigned keys work again, approving does not
        c.set_pair_key(None);
        c.on_line(r#"{"evt":"key","key":"confirm","press":"short"}"#, NOW, 0).unwrap();
        assert_eq!(c.answer_for(id), None);
        assert_eq!(state(&c, NOW, 100)["footer"], "Freigeben nur am Mac");
    }

    #[test]
    fn agents_get_the_frontmost_window_and_bring_it_back() {
        let mut c = controller();
        c.on_line(r#"{"evt":"key","key":"agent","n":2,"press":"long"}"#, NOW, 0).unwrap();
        assert_eq!(c.take_mac_requests(), [MacRequest::Assign { n: 2 }]);
        c.assign_agent(2, Some(&front(VSCODE, "main.rs \u{2014} leitstand")), NOW, 0).unwrap();
        assert_eq!(c.overview(NOW).unwrap().agents[1].as_ref().unwrap().workspace, "leitstand");
        assert_eq!(state(&c, NOW, 100)["footer"], "A2: main.rs", "named after its tab");
        assert_ne!(state(&c, NOW, NOTICE_MS)["footer"], "A2: main.rs", "notice times out");
        c.on_line(r#"{"evt":"key","key":"agent","n":2,"press":"short"}"#, NOW, 0).unwrap();
        assert_eq!(
            c.take_mac_requests(),
            [MacRequest::Focus {
                n: 2,
                window: WindowRef { app: VSCODE.into(), title: "main.rs \u{2014} leitstand".into(), workspace: "leitstand".into(), tab: true }
            }]
        );
        // long press again lets go of the window
        c.on_line(r#"{"evt":"key","key":"agent","n":2,"press":"long"}"#, NOW, 0).unwrap();
        assert!(c.overview(NOW).unwrap().agents[1].is_none());
        // nothing in front: nothing assigned, a hint instead
        c.take_device_lines();
        c.assign_agent(3, None, NOW, 0).unwrap();
        assert!(c.overview(NOW).unwrap().agents[2].is_none());
        assert_eq!(c.take_device_lines(), [r#"{"cmd":"beep","pattern":"double"}"#]);
    }

    #[test]
    fn every_project_has_its_own_agents_and_its_key_brings_them_up() {
        let mut c = controller();
        let o = c.overview(NOW).unwrap();
        let (first, second) = (o.projects[0].project.id, o.projects[1].project.id);
        c.assign_agent(1, Some(&front(VSCODE, "Claude-Sitzung A")), NOW, 0).unwrap();
        c.assign_agent(3, Some(&front("com.apple.Terminal", "Claude-Sitzung B")), NOW, 0).unwrap();
        c.on_line(r#"{"evt":"key","key":"slot","n":2,"press":"short"}"#, NOW, 0).unwrap();
        assert_eq!(c.overview(NOW).unwrap().active, Some(second));
        assert!(c.overview(NOW).unwrap().agents.iter().all(Option::is_none), "P2 has no agents yet");
        assert_eq!(state(&c, NOW, 0)["agents"][0]["mode"], "off");
        c.take_mac_requests();
        c.on_line(r#"{"evt":"key","key":"slot","n":1,"press":"short"}"#, NOW, 0).unwrap();
        assert_eq!(c.overview(NOW).unwrap().active, Some(first));
        let focus = c.take_mac_requests();
        assert!(
            matches!(&focus[..], [MacRequest::FocusAll { windows }]
                if windows.iter().map(|w| w.title.as_str()).collect::<Vec<_>>() == ["Claude-Sitzung A", "Claude-Sitzung B"]
                    && windows[1].app == "com.apple.Terminal")
        );
        assert_eq!(state(&c, NOW, 0)["agents"][0]["mode"], "on");
    }

    #[test]
    fn window_titles_give_the_folder() {
        assert_eq!(workspace_from_title("main.rs \u{2014} leitstand").as_deref(), Some("leitstand"));
        assert_eq!(
            workspace_from_title("\u{25cf} main.rs \u{2014} leitstand \u{2014} Visual Studio Code").as_deref(),
            Some("leitstand")
        );
        assert_eq!(workspace_from_title("kliqtape").as_deref(), Some("kliqtape"));
        assert_eq!(workspace_from_title("Visual Studio Code"), None);
        assert_eq!(workspace_from_title(""), None);
    }

    #[test]
    fn projects_take_the_colour_of_their_vs_code_profile() {
        let mut c = controller();
        let id = c.overview(NOW).unwrap().projects[0].project.id;
        c.add_folder(id, "/Users/x/Developer/leitstand").unwrap();
        // A workspace with roots inside the project folder
        let roots = ["/Users/x/Developer/leitstand".to_string(), "/Users/x/Developer/leitstand/firmware".to_string()];
        assert!(c.profile_color(&roots, "#4a2a6b").unwrap());
        assert_eq!(c.overview(NOW).unwrap().projects[0].project.color, "#9e40ff");
        assert!(!c.profile_color(&roots, "#4a2a6b").unwrap(), "same colour, nothing to do");
        assert!(!c.profile_color(&["/Users/x/elsewhere".into()], "#6b1f26").unwrap());
        assert!(!c.profile_color(&roots, "kaputt").unwrap());
    }

    #[test]
    fn colours_can_be_changed_and_are_checked() {
        let mut c = controller();
        let mut colors = Colors::default();
        colors.agents[0] = "#123456".into();
        colors.pause = "#ffee00".into();
        c.set_colors(colors.clone()).unwrap();
        c.assign_agent(1, Some(&front(VSCODE, "leitstand")), NOW, 0).unwrap(); // free agents stay dark
        let st = state(&c, NOW, 0);
        assert_eq!(st["agents"][0]["color"], "#123456");
        assert_eq!(st["fkeys"]["pause"], "#ffee00");
        colors.model = "blau".into();
        assert!(c.set_colors(colors).is_err());
        assert_eq!(c.overview(NOW).unwrap().colors.model, "#0000ff", "unchanged after a refused change");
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
    fn the_freigabe_runs_on_the_mac_and_shows_in_the_footer() {
        let mut c = controller();
        assert!(state(&c, NOW, 100).get("window").is_none(), "nothing open: footer stays empty");
        c.on_line(r#"{"evt":"key","key":"confirm","press":"long"}"#, NOW, 0).unwrap();
        c.on_line(r#"{"evt":"knob","delta":1}"#, NOW, 0).unwrap();
        c.on_line(r#"{"evt":"key","key":"confirm","press":"short"}"#, NOW, 0).unwrap();
        assert_eq!(c.take_mac_requests(), [MacRequest::OpenRelease { minutes: 30, targets: "github".into() }]);
        c.on_line(r#"{"evt":"key","key":"confirm","press":"long"}"#, NOW, 0).unwrap();
        c.on_line(r#"{"evt":"key","key":"cancel","press":"short"}"#, NOW, 0).unwrap();
        assert_eq!(c.take_mac_requests(), [MacRequest::CloseRelease]);

        // What `freigabe` wrote; minutes are rounded up, the label is cut
        let r = parse_release(&format!(r#"{{"until": {}, "label": "GitHub, Pi"}}"#, NOW + 11 * 60 + 5)).unwrap();
        c.set_release(Some(r));
        let st = state(&c, NOW, 100);
        assert_eq!(st["window"], json!({"label": "SSH GitHub, Pi", "remaining": "12 min"}));
        c.set_release(Some(Release { label: "GitHub, Pi, KI-Server, WeddingKids".into(), until: NOW + 30 }));
        let st = state(&c, NOW, 100);
        assert_eq!(st["window"]["label"].as_str().unwrap().len(), 24);
        assert_eq!(st["window"]["remaining"], "<1 min");
        // over: empty again, also for a file that is broken or left behind
        assert!(state(&c, NOW + 31, 100).get("window").is_none());
        assert_eq!(parse_release("kaputt"), None);
        assert_eq!(parse_release(r#"{"until": 5, "label": ""}"#), None);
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

    #[test]
    fn a_key_from_the_keychain_after_hello_still_signs_this_connection() {
        let mut c = controller();
        let key: pairing::Key = [7; 32];
        c.begin_key_load();
        c.on_line(r#"{"evt":"hello","fw":"0.8.0","proto":3,"paired":true}"#, NOW, 0).unwrap();
        let nonce = nonce_of(&c.take_device_lines());
        assert_eq!(state(&c, NOW, 100)["footer"], "Schluesselbund am Mac erlauben");
        assert!(c.overview(NOW).unwrap().pairing.loading);

        // Meanwhile the device counts as unpaired: it approves nothing
        let dir = "/Users/x/Developer/leitstand";
        let ask = json!({"hook_event_name":"PermissionRequest","session_id":"s1","cwd":dir,
                         "tool_name":"Bash","tool_input":{"command":"npm test"}});
        let confirm = |ctr| signed(&key, &nonce, r#"{"evt":"key","key":"confirm","press":"short"}"#, ctr);
        let id = hook(&mut c, ask.clone(), None, 0).unwrap();
        c.on_line(&confirm(1), NOW, 0).unwrap();
        assert_eq!(c.answer_for(id), None);
        // Denying works unpaired too
        c.on_line(&signed(&key, &nonce, r#"{"evt":"key","key":"cancel","press":"short"}"#, 2), NOW, 0).unwrap();
        assert_eq!(c.answer_for(id), Some(false));

        // The user allowed the keychain: later presses are checked and count
        c.key_loaded(Some(key));
        assert!(!c.overview(NOW).unwrap().pairing.loading);
        let id = hook(&mut c, ask, None, 0).unwrap();
        c.on_line(&confirm(3), NOW, 0).unwrap();
        assert_eq!(c.answer_for(id), Some(true));
    }

    #[test]
    fn a_pairing_while_the_keychain_waits_keeps_the_new_key() {
        let mut c = controller();
        c.begin_key_load();
        c.on_line(r#"{"evt":"hello","fw":"0.8.0","proto":3,"paired":false}"#, NOW, 0).unwrap();
        let nonce = nonce_of(&c.take_device_lines());
        c.start_pairing().unwrap();
        // The keychain answers while the device still waits for both keys
        c.key_loaded(Some([1; 32]));
        assert!(!c.overview(NOW).unwrap().pairing.paired, "the old key must not replace the pairing");

        // Or only after the device confirmed: the new key stays, waiting ends
        let mut c = controller();
        c.begin_key_load();
        c.on_line(r#"{"evt":"hello","fw":"0.8.0","proto":3,"paired":false}"#, NOW, 0).unwrap();
        let nonce2 = nonce_of(&c.take_device_lines());
        assert_ne!(nonce, nonce2);
        c.start_pairing().unwrap();
        let lines = c.take_device_lines();
        let key_hex = serde_json::from_str::<Value>(&lines[0]).unwrap()["key"].as_str().unwrap().to_string();
        let key: pairing::Key = pairing::from_hex(&key_hex).unwrap();
        c.on_line(&signed(&key, &nonce2, r#"{"evt":"paired"}"#, 1), NOW, 0).unwrap();
        let p = c.overview(NOW).unwrap().pairing;
        assert!(p.paired && !p.loading, "paired, no longer waiting for the keychain");
        c.key_loaded(Some([1; 32]));
        let confirm = signed(&key, &nonce2, r#"{"evt":"key","key":"confirm","press":"short"}"#, 2);
        c.on_line(&confirm, NOW, 0).unwrap();
        assert_ne!(state(&c, NOW, 100)["footer"], "Ungueltige Taste ignoriert", "still the new key");
    }

    #[test]
    fn unpairing_while_the_keychain_waits_stays_unpaired() {
        let mut c = controller();
        c.begin_key_load();
        c.set_pair_key(None);
        c.key_loaded(Some([1; 32]));
        assert!(!c.overview(NOW).unwrap().pairing.paired);
    }

    #[test]
    fn session_lasts_from_hello_until_the_device_is_lost() {
        let mut c = controller();
        c.set_pair_key(Some([7; 32]));
        assert!(!c.has_session(), "no hello yet: the device link must retry");
        c.on_line(r#"{"evt":"key","key":"confirm","press":"short"}"#, NOW, 0).unwrap();
        assert!(!c.has_session(), "only a hello starts a session");
        c.on_line(r#"{"evt":"hello","fw":"0.8.0","proto":3,"paired":true}"#, NOW, 0).unwrap();
        assert!(c.has_session());
        c.device_lost();
        assert!(!c.has_session());
    }
}
