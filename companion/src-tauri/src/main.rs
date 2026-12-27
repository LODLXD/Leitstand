// Leitstand Mac app: menu bar, window, the USB link to the device and what
// the keys do on the Mac. Everything that decides something lives in leitstand-core;
// this file only moves bytes, runs threads and wires up Tauri.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod bridge;
mod hooks;
mod keychain;
mod mac;

use std::io::{ErrorKind, Read, Write};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use leitstand_core::assist::{REVIEW_TAB, tab_label};
use leitstand_core::changelog::Versions;
use leitstand_core::colors::Colors;
use leitstand_core::controller::{
    Calendar, Controller, DeviceSettings, MacRequest, Overview, ProjectDetail, RELEASE_FILE, Release, WindowRef,
    parse_release,
};
use leitstand_core::project_manager::{self, Listed};
use leitstand_core::store::{AppWindow, Project, Store, VSCODE};
use leitstand_core::time::clock;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};

const TRAY_ID: &str = "leitstand";
/// Keep the device "online": it shows "Nicht verbunden" after 5 s silence.
const STATE_EVERY: Duration = Duration::from_secs(1);
const HEARTBEAT_EVERY: Duration = Duration::from_secs(5);
/// The firmware greets within a loop pass of the port opening; well past
/// that, the hello was lost and the port is opened again.
const HELLO_WAIT: Duration = Duration::from_secs(3);
/// How often the device link checks that macOS still lists its port.
const PORT_CHECK_EVERY: Duration = Duration::from_secs(2);
/// A loop pass takes about 20 ms; when the wall clock moved this much more
/// than the monotonic one, the Mac slept in between.
const SLEEP_GAP: Duration = Duration::from_secs(2);

#[derive(Clone)]
pub struct Shared {
    controller: Arc<Mutex<Controller>>,
    started: Instant,
}

impl Shared {
    pub fn lock(&self) -> MutexGuard<'_, Controller> {
        // A panic in one thread must not take the whole app down with it
        self.controller.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Monotonic milliseconds for animations and timeouts.
    pub fn ms(&self) -> u64 {
        self.started.elapsed().as_millis() as u64
    }
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

type Res<T> = Result<T, String>;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

// --- commands for the window ---

#[tauri::command]
fn overview(state: State<Shared>) -> Res<Overview> {
    state.lock().overview(now()).map_err(err)
}

#[tauri::command]
fn start(state: State<Shared>, id: i64) -> Res<()> {
    state.lock().start(id, now()).map_err(err)
}

#[tauri::command]
fn stop(state: State<Shared>) -> Res<()> {
    state.lock().stop(now()).map_err(err)
}

fn check_project(name: &str, color: &str) -> Res<()> {
    if name.trim().is_empty() || name.chars().count() > 32 {
        return Err("Der Name braucht 1 bis 32 Zeichen.".into());
    }
    let hex = color.strip_prefix('#').unwrap_or("");
    if hex.len() != 6 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err("Die Farbe muss als #rrggbb angegeben sein.".into());
    }
    Ok(())
}

#[tauri::command]
fn add_project(state: State<Shared>, name: String, color: String, slot: Option<u8>) -> Res<i64> {
    check_project(&name, &color)?;
    state.lock().add_project(name.trim(), &color, slot).map_err(err)
}

#[tauri::command]
fn update_project(state: State<Shared>, id: i64, name: String, color: String) -> Res<()> {
    check_project(&name, &color)?;
    state.lock().update_project(id, name.trim(), &color).map_err(err)
}

#[tauri::command]
fn archive_project(state: State<Shared>, id: i64) -> Res<()> {
    state.lock().archive_project(id, now()).map_err(err)
}

#[tauri::command]
fn archived_projects(state: State<Shared>) -> Res<Vec<Project>> {
    state.lock().archived_projects().map_err(err)
}

#[tauri::command]
fn delete_project(state: State<Shared>, id: i64) -> Res<()> {
    state.lock().delete_project(id).map_err(err)
}

#[tauri::command]
fn restore_project(state: State<Shared>, id: i64) -> Res<()> {
    state.lock().restore_project(id).map_err(err)
}

#[tauri::command]
fn resume_after_sleep(state: State<Shared>, keep: bool) -> Res<()> {
    state.lock().resume_after_sleep(keep, now()).map_err(err)
}

