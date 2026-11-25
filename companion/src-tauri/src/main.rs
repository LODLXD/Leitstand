// Leitstand Mac app: menu bar, window and the USB link to the device.
// Everything that decides something lives in leitstand-core; this file only
// moves bytes, runs the threads and wires up Tauri.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::io::{ErrorKind, Read, Write};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use leitstand_core::controller::{Controller, Overview};
use leitstand_core::store::Store;
use leitstand_core::time::clock;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, State, WindowEvent};

const TRAY_ID: &str = "leitstand";
/// Keep the device "online": it shows "Nicht verbunden" after 5 s silence.
const STATE_EVERY: Duration = Duration::from_secs(1);
const HEARTBEAT_EVERY: Duration = Duration::from_secs(5);

#[derive(Clone)]
struct Shared(Arc<Mutex<Controller>>);

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Controller> {
        // A panic in one thread must not take the whole app down with it
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

fn err(e: impl std::fmt::Display) -> String {
    format!("Datenbankfehler: {e}")
}

// --- commands for the window ---

#[tauri::command]
fn overview(state: State<Shared>) -> Result<Overview, String> {
    state.lock().overview(now()).map_err(err)
}

#[tauri::command]
fn start(state: State<Shared>, id: i64) -> Result<(), String> {
    state.lock().start(id, now()).map_err(err)
}

#[tauri::command]
fn stop(state: State<Shared>) -> Result<(), String> {
    state.lock().stop(now()).map_err(err)
}

fn check_project(name: &str, color: &str) -> Result<(), String> {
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
fn add_project(state: State<Shared>, name: String, color: String) -> Result<i64, String> {
    check_project(&name, &color)?;
    state.lock().add_project(name.trim(), &color).map_err(err)
}

#[tauri::command]
fn update_project(state: State<Shared>, id: i64, name: String, color: String) -> Result<(), String> {
    check_project(&name, &color)?;
    state.lock().update_project(id, name.trim(), &color).map_err(err)
}

#[tauri::command]
fn archive_project(state: State<Shared>, id: i64) -> Result<(), String> {
    state.lock().archive_project(id, now()).map_err(err)
}

// --- device link ---

/// The Leitstand shows up as a USB modem. The first one wins; with two such
/// devices plugged in this needs a choice in the settings (later).
fn find_port() -> Option<String> {
    let ports = serialport::available_ports().ok()?;
    ports.into_iter().map(|p| p.port_name).find(|n| n.starts_with("/dev/cu.usbmodem"))
}

fn device_loop(shared: Shared, app: AppHandle) {
    let started = Instant::now();
    let ms = move || started.elapsed().as_millis() as u64;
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
            {
                let mut c = shared.lock();
                while let Some(pos) = buffer.iter().position(|b| *b == b'\n') {
                    let line: Vec<u8> = buffer.drain(..=pos).collect();
                    match c.on_line(&String::from_utf8_lossy(&line), now(), ms()) {
                        Ok(lines) => outgoing.extend(lines),
                        Err(e) => eprintln!("leitstand: {e}"),
                    }
                }
                // Garbage without line ends must not grow forever
                if buffer.len() > 4096 {
                    buffer.clear();
                }
                c.tick(ms());
                if let Ok(state) = c.state_line(now())
                    && (state != last_sent || last_sent_at.elapsed() >= STATE_EVERY) {
                        outgoing.push(state.clone());
                        last_sent = state;
                        last_sent_at = Instant::now();
                    }
                if c.take_open_window() {
                    show_window(&app);
                }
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

/// Heartbeat for the running entry and the menu bar title, also without a
/// device (the timer can run from the window alone).
fn clock_loop(shared: Shared, app: AppHandle) {
    let mut last_heartbeat = Instant::now();
    loop {
        let overview = {
            let c = shared.lock();
            if last_heartbeat.elapsed() >= HEARTBEAT_EVERY {
                let _ = c.heartbeat(now());
                last_heartbeat = Instant::now();
            }
            c.overview(now()).ok()
        };
        if let (Some(o), Some(tray)) = (overview, app.tray_by_id(TRAY_ID)) {
            let title = match o.projects.iter().find(|p| Some(p.project.id) == o.active) {
                Some(p) if o.running => format!("{} {}", short(&p.project.name), clock(o.session)),
                Some(p) => format!("{} gestoppt", short(&p.project.name)),
                None => String::new(),
            };
            let _ = tray.set_title(Some(title));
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
        .setup(|app| {
            // Menu bar app: no Dock icon, the window opens from the menu bar
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let store = Store::open(&dir.join("leitstand.sqlite"))?;
            let shared = Shared(Arc::new(Mutex::new(Controller::new(store)?)));
            app.manage(shared.clone());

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
                        // Quitting stops the timer: time without the app is
                        // not tracked
                        let _ = tray_shared.lock().stop(now());
                        app.exit(0);
                    }
                    _ => {}
                })
                .build(app)?;

            let handle = app.handle().clone();
            let s = shared.clone();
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
        .invoke_handler(tauri::generate_handler![overview, start, stop, add_project, update_project, archive_project])
        .run(tauri::generate_context!())
        .expect("Leitstand konnte nicht starten");
}
