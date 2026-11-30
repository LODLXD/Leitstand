//! Key colours the user can change in the app: the four agents and the four
//! bottom keys. Project keys light in their project's colour.

use serde::{Deserialize, Serialize};

use crate::store::Error;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Colors {
    /// A1..A4
    pub agents: [String; 4],
    pub confirm: String,
    pub pause: String,
    pub cancel: String,
    pub model: String,
}

impl Default for Colors {
    /// Saturated colours that stay apart on WS2812B LEDs (screen colours like
    /// #22c55e look bluish there, docs/DECISIONS.md 29.11.2026). The bottom
    /// keys match the firmware's own defaults.
    fn default() -> Self {
        Self {
            agents: ["#00d5ff", "#8a2bff", "#ff2bd6", "#ff7a00"].map(String::from),
            confirm: "#00ff00".into(),
            pause: "#ffa000".into(),
            cancel: "#ff0000".into(),
            model: "#0000ff".into(),
        }
    }
}

/// `#rrggbb`, the only form the device understands.
pub fn is_hex(c: &str) -> bool {
    c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|ch| ch.is_ascii_hexdigit())
}

impl Colors {
    pub fn validate(&self) -> Result<(), Error> {
        let all = self.agents.iter().chain([&self.confirm, &self.pause, &self.cancel, &self.model]);
        for c in all {
            if !is_hex(c) {
                return Err(Error::Invalid(format!("„{c}“ ist keine Farbe im Format #rrggbb.")));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_valid_and_broken_colours_are_refused() {
        assert!(Colors::default().validate().is_ok());
        let mut c = Colors::default();
        c.agents[2] = "pink".into();
        assert!(c.validate().is_err());
        c.agents[2] = "#ff00".into();
        assert!(c.validate().is_err());
    }
}