#[tauri::command]
fn dismiss_sleep(state: State<Shared>) {
    state.lock().dismiss_sleep();
}

#[tauri::command]
fn project_detail(state: State<Shared>, id: i64) -> Res<ProjectDetail> {
    state.lock().project_detail(id).map_err(err)
}

#[tauri::command]
fn add_folder(state: State<Shared>, id: i64, path: String) -> Res<()> {
    state.lock().add_folder(id, &path).map_err(err)
}

#[tauri::command]
fn remove_folder(state: State<Shared>, id: i64, path: String) -> Res<()> {
    state.lock().remove_folder(id, &path).map_err(err)
}

#[tauri::command]
fn set_slot(state: State<Shared>, slot: u8, project: Option<i64>) -> Res<()> {
    state.lock().set_slot(slot, project).map_err(err)
}

#[tauri::command]
fn clear_agent(state: State<Shared>, n: u8) -> Res<()> {
    state.lock().clear_agent(n).map_err(err)
}

/// "Fenster zeigen" in the window: same as a short press on the agent key.
#[tauri::command]
fn focus_agent(state: State<Shared>, n: u8) -> Res<()> {
    let agent = state
        .lock()
        .overview(now())
        .map_err(err)?
        .agents
        .get(n as usize - 1)
        .cloned()
        .flatten()
        .ok_or("Dieser Agent hat noch kein Fenster.")?;
    show_agent(&WindowRef::from(&agent)).map_err(|e| {
        log(&format!("focus A{n} {}: {e}", agent.title));
        format!("Fenster „{}“: {e}", agent.workspace)
    })
}

/// Brings the VS Code window named `workspace` to the front.
fn raise_vscode(workspace: &str) {
    let w = WindowRef { app: VSCODE.into(), title: String::new(), workspace: workspace.into(), tab: false };
    if let Err(e) = mac::raise_window(&w) {
        log(&format!("raise {workspace}: {e}"));
    }
}

/// The tab of an agent: the first part of its title, or all of it in a
/// window without a folder.
fn label_of(w: &WindowRef) -> String {
    tab_label(&w.title).unwrap_or_else(|| w.title.clone())
}

/// An agent's window to the front. In VS Code only the Leitstand extension
/// selects the tab; the app then raises the window, whose title now starts
/// with that tab. The app never types into VS Code (docs/DECISIONS.md,
/// 05.12.2026): without the extension the key says so instead.
fn show_agent(w: &WindowRef) -> Result<(), String> {
    if w.app != VSCODE {
        return mac::raise_window(w);
    }
    let b = bridge();
    if b.windows() == 0 {
        return Err("VS-Code-Erweiterung nicht verbunden".into());
    }
    let label = label_of(w);
    // The reviewer is not a tab but Antigravity's panel
    if label == REVIEW_TAB {
        mac::raise_window(w)?;
        if b.run_in(&w.workspace, "focus_gemini") != Some(true) {
            log(&format!("gemini panel not shown in {}", w.workspace));
        }
        return Ok(());
    }
    let target = WindowRef { app: VSCODE.into(), title: label.clone(), workspace: w.workspace.clone(), tab: true };
    if b.show(&w.workspace, &label) == Some(true) {
        return mac::raise_window(&target);
    }
    // At least the window, if it can be found by its folder
    let _ = mac::raise_window(&WindowRef { title: String::new(), ..target });
    Err(format!("Tab {label} nicht gefunden"))
}

/// The windows of a project key, each once and without tab changes.
fn raise_project(windows: Vec<WindowRef>) {
    let mut seen = std::collections::HashSet::new();
    // Agents in one VS Code window share it: raise that window once
    let once: Vec<WindowRef> = windows
        .into_iter()
        .filter(|w| seen.insert(if w.app == VSCODE { (w.app.clone(), w.workspace.clone()) } else { (w.app.clone(), w.title.clone()) }))
        .collect();
    // The first (A1) ends on top
    for w in once.into_iter().rev() {
        let w = if w.app == VSCODE { WindowRef { title: label_of(&w), ..w } } else { w };
        if let Err(e) = mac::raise_window(&w) {
            log(&format!("raise {}: {e}", w.title));
        }
    }
}

