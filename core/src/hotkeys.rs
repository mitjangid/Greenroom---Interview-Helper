//! Hotkey text parsing, normalization, and conflict checks.
//! Example text: "Ctrl+Shift+Space". The app registers these as global
//! shortcuts, with in-app shortcuts as the fallback.

use crate::config::Hotkeys;

/// (config field name, user-facing action label)
pub const HOTKEY_ACTIONS: [(&str, &str); 4] = [
    ("toggle_panel", "Show/hide panel"),
    ("push_to_talk", "Push-to-talk"),
    ("end_answer", "End answer"),
    ("open_settings", "Open Settings"),
];

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ParsedHotkey {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub win: bool,
    pub key: String,
}

impl ParsedHotkey {
    pub fn canonical(&self) -> String {
        let mut parts = Vec::new();
        if self.ctrl {
            parts.push("Ctrl".to_string());
        }
        if self.shift {
            parts.push("Shift".to_string());
        }
        if self.alt {
            parts.push("Alt".to_string());
        }
        if self.win {
            parts.push("Win".to_string());
        }
        parts.push(self.key.clone());
        parts.join("+")
    }
}

fn normalize_named_key(lower: &str) -> Option<&'static str> {
    Some(match lower {
        "space" => "Space",
        "comma" => "Comma",
        "period" | "dot" => "Period",
        "slash" => "Slash",
        "semicolon" => "Semicolon",
        "minus" => "Minus",
        "equal" => "Equal",
        "escape" | "esc" => "Escape",
        "enter" | "return" => "Enter",
        "tab" => "Tab",
        "backspace" => "Backspace",
        "delete" | "del" => "Delete",
        "insert" => "Insert",
        "home" => "Home",
        "end" => "End",
        "pageup" => "PageUp",
        "pagedown" => "PageDown",
        "up" | "arrowup" => "Up",
        "down" | "arrowdown" => "Down",
        "left" | "arrowleft" => "Left",
        "right" | "arrowright" => "Right",
        "f1" => "F1",
        "f2" => "F2",
        "f3" => "F3",
        "f4" => "F4",
        "f5" => "F5",
        "f6" => "F6",
        "f7" => "F7",
        "f8" => "F8",
        "f9" => "F9",
        "f10" => "F10",
        "f11" => "F11",
        "f12" => "F12",
        _ => return None,
    })
}

/// Parse hotkey text such as "Ctrl+Shift+Space". Returns a clear error message
/// for unknown keys, unknown modifiers, or missing parts.
pub fn parse_hotkey(text: &str) -> Result<ParsedHotkey, String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err("Type a shortcut, for example Ctrl+Shift+Space.".to_string());
    }
    let parts: Vec<&str> = trimmed.split('+').map(str::trim).collect();
    if parts.iter().any(|p| p.is_empty()) {
        return Err("A shortcut needs a key. Example: Ctrl+Shift+Space.".to_string());
    }
    let (key_part, modifier_parts) = parts.split_last().unwrap();
    let mut parsed = ParsedHotkey {
        ctrl: false,
        shift: false,
        alt: false,
        win: false,
        key: String::new(),
    };
    for m in modifier_parts {
        match m.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => parsed.ctrl = true,
            "shift" => parsed.shift = true,
            "alt" | "option" => parsed.alt = true,
            "win" | "super" | "cmd" | "command" | "meta" | "windows" => parsed.win = true,
            other => {
                return Err(format!(
                    "Unknown modifier '{other}'. Use Ctrl, Shift, Alt, or Win."
                ))
            }
        }
    }
    let lower_key = key_part.to_ascii_lowercase();
    let key = if lower_key.len() == 1 {
        let ch = lower_key.chars().next().unwrap();
        if ch.is_ascii_alphanumeric() {
            ch.to_ascii_uppercase().to_string()
        } else {
            return Err(format!(
                "Unknown key '{key_part}'. Use a letter, digit, F1-F12, or a key like Space or Comma."
            ));
        }
    } else if let Some(named) = normalize_named_key(&lower_key) {
        named.to_string()
    } else {
        return Err(format!(
            "Unknown key '{key_part}'. Use a letter, digit, F1-F12, or a key like Space or Comma."
        ));
    };
    parsed.key = key;
    Ok(parsed)
}

/// Canonical text for a hotkey, e.g. "Ctrl+Shift+Space".
pub fn normalize_hotkey(text: &str) -> Result<String, String> {
    Ok(parse_hotkey(text)?.canonical())
}

fn hotkey_value<'a>(hotkeys: &'a Hotkeys, action: &str) -> Option<&'a str> {
    Some(match action {
        "toggle_panel" => &hotkeys.toggle_panel,
        "push_to_talk" => &hotkeys.push_to_talk,
        "end_answer" => &hotkeys.end_answer,
        "open_settings" => &hotkeys.open_settings,
        _ => return None,
    })
}

