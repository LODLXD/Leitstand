// Leitstand Mac app: menu bar, window, the USB link to the device and the
// project keys. Everything that decides something lives in leitstand-core;
// this file only moves bytes, runs threads and wires up Tauri.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod actions;

use std::io::{ErrorKind, Read, Write};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use leitstand_core::buttons::{Button, Preset};
use leitstand_core::controller::{ActionRequest, Calendar, Controller, DeviceSettings, Overview, ProjectDetail};
use leitstand_core::store::{Project, Store};
use leitstand_core::time::clock;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, State, WindowEvent};

use actions::Runner;

const TRAY_ID: &str = "leitstand";
/// Keep the device "online": it shows "Nicht verbunden" after 5 s silence.
const STATE_EVERY: Duration = Duration::from_secs(1);
const HEARTBEAT_EVERY: Duration = Duration::from_secs(5);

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
fn add_project(state: State<Shared>, name: String, color: String) -> Res<i64> {
    check_project(&name, &color)?;
    state.lock().add_project(name.trim(), &color).map_err(err)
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
fn set_button(state: State<Shared>, id: i64, button: Button) -> Res<()> {
    state.lock().set_button(id, &button).map_err(err)
}

#[tauri::command]
fn clear_button(state: State<Shared>, id: i64, slot: u8) -> Res<()> {
    state.lock().clear_button(id, slot).map_err(err)
}

#[tauri::command]
fn presets(state: State<Shared>) -> Vec<Preset> {
    state.lock().presets()
}

/// Tries a key from the window, exactly as if it was pressed on the device.
#[tauri::command]
fn try_button(state: State<Shared>, runner: State<Runner>, id: i64, slot: u8) -> Res<()> {
    let detail = state.lock().project_detail(id).map_err(err)?;
    let button = detail.buttons.into_iter().find(|b| b.slot == slot).ok_or("Die Taste ist nicht belegt.")?;
    let folder = detail.folders.into_iter().next();
    if button.needs_folder() && folder.is_none() {
        return Err("Erst einen Ordner verbinden: die Taste läuft im Projektordner.".into());
    }
    runner.run(ActionRequest { project_id: id, button, folder }, &state, state.ms());
    Ok(())
}

#[tauri::command]
fn button_output(runner: State<Runner>, id: i64, slot: u8) -> Option<String> {
    runner.output((id, slot))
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
fn models(state: State<Shared>) -> Vec<&'static str> {
    state.lock().models()
}

#[tauri::command]
fn set_model(state: State<Shared>, index: usize) -> Res<()> {
    state.lock().set_model(index).map_err(err)
}

#[tauri::command]
fn data_folder(app: AppHandle) -> Res<String> {
    app.path().app_data_dir().map(|p| p.display().to_string()).map_err(err)
}

// --- device link ---

/// The Leitstand shows up as a USB modem. The first one wins; with two such
/// devices plugged in this needs a choice in the settings (later).
fn find_port() -> Option<String> {
    let ports = serialport::available_ports().ok()?;
    ports.into_iter().map(|p| p.port_name).find(|n| n.starts_with("/dev/cu.usbmodem"))
}

fn device_loop(shared: Shared, runner: Runner, app: AppHandle) {
    loop {
        let Some(name) = find_port() else {
            thread::sleep(Duration::from_secs(1));
            continue;
        };
        let Ok(mut port) = serialport::new(&name, 115_200).timeout(Duration::from_millis(20)).open() else {
            thread::sleep(Duration::from_secs(1));
            continue;
        };
        // The firmware greets with "hello" when it sees the port opened
        let _ = port.write_data_terminal_ready(true);

        let mut buffer: Vec<u8> = Vec::new();
        let mut last_sent = String::new();
        let mut last_sent_at = Instant::now() - STATE_EVERY;
        'connected: loop {
            let mut chunk = [0u8; 512];
            match port.read(&mut chunk) {
                Ok(0) => {}
                Ok(n) => buffer.extend_from_slice(&chunk[..n]),
                Err(e) if e.kind() == ErrorKind::TimedOut => {}
                Err(_) => break 'connected,
            }

            let mut outgoing = Vec::new();
            let actions;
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
                c.tick(shared.ms());
                outgoing.extend(c.take_device_lines());
                actions = c.take_actions();
                if c.take_open_window() {
                    show_window(&app);
                }
            }
            // Outside the lock: running an action reports back through it
            for request in actions {
                runner.run(request, &shared, shared.ms());
            }
            if let Ok(state) = shared.lock().state_line(now(), shared.ms())
                && (state != last_sent || last_sent_at.elapsed() >= STATE_EVERY)
            {
                outgoing.push(state.clone());
                last_sent = state;
                last_sent_at = Instant::now();
            }
            for line in outgoing {
                if port.write_all(format!("{line}\n").as_bytes()).is_err() {
                    break 'connected;
                }
            }
        }
        shared.lock().device_lost();
        thread::sleep(Duration::from_secs(1));
    }
}

/// Heartbeat for the running entry, status keys and the menu bar title,
/// also without a device (the timer can run from the window alone).
fn clock_loop(shared: Shared, runner: Runner, app: AppHandle) {
    let mut last_heartbeat = Instant::now();
    let mut last_tick = now();
    let mut woke;
    loop {
        runner.poll(&shared);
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
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            // Menu bar app: no Dock icon, the window opens from the menu bar
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let store = Store::open(&dir.join("leitstand.sqlite")).map_err(|e| e.to_string())?;
            let controller = Controller::new(store).map_err(|e| e.to_string())?;
            let shared = Shared { controller: Arc::new(Mutex::new(controller)), started: Instant::now() };
            let runner = Runner::default();
            app.manage(shared.clone());
            app.manage(runner.clone());

            let open = MenuItem::with_id(app, "open", "Leitstand öffnen", true, None::<&str>)?;
            let toggle = MenuItem::with_id(app, "toggle", "Timer starten oder stoppen", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Beenden", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open, &toggle, &PredefinedMenuItem::separator(app)?, &quit])?;
            let (tray_shared, tray_runner) = (shared.clone(), runner.clone());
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
                        // Quitting stops the timer and anything the keys
                        // started: time without the app is not tracked
                        let _ = tray_shared.lock().stop(now());
                        tray_runner.stop_all();
                        app.exit(0);
                    }
                    _ => {}
                })
                .build(app)?;

            let (handle, s, r) = (app.handle().clone(), shared.clone(), runner.clone());
            thread::spawn(move || device_loop(s, r, handle));
            let handle = app.handle().clone();
            thread::spawn(move || clock_loop(shared, runner, handle));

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
            resume_after_sleep,
            dismiss_sleep,
            project_detail,
            add_folder,
            remove_folder,
            set_button,
            clear_button,
            presets,
            try_button,
            button_output,
            calendar,
            add_entry,
            update_entry,
            delete_entry,
            device_settings,
            set_device_settings,
            models,
            set_model,
            data_folder,
        ])
        .run(tauri::generate_context!())
        .expect("Leitstand konnte nicht starten");
}