/// Ending a project with its programs. VS Code through the extension (an
/// agent's tab, or the whole project window), other apps by their close
/// button.
fn close_project(windows: Vec<WindowRef>) {
    let (code, other): (Vec<_>, Vec<_>) = windows.into_iter().partition(|w| w.app == VSCODE);
    for w in code {
        let done = if w.tab { bridge().close_tab(&w.workspace, &label_of(&w)) } else { bridge().close_window(&w.title) };
        if done != Some(true) {
            log(&format!("close {}: not closed", w.title));
        }
    }
    for (title, e) in mac::close_all(&other) {
        log(&format!("close {title}: {e}"));
    }
}

static BRIDGE: std::sync::OnceLock<bridge::Bridge> = std::sync::OnceLock::new();

fn bridge() -> &'static bridge::Bridge {
    BRIDGE.get_or_init(bridge::Bridge::default)
}

/// For the Tasten view: what is connected.
#[tauri::command]
fn assist_status(state: State<Shared>) -> serde_json::Value {
    serde_json::json!({
        "windows": bridge().windows(),
        "hooks": hooks::installed(),
        "approvals": state.lock().approvals(),
    })
}

#[tauri::command]
fn set_claude_hooks(on: bool) -> Res<()> {
    hooks::set(on)
}

#[tauri::command]
fn set_approvals(state: State<Shared>, on: bool) -> Res<()> {
    state.lock().set_approvals(on).map_err(err)
}

/// Offers a new key to the device; returns the code to compare. The key
/// goes to the keychain once the device confirmed it (serial loop).
#[tauri::command]
fn start_pairing(state: State<Shared>) -> Res<String> {
    state.lock().start_pairing()
}

/// Forgets the key on this Mac: key presses count unsigned again, and the
/// device approves nothing until the next pairing.
#[tauri::command]
fn unpair(state: State<Shared>) -> Res<()> {
    keychain::delete()?;
    state.lock().set_pair_key(None);
    Ok(())
}

#[tauri::command]
fn remove_window(state: State<Shared>, project: i64, app: String, title: String) -> Res<()> {
    state.lock().remove_window(project, &app, &title).map_err(err)
}

#[tauri::command]
fn set_colors(state: State<Shared>, colors: Colors) -> Res<()> {
    state.lock().set_colors(colors).map_err(err)
}

#[tauri::command]
fn calendar(state: State<Shared>, from: i64, to: i64) -> Res<Calendar> {
    state.lock().calendar(from, to, now()).map_err(err)
}

#[tauri::command]
fn add_entry(state: State<Shared>, project: i64, start: i64, end: i64) -> Res<i64> {
    state.lock().add_entry(project, start, end, now()).map_err(err)
}

#[tauri::command]
fn update_entry(state: State<Shared>, id: i64, project: i64, start: i64, end: i64) -> Res<()> {
    state.lock().update_entry(id, project, start, end, now()).map_err(err)
}

#[tauri::command]
fn delete_entry(state: State<Shared>, id: i64) -> Res<()> {
    state.lock().delete_entry(id).map_err(err)
}

#[tauri::command]
fn device_settings(state: State<Shared>) -> DeviceSettings {
    state.lock().device_settings()
}

#[tauri::command]
fn set_device_settings(state: State<Shared>, settings: DeviceSettings) -> Res<()> {
    state.lock().set_device_settings(settings).map_err(err)
}

#[tauri::command]
fn data_folder(app: AppHandle) -> Res<String> {
    app.path().app_data_dir().map(|p| p.display().to_string()).map_err(err)
}

/// Both changelogs are built into the app, so the settings show what this
/// build contains without reading files.
#[tauri::command]
fn versions() -> Versions {
    Versions::new(env!("CARGO_PKG_VERSION"), include_str!("../../CHANGELOG.md"), include_str!("../../../CHANGELOG.md"))
}

// --- device link ---

/// The Leitstand shows up as a USB modem. The first one wins; with two such
/// devices plugged in this needs a choice in the settings (later).
fn find_port() -> Option<String> {
    let ports = serialport::available_ports().ok()?;
    ports.into_iter().map(|p| p.port_name).find(|n| n.starts_with("/dev/cu.usbmodem"))
}

