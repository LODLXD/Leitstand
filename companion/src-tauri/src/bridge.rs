// The local socket for VS Code and Claude Code (docs/COMPANION.md, "VS Code").
// The Leitstand extension in each VS Code window keeps a connection open and
// answers `show` and `run`; Claude Code hooks (this app started with --hook)
// connect once per event. The socket lives in ~/.leitstand with 0700, so only
// this user's programs reach it.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use leitstand_core::assist::{ASK_WAIT_MS, HookInput, folder_name};
use serde_json::{Value, json};

use crate::{Shared, log, mac, now};

/// How long a window gets to answer `show` or `run`.
const REPLY_WAIT: Duration = Duration::from_millis(1500);
/// A chat asked for while its window still opens waits this long for it.
const QUEUE_FOR: Duration = Duration::from_secs(45);

pub fn socket_path() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".leitstand").join("bridge.sock"))
}

struct Window {
    conn: u64,
    workspace: String,
    folders: Vec<String>,
    focused: bool,
    last_focus: Instant,
    out: UnixStream,
}

/// What the app hands VS Code windows over to.
fn sync_color(shared: &Shared, folders: &[String], color: &str) {
    match shared.lock().profile_color(folders, color) {
        Ok(true) => log(&format!("profile colour {color} for {folders:?}")),
        Ok(false) => {}
        Err(e) => log(&format!("profile colour: {e}")),
    }
}

#[derive(Default)]
struct Inner {
    windows: Vec<Window>,
    next: u64,
    replies: HashMap<u64, Sender<Value>>,
    /// Set by start: profile colours go to the projects
    shared: Option<Shared>,
    /// (folder, action, until): run when a window on that folder connects
    queued: Vec<(String, String, Instant)>,
}

#[derive(Clone, Default)]
pub struct Bridge(Arc<Mutex<Inner>>);

