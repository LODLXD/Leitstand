//! Which Claude Code permission requests the device keys may approve.
//!
//! Deny by default: anyone on the USB line can send a key press
//! (docs/SECURITY.md), so the device only approves what is known to be
//! harmless. Everything else is "critical": the device can only deny it,
//! approving happens at the Mac. The rules decide on the request alone,
//! without looking at the disk, so they stay pure and testable.

use std::path::{Component, Path, PathBuf};

use serde_json::Value;

use crate::assist::HookInput;

/// Tools that only read inside the project.
const READ_TOOLS: [&str; 4] = ["read", "grep", "glob", "ls"];
/// Tools that change files; approvable only inside the project.
const EDIT_TOOLS: [&str; 4] = ["edit", "multiedit", "write", "notebookedit"];

/// Files the device never approves, even inside the project: the agent
/// rules, and manifests that decide which code builds and tests run.
/// Every name starting with a dot (`.git`, `.github`, `.claude`, `.vscode`,
/// `.env`, `.ssh`, ...) is protected anyway.
const PROTECTED_FILES: [&str; 9] =
    ["AGENTS.md", "CLAUDE.md", "package.json", "package-lock.json", "Cargo.toml", "Cargo.lock", "build.rs", "platformio.ini", "Makefile"];

/// Shell commands the device may approve: the words they start with. Only
/// one command each, no chaining, redirection or substitution (see
/// `words`), and every further word is checked by `word_ok`.
const SAFE_COMMANDS: [&[&str]; 22] = [
    &["pwd"],
    &["ls"],
    &["cat"],
    &["head"],
    &["tail"],
    &["wc"],
    &["git", "status"],
    &["git", "diff"],
    &["git", "log"],
    &["git", "show"],
    &["git", "add"],
    &["git", "commit"],
    &["npm", "test"],
    &["npm", "run", "build"],
    &["npm", "run", "lint"],
    &["npm", "run", "test"],
    &["cargo", "test"],
    &["cargo", "build"],
    &["cargo", "check"],
    &["cargo", "clippy"],
    &["pio", "test"],
    &[".venv/bin/pio", "test"],
];

/// Options that let a safe command write files or run other programs.
const UNSAFE_OPTIONS: [&str; 8] = ["--config", "-Z", "--script-shell", "--output", "--ext-diff", "--textconv", "--exec", "--target-dir"];

/// Whether a permission request may only be approved at the Mac.
pub fn is_critical(h: &HookInput) -> bool {
    !device_may_approve(h)
}

fn device_may_approve(h: &HookInput) -> bool {
    let Some(project) = project_dir(&h.cwd) else { return false };
    // Case-insensitive: a differently spelled name must never slip through
    let tool = h.tool_name.as_deref().unwrap_or("").to_ascii_lowercase();
    let input = |key: &str| h.tool_input.as_ref().and_then(|i| i.get(key)).and_then(Value::as_str);
    if READ_TOOLS.contains(&tool.as_str()) {
        // Grep and Glob search the project when no path is given
        let path = input("file_path").or_else(|| input("path")).unwrap_or(".");
        return path_ok(&project, path);
    }
    if EDIT_TOOLS.contains(&tool.as_str()) {
        return input("file_path").or_else(|| input("notebook_path")).is_some_and(|p| path_ok(&project, p));
    }
    if tool == "bash" {
        return input("command").is_some_and(command_ok);
    }
    // MCP servers, web access, anything new or unknown
    false
}

/// The session's folder, if it is narrow enough to be a project. A session
/// in `/` or the home folder (`/Users/x`) would make the whole disk or
/// home "the project", so it gets no device approvals at all.
fn project_dir(cwd: &str) -> Option<PathBuf> {
    let dir = normalize(Path::new(cwd))?;
    (dir.components().count() > 3).then_some(dir)
}

/// The path, absolute and without `.` and `..`, by text only (symbolic
/// links are not followed). None for relative paths.
fn normalize(path: &Path) -> Option<PathBuf> {
    if !path.is_absolute() {
        return None;
    }
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            c => out.push(c),
        }
    }
    Some(out)
}