fn device_loop(shared: Shared, app: AppHandle) {
    loop {
        let Some(name) = find_port() else {
            thread::sleep(Duration::from_secs(1));
            continue;
        };
        let mut port = match serialport::new(&name, 115_200).timeout(Duration::from_millis(20)).open() {
            Ok(port) => port,
            Err(e) => {
                log(&format!("device: {name} not opened: {e}"));
                thread::sleep(Duration::from_secs(1));
                continue;
            }
        };
        // The firmware greets with "hello" when it sees the port opened. DTR
        // off first, so it sees a new open even if it missed the last close
        // (the Mac slept with the port open).
        let _ = port.write_data_terminal_ready(false);
        thread::sleep(Duration::from_millis(50));
        let _ = port.write_data_terminal_ready(true);
        log(&format!("device: {name} opened"));

        let opened_at = Instant::now();
        let mut buffer: Vec<u8> = Vec::new();
        let mut last_sent = String::new();
        let mut last_sent_at = Instant::now() - STATE_EVERY;
        let mut release_read_at = Instant::now() - STATE_EVERY;
        let mut port_checked_at = Instant::now();
        let mut greeted = false;
        let mut pass_mono = Instant::now();
        let mut pass_wall = SystemTime::now();
        let reason = 'connected: loop {
            let mut chunk = [0u8; 512];
            match port.read(&mut chunk) {
                // A timeout is Err(TimedOut); 0 bytes from a readable port is
                // end of file: the device is gone
                Ok(0) => break 'connected "end of file".to_string(),
                Ok(n) => buffer.extend_from_slice(&chunk[..n]),
                Err(e) if e.kind() == ErrorKind::TimedOut => {}
                Err(e) => break 'connected format!("read: {e}"),
            }
            // After sleep the open port can go quiet without an error: the
            // device then waits for a session forever and its keys do nothing.
            // Instant stands still while the Mac sleeps, the wall clock does
            // not, so a gap between them means it slept: start over, even if
            // the port kept its name.
            let wall = SystemTime::now().duration_since(pass_wall).unwrap_or_default();
            if wall.saturating_sub(pass_mono.elapsed()) >= SLEEP_GAP {
                break 'connected format!("Mac slept {} s", wall.as_secs());
            }
            pass_mono = Instant::now();
            pass_wall = SystemTime::now();
            // The port went away, or came back under another name
            if port_checked_at.elapsed() >= PORT_CHECK_EVERY {
                port_checked_at = Instant::now();
                if find_port().as_deref() != Some(name.as_str()) {
                    break 'connected "port gone".to_string();
                }
            }

            let mut outgoing = Vec::new();
            let requests;
            let new_key;
            {
                let mut c = shared.lock();
                while let Some(pos) = buffer.iter().position(|b| *b == b'\n') {
                    let line: Vec<u8> = buffer.drain(..=pos).collect();
                    if let Err(e) = c.on_line(&String::from_utf8_lossy(&line), now(), shared.ms()) {
                        eprintln!("leitstand: {e}");
                    }
                }
                // Garbage without line ends must not grow forever
                if buffer.len() > 4096 {
                    buffer.clear();
                }
                // Checked after the lines above, so a hello read in this pass counts
                if !greeted && c.has_session() {
                    greeted = true;
                    log(&format!("device: hello after {} ms", opened_at.elapsed().as_millis()));
                }
                if !greeted && opened_at.elapsed() >= HELLO_WAIT {
                    drop(c);
                    break 'connected "no hello".to_string();
                }
                c.tick(shared.ms());
                outgoing.extend(c.take_device_lines());
                requests = c.take_mac_requests();
                new_key = c.take_new_key();
                if let Some(request) = c.take_window_request() {
                    show_window(&app);
                    // The window switches to the project or the new-project form
                    let _ = app.emit("navigate", request);
                }
            }
            if let Some(key) = new_key {
                match keychain::store(&key) {
                    Ok(()) => log("paired with the device"),
                    Err(e) => {
                        log(&format!("pairing: {e}"));
                        // Not kept: unpaired again rather than lost after a restart
                        shared.lock().set_pair_key(None);
                        shared.lock().notify("Koppeln: Schluesselbund ging nicht", shared.ms());
                    }
                }
            }
            // AppleScript takes a moment; never hold up the device loop for it
            for request in requests {
                let s = shared.clone();
                thread::spawn(move || run_mac_request(request, &s));
            }
            // The Freigabe in the footer: `freigabe` may run from a terminal
            // too, so its status file is the truth, read once a second
            if release_read_at.elapsed() >= STATE_EVERY {
                release_read_at = Instant::now();
                shared.lock().set_release(read_release());
            }
            if let Ok(state) = shared.lock().state_line(now(), shared.ms())
                && (state != last_sent || last_sent_at.elapsed() >= STATE_EVERY)
            {
                outgoing.push(state.clone());
                last_sent = state;
                last_sent_at = Instant::now();
            }
            for line in outgoing {
                if let Err(e) = port.write_all(format!("{line}\n").as_bytes()) {
                    break 'connected format!("write: {e}");
                }
            }
        };
        log(&format!("device: {name} closed ({reason})"));
        drop(port);
        shared.lock().device_lost();
        thread::sleep(Duration::from_secs(1));
    }
}

