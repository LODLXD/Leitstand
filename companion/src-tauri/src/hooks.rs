// Connects Claude Code to the app: hook entries in ~/.claude/settings.json
// that call this app with --hook. Only entries the app added are touched,
// everything else in the file stays as it is (order included). A copy of
// the file before the change sits next to it.

use std::path::PathBuf;

use leitstand_core::assist::ASK_WAIT_MS;
use serde_json::{Map, Value, json};

/// Events the app listens to; PermissionRequest waits for the device keys.
const EVENTS: [&str; 6] = ["UserPromptSubmit", "PostToolUse", "Stop", "PermissionRequest", "Notification", "SessionEnd"];
const FLAG: &str = "--hook";

fn settings_path() -> Result<PathBuf, String> {
    let home = std::env::var_os("HOME").ok_or("HOME fehlt")?;
    Ok(PathBuf::from(home).join(".claude").join("settings.json"))
}

fn command() -> Result<String, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    Ok(format!("\"{}\" {FLAG}", exe.display()))
}

/// A hook group the app wrote (any build of it, old paths included).
fn is_ours(group: &Value) -> bool {
    group["hooks"].as_array().is_some_and(|hooks| {
        hooks.iter().any(|h| h["command"].as_str().is_some_and(|c| c.ends_with(FLAG) && c.to_lowercase().contains("leitstand")))
    })
}

fn read() -> Result<Value, String> {
    match std::fs::read_to_string(settings_path()?) {
        Ok(text) => serde_json::from_str(&text).map_err(|e| format!("~/.claude/settings.json ist kein gültiges JSON: {e}")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(json!({})),
        Err(e) => Err(e.to_string()),
    }
}

pub fn installed() -> bool {
    read().is_ok_and(|v| {
        v["hooks"].as_object().is_some_and(|h| h.values().flat_map(|g| g.as_array().into_iter().flatten()).any(is_ours))
    })
}

/// Adds (`on`) or removes the app's hook entries.
pub fn set(on: bool) -> Result<(), String> {
    let path = settings_path()?;
    let mut settings = read()?;
    let root = settings.as_object_mut().ok_or("~/.claude/settings.json ist kein JSON-Objekt")?;
    let hooks = root.entry("hooks").or_insert_with(|| Value::Object(Map::new()));
    let hooks = hooks.as_object_mut().ok_or("„hooks“ in ~/.claude/settings.json ist kein Objekt")?;
    for groups in hooks.values_mut() {
        if let Some(list) = groups.as_array_mut() {
            list.retain(|g| !is_ours(g));
        }
    }
    if on {
        let cmd = command()?;
        for event in EVENTS {
            // Seconds; the permission hook waits for a key, the others not
            let timeout = if event == "PermissionRequest" { ASK_WAIT_MS / 1000 + 15 } else { 5 };
            let group = json!({"matcher": "", "hooks": [{"type": "command", "command": cmd, "timeout": timeout}]});
            match hooks.entry(event).or_insert_with(|| json!([])).as_array_mut() {
                Some(list) => list.push(group),
                None => return Err(format!("„hooks.{event}“ in ~/.claude/settings.json ist keine Liste")),
            }
        }
    }
    hooks.retain(|_, groups| groups.as_array().is_none_or(|l| !l.is_empty()));
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    if path.exists() {
        std::fs::copy(&path, path.with_extension("json.leitstand-backup")).map_err(|e| e.to_string())?;
    }
    let text = serde_json::to_string_pretty(&settings).map_err(|e| e.to_string())? + "\n";
    // Written next to it and moved, so Claude Code never reads half a file
    let tmp = path.with_extension("json.leitstand-tmp");
    std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &path).map_err(|e| e.to_string())
}