/// A path inside the project that touches nothing protected.
fn path_ok(project: &Path, path: &str) -> bool {
    if path.starts_with('~') {
        return false;
    }
    let Some(full) = normalize(&project.join(path)) else { return false };
    let Ok(inside) = full.strip_prefix(project) else { return false };
    inside.components().all(|c| match c {
        Component::Normal(name) => {
            let name = name.to_string_lossy();
            !name.starts_with('.') && !PROTECTED_FILES.iter().any(|p| p.eq_ignore_ascii_case(&name))
        }
        _ => false,
    })
}

fn command_ok(command: &str) -> bool {
    let Some(words) = words(command) else { return false };
    SAFE_COMMANDS.iter().any(|safe| {
        words.len() >= safe.len()
            && words.iter().zip(safe.iter()).all(|(w, s)| w == s)
            && words[safe.len()..].iter().all(|w| word_ok(w))
    })
}

/// A further word of a safe command: no option that runs or writes other
/// things, and nothing that points outside the project or at a protected
/// file. Commit messages are checked the same way; when in doubt the
/// request simply goes to the Mac.
fn word_ok(word: &str) -> bool {
    if UNSAFE_OPTIONS.iter().any(|o| word.starts_with(o)) || word == "-t" {
        return false;
    }
    if word.starts_with('-') {
        // The value of `--option=value` may be a path (--prefix, --manifest-path)
        return word.split_once('=').is_none_or(|(_, value)| value.is_empty() || word_ok(value));
    }
    !(word.starts_with('/') || word.starts_with('~') || word == ".." || word.contains("../") || word.contains("/.."))
        && word.split('/').all(|part| {
            // `.` alone and revision ranges like main...HEAD are fine
            let hidden = part.starts_with('.') && part != "." && !part.chars().all(|c| c == '.');
            !hidden && !PROTECTED_FILES.iter().any(|p| p.eq_ignore_ascii_case(part))
        })
}