/// The open Freigabe-Fenster from the status file of `freigabe`, if any.
fn read_release() -> Option<Release> {
    let home = std::env::var("HOME").ok()?;
    let text = std::fs::read_to_string(std::path::Path::new(&home).join(RELEASE_FILE)).ok()?;
    parse_release(&text)
}

/// Where `log` writes: set once at startup.
static LOG: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();

/// A line in leitstand.log next to the database, to find out why a key did
/// not do what it should (the app has no console). Kept small.
fn log(line: &str) {
    let Some(path) = LOG.get() else { return };
    if std::fs::metadata(path).map(|m| m.len() > 200_000).unwrap_or(false) {
        let _ = std::fs::remove_file(path);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{} {line}", now());
    }
}

/// Carries out a key on the Mac and reports the result to the device footer.
fn run_mac_request(request: MacRequest, shared: &Shared) {
    // Keys that use the frontmost window read it first, outside the lock
    let front = || match mac::front_window() {
        Ok(w) => {
            log(&format!("front window: {w:?}"));
            Ok(w)
        }
        Err(e) => {
            log(&format!("front window: {e}"));
            shared.lock().notify(&e, shared.ms());
            Err(())
        }
    };
    let report = |what: &str, r: Result<(), leitstand_core::store::Error>| {
        if let Err(e) = r {
            log(&format!("{what}: {e}"));
            shared.lock().notify(&e.to_string(), shared.ms());
        }
    };
    match request {
        MacRequest::NewWindow { folder, assistant } => {
            // The project's window is open: a new chat there instead of a
            // second window (VS Code would only bring the first one back)
            let open = folder.as_deref().and_then(|f| bridge().workspace_of_folder(f));
            if let Some(ws) = open {
                raise_vscode(&ws);
                if bridge().run_in(&ws, assistant.new_chat()) != Some(true) {
                    shared.lock().notify("Neuer Chat ging nicht", shared.ms());
                }
                return;
            }
            if let Err(e) = mac::new_window(folder.as_deref()) {
                log(&format!("new window: {e}"));
                shared.lock().notify(&e, shared.ms());
            } else if let Some(f) = folder {
                bridge().queue(&f, assistant.new_chat());
            }
        }
        MacRequest::Review { project, folder } => {
            if let Some(ws) = bridge().workspace_of_folder(&folder) {
                raise_vscode(&ws);
                if bridge().run_in(&ws, "review") == Some(true) {
                    // Only now: the chat is open and the request on the clipboard.
                    // The lock is released before `report`, which locks again.
                    let r = shared.lock().review_started(project, &ws, now(), shared.ms());
                    report("review", r);
                } else {
                    shared.lock().notify("A4: Gemini ging nicht (Antigravity da?)", shared.ms());
                }
                return;
            }
            // No window yet: the review starts once it is open. A4 stays free,
            // because nobody knows yet whether that works.
            if let Err(e) = mac::new_window(Some(&folder)) {
                log(&format!("new window: {e}"));
                shared.lock().notify(&e, shared.ms());
            } else {
                bridge().queue(&folder, "review");
                shared.lock().notify("A4: Pruefung startet im neuen Fenster", shared.ms());
            }
        }
        MacRequest::EmptyWindow => {
            if let Err(e) = mac::new_empty_window() {
                log(&format!("empty window: {e}"));
                shared.lock().notify(&e, shared.ms());
            }
        }
        MacRequest::Focus { n, window } => {
            if let Err(e) = show_agent(&window) {
                log(&format!("focus A{n} {}: {e}", window.title));
                shared.lock().window_missing(n, &window.workspace, shared.ms());
            }
        }
        MacRequest::FocusAll { windows } => {
            raise_project(windows);
        }
        MacRequest::Assist(action) => {
            let text = match bridge().run_front(action.name()) {
                None => Some("VS-Code-Erweiterung fehlt"),
                Some(false) => Some("In VS Code nichts zu tun"),
                Some(true) => None,
            };
            if let Some(t) = text {
                shared.lock().notify(t, shared.ms());
            }
        }
        MacRequest::CloseAll { windows } => {
            close_project(windows);
        }
        MacRequest::Assign { n } => {
            if let Ok(mut w) = front() {
                // VS Code: the extension names the tab in front; the window
                // title is not reliable (shortened, profile, app name)
                if let Some(win) = w.as_mut().filter(|w| w.app == VSCODE)
                    && let Some((label, ws)) = bridge().front_tab()
                {
                    win.title = if ws.is_empty() { label } else { format!("{label} \u{2014} {ws}") };
                }
                let r = shared.lock().assign_agent(n, w.as_ref(), now(), shared.ms());
                report("assign", r);
            }
        }
        MacRequest::NewProject { slot } => {
            if let Ok(w) = front() {
                // Read outside the lock: the bridge and the file are slow
                let listed = w.as_ref().and_then(listed_project);
                let r = shared.lock().project_from_window(slot, w.as_ref(), listed.as_ref(), now(), shared.ms());
                report("new project", r);
            }
        }
        MacRequest::OpenRelease { minutes, targets } => {
            // Waits for the YubiKey touches (one per target), so in this thread
            let mut args = vec![format!("{minutes}m")];
            args.extend(targets.split_whitespace().map(str::to_string));
            let text = match mac::freigabe(&args) {
                Ok(()) => "Freigabe offen".to_string(),
                Err(e) => {
                    log(&format!("freigabe: {e}"));
                    e
                }
            };
            shared.lock().notify(&text, shared.ms());
        }
        MacRequest::CloseRelease => {
            let text = match mac::freigabe(&["zu".to_string()]) {
                Ok(()) => "Freigabe geschlossen".to_string(),
                Err(e) => {
                    log(&format!("freigabe zu: {e}"));
                    e
                }
            };
            shared.lock().notify(&text, shared.ms());
        }
        MacRequest::AddWindow { project } => {
            if let Ok(w) = front() {
                let r = shared.lock().add_window(project, w.as_ref(), now(), shared.ms());
                report("add window", r);
            }
        }
    }
}