fn action_label(action: &str) -> &'static str {
    HOTKEY_ACTIONS
        .iter()
        .find(|(field, _)| *field == action)
        .map(|(_, label)| *label)
        .unwrap_or("Shortcut")
}

/// Check all hotkeys. Returns one clear error message on the first problem.
pub fn validate_hotkeys(hotkeys: &Hotkeys) -> Result<(), String> {
    let mut seen: Vec<(String, String)> = Vec::new();
    for (action, _) in HOTKEY_ACTIONS {
        let Some(value) = hotkey_value(hotkeys, action) else {
            continue;
        };
        let canonical = parse_hotkey(value)
            .map_err(|msg| format!("{}: {}", action_label(action), msg))?
            .canonical();
        if let Some((other_action, _)) = seen.iter().find(|(_, key)| key == &canonical) {
            return Err(format!(
                "The shortcut {canonical} is used by both '{}' and '{}'. Choose a different shortcut.",
                action_label(other_action),
                action_label(action)
            ));
        }
        seen.push((action.to_string(), canonical));
    }
    Ok(())
}

/// Check one changed shortcut against the others. Returns a user-facing error.
pub fn check_hotkey_conflict(hotkeys: &Hotkeys, action: &str) -> Result<String, String> {
    let Some(value) = hotkey_value(hotkeys, action) else {
        return Err("Unknown shortcut action.".to_string());
    };
    let canonical =
        parse_hotkey(value).map_err(|msg| format!("{}: {}", action_label(action), msg))?;
    for (other, _) in HOTKEY_ACTIONS {
        if other == action {
            continue;
        }
        let Some(other_value) = hotkey_value(hotkeys, other) else {
            continue;
        };
        if let Ok(other_parsed) = parse_hotkey(other_value) {
            if other_parsed == canonical {
                return Err(format!(
                    "The shortcut {} is already used by '{}'.",
                    canonical.canonical(),
                    action_label(other)
                ));
            }
        }
    }
    Ok(canonical.canonical())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_default_shortcuts() {
        assert_eq!(
            normalize_hotkey("Ctrl+Shift+Space").unwrap(),
            "Ctrl+Shift+Space"
        );
        assert_eq!(normalize_hotkey("ctrl+shift+v").unwrap(), "Ctrl+Shift+V");
        assert_eq!(normalize_hotkey("Esc").unwrap(), "Escape");
        assert_eq!(
            normalize_hotkey("Shift+Ctrl+Comma").unwrap(),
            "Ctrl+Shift+Comma"
        );
        assert_eq!(normalize_hotkey("Alt+F4").unwrap(), "Alt+F4");
        assert_eq!(normalize_hotkey("Win+1").unwrap(), "Win+1");
    }

    #[test]
    fn rejects_bad_shortcuts() {
        assert!(parse_hotkey("").is_err());
        assert!(parse_hotkey("Ctrl+").is_err());
        assert!(parse_hotkey("Hyper+Space")
            .unwrap_err()
            .contains("Unknown modifier"));
        assert!(parse_hotkey("Ctrl+Banana")
            .unwrap_err()
            .contains("Unknown key"));
        assert!(parse_hotkey("Ctrl+??").is_err());
    }

    #[test]
    fn defaults_are_valid_and_unique() {
        assert!(validate_hotkeys(&Hotkeys::default()).is_ok());
    }

    #[test]
    fn detects_duplicate_shortcuts() {
        let h = Hotkeys {
            push_to_talk: "ctrl+shift+space".into(),
            ..Default::default()
        };
        let err = validate_hotkeys(&h).unwrap_err();
        assert!(err.contains("more than one action") || err.contains("used by both"));
        let err = check_hotkey_conflict(&h, "push_to_talk").unwrap_err();
        assert!(err.contains("Show/hide panel"), "{err}");
    }

    #[test]
    fn reports_invalid_shortcut_with_action_name() {
        let h = Hotkeys {
            open_settings: "Ctrl+Nope".into(),
            ..Default::default()
        };
        let err = validate_hotkeys(&h).unwrap_err();
        assert!(err.contains("Open Settings"));
        assert!(err.contains("Unknown key"));
    }

    #[test]
    fn accepts_changed_shortcut_without_conflict() {
        let h = Hotkeys {
            end_answer: "Ctrl+Shift+X".into(),
            ..Default::default()
        };
        assert_eq!(
            check_hotkey_conflict(&h, "end_answer").unwrap(),
            "Ctrl+Shift+X"
        );
        assert!(validate_hotkeys(&h).is_ok());
    }
}