/// Splits a single simple shell command into words. None as soon as the
/// shell could do more than run one program: chaining, pipes, redirection,
/// substitution, variables, escapes. Single quotes keep their content as is,
/// double quotes only without `$`, backticks and backslashes.
fn words(command: &str) -> Option<Vec<String>> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut started = false;
    let mut chars = command.trim().chars();
    while let Some(c) = chars.next() {
        match c {
            ' ' | '\t' => {
                if started {
                    words.push(std::mem::take(&mut word));
                    started = false;
                }
            }
            '\'' => {
                started = true;
                loop {
                    match chars.next()? {
                        '\'' => break,
                        c => word.push(c),
                    }
                }
            }
            '"' => {
                started = true;
                loop {
                    match chars.next()? {
                        '"' => break,
                        '$' | '`' | '\\' => return None,
                        c => word.push(c),
                    }
                }
            }
            ';' | '&' | '|' | '<' | '>' | '(' | ')' | '{' | '}' | '$' | '`' | '\\' | '\n' | '\r' | '#' | '!' => return None,
            c => {
                started = true;
                word.push(c);
            }
        }
    }
    if started {
        words.push(word);
    }
    (!words.is_empty()).then_some(words)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const DIR: &str = "/Users/x/Developer/leitstand";

    fn critical(tool: &str, input: Value) -> bool {
        critical_in(DIR, tool, input)
    }

    fn critical_in(cwd: &str, tool: &str, input: Value) -> bool {
        is_critical(&serde_json::from_value(json!({"cwd": cwd, "tool_name": tool, "tool_input": input})).unwrap())
    }

    fn bash(command: &str) -> bool {
        critical("Bash", json!({"command": command}))
    }

    #[test]
    fn everyday_commands_stay_on_the_device() {
        for command in [
            "npm test",
            "npm run build",
            "cargo test -p leitstand-core --locked",
            "cargo clippy --workspace --all-targets --locked -- -D warnings",
            ".venv/bin/pio test -e native",
            "git status",
            "git diff main...HEAD",
            "git log --oneline -5",
            "git add companion/core/src/approval.rs",
            "git commit -m \"fix: match tool names\"",
            "ls -la docs",
            "cat docs/SECURITY.md",
        ] {
            assert!(!bash(command), "{command}");
        }
    }

    #[test]
    fn everything_else_in_the_shell_goes_to_the_mac() {
        for command in [
            "git push origin main",
            "git -C . push",
            "GIT PUSH",
            "git reset --hard",
            "git branch -D main",
            "rm -rf build",
            "mv a b",
            "sudo ls",
            "bash -c \"git status\"",
            "python3 -c 'print(1)'",
            "npx something",
            "curl https://example.com",
            "npm ci",
            // chained, piped, redirected, substituted
            "npm test && git push",
            "git status; rm -rf /",
            "cat docs/x | sh",
            "echo x > ~/.zshrc",
            "git commit -m \"$(cat msg)\"",
            "npm test `whoami`",
            "ls\nrm -rf /",
            // outside the project or at protected files
            "cat /etc/passwd",
            "cat ~/.ssh/id_ed25519",
            "cat ../../.ssh/id_ed25519",
            "cat .env",
            "git add .github/workflows/ci.yml",
            "git diff --output=/tmp/x",
            "cargo test --config build.rustc-wrapper=x",
            "npm run build --script-shell=sh",
            "npm test --prefix=../other",
            "cargo test --manifest-path=/Users/x/other/Cargo.toml",
            "",
            "\"unclosed",
        ] {
            assert!(bash(command), "{command:?}");
        }
    }

    #[test]
    fn files_inside_the_project_stay_on_the_device() {
        assert!(!critical("Edit", json!({"file_path": format!("{DIR}/companion/core/src/approval.rs")})));
        assert!(!critical("Write", json!({"file_path": format!("{DIR}/docs/NEW.md")})));
        assert!(!critical("Read", json!({"file_path": format!("{DIR}/README.md")})));
        assert!(!critical("Grep", json!({"pattern": "is_critical"})), "no path: searches the project");
        assert!(!critical("Glob", json!({"pattern": "**/*.rs", "path": "companion"})));
        assert!(!critical("Write", json!({"file_path": "docs/NEW.md"})), "relative to the project");
    }

    #[test]
    fn files_outside_or_protected_go_to_the_mac() {
        for path in [
            "/Users/x/.zshrc".to_string(),
            "/Users/x/Developer/other/README.md".into(),
            format!("{DIR}/../other/x"),
            format!("{DIR}/.github/workflows/ci.yml"),
            format!("{DIR}/.git/hooks/pre-commit"),
            format!("{DIR}/.claude/settings.json"),
            format!("{DIR}/.vscode/tasks.json"),
            format!("{DIR}/.env"),
            format!("{DIR}/AGENTS.md"),
            format!("{DIR}/claude.md"),
            format!("{DIR}/companion/package.json"),
            format!("{DIR}/companion/Cargo.toml"),
            format!("{DIR}/firmware/platformio.ini"),
            "../other/x".into(),
        ] {
            assert!(critical("Write", json!({"file_path": path})), "{path}");
        }
        assert!(critical("Edit", json!({})), "no path");
        assert!(critical("Read", json!({"file_path": "/Users/x/.ssh/id_ed25519"})));
        assert!(critical("Grep", json!({"pattern": "token", "path": "/Users/x"})));
    }

    #[test]
    fn other_and_unknown_tools_go_to_the_mac() {
        for tool in ["mcp__github__merge", "MCP__github__merge", "WebFetch", "WebSearch", "Task", "SomethingNew", ""] {
            assert!(critical(tool, json!({"command": "ls", "file_path": format!("{DIR}/README.md")})), "{tool}");
        }
        assert!(!critical("BASH", json!({"command": "git status"})), "tool names in any spelling");
        assert!(critical("Bash", json!({})), "no command");
    }

    #[test]
    fn a_session_in_home_or_root_gets_no_device_approvals() {
        for cwd in ["/", "/Users", "/Users/x", "/Users/x/Developer/..", "", "relative"] {
            assert!(critical_in(cwd, "Bash", json!({"command": "git status"})), "{cwd:?}");
            assert!(critical_in(cwd, "Read", json!({"file_path": "/Users/x/notes.md"})), "{cwd:?}");
        }
        assert!(!critical_in("/Users/x/Developer", "Bash", json!({"command": "ls"})));
    }
}