/// The Project Manager entry of a VS Code window, through the folders the
/// extension reported for it. `None` for other apps, without the extension
/// or when the list does not know the folder.
fn listed_project(w: &AppWindow) -> Option<Listed> {
    if w.app != VSCODE {
        return None;
    }
    let (workspace, folders) = bridge().folders_in_title(&w.title)?;
    let home = std::env::var("HOME").ok()?;
    let json = std::fs::read_to_string(std::path::Path::new(&home).join(project_manager::PROJECTS_FILE)).ok()?;
    let listed = project_manager::find(&json, &folders, &home);
    log(&format!("project manager: {workspace} -> {:?}", listed.as_ref().map(|l| &l.name)));
    listed
}

/// Heartbeat for the running entry and the menu bar title,
/// also without a device (the timer can run from the window alone).
fn clock_loop(shared: Shared, app: AppHandle) {
    let mut last_heartbeat = Instant::now();
    let mut last_tick = now();
    let mut woke;
    loop {
        let overview = {
            let mut c = shared.lock();
            // Before the heartbeat, or it would stretch the entry over the sleep
            let t = now();
            woke = c.check_sleep(last_tick, t).unwrap_or(false);
            last_tick = t;
            if last_heartbeat.elapsed() >= HEARTBEAT_EVERY {
                let _ = c.heartbeat(now());
                last_heartbeat = Instant::now();
            }
            c.overview(now()).ok()
        };
        if let (Some(o), Some(tray)) = (overview, app.tray_by_id(TRAY_ID)) {
            let title = match o.projects.iter().find(|p| Some(p.project.id) == o.active) {
                // Same number as the window and the device: today's total for the project
                Some(p) if o.running => format!("{} {}", short(&p.project.name), clock(p.today)),
                Some(p) if o.slept.is_some() => format!("{} pausiert", short(&p.project.name)),
                Some(p) => format!("{} gestoppt", short(&p.project.name)),
                None => String::new(),
            };
            let _ = tray.set_title(Some(title));
        }
        if woke {
            // The window asks whether the sleep was work
            show_window(&app);
        }
        thread::sleep(Duration::from_secs(1));
    }
}

