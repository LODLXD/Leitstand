// The Mac side of the keys: windows of any app (docs/COMPANION.md, "Tasten").
// Reading, raising and closing windows go through AppleScript and System
// Events, which needs the Accessibility permission for Leitstand (macOS asks
// on first use). Opening a VS Code window only needs `open`.

use std::process::Command;

use leitstand_core::controller::WindowRef;
use leitstand_core::store::{AppWindow, VSCODE};

use crate::log;

/// Our own bundle id: pressing a key while the Leitstand window is in front
/// must not make that window a project or an agent.
const SELF_ID: &str = "io.github.lodlxd.leitstand";

/// Short enough for the device footer (ASCII, the display has no umlauts).
const NO_ACCESS: &str = "Bedienungshilfen fuer Leitstand erlauben";

fn osascript(script: &str, args: &[&str]) -> Result<String, String> {
    let out = Command::new("/usr/bin/osascript")
        .arg("-e")
        .arg(script)
        .args(args)
        .output()
        .map_err(|e| format!("osascript: {e}"))?;
    if !out.status.success() {
        let msg = String::from_utf8_lossy(&out.stderr);
        // -1719 / -25211: no Accessibility permission (again after an update)
        return Err(if msg.contains("-1719") || msg.contains("-25211") || msg.contains("assistive") {
            NO_ACCESS.into()
        } else {
            msg.trim().to_string()
        });
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim_end_matches('\n').to_string())
}

/// Runs `~/.local/bin/freigabe` (Aaron's YubiKey setup, outside this repo)
/// and waits for it: opening waits for a YubiKey touch per target. The
/// device shows the last line it printed on errors.
pub fn freigabe(args: &[String]) -> Result<(), String> {
    let home = std::env::var("HOME").map_err(|_| "HOME fehlt".to_string())?;
    let path = std::path::Path::new(&home).join(".local/bin/freigabe");
    if !path.exists() {
        return Err("freigabe fehlt (~/.local/bin)".into());
    }
    let out = Command::new(path).args(args).output().map_err(|e| format!("freigabe: {e}"))?;
    if out.status.success() {
        return Ok(());
    }
    let err = String::from_utf8_lossy(&out.stderr);
    Err(err.lines().rfind(|l| !l.trim().is_empty()).unwrap_or("Freigabe ging nicht").chars().take(60).collect())
}

/// A new VS Code window, in `folder` if given. VS Code hands the arguments
/// to its running instance, so this also works when it is already open.
pub fn new_window(folder: Option<&str>) -> Result<(), String> {
    let mut cmd = Command::new("/usr/bin/open");
    cmd.args(["-n", "-b", VSCODE, "--args", "--new-window"]);
    if let Some(f) = folder {
        cmd.arg(f);
    }
    let status = cmd.status().map_err(|e| format!("open: {e}"))?;
    if status.success() { Ok(()) } else { Err("VS Code ließ sich nicht öffnen. Ist es installiert?".into()) }
}

/// A new empty VS Code window in the default profile, for work outside the
/// projects (their windows keep their own profiles). VS Code calls that
/// profile "Default"; a name it does not know would make a new empty one.
pub fn new_empty_window() -> Result<(), String> {
    let status = Command::new("/usr/bin/open")
        .args(["-n", "-b", VSCODE, "--args", "--new-window", "--profile", "Default"])
        .status()
        .map_err(|e| format!("open: {e}"))?;
    if status.success() { Ok(()) } else { Err("VS Code ließ sich nicht öffnen. Ist es installiert?".into()) }
}

/// Bundle id, name and title of the frontmost window, one per line.
const FRONT: &str = r#"tell application "System Events"
  if not (UI elements enabled) then return "NOACCESS"
  set p to first application process whose frontmost is true
  set b to bundle identifier of p
  set n to name of p
  set t to ""
  try
    set t to name of front window of p
  end try
end tell
if b is missing value then set b to ""
if t is missing value then set t to ""
return b & linefeed & n & linefeed & t"#;

/// The frontmost window of any app: the key is pressed while the user looks
/// at it. `None` without a window or when it is the Leitstand window.
pub fn front_window() -> Result<Option<AppWindow>, String> {
    // Without Accessibility, System Events still names the app but every
    // window title comes back empty: say so instead of saving a blank window
    let out = osascript(FRONT, &[])?;
    if out == "NOACCESS" {
        return Err(NO_ACCESS.into());
    }
    let mut lines = out.splitn(3, '\n');
    let app = lines.next().unwrap_or("").trim().to_string();
    let app_name = lines.next().unwrap_or("").trim().to_string();
    let title = lines.next().unwrap_or("").trim().to_string();
    if app.is_empty() || app == SELF_ID || (title.is_empty() && app_name.is_empty()) {
        return Ok(None);
    }
    Ok(Some(AppWindow { app, app_name, title }))
}

