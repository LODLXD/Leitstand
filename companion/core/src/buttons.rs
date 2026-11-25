//! The six project keys: what each one does and what its LED shows
//! (docs/COMPANION.md). Running the actions is the app's job; this module
//! only describes them and keeps their state.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Replaced by the project's first folder. Commands also run inside that
/// folder and get it as the environment variable `LEITSTAND_FOLDER`.
pub const FOLDER: &str = "{ordner}";
pub const FOLDER_ENV: &str = "LEITSTAND_FOLDER";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Action {
    /// `open` a URL, file or folder, optionally with a given app.
    Open { target: String, app: String },
    /// Run once in the project folder; LED shows running, then ok or failed.
    Command { command: String },
    /// Start on the first press, stop on the next; LED on while it runs.
    Toggle { command: String },
    /// Run every `every` seconds; exit code 0 is green, anything else red.
    Status { command: String, every: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Button {
    pub slot: u8,
    pub label: String,
    #[serde(flatten)]
    pub action: Action,
}

impl Button {
    pub fn validate(&self) -> Result<(), String> {
        if !(1..=6).contains(&self.slot) {
            return Err("Es gibt nur die Tasten 1 bis 6.".into());
        }
        if self.label.trim().is_empty() || self.label.chars().count() > 24 {
            return Err("Die Beschriftung braucht 1 bis 24 Zeichen.".into());
        }
        let (text, what) = match &self.action {
            Action::Open { target, .. } => (target, "Ziel"),
            Action::Command { command } | Action::Toggle { command } => (command, "Befehl"),
            Action::Status { command, every } => {
                if !(10..=3600).contains(every) {
                    return Err("Prüfen geht alle 10 bis 3600 Sekunden.".into());
                }
                (command, "Befehl")
            }
        };
        if text.trim().is_empty() {
            return Err(format!("Das {what} fehlt."));
        }
        Ok(())
    }

    /// Commands always run inside the project folder; `open` only needs it
    /// when the target mentions it.
    pub fn needs_folder(&self) -> bool {
        match &self.action {
            Action::Open { target, app } => target.contains(FOLDER) || app.contains(FOLDER),
            _ => true,
        }
    }
}

/// Puts the folder into a command. Quoted for the shell, so folders with
/// spaces work: `cd {ordner}` becomes `cd '/Users/x/My Project'`.
pub fn expand_for_shell(text: &str, folder: &str) -> String {
    text.replace(FOLDER, &format!("'{}'", folder.replace('\'', r"'\''")))
}

/// For `open`: the folder goes in as a plain argument, no quoting.
pub fn expand_plain(text: &str, folder: &str) -> String {
    text.replace(FOLDER, folder)
}

fn open(slot: u8, label: &str, target: &str, app: &str) -> Button {
    Button { slot, label: label.into(), action: Action::Open { target: target.into(), app: app.into() } }
}

/// Buttons every new project starts with. Only things that work without
/// knowing the project's tools; the rest comes from the presets.
pub fn default_buttons() -> Vec<Button> {
    vec![
        open(1, "VS Code", FOLDER, "Visual Studio Code"),
        Button {
            slot: 2,
            label: "Claude".into(),
            // The folder comes in as LEITSTAND_FOLDER, so no quoting games
            // between the shell and AppleScript
            action: Action::Command {
                command: r#"osascript -e 'tell application "Terminal" to do script "cd " & quoted form of (system attribute "LEITSTAND_FOLDER") & " && claude"' -e 'tell application "Terminal" to activate'"#.into(),
            },
        },
        open(6, "Finder", FOLDER, ""),
    ]
}

#[derive(Debug, Clone, Serialize)]
pub struct Preset {
    pub name: &'static str,
    pub hint: &'static str,
    pub button: Button,
}

/// Ready-made buttons offered in the window; the slot is set when chosen.
pub fn presets() -> Vec<Preset> {
    let cmd = |label: &str, command: &str| Button { slot: 1, label: label.into(), action: Action::Command { command: command.into() } };
    let toggle = |label: &str, command: &str| Button { slot: 1, label: label.into(), action: Action::Toggle { command: command.into() } };
    let status = |label: &str, command: &str, every| Button {
        slot: 1,
        label: label.into(),
        action: Action::Status { command: command.into(), every },
    };
    vec![
        Preset { name: "VS Code öffnen", hint: "Projektordner in VS Code", button: default_buttons()[0].clone() },
        Preset { name: "Claude im Terminal", hint: "Neue Claude-Sitzung im Projektordner", button: default_buttons()[1].clone() },
        Preset { name: "Finder öffnen", hint: "Projektordner im Finder", button: default_buttons()[2].clone() },
        Preset { name: "Im Browser öffnen", hint: "Adresse anpassen, z. B. dein Dev-Server", button: open(1, "Browser", "http://localhost:5173", "") },
        Preset { name: "Dev-Server ein/aus", hint: "Läuft, bis du wieder drückst", button: toggle("Dev-Server", "npm run dev") },
        Preset { name: "Docker ein/aus", hint: "docker compose im Projektordner", button: toggle("Docker", "docker compose up") },
        Preset { name: "Tests", hint: "Grün oder rot nach dem Lauf", button: cmd("Tests", "npm test") },
        Preset { name: "Pull Request öffnen", hint: "Braucht die GitHub-CLI gh", button: cmd("PR", "gh pr view --web") },
        Preset { name: "CI-Status", hint: "Grün, wenn alle Checks des PR durch sind", button: status("CI", "gh pr checks", 60) },
        Preset { name: "Seite erreichbar", hint: "Adresse anpassen", button: status("Online", "curl -fsS -o /dev/null --max-time 5 https://example.com", 60) },
        Preset { name: "Notiz in AFFiNE", hint: "Adresse der Projektnotiz eintragen", button: open(1, "Notiz", "https://", "") },
    ]
}

/// What a key's LED shows right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Light {
    /// Assigned, nothing going on: dimmed in the project colour.
    Idle,
    /// Pressed, an open action: brief flash until the time.
    Flash { until_ms: u64 },
    Running,
    Ok { until_ms: u64 },
    Failed { until_ms: u64 },
    /// A toggle that is on.
    On,
    StatusOk,
    StatusFailed,
}

/// How long ok and failed stay visible after a command.
pub const RESULT_MS: u64 = 10_000;
pub const FLASH_MS: u64 = 400;

const GREEN: &str = "#22c55e";
const RED: &str = "#ef4444";

pub fn led(light: Option<Light>, project_color: &str, now_ms: u64) -> Value {
    let (color, mode) = match light {
        None => ("#000000", "off"),
        Some(Light::Idle) => (project_color, "dim"),
        Some(Light::Flash { until_ms }) if now_ms < until_ms => (project_color, "on"),
        Some(Light::Flash { .. }) => (project_color, "dim"),
        Some(Light::Running) => (project_color, "pulse"),
        Some(Light::Ok { until_ms }) if now_ms < until_ms => (GREEN, "on"),
        Some(Light::Failed { until_ms }) if now_ms < until_ms => (RED, "blink"),
        Some(Light::Ok { .. } | Light::Failed { .. }) => (project_color, "dim"),
        Some(Light::On) => (project_color, "on"),
        Some(Light::StatusOk) => (GREEN, "dim"),
        Some(Light::StatusFailed) => (RED, "on"),
    };
    json!({"color": color, "mode": mode})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_flat_with_kind() {
        let b = Button { slot: 3, label: "Tests".into(), action: Action::Command { command: "npm test".into() } };
        let json = serde_json::to_string(&b).unwrap();
        assert_eq!(json, r#"{"slot":3,"label":"Tests","kind":"command","command":"npm test"}"#);
        assert_eq!(serde_json::from_str::<Button>(&json).unwrap(), b);
    }

    #[test]
    fn validation() {
        let mut b = Button { slot: 7, label: "x".into(), action: Action::Command { command: "ls".into() } };
        assert!(b.validate().is_err());
        b.slot = 1;
        assert!(b.validate().is_ok());
        b.action = Action::Status { command: "true".into(), every: 2 };
        assert!(b.validate().is_err());
        b.action = Action::Open { target: " ".into(), app: String::new() };
        assert!(b.validate().is_err());
        for preset in presets() {
            assert!(preset.button.validate().is_ok(), "{}", preset.name);
        }
    }

    #[test]
    fn folder_is_quoted_for_the_shell() {
        assert_eq!(expand_for_shell("cd {ordner} && ls", "/Users/x/My Project"), "cd '/Users/x/My Project' && ls");
        assert_eq!(expand_for_shell("{ordner}", "/a/it's"), r"'/a/it'\''s'");
        assert_eq!(expand_plain("{ordner}", "/Users/x/My Project"), "/Users/x/My Project");
        assert!(default_buttons()[0].needs_folder());
        assert!(!open(1, "x", "https://example.com", "").needs_folder());
    }

    #[test]
    fn leds() {
        assert_eq!(led(None, "#123456", 0)["mode"], "off");
        assert_eq!(led(Some(Light::Idle), "#123456", 0), json!({"color": "#123456", "mode": "dim"}));
        assert_eq!(led(Some(Light::Ok { until_ms: 100 }), "#123456", 50)["color"], GREEN);
        assert_eq!(led(Some(Light::Ok { until_ms: 100 }), "#123456", 150)["mode"], "dim");
        assert_eq!(led(Some(Light::Failed { until_ms: 100 }), "#123456", 50)["mode"], "blink");
        assert_eq!(led(Some(Light::Running), "#123456", 0)["mode"], "pulse");
    }
}
