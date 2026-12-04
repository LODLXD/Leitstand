// The Mac side of the keys: windows of any app (docs/COMPANION.md, "Tasten").
// Reading, raising and closing windows go through AppleScript and System
// Events, which needs the Accessibility permission for Leitstand (macOS asks
// on first use). Opening a VS Code window only needs `open`.

use std::process::Command;

use leitstand_core::controller::WindowRef;
use leitstand_core::store::{AppWindow, VSCODE};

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

/// The frontmost window of any app: the key is pressed while the user looks
/// at it. `None` without a window or when it is the Leitstand window.
pub fn front_window() -> Result<Option<AppWindow>, String> {
    // Without Accessibility, System Events still names the app but every
    // window title comes back empty: say so instead of saving a blank window
    let script = r#"tell application "System Events"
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
    let out = osascript(script, &[])?;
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
/// reachable through the app's Window menu, which lists every window. A
/// VS Code tab that is not in front (several Claude sessions in one window)
/// has no window of its own: VS Code's editor list (Quick Open, "edt ")
/// selects it, window by window, until the title matches. With `close`, the
/// found window is closed afterwards; in VS Code only the tab.
const FIND: &str = r#"on run argv
  set appId to item 1 of argv
  set wanted to item 2 of argv
  set ws to item 3 of argv
  set doClose to (item 4 of argv) is "close"
  set tabSearch to (item 4 of argv) is not "raise"
  set sep to " " & (character id 8212) & " "
  set seen to {}
  tell application "System Events"
    set ps to application processes whose bundle identifier is appId
    if ps is {} then return "App laeuft nicht"
    set p to item 1 of ps
    set best to missing value
    repeat with w in windows of p
      set t to name of w
      if t is missing value then set t to ""
      set end of seen to t
      if wanted is not "" and t is wanted then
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
      perform action "AXRaise" of best
      set frontmost of p to true
      if doClose then my closeFront(p, appId)
      return "ok"
    end if
    set frontmost of p to true
    delay 0.15
    repeat with mb in menu bar items of menu bar 1 of p
      if name of mb is in {"Window", "Fenster"} then
        set best to missing value
        repeat with mi in menu items of menu 1 of mb
          set t to name of mi
          if t is not missing value then
            if wanted is not "" and t is wanted then
              set best to mi
              exit repeat
            else if best is missing value and my matches(t, ws, sep) then
              set best to mi
            end if
          end if
        end repeat
        if best is not missing value then
          click best
          if doClose then
            delay 0.4
            my closeFront(p, appId)
          end if
          return "ok"
        end if
      end if
    end repeat
  end tell
  if appId is "com.microsoft.VSCode" and wanted is not "" and tabSearch then
    if my vscodeTab(p, wanted) then
      if doClose then my closeFront(p, appId)
      return "ok"
    end if
  end if
  set AppleScript's text item delimiters to " | "
  return "nicht gefunden, offen: " & (seen as text)
end run

-- Selects an open editor tab by its label in each VS Code window. The text
-- goes in through the clipboard (umlauts survive), which is put back after.
on vscodeTab(p, wanted)
  set label to wanted
  if label ends with "…" then set label to text 1 thru -2 of label
  set oldClip to missing value
  try
    set oldClip to the clipboard as text
  end try
  set the clipboard to ("edt " & label)
  set found to false
  tell application "System Events"
    set frontmost of p to true
    delay 0.1
    repeat with w in windows of p
      perform action "AXRaise" of w
      delay 0.2
      keystroke "p" using command down
      delay 0.3
      keystroke "v" using command down
      delay 0.5
      key code 36
      delay 0.5
      set t to ""
      try
        set t to name of front window of p
      end try
      if wanted is not "" and t is wanted then
        set found to true
        exit repeat
      end if
      key code 53
      delay 0.1
    end repeat
  end tell
  if oldClip is not missing value then set the clipboard to oldClip
  return found
end vscodeTab

on matches(t, ws, sep)
  if ws is "" then return false
  return t is ws or t ends with (sep & ws) or t starts with (ws & sep) or t contains (sep & ws & sep)
end matches

on closeFront(p, appId)
  tell application "System Events"
    if appId is "com.microsoft.VSCode" then
      -- one window holds many sessions: close the tab, not the window
      keystroke "w" using command down
      return
    end if
    try
      click (first button of front window of p whose subrole is "AXCloseButton")
    on error
      keystroke "w" using command down
    end try
  end tell
end closeFront"#;

fn find(w: &WindowRef, action: &str) -> Result<(), String> {
    let result = osascript(FIND, &[&w.app, &w.title, &w.workspace, action])?;
    if result == "ok" { Ok(()) } else { Err(result) }
}

/// Brings a window to the front, also when it is minimised or on another
/// desktop. `Err` explains why not, with the open titles for the log.
pub fn focus_window(w: &WindowRef) -> Result<(), String> {
    find(w, "focus")
}

/// Only the window, never a search through VS Code tabs: the Leitstand
/// extension picks the tab, or a project key just brings its windows.
pub fn raise_window(w: &WindowRef) -> Result<(), String> {
    find(w, "raise")
}

/// Several windows, the first ends on top. Returns what failed, for the log.
pub fn raise_all(windows: &[WindowRef]) -> Vec<(String, String)> {
    windows.iter().rev().filter_map(|w| raise_window(w).err().map(|e| (w.title.clone(), e))).collect()
}

/// Closes the windows (ending a project with its programs). An app may still
/// ask about unsaved changes; that dialog stays for the user.
pub fn close_all(windows: &[WindowRef]) -> Vec<(String, String)> {
    windows.iter().filter_map(|w| find(w, "close").err().map(|e| (w.title.clone(), e))).collect()
}