/// Finds a window of `app`: exact title first (two sessions can share a
/// folder), else a title with the workspace. Windows on the current desktop
/// are raised directly; windows on other desktops or in full screen are only
/// reachable through the app's Window menu, which lists every window. Tabs
/// inside VS Code are the Leitstand extension's job: this script never
/// types into VS Code (docs/DECISIONS.md, 05.12.2026). With `close`, the
/// found window is closed afterwards (other apps only, see close_all).
const FIND: &str = r#"on run argv
  set appId to item 1 of argv
  set wanted to item 2 of argv
  set ws to item 3 of argv
  set doClose to (item 4 of argv) is "close"
  set sep to " " & (character id 8212) & " "
  set seen to {}
  tell application "System Events"
    set ps to application processes whose bundle identifier is appId
    if ps is {} then return "App laeuft nicht"
    set p to item 1 of ps
    -- Activate first: activating after AXRaise puts the app's last used
    -- window back on top, which hides the one just raised (the Leitstand
    -- window has the focus at this point)
    set frontmost of p to true
    delay 0.15
    set best to missing value
    repeat with w in windows of p
      set t to name of w
      if t is missing value then set t to ""
      set end of seen to t
      if my isWanted(t, wanted, sep) and (ws is "" or my matches(t, ws, sep)) then
        set best to w
        exit repeat
      else if best is missing value and my matches(t, ws, sep) then
        set best to w
      end if
    end repeat
    if best is not missing value then
      try
        set value of attribute "AXMinimized" of best to false
      end try
      set picked to name of best
      perform action "AXRaise" of best
      try
        set value of attribute "AXMain" of best to true
      end try
      if doClose then
        my closeFront(p, appId)
        return "ok"
      end if
      return my describeRaise(p, picked)
    end if
    repeat with mb in menu bar items of menu bar 1 of p
      if name of mb is in {"Window", "Fenster"} then
        set best to missing value
        repeat with mi in menu items of menu 1 of mb
          set t to name of mi
          if t is not missing value then
            if my isWanted(t, wanted, sep) and (ws is "" or my matches(t, ws, sep)) then
              set best to mi
              exit repeat
            else if best is missing value and my matches(t, ws, sep) then
              set best to mi
            end if
          end if
        end repeat
        if best is not missing value then
          set picked to name of best
          click best
          if doClose then
            delay 0.4
            my closeFront(p, appId)
            return "ok"
          end if
          return my describeRaise(p, picked)
        end if
      end if
    end repeat
  end tell
  set AppleScript's text item delimiters to " | "
  return "nicht gefunden, offen: " & (seen as text)
end run

-- For the log: which window was chosen and which one is in front afterwards
on describeRaise(p, picked)
  delay 0.2
  set f to ""
  tell application "System Events"
    try
      set f to name of front window of p
    end try
  end tell
  return "ok" & linefeed & picked & linefeed & f
end describeRaise

-- The title is the wanted one, or starts with it: VS Code adds the folder,
-- the profile and its own name after the tab. The caller also checks the
-- folder, because several windows can have a tab of the same name (every
-- new Claude chat is "Claude Code").
on isWanted(t, wanted, sep)
  if wanted is "" then return false
  return t is wanted or t starts with (wanted & sep)
end isWanted

on matches(t, ws, sep)
  if ws is "" then return false
  return t is ws or t ends with (sep & ws) or t starts with (ws & sep) or t contains (sep & ws & sep)
end matches

on closeFront(p, appId)
  tell application "System Events"
    try
      click (first button of front window of p whose subrole is "AXCloseButton")
    on error
      keystroke "w" using command down
    end try
  end tell
end closeFront"#;

fn find(w: &WindowRef, action: &str) -> Result<(), String> {
    let result = osascript(FIND, &[&w.app, &w.title, &w.workspace, action])?;
    let mut lines = result.lines();
    if lines.next() != Some("ok") {
        return Err(result);
    }
    // The only proof of what a key did: the script runs with the app's
    // Accessibility permission, nothing else can look
    if let (Some(picked), front) = (lines.next(), lines.next().unwrap_or("")) {
        let note = if picked == front { "ist vorne".to_string() } else { format!("NICHT vorne, dort: {front}") };
        log(&format!("raise {picked}: {note}"));
    }
    Ok(())
}

/// Brings a window to the front, also when it is minimised or on another
/// desktop. Only the window: in VS Code the extension has picked the tab
/// before. `Err` explains why not, with the open titles for the log.
pub fn raise_window(w: &WindowRef) -> Result<(), String> {
    find(w, "raise")
}

/// Closes the windows (ending a project with its programs). An app may still
/// ask about unsaved changes; that dialog stays for the user.
pub fn close_all(windows: &[WindowRef]) -> Vec<(String, String)> {
    windows.iter().filter_map(|w| find(w, "close").err().map(|e| (w.title.clone(), e))).collect()
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    /// AppleScript only fails when it runs, clippy does not see into the
    /// strings. A reserved word as a handler name (`named`) once broke every
    /// key that raises a window.
    #[test]
    fn apple_scripts_compile() {
        for (name, script) in [("FRONT", FRONT), ("FIND", FIND)] {
            let out = Command::new("/usr/bin/osacompile")
                .args(["-o", "/dev/null", "-e", script])
                .output()
                .expect("osacompile runs on macOS");
            assert!(out.status.success(), "{name}: {}", String::from_utf8_lossy(&out.stderr));
        }
    }
}