fn short(name: &str) -> String {
    let mut s: String = name.chars().take(14).collect();
    if name.chars().count() > 14 {
        s.push('…');
    }
    s
}

fn show_window(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

fn main() {
    // Claude Code calls the app as a hook: hand over and quit, no window
    if std::env::args().nth(1).as_deref() == Some("--hook") {
        bridge::run_hook();
        return;
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            // Menu bar app: no Dock icon, the window opens from the menu bar
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let _ = LOG.set(dir.join("leitstand.log"));
            let store = Store::open(&dir.join("leitstand.sqlite")).map_err(|e| e.to_string())?;
            let mut controller = Controller::new(store).map_err(|e| e.to_string())?;
            // After an update macOS asks before it gives out the key (the
            // keychain binds it to one build without an Apple team ID). Do
            // not wait for that: the device connects at once and counts as
            // unpaired until the key is there (docs/DECISIONS.md, 5.12.2026).
            controller.begin_key_load();
            let shared = Shared { controller: Arc::new(Mutex::new(controller)), started: Instant::now() };
            let key_shared = shared.clone();
            thread::spawn(move || {
                let key = keychain::load();
                log(if key.is_some() { "pairing key loaded" } else { "no pairing key in the keychain" });
                key_shared.lock().key_loaded(key);
            });
            app.manage(shared.clone());
            if let Err(e) = bridge().start(shared.clone()) {
                log(&format!("bridge: {e}"));
            }

            let open = MenuItem::with_id(app, "open", "Leitstand öffnen", true, None::<&str>)?;
            let toggle = MenuItem::with_id(app, "toggle", "Timer starten oder stoppen", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Beenden", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open, &toggle, &PredefinedMenuItem::separator(app)?, &quit])?;
            let tray_shared = shared.clone();
            TrayIconBuilder::with_id(TRAY_ID)
                .icon(app.default_window_icon().cloned().expect("bundle icon"))
                .menu(&menu)
                .on_menu_event(move |app, event| match event.id().as_ref() {
                    "open" => show_window(app),
                    "toggle" => {
                        let mut c = tray_shared.lock();
                        if let Ok(o) = c.overview(now()) {
                            let _ = match (o.running, o.active) {
                                (true, _) => c.stop(now()),
                                (false, Some(id)) => c.start(id, now()),
                                _ => Ok(()),
                            };
                        }
                    }
                    "quit" => {
                        // Quitting stops the timer: time without the app is not tracked
                        let _ = tray_shared.lock().stop(now());
                        app.exit(0);
                    }
                    _ => {}
                })
                .build(app)?;

            let (handle, s) = (app.handle().clone(), shared.clone());
            thread::spawn(move || device_loop(s, handle));
            let handle = app.handle().clone();
            thread::spawn(move || clock_loop(shared, handle));

            show_window(app.handle());
            Ok(())
        })
        .on_window_event(|window, event| {
            // Closing the window keeps the app (and the timer) running
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            overview,
            start,
            stop,
            add_project,
            update_project,
            archive_project,
            archived_projects,
            restore_project,
            delete_project,
            resume_after_sleep,
            dismiss_sleep,
            project_detail,
            add_folder,
            remove_folder,
            set_slot,
            clear_agent,
            focus_agent,
            assist_status,
            set_claude_hooks,
            set_approvals,
            start_pairing,
            unpair,
            remove_window,
            set_colors,
            calendar,
            add_entry,
            update_entry,
            delete_entry,
            device_settings,
            set_device_settings,
            data_folder,
            versions,
        ])
        .run(tauri::generate_context!())
        .expect("Leitstand konnte nicht starten");
}
