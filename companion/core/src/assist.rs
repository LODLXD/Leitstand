//! The AI assistants in VS Code: what Claude Code tells the app through its
//! hooks, and what the keys ask of Claude Code and Gemini (Google
//! Antigravity) through the Leitstand extension (docs/COMPANION.md,
//! "VS Code").

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// How long a hook waits for Bestätigen or Abbrechen. Claude Code shows its
/// own dialog at the same time, so waiting never blocks the mouse.
pub const ASK_WAIT_MS: u64 = 120_000;

/// The longest text of a request in the device footer.
const ASK_TEXT_MAX: usize = 34;

/// One event from a Claude Code hook, the fields the app uses.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct HookInput {
    #[serde(default)]
    pub hook_event_name: String,
    #[serde(default)]
    pub session_id: String,
    #[serde(default)]
    pub cwd: String,
    #[serde(default)]
    pub tool_name: Option<String>,
    #[serde(default)]
    pub tool_input: Option<Value>,
    #[serde(default)]
    pub notification_type: Option<String>,
    #[serde(default)]
    pub session_title: Option<String>,
}

/// What an agent key shows (docs/PROTOCOL.md, LEDs of the agents).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentState {
    Working,
    /// Finished, waits for the next prompt
    Done,
    /// A question or a permission request
    NeedsMe,
}

impl AgentState {
    pub fn led_mode(state: Option<Self>) -> &'static str {
        match state {
            None | Some(Self::Working) => "on",
            Some(Self::Done) => "dim",
            Some(Self::NeedsMe) => "pulse",
        }
    }

    /// The state a hook event leads to; `None` leaves it as it is.
    pub fn after(h: &HookInput) -> Option<Self> {
        match h.hook_event_name.as_str() {
            "UserPromptSubmit" | "PostToolUse" => Some(Self::Working),
            "Stop" => Some(Self::Done),
            "PermissionRequest" => Some(Self::NeedsMe),
            "Notification" => match h.notification_type.as_deref() {
                Some("permission_prompt" | "idle_prompt" | "elicitation_dialog" | "agent_needs_input") => {
                    Some(Self::NeedsMe)
                }
                _ => None,
            },
            _ => None,
        }
    }
}

/// A permission request waiting for Bestätigen or Abbrechen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ask {
    pub id: u64,
    pub session: String,
    /// Agent key of the session, if the app knows it
    pub agent: Option<(i64, u8)>,
    /// For the footer, ASCII
    pub text: String,
    pub since_ms: u64,
    /// Only Abbrechen works on the device (docs/SECURITY.md)
    pub critical: bool,
}

/// Commands that reach beyond this Mac or cannot be undone. The device keys
/// must never approve them, because anyone on the USB line can send a key
/// press (docs/SECURITY.md). Matched as parts of the lowercased command,
/// so `rm -rf` is caught by `rm -r`. Kept short on purpose: when in doubt,
/// add to it.
pub const CRITICAL_COMMANDS: [&str; 20] = [
    "git push",
    "git reset --hard",
    "git clean",
    "git branch -d",
    "git rebase",
    "git filter",
    "rm -r",
    "rm -f",
    "sudo ",
    "gh pr merge",
    "gh repo",
    "gh release",
    "gh api",
    "kubectl delete",
    "kubectl apply",
    "docker system prune",
    "curl ",
    "ssh ",
    "scp ",
    "rsync ",
];

/// Whether a permission request may only be approved at the Mac. Tools of
/// MCP servers count as critical: they can do anything outside this Mac.
pub fn is_critical(h: &HookInput) -> bool {
    // Case-insensitive: a differently spelled name must never slip through
    let tool = h.tool_name.as_deref().unwrap_or("").to_ascii_lowercase();
    if tool.starts_with("mcp__") {
        return true;
    }
    if tool != "bash" {
        return false;
    }
    let command = h.tool_input.as_ref().and_then(|i| i.get("command")).and_then(Value::as_str).unwrap_or("");
    let command = command.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    CRITICAL_COMMANDS.iter().any(|c| command.contains(c))
}

/// What the model key starts. A4 has its own request (`MacRequest::Review`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Assistant {
    Claude,
}

/// What Bestätigen and Abbrechen do in VS Code when nothing is asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssistAction {
    /// Accept the proposed changes (Claude Code and Antigravity)
    Accept,
    /// Reject them
    Reject,
    /// Stop the running answer (Antigravity; Claude Code has no command)
    Interrupt,
}

impl AssistAction {
    /// The word the extension understands (vscode/src/extension.ts).
    pub fn name(self) -> &'static str {
        match self {
            Self::Accept => "accept",
            Self::Reject => "reject",
            Self::Interrupt => "interrupt",
        }
    }
}

impl Assistant {
    pub fn new_chat(self) -> &'static str {
        match self {
            Self::Claude => "new_claude",
        }
    }
}

/// The last folder of a path: what VS Code shows as the workspace.
pub fn folder_name(path: &str) -> &str {
    path.trim_end_matches('/').rsplit('/').next().unwrap_or("")
}