impl Bridge {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Opens the socket and answers connections in the background.
    pub fn start(&self, shared: Shared) -> Result<(), String> {
        self.lock().shared = Some(shared.clone());
        let path = socket_path().ok_or("HOME fehlt")?;
        let dir = path.parent().expect("socket has a folder");
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700)).map_err(|e| e.to_string())?;
        // A socket file left over from the last run blocks bind
        let _ = std::fs::remove_file(&path);
        let listener = UnixListener::bind(&path).map_err(|e| e.to_string())?;
        let bridge = self.clone();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (b, s) = (bridge.clone(), shared.clone());
                thread::spawn(move || b.serve(stream, &s));
            }
        });
        Ok(())
    }

    fn serve(&self, stream: UnixStream, shared: &Shared) {
        let Ok(read) = stream.try_clone() else { return };
        let mut lines = BufReader::new(read).lines();
        let Some(Ok(first)) = lines.next() else { return };
        let Ok(hello) = serde_json::from_str::<Value>(&first) else { return };
        match hello["hello"].as_str() {
            Some("vscode") => self.serve_window(stream, &hello, lines),
            Some("hook") => serve_hook(stream, &hello["input"], shared),
            _ => {}
        }
    }

    fn serve_window(&self, stream: UnixStream, hello: &Value, lines: std::io::Lines<BufReader<UnixStream>>) {
        let conn = {
            let mut inner = self.lock();
            inner.next += 1;
            let conn = inner.next;
            inner.windows.push(Window {
                conn,
                workspace: String::new(),
                folders: Vec::new(),
                focused: false,
                last_focus: Instant::now(),
                out: stream,
            });
            conn
        };
        self.on_window_line(conn, hello);
        for line in lines {
            let Ok(line) = line else { break };
            if let Ok(msg) = serde_json::from_str::<Value>(&line) {
                self.on_window_line(conn, &msg);
            }
        }
        self.lock().windows.retain(|w| w.conn != conn);
    }

    fn on_window_line(&self, conn: u64, msg: &Value) {
        let mut inner = self.lock();
        if let Some(id) = msg["id"].as_u64() {
            if let Some(tx) = inner.replies.remove(&id) {
                let _ = tx.send(msg.clone());
            }
            return;
        }
        let shared = inner.shared.clone();
        let Some(w) = inner.windows.iter_mut().find(|w| w.conn == conn) else { return };
        if msg["hello"] == "vscode" {
            w.workspace = msg["workspace"].as_str().unwrap_or("").to_string();
            w.folders = msg["folders"].as_array().into_iter().flatten().filter_map(Value::as_str).map(String::from).collect();
            log(&format!("vscode window: {} {:?}", w.workspace, w.folders));
            if let (Some(color), Some(shared)) = (msg["color"].as_str(), shared) {
                let (folders, color) = (w.folders.clone(), color.to_string());
                // Not under the bridge lock: the controller has its own
                thread::spawn(move || sync_color(&shared, &folders, &color));
            }
        }
        if let Some(f) = msg["focused"].as_bool() {
            w.focused = f;
            if f {
                w.last_focus = Instant::now();
            }
        }
        // A chat the model key asked for before this window was open
        let Some(w) = inner.windows.iter().find(|w| w.conn == conn) else { return };
        let folders = w.folders.clone();
        let now = Instant::now();
        inner.queued.retain(|(_, _, until)| *until > now);
        let due: Vec<String> =
            inner.queued.iter().filter(|(f, _, _)| shows_folder(&folders, f)).map(|(_, a, _)| a.clone()).collect();
        inner.queued.retain(|(f, _, _)| !shows_folder(&folders, f));
        drop(inner);
        for action in due {
            let bridge = self.clone();
            thread::spawn(move || {
                // Give the new window a moment to load its extensions
                thread::sleep(Duration::from_secs(2));
                bridge.ask(|w| w.conn == conn, json!({"cmd": "run", "action": action}));
            });
        }
    }

    /// Sends `msg` to the windows `pick` chooses; `None` without such a
    /// window, else whether one said ok.
    fn ask(&self, pick: impl Fn(&Window) -> bool, msg: Value) -> Option<bool> {
        self.ask_all(pick, msg).map(|answers| answers.iter().any(|a| a["ok"] == true))
    }

    /// Like `ask`, with the answers that came in time.
    fn ask_all(&self, pick: impl Fn(&Window) -> bool, mut msg: Value) -> Option<Vec<Value>> {
        let (tx, rx) = mpsc::channel();
        // Request ids sent, to take back the ones nobody answered
        let mut sent = Vec::new();
        {
            let mut inner = self.lock();
            let mut outs = Vec::new();
            for w in inner.windows.iter_mut().filter(|w| pick(w)) {
                outs.push(w.out.try_clone());
            }
            for out in outs {
                inner.next += 1;
                let id = inner.next;
                msg["id"] = json!(id);
                if let Ok(mut out) = out
                    && writeln!(out, "{msg}").is_ok()
                {
                    inner.replies.insert(id, tx.clone());
                    sent.push(id);
                }
            }
        }
        if sent.is_empty() {
            return None;
        }
        let deadline = Instant::now() + REPLY_WAIT;
        let mut answers = Vec::new();
        for _ in 0..sent.len() {
            match rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
                Ok(v) => answers.push(v),
                Err(_) => break,
            }
        }
        // A window that timed out or closed never answers: forget its id
        let mut inner = self.lock();
        for id in sent {
            inner.replies.remove(&id);
        }
        Some(answers)
    }

    /// The tab in front of the focused VS Code window and that window's
    /// workspace name: what an agent key remembers. Only the focused window
    /// answers, so it does not matter which one is asked.
    pub fn front_tab(&self) -> Option<(String, String)> {
        let answers = self.ask_all(|_| true, json!({"cmd": "active"}))?;
        let front = answers.iter().find(|a| a["ok"] == true)?;
        Some((front["label"].as_str()?.to_string(), front["workspace"].as_str().unwrap_or("").to_string()))
    }

    /// Closes the tab `label` in the window of `workspace`, never in another
    /// project's window: the same name can be open there too. Without such a
    /// window only windows without a folder are asked.
    pub fn close_tab(&self, workspace: &str, label: &str) -> Option<bool> {
        let target = if self.has_workspace(workspace) { workspace } else { "" };
        self.ask(|w| w.workspace == target, json!({"cmd": "close", "label": label}))
    }

    /// Closes the windows whose workspace name is part of `title`.
    pub fn close_window(&self, title: &str) -> Option<bool> {
        let parts = title_parts(title);
        self.ask(|w| !w.workspace.is_empty() && parts.contains(&w.workspace.as_str()), json!({"cmd": "close_window"}))
    }

    fn has_workspace(&self, workspace: &str) -> bool {
        self.lock().windows.iter().any(|w| w.workspace == workspace)
    }

    pub fn windows(&self) -> usize {
        self.lock().windows.len()
    }

    /// The open window of a project folder, by its name in VS Code. A window
    /// on a subfolder or on a workspace file with roots inside it counts.
    pub fn workspace_of_folder(&self, folder: &str) -> Option<String> {
        self.lock().windows.iter().find(|w| shows_folder(&w.folders, folder)).map(|w| w.workspace.clone())
    }

    /// The folders of the open window whose workspace name is one part of
    /// `title`. Any part, not the last: VS Code adds the profile name after
    /// the folder ("Claude Code \u{2014} leitstand \u{2014} Web & App").
    pub fn folders_in_title(&self, title: &str) -> Option<(String, Vec<String>)> {
        let parts = title_parts(title);
        self.lock()
            .windows
            .iter()
            .find(|w| !w.workspace.is_empty() && parts.contains(&w.workspace.as_str()))
            .map(|w| (w.workspace.clone(), w.folders.clone()))
    }

    /// Selects the tab `label` in the window of `workspace`. Without such a
    /// window every one is asked: the one with the tab selects it.
    pub fn show(&self, workspace: &str, label: &str) -> Option<bool> {
        let known = self.has_workspace(workspace);
        self.ask(|w| !known || w.workspace == workspace, json!({"cmd": "show", "label": label}))
    }

    pub fn run_in(&self, workspace: &str, action: &str) -> Option<bool> {
        self.ask(|w| w.workspace == workspace, json!({"cmd": "run", "action": action}))
    }

    /// In the window in front, else the one used last.
    pub fn run_front(&self, action: &str) -> Option<bool> {
        let conn = {
            let inner = self.lock();
            inner.windows.iter().find(|w| w.focused).or_else(|| inner.windows.iter().max_by_key(|w| w.last_focus)).map(|w| w.conn)
        }?;
        self.ask(|w| w.conn == conn, json!({"cmd": "run", "action": action}))
    }

    pub fn queue(&self, folder: &str, action: &str) {
        self.lock().queued.push((folder.trim_end_matches('/').to_string(), action.to_string(), Instant::now() + QUEUE_FOR));
    }
}

