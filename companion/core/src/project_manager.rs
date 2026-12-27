//! Projects from the VS Code extension Project Manager (alefragnani), so a
//! project key made from a VS Code window gets the same name and area as in
//! VS Code instead of the window title (docs/COMPANION.md, "Tasten am Mac").
//! Read only: the list belongs to Project Manager, Leitstand never writes it.

use serde::Deserialize;

/// Where Project Manager keeps its list, relative to the home folder. The
/// setting `projectManager.projectsLocation` can move it; then nothing is
/// found and the window title is used as before.
pub const PROJECTS_FILE: &str = "Library/Application Support/Code/User/globalStorage/alefragnani.project-manager/projects.json";

/// Key colour per area tag. Saturated, because the LEDs show pale colours
/// wrong (docs/DECISIONS.md, 29.11.2026).
/// The colours of the VS Code profiles of the same name, made bright for
/// the LEDs (colors::led_color of each profile's status bar). Used until a
/// window of the project connects and reports its profile colour itself.
const TAG_COLORS: [(&str, &str); 5] = [
    ("Web & App", "#ffba40"),
    ("Infra & GitOps", "#ff4051"),
    ("Hardware & System", "#9e40ff"),
    ("Unity & C#", "#40ffa7"),
    ("GitHub & Profile", "#64748b"),
];

#[derive(Debug, Deserialize)]
struct Entry {
    name: String,
    #[serde(rename = "rootPath")]
    root_path: String,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default = "enabled")]
    enabled: bool,
}

fn enabled() -> bool {
    true
}

/// A project from the list that matches a window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    pub name: String,
    /// The repo folder; for a `.code-workspace` entry the folder it lies in
    pub folder: String,
    /// From the first tag that is an area, else none (the app picks one)
    pub color: Option<String>,
}

/// The project whose folder holds one of the window's `folders`. The
/// deepest folder wins, like `Store::project_for_path`. A broken or
/// missing list finds nothing.
pub fn find(json: &str, folders: &[String], home: &str) -> Option<Listed> {
    let entries: Vec<Entry> = serde_json::from_str(json).ok()?;
    let mut best: Option<Listed> = None;
    for e in entries.into_iter().filter(|e| e.enabled) {
        let folder = repo_folder(&e.root_path, home);
        if folder.is_empty() {
            continue;
        }
        let inside = |f: &String| {
            let f = f.trim_end_matches('/');
            f == folder || f.starts_with(&format!("{folder}/"))
        };
        if folders.iter().any(inside) && best.as_ref().is_none_or(|b| folder.len() > b.folder.len()) {
            let color = e.tags.iter().find_map(|t| TAG_COLORS.iter().find(|(tag, _)| tag == t)).map(|(_, c)| c.to_string());
            best = Some(Listed { name: e.name, folder, color });
        }
    }
    best
}

/// `~` and `$home` as Project Manager allows them; a workspace file stands
/// for the folder it lies in, which holds all its roots.
fn repo_folder(root: &str, home: &str) -> String {
    let home = home.trim_end_matches('/');
    let path = if let Some(rest) = root.strip_prefix("~/").or_else(|| root.strip_prefix("$home/")) {
        format!("{home}/{rest}")
    } else {
        root.to_string()
    };
    let path = path.trim_end_matches('/');
    let path = if path.ends_with(".code-workspace") { path.rsplit_once('/').map_or("", |(dir, _)| dir) } else { path };
    path.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str = r#"[
        {"name": "Leitstand", "rootPath": "/Users/x/Developer/leitstand/leitstand.code-workspace", "paths": [], "tags": ["Hardware & System"], "enabled": true},
        {"name": "Kliqtape", "rootPath": "/Users/x/Desktop/Open Source/kliqtape", "tags": ["Web & App"], "enabled": true},
        {"name": "Profil", "rootPath": "~/Developer/Guppy997", "tags": ["Persönlich"]},
        {"name": "Alt", "rootPath": "/Users/x/Developer/alt", "tags": [], "enabled": false},
        {"name": "Repo", "rootPath": "/Users/x/Developer/repo", "tags": []},
        {"name": "Repo Web", "rootPath": "/Users/x/Developer/repo/apps/web", "tags": ["Web & App"]}
    ]"#;

    fn folders(f: &[&str]) -> Vec<String> {
        f.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn workspace_file_matches_its_roots() {
        let roots = folders(&["/Users/x/Developer/leitstand/firmware", "/Users/x/Developer/leitstand"]);
        let p = find(LIST, &roots, "/Users/x").unwrap();
        assert_eq!(p.name, "Leitstand");
        assert_eq!(p.folder, "/Users/x/Developer/leitstand");
        assert_eq!(p.color.as_deref(), Some("#9e40ff"));
    }

    #[test]
    fn plain_folder_with_spaces_and_area_colour() {
        let p = find(LIST, &folders(&["/Users/x/Desktop/Open Source/kliqtape/"]), "/Users/x").unwrap();
        assert_eq!((p.name.as_str(), p.color.as_deref()), ("Kliqtape", Some("#ffba40")));
    }

    #[test]
    fn home_shortcut_and_unknown_tag() {
        let p = find(LIST, &folders(&["/Users/x/Developer/Guppy997"]), "/Users/x/").unwrap();
        assert_eq!((p.name.as_str(), p.color), ("Profil", None));
    }

    #[test]
    fn deepest_folder_wins() {
        let p = find(LIST, &folders(&["/Users/x/Developer/repo/apps/web/src"]), "/Users/x").unwrap();
        assert_eq!(p.name, "Repo Web");
        assert_eq!(find(LIST, &folders(&["/Users/x/Developer/repo/docs"]), "/Users/x").unwrap().name, "Repo");
    }

    #[test]
    fn nothing_for_disabled_similar_or_broken() {
        assert_eq!(find(LIST, &folders(&["/Users/x/Developer/alt"]), "/Users/x"), None);
        assert_eq!(find(LIST, &folders(&["/Users/x/Developer/repo-old"]), "/Users/x"), None);
        assert_eq!(find(LIST, &[], "/Users/x"), None);
        assert_eq!(find("not json", &folders(&["/Users/x/Developer/repo"]), "/Users/x"), None);
    }
}
