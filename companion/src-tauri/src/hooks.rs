// Connects Claude Code to the app: hook entries in ~/.claude/settings.json
// that call this app with --hook. Only entries the app added are touched,
// everything else in the file stays as it is (order included). A copy of
// the file before the change sits next to it.

use std::path::PathBuf;

use leitstand_core::claude_hooks::{self, FLAG};
use serde_json::{Value, json};

fn settings_path() -> Result<PathBuf, String> {
    let home = std::env::var_os("HOME").ok_or("HOME fehlt")?;
    Ok(PathBuf::from(home).join(".claude").join("settings.json"))
}

fn command() -> Result<String, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    Ok(format!("\"{}\" {FLAG}", exe.display()))
}

fn read() -> Result<Value, String> {
    match std::fs::read_to_string(settings_path()?) {
        Ok(text) => serde_json::from_str(&text).map_err(|e| format!("~/.claude/settings.json ist kein gültiges JSON: {e}")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(json!({})),
        Err(e) => Err(e.to_string()),
    }
}

pub fn installed() -> bool {
    read().is_ok_and(|v| claude_hooks::installed(&v))
}

/// Adds (`on`) or removes the app's hook entries; the change itself is
/// decided (and tested) in core.
pub fn set(on: bool) -> Result<(), String> {
    let path = settings_path()?;
    let cmd = if on { Some(command()?) } else { None };
    let settings = claude_hooks::with_hooks(read()?, cmd.as_deref())?;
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
