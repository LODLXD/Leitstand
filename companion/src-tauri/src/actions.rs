// Runs what a project key stands for and reports the result as its LED.
// Commands run in a login shell (so Homebrew tools like npm and gh are on
// the PATH), inside the project folder, never blocking the device loop.

use std::collections::HashMap;
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use leitstand_core::buttons::{self, Action, FOLDER_ENV, Light};
use leitstand_core::controller::ActionRequest;

use crate::Shared;

type Key = (i64, u8);

/// Last output per key, shown in the window to find out why a key is red.
const OUTPUT_LIMIT: usize = 4000;

#[derive(Clone, Default)]
pub struct Runner {
    toggles: Arc<Mutex<HashMap<Key, Child>>>,
    outputs: Arc<Mutex<HashMap<Key, String>>>,
    status_due: Arc<Mutex<HashMap<Key, Instant>>>,
}

fn shell(command: &str, folder: Option<&str>) -> Command {
    let mut cmd = Command::new("/bin/zsh");
    cmd.arg("-lc").arg(match folder {
        Some(f) => buttons::expand_for_shell(command, f),
        None => command.to_string(),
    });
    if let Some(f) = folder {
        cmd.current_dir(f).env(FOLDER_ENV, f);
    }
    cmd.stdin(Stdio::null());
    cmd
}

fn tail(text: &str) -> String {
    let start = text.len().saturating_sub(OUTPUT_LIMIT);
    // Never cut inside a UTF-8 character
    let start = (start..=text.len()).find(|i| text.is_char_boundary(*i)).unwrap_or(text.len());
    text[start..].to_string()
}

impl Runner {
    pub fn output(&self, key: Key) -> Option<String> {
        self.outputs.lock().ok()?.get(&key).cloned()
    }

    fn remember(&self, key: Key, text: String) {
        if let Ok(mut outputs) = self.outputs.lock() {
            outputs.insert(key, tail(&text));
        }
    }

    pub fn run(&self, request: ActionRequest, shared: &Shared, now_ms: u64) {
        let key = (request.project_id, request.button.slot);
        let folder = request.folder.clone();
        match request.button.action.clone() {
            Action::Open { target, app } => {
                let f = folder.as_deref().unwrap_or("");
                let mut cmd = Command::new("/usr/bin/open");
                if !app.trim().is_empty() {
                    cmd.arg("-a").arg(buttons::expand_plain(&app, f));
                }
                cmd.arg(buttons::expand_plain(&target, f));
                let light = match cmd.output() {
                    Ok(out) if out.status.success() => Light::Flash { until_ms: now_ms + buttons::FLASH_MS },
                    Ok(out) => {
                        self.remember(key, String::from_utf8_lossy(&out.stderr).into_owned());
                        Light::Failed { until_ms: now_ms + buttons::RESULT_MS }
                    }
                    Err(e) => {
                        self.remember(key, e.to_string());
                        Light::Failed { until_ms: now_ms + buttons::RESULT_MS }
                    }
                };
                shared.lock().set_light(key.0, key.1, light);
            }
            Action::Command { command } => {
                shared.lock().set_light(key.0, key.1, Light::Running);
                let (shared, runner) = (shared.clone(), self.clone());
                thread::spawn(move || {
                    let result = shell(&command, folder.as_deref()).output();
                    let ok = match result {
                        Ok(out) => {
                            let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
                            text.push_str(&String::from_utf8_lossy(&out.stderr));
                            runner.remember(key, text);
                            out.status.success()
                        }
                        Err(e) => {
                            runner.remember(key, e.to_string());
                            false
                        }
                    };
                    let until_ms = shared.ms() + buttons::RESULT_MS;
                    let light = if ok { Light::Ok { until_ms } } else { Light::Failed { until_ms } };
                    shared.lock().set_light(key.0, key.1, light);
                });
            }
            Action::Toggle { command } => self.toggle(key, &command, folder.as_deref(), shared),
            // Pressing a status key checks right away
            Action::Status { .. } => {
                if let Ok(mut due) = self.status_due.lock() {
                    due.remove(&key);
                }
            }
        }
    }

    fn toggle(&self, key: Key, command: &str, folder: Option<&str>, shared: &Shared) {
        let Ok(mut toggles) = self.toggles.lock() else { return };
        if let Some(mut child) = toggles.remove(&key) {
            // Its own process group, so npm and everything it started stop too
            let _ = Command::new("/bin/kill").arg("-TERM").arg(format!("-{}", child.id())).status();
            let _ = child.wait();
            shared.lock().set_light(key.0, key.1, Light::Idle);
            return;
        }
        let mut cmd = shell(command, folder);
        cmd.stdout(Stdio::null()).stderr(Stdio::null()).process_group(0);
        match cmd.spawn() {
            Ok(child) => {
                toggles.insert(key, child);
                shared.lock().set_light(key.0, key.1, Light::On);
            }
            Err(e) => {
                self.remember(key, e.to_string());
                let until_ms = shared.ms() + buttons::RESULT_MS;
                shared.lock().set_light(key.0, key.1, Light::Failed { until_ms });
            }
        }
    }

    /// Notices toggles that ended on their own (crashed dev server) and runs
    /// due status checks. Called about once a second.
    pub fn poll(&self, shared: &Shared) {
        if let Ok(mut toggles) = self.toggles.lock() {
            let ended: Vec<(Key, bool)> = toggles
                .iter_mut()
                .filter_map(|(k, c)| c.try_wait().ok().flatten().map(|s| (*k, s.success())))
                .collect();
            for (key, ok) in ended {
                toggles.remove(&key);
                let light = if ok { Light::Idle } else { Light::Failed { until_ms: shared.ms() + buttons::RESULT_MS } };
                shared.lock().set_light(key.0, key.1, light);
            }
        }

        let Ok(requests) = shared.lock().status_buttons() else { return };
        for request in requests {
            let key = (request.project_id, request.button.slot);
            let Action::Status { command, every } = request.button.action else { continue };
            {
                let Ok(mut due) = self.status_due.lock() else { return };
                if due.get(&key).is_some_and(|at| Instant::now() < *at) {
                    continue;
                }
                due.insert(key, Instant::now() + Duration::from_secs(every as u64));
            }
            let (shared, runner, folder) = (shared.clone(), self.clone(), request.folder);
            thread::spawn(move || {
                let ok = match shell(&command, folder.as_deref()).output() {
                    Ok(out) => {
                        let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
                        text.push_str(&String::from_utf8_lossy(&out.stderr));
                        runner.remember(key, text);
                        out.status.success()
                    }
                    Err(e) => {
                        runner.remember(key, e.to_string());
                        false
                    }
                };
                shared.lock().set_light(key.0, key.1, if ok { Light::StatusOk } else { Light::StatusFailed });
            });
        }
    }

    /// Dev servers and the like stop with the app.
    pub fn stop_all(&self) {
        if let Ok(mut toggles) = self.toggles.lock() {
            for (_, mut child) in toggles.drain() {
                let _ = Command::new("/bin/kill").arg("-TERM").arg(format!("-{}", child.id())).status();
                let _ = child.wait();
            }
        }
    }
}
