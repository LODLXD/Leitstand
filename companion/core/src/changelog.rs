//! Splits a changelog in the Keep a Changelog format (CHANGELOG.md of the
//! firmware and of the app) into versions for the Versionen section of the
//! settings. The app embeds both files at build time, so this only parses.

use serde::Serialize;

/// One `## [x.y.z] - date` block.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Version {
    /// "0.8.0", or "Unveröffentlicht" for changes not released yet
    pub version: String,
    /// "2026-12-02", empty when the heading has none
    pub date: String,
    pub sections: Vec<Section>,
}

/// One `### Hinzugefügt` block with its points.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Section {
    pub title: String,
    /// Plain text; `code` stays in backticks for the window to show as code
    pub items: Vec<String>,
}

/// The Versionen section of the settings: the running app and both logs.
#[derive(Debug, Clone, Serialize)]
pub struct Versions {
    pub app: String,
    pub app_log: Vec<Version>,
    pub firmware_log: Vec<Version>,
}

impl Versions {
    pub fn new(app: &str, app_log: &str, firmware_log: &str) -> Self {
        Versions { app: app.to_string(), app_log: parse(app_log), firmware_log: parse(firmware_log) }
    }
}

/// Newest first, as in the file. Text before the first version is the
/// file's introduction and left out.
pub fn parse(text: &str) -> Vec<Version> {
    let mut versions: Vec<Version> = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(heading) = trimmed.strip_prefix("## ") {
            let (version, date) = match heading.split_once(" - ") {
                Some((v, d)) => (v, d.trim()),
                None => (heading, ""),
            };
            let version = version.trim().trim_start_matches('[').trim_end_matches(']');
            versions.push(Version { version: version.to_string(), date: date.to_string(), sections: Vec::new() });
        } else if let Some(title) = trimmed.strip_prefix("### ") {
            if let Some(v) = versions.last_mut() {
                v.sections.push(Section { title: title.trim().to_string(), items: Vec::new() });
            }
        } else if let Some(item) = trimmed.strip_prefix("- ") {
            if let Some(s) = versions.last_mut().and_then(|v| v.sections.last_mut()) {
                s.items.push(plain(item));
            }
        } else if !trimmed.is_empty() {
            // A point wrapped onto the next line belongs to that point
            if let Some(last) = versions.last_mut().and_then(|v| v.sections.last_mut()).and_then(|s| s.items.last_mut()) {
                last.push(' ');
                last.push_str(&plain(trimmed));
            }
        }
    }
    versions
}

/// Markdown the window shows as text: bold marks go, links keep their text.
fn plain(text: &str) -> String {
    let text = text.replace("**", "");
    let mut out = String::with_capacity(text.len());
    let mut rest = text.as_str();
    while let Some(open) = rest.find('[') {
        let after = &rest[open + 1..];
        // A link only when the very next "]" is followed by "("
        let link = after
            .find(']')
            .filter(|&mid| after[mid + 1..].starts_with('('))
            .and_then(|mid| after[mid + 2..].find(')').map(|close| (mid, mid + 2 + close)));
        match link {
            Some((mid, close)) => {
                out.push_str(&rest[..open]);
                out.push_str(&after[..mid]);
                rest = &after[close + 1..];
            }
            None => {
                out.push_str(&rest[..=open]);
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "# Changelog\n\nIntro with a [link](https://example.org).\n\n\
        ## [Unveröffentlicht]\n\n### Behoben\n\n- Reconnects after sleep\n\n\
        ## [0.8.0] - 2026-12-02\n\n### Hinzugefügt\n\n- **Kopplung:** `pair` shows a code,\n  held for 3 s\n- See [PROTOCOL.md](PROTOCOL.md)\n\n\
        ### Geändert\n\n- Protokoll 3\n";

    #[test]
    fn splits_versions_sections_and_items() {
        let v = parse(SAMPLE);
        assert_eq!(v.len(), 2, "the introduction is no version");
        assert_eq!(v[0].version, "Unveröffentlicht");
        assert_eq!(v[0].date, "");
        assert_eq!(v[0].sections[0].items, ["Reconnects after sleep"]);
        assert_eq!(v[1].version, "0.8.0");
        assert_eq!(v[1].date, "2026-12-02");
        let titles: Vec<&str> = v[1].sections.iter().map(|s| s.title.as_str()).collect();
        assert_eq!(titles, ["Hinzugefügt", "Geändert"]);
    }

    #[test]
    fn items_become_plain_text_and_keep_code() {
        let items = &parse(SAMPLE)[1].sections[0].items;
        assert_eq!(items[0], "Kopplung: `pair` shows a code, held for 3 s", "wrapped line joins its point");
        assert_eq!(items[1], "See PROTOCOL.md");
    }

    #[test]
    fn a_bracket_without_link_stays() {
        assert_eq!(plain("[x] and a [link](u) and [y"), "[x] and a link and [y");
    }

    #[test]
    fn both_real_changelogs_parse() {
        for text in [include_str!("../../CHANGELOG.md"), include_str!("../../../CHANGELOG.md")] {
            let v = parse(text);
            assert!(!v.is_empty());
            assert!(v.iter().all(|v| !v.sections.is_empty() && v.sections.iter().all(|s| !s.items.is_empty())));
        }
    }
}