/// The tab part of a VS Code window title, "main.rs \u{2014} leitstand" gives
/// "main.rs". VS Code puts the active tab first.
pub fn tab_label(title: &str) -> Option<String> {
    let mut parts = title.split(" \u{2014} ").map(|p| p.trim().trim_start_matches('\u{25cf}').trim());
    let first = parts.next()?;
    // A title of only the folder has no tab
    if parts.next().is_none() || first.is_empty() { None } else { Some(first.to_string()) }
}

/// The name A4 gets once its key started a review. It stands where a chat
/// tab would, so the display shows it and focusing knows to open the Gemini
/// panel instead of looking for a tab.
pub const REVIEW_TAB: &str = "Gemini Review";

/// What an agent is called: the name of its chat tab (Claude names the tab
/// after the session), else the folder. The folder alone says little when
/// several agents work in the same repo.
pub fn agent_label(title: &str, workspace: &str) -> String {
    tab_label(title).unwrap_or_else(|| workspace.to_string())
}

/// The display has no umlauts and no room: "Bash: git push origin" etc.
pub fn ask_text(h: &HookInput) -> String {
    let tool = h.tool_name.as_deref().unwrap_or("Werkzeug");
    let input = h.tool_input.as_ref();
    let detail = ["command", "file_path", "url", "pattern", "prompt"]
        .iter()
        .find_map(|k| input.and_then(|i| i.get(*k)).and_then(Value::as_str))
        .map(|s| folder_name_if_path(s.lines().next().unwrap_or("")))
        .unwrap_or_default();
    let text = if detail.is_empty() { tool.to_string() } else { format!("{tool}: {detail}") };
    let text = ascii(&text);
    if text.chars().count() > ASK_TEXT_MAX {
        let mut s: String = text.chars().take(ASK_TEXT_MAX - 2).collect();
        s.push_str("..");
        s
    } else {
        text
    }
}

/// Long paths say little on a small display, the file name says more.
fn folder_name_if_path(s: &str) -> String {
    if s.starts_with('/') && !s.contains(' ') { folder_name(s).to_string() } else { s.to_string() }
}

/// Umlauts spelled out, anything else outside ASCII becomes `?`.
pub fn ascii(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            'ä' => out.push_str("ae"),
            'ö' => out.push_str("oe"),
            'ü' => out.push_str("ue"),
            'Ä' => out.push_str("Ae"),
            'Ö' => out.push_str("Oe"),
            'Ü' => out.push_str("Ue"),
            'ß' => out.push_str("ss"),
            '\u{2014}' | '\u{2013}' => out.push('-'),
            // VS Code shortens long tab names with an ellipsis
            '\u{2026}' => out.push_str(".."),
            c if c.is_ascii() && !c.is_ascii_control() => out.push(c),
            _ => out.push('?'),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn agents_are_named_after_their_chat_tab() {
        let title = "Prüfung Login \u{2014} leitstand \u{2014} Visual Studio Code";
        assert_eq!(super::agent_label(title, "leitstand"), "Prüfung Login");
        assert_eq!(super::ascii(&super::agent_label(title, "leitstand")), "Pruefung Login");
        // a window that shows only the folder
        assert_eq!(super::agent_label("leitstand", "leitstand"), "leitstand");
    }

    use super::*;
    use serde_json::json;

    fn hook(v: Value) -> HookInput {
        serde_json::from_value(v).unwrap()
    }

    #[test]
    fn requests_read_short_on_the_display() {
        let h = hook(json!({"hook_event_name":"PermissionRequest","tool_name":"Bash","tool_input":{"command":"git push origin main"}}));
        assert_eq!(ask_text(&h), "Bash: git push origin main");
        let h = hook(json!({"tool_name":"Write","tool_input":{"file_path":"/Users/x/Developer/leitstand/README.md"}}));
        assert_eq!(ask_text(&h), "Write: README.md");
        let h = hook(json!({"tool_name":"Bash","tool_input":{"command":"echo Grüße an alle, die das hier lesen und warten"}}));
        let t = ask_text(&h);
        assert!(t.starts_with("Bash: echo Gruesse") && t.ends_with("..") && t.chars().count() == 34, "{t}");
        assert_eq!(ask_text(&hook(json!({}))), "Werkzeug");
    }

    #[test]
    fn hook_events_set_the_state() {
        let state = |v: Value| AgentState::after(&hook(v));
        assert_eq!(state(json!({"hook_event_name":"UserPromptSubmit"})), Some(AgentState::Working));
        assert_eq!(state(json!({"hook_event_name":"Stop"})), Some(AgentState::Done));
        assert_eq!(state(json!({"hook_event_name":"Notification","notification_type":"idle_prompt"})), Some(AgentState::NeedsMe));
        assert_eq!(state(json!({"hook_event_name":"Notification","notification_type":"auth_success"})), None);
        assert_eq!(AgentState::led_mode(Some(AgentState::NeedsMe)), "pulse");
    }

    #[test]
    fn titles_give_the_tab() {
        assert_eq!(tab_label("Fix the LEDs \u{2014} leitstand").as_deref(), Some("Fix the LEDs"));
        assert_eq!(tab_label("\u{25cf} main.rs \u{2014} leitstand \u{2014} Visual Studio Code").as_deref(), Some("main.rs"));
        assert_eq!(tab_label("leitstand"), None);
        assert_eq!(folder_name("/Users/x/Developer/leitstand/"), "leitstand");
    }
}
