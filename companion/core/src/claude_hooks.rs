//! The hook entries of the app in Claude Code's `~/.claude/settings.json`,
//! as a pure change of the JSON: reading and writing the file is the app's
//! part (src-tauri/src/hooks.rs). Only entries the app added are touched,
//! everything else stays as it is, order included.

use serde_json::{Map, Value, json};

use crate::assist::ASK_WAIT_MS;

/// Events the app listens to; PermissionRequest waits for the device keys.
pub const EVENTS: [&str; 6] = ["UserPromptSubmit", "PostToolUse", "Stop", "PermissionRequest", "Notification", "SessionEnd"];
/// The argument that makes the app act as a hook.
pub const FLAG: &str = "--hook";

/// A hook group the app wrote (any build of it, old paths included).
pub fn is_ours(group: &Value) -> bool {
    group["hooks"].as_array().is_some_and(|hooks| {
        hooks.iter().any(|h| h["command"].as_str().is_some_and(|c| c.ends_with(FLAG) && c.to_lowercase().contains("leitstand")))
    })
}

/// Whether the settings hold any hook of the app.
pub fn installed(settings: &Value) -> bool {
    settings["hooks"].as_object().is_some_and(|h| h.values().flat_map(|g| g.as_array().into_iter().flatten()).any(is_ours))
}

/// The settings with the app's hooks: added for `command` (the app's own
/// call, ending in `--hook`), or removed with `None`. Earlier entries of the
/// app are always replaced, so calling it twice changes nothing more.
pub fn with_hooks(mut settings: Value, command: Option<&str>) -> Result<Value, String> {
    let root = settings.as_object_mut().ok_or("~/.claude/settings.json ist kein JSON-Objekt")?;
    let hooks = root.entry("hooks").or_insert_with(|| Value::Object(Map::new()));
    let hooks = hooks.as_object_mut().ok_or("„hooks“ in ~/.claude/settings.json ist kein Objekt")?;
    for groups in hooks.values_mut() {
        if let Some(list) = groups.as_array_mut() {
            list.retain(|g| !is_ours(g));
        }
    }
    if let Some(cmd) = command {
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
    // Only lists the app emptied go; other empty values stay
    hooks.retain(|_, groups| groups.as_array().is_none_or(|l| !l.is_empty()));
    if hooks.is_empty() && command.is_none() {
        root.remove("hooks");
    }
    Ok(settings)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CMD: &str = "\"/Applications/Leitstand.app/Contents/MacOS/leitstand\" --hook";

    fn theirs() -> Value {
        json!({"matcher": "", "hooks": [{"type": "command", "command": "node other-tool.js", "timeout": 5}]})
    }

    #[test]
    fn adds_one_group_per_event_and_keeps_everything_else() {
        let before = json!({"model": "opus", "hooks": {"Stop": [theirs()]}});
        let after = with_hooks(before, Some(CMD)).unwrap();
        assert_eq!(after["model"], "opus");
        assert!(installed(&after));
        for event in EVENTS {
            assert_eq!(after["hooks"][event].as_array().unwrap().iter().filter(|g| is_ours(g)).count(), 1, "{event}");
        }
        assert_eq!(after["hooks"]["Stop"][0], theirs(), "their hook stays first");
        assert_eq!(after["hooks"]["PermissionRequest"][0]["hooks"][0]["timeout"], ASK_WAIT_MS / 1000 + 15);
    }

    #[test]
    fn twice_is_the_same_as_once() {
        let once = with_hooks(json!({}), Some(CMD)).unwrap();
        assert_eq!(with_hooks(once.clone(), Some(CMD)).unwrap(), once);
    }

    #[test]
    fn removing_keeps_their_hooks_and_drops_only_emptied_lists() {
        let before = json!({"hooks": {"Stop": [theirs()], "PreToolUse": []}});
        let on = with_hooks(before, Some(CMD)).unwrap();
        let off = with_hooks(on, None).unwrap();
        assert!(!installed(&off));
        assert_eq!(off["hooks"]["Stop"], json!([theirs()]));
        assert_eq!(off["hooks"].as_object().unwrap().len(), 1, "lists the app emptied are gone");
        // nothing left at all: no empty "hooks" behind
        let clean = with_hooks(with_hooks(json!({"model": "opus"}), Some(CMD)).unwrap(), None).unwrap();
        assert_eq!(clean, json!({"model": "opus"}));
    }

    #[test]
    fn an_old_build_of_the_app_counts_as_ours() {
        let old = json!({"hooks": [{"type": "command", "command": "/Users/x/old/Leitstand --hook"}]});
        assert!(is_ours(&old));
        assert!(!is_ours(&theirs()));
        assert!(!is_ours(&json!({"hooks": [{"command": "other --hook"}]})), "another tool with the same flag");
    }

    #[test]
    fn broken_shapes_are_refused_not_overwritten() {
        assert!(with_hooks(json!([]), Some(CMD)).is_err());
        assert!(with_hooks(json!({"hooks": "x"}), Some(CMD)).is_err());
        assert!(with_hooks(json!({"hooks": {"Stop": {}}}), Some(CMD)).is_err());
    }
}
