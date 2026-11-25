//! Events from the device (docs/PROTOCOL.md, protocol 2).

use serde_json::Value;

pub const PROTOCOL_VERSION: i64 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Press {
    Short,
    Long,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Agent(u8),
    Slot(u8),
    Confirm,
    Cancel,
    Pause,
    Model,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Hello { firmware: String, protocol: i64 },
    Knob(i32),
    KnobPress(Press),
    Key(Key, Press),
}

fn press(v: &Value) -> Option<Press> {
    match v.as_str()? {
        "short" => Some(Press::Short),
        "long" => Some(Press::Long),
        _ => None,
    }
}

/// One line from the device. Anything unknown or broken is `None`: the
/// device may be newer than the app, and a bad line must never stop it.
pub fn parse_event(line: &str) -> Option<Event> {
    let v: Value = serde_json::from_str(line.trim()).ok()?;
    match v.get("evt")?.as_str()? {
        "hello" => Some(Event::Hello {
            firmware: v.get("fw").and_then(Value::as_str).unwrap_or("").to_string(),
            protocol: v.get("proto").and_then(Value::as_i64).unwrap_or(0),
        }),
        "knob" => {
            if let Some(d) = v.get("delta").and_then(Value::as_i64) {
                Some(Event::Knob(d.clamp(-10, 10) as i32))
            } else {
                Some(Event::KnobPress(press(v.get("press")?)?))
            }
        }
        "key" => {
            let p = press(v.get("press")?)?;
            let n = v.get("n").and_then(Value::as_u64).unwrap_or(0);
            let key = match v.get("key")?.as_str()? {
                "agent" if (1..=4).contains(&n) => Key::Agent(n as u8),
                "slot" if (1..=6).contains(&n) => Key::Slot(n as u8),
                "confirm" => Key::Confirm,
                "cancel" => Key::Cancel,
                "pause" => Key::Pause,
                "model" => Key::Model,
                _ => return None,
            };
            Some(Event::Key(key, p))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_all_events() {
        assert_eq!(
            parse_event(r#"{"evt":"hello","fw":"0.4.0","proto":2,"display":"dwin480x272"}"#),
            Some(Event::Hello { firmware: "0.4.0".into(), protocol: 2 })
        );
        assert_eq!(parse_event(r#"{"evt":"knob","delta":-1}"#), Some(Event::Knob(-1)));
        assert_eq!(parse_event(r#"{"evt":"knob","press":"long"}"#), Some(Event::KnobPress(Press::Long)));
        assert_eq!(
            parse_event(r#"{"evt":"key","key":"agent","n":2,"press":"short"}"#),
            Some(Event::Key(Key::Agent(2), Press::Short))
        );
        assert_eq!(
            parse_event(r#"{"evt":"key","key":"pause","press":"short"}"#),
            Some(Event::Key(Key::Pause, Press::Short))
        );
    }

    #[test]
    fn ignores_broken_or_unknown_lines() {
        for line in [
            "",
            "not json",
            r#"{"evt":"key","key":"agent","n":9,"press":"short"}"#,
            r#"{"evt":"key","key":"turbo","press":"short"}"#,
            r#"{"evt":"knob","press":"double"}"#,
            r#"{"evt":"future"}"#,
            r#"[1,2]"#,
        ] {
            assert_eq!(parse_event(line), None, "{line}");
        }
    }
}