/// The parts of a VS Code window title ("tab \u{2014} folder \u{2014} profile").
fn title_parts(title: &str) -> Vec<&str> {
    title.split(" \u{2014} ").map(|p| p.trim().trim_start_matches('\u{25cf}').trim()).collect()
}

/// Whether a VS Code window with these `folders` has `folder` or a folder
/// inside it open.
fn shows_folder(folders: &[String], folder: &str) -> bool {
    let folder = folder.trim_end_matches('/');
    !folder.is_empty()
        && folders.iter().map(|f| f.trim_end_matches('/')).any(|f| f == folder || f.starts_with(&format!("{folder}/")))
}

/// One hook event. A permission request stays connected until a device key
/// answers it, the session goes on without it or the wait ends.
fn serve_hook(mut stream: UnixStream, input: &Value, shared: &Shared) {
    let Ok(h) = serde_json::from_value::<HookInput>(input.clone()) else { return };
    // Which tab sent the prompt: the window in front (read outside the lock)
    let front = if h.hook_event_name == "UserPromptSubmit" { mac::front_window().ok().flatten() } else { None };
    let id = match shared.lock().on_hook(&h, front.as_ref(), shared.ms()) {
        Ok(id) => id,
        Err(e) => {
            log(&format!("hook: {e}"));
            None
        }
    };
    log(&format!("hook {} {} {}", h.hook_event_name, folder_name(&h.cwd), now()));
    let Some(id) = id else { return };
    let reply = loop {
        thread::sleep(Duration::from_millis(100));
        let mut c = shared.lock();
        if let Some(allow) = c.answer_for(id) {
            break json!({"decision": if allow { "allow" } else { "deny" }});
        }
        if !c.is_asking(id) {
            break json!({});
        }
        // The hook process ended (Claude Code answered in its own dialog)
        drop(c);
        if hook_gone(&stream) {
            shared.lock().drop_ask(id);
            return;
        }
    };
    let _ = writeln!(stream, "{reply}");
}

/// A closed peer reads as end of file.
fn hook_gone(stream: &UnixStream) -> bool {
    let _ = stream.set_nonblocking(true);
    let mut buf = [0u8; 1];
    let gone = matches!((&*stream).read(&mut buf), Ok(0));
    let _ = stream.set_nonblocking(false);
    gone
}

/// `leitstand --hook`: called by Claude Code with the event on stdin. Hands
/// it to the running app and, for a permission request, prints the answer.
/// Without the app it does nothing, so Claude Code is never held up.
pub fn run_hook() {
    let mut input = String::new();
    let _ = std::io::stdin().read_to_string(&mut input);
    let Ok(value) = serde_json::from_str::<Value>(&input) else { return };
    let Some(Ok(mut stream)) = socket_path().map(UnixStream::connect) else { return };
    if writeln!(stream, "{}", json!({"hello": "hook", "input": value})).is_err() {
        return;
    }
    if value["hook_event_name"] != "PermissionRequest" {
        return;
    }
    let _ = stream.set_read_timeout(Some(Duration::from_millis(ASK_WAIT_MS + 10_000)));
    let mut line = String::new();
    let _ = BufReader::new(stream).read_line(&mut line);
    let decision = serde_json::from_str::<Value>(&line).ok().and_then(|v| v["decision"].as_str().map(String::from));
    if let Some(behavior) = decision {
        let mut d = json!({"behavior": behavior});
        if behavior == "deny" {
            d["message"] = json!("Am Leitstand abgelehnt.");
        }
        println!("{}", json!({"hookSpecificOutput": {"hookEventName": "PermissionRequest", "decision": d}}));
    }
}
