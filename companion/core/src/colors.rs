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

/// A colour bright and saturated enough for the LEDs, same hue. VS Code
/// profiles use dark colours (status bar #4a2a6b) that barely light a
/// WS2812B; this keeps the hue and turns saturation and brightness up.
pub fn led_color(hex: &str) -> Option<String> {
    if !is_hex(hex) {
        return None;
    }
    let ch = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).map(|v| v as f32 / 255.0).unwrap_or(0.0);
    let (r, g, b) = (ch(1), ch(3), ch(5));
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    if d < 0.02 {
        // Grey stays grey, just brighter
        return Some("#c0c0c0".into());
    }
    let h = if max == r {
        60.0 * ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    let s = (d / max).max(0.75);
    // HSV back to RGB with full brightness
    let c = s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let (r, g, b) = match h as u32 / 60 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = 1.0 - c;
    let byte = |v: f32| ((v + m) * 255.0).round() as u8;
    Some(format!("#{:02x}{:02x}{:02x}", byte(r), byte(g), byte(b)))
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
    fn profile_colours_get_bright_for_the_leds() {
        // The four VS Code profiles (status bar colours)
        assert_eq!(led_color("#6b4f1d").as_deref(), Some("#ffba40"), "Web & App");
        assert_eq!(led_color("#6b1f26").as_deref(), Some("#ff4051"), "Infra & GitOps");
        assert_eq!(led_color("#4a2a6b").as_deref(), Some("#9e40ff"), "Hardware & System");
        assert_eq!(led_color("#1f5a3f").as_deref(), Some("#40ffa7"), "Unity & C#");
        assert_eq!(led_color("#333333").as_deref(), Some("#c0c0c0"));
        assert_eq!(led_color("lila"), None);
    }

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
