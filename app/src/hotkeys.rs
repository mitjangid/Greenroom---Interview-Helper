//! Global hotkey registration with global-hotkey. The pure parsing and
//! conflict checks live in greenroom-core::hotkeys.

use eframe::egui;
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use greenroom_core::config::Hotkeys;
use greenroom_core::hotkeys::{parse_hotkey, ParsedHotkey, HOTKEY_ACTIONS};
use std::sync::Mutex;

/// Pressed hotkey ids, filled by the global event handler. The handler wakes the
/// UI thread with a repaint request, and the UI thread drains this queue.
static PENDING: Mutex<Vec<u32>> = Mutex::new(Vec::new());

/// Install the global hotkey event handler. Call this once after the app context
/// exists. The handler replaces the shared event receiver so that the UI thread
/// and a wake-up thread do not compete for the same events.
pub fn install_event_handler(ctx: egui::Context) {
    GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
        if event.state() == HotKeyState::Pressed {
            if let Ok(mut pending) = PENDING.lock() {
                pending.push(event.id());
            }
        }
        ctx.request_repaint();
    }));
}

pub struct HotkeyManager {
    manager: GlobalHotKeyManager,
    registered: Vec<(u32, &'static str, HotKey)>,
}

impl HotkeyManager {
    /// Register all valid hotkeys. Returns the manager and a list of problems
    /// (for example a shortcut already used by another app).
    pub fn new(hotkeys: &Hotkeys) -> (Option<Self>, Vec<String>) {
        let manager = match GlobalHotKeyManager::new() {
            Ok(m) => m,
            Err(err) => {
                return (
                    None,
                    vec![format!(
                        "Global shortcuts are not available. Use the buttons in the app instead. Details: {err}"
                    )],
                )
            }
        };
        let mut registered = Vec::new();
        let mut problems = Vec::new();
        for (action, label) in HOTKEY_ACTIONS {
            let Some(text) = value_for(hotkeys, action) else {
                continue;
            };
            let parsed = match parse_hotkey(text) {
                Ok(p) => p,
                Err(msg) => {
                    problems.push(format!("{label}: {msg}"));
                    continue;
                }
            };
            let Some(code) = to_code(&parsed.key) else {
                problems.push(format!("{label}: the key {} is not supported.", parsed.key));
                continue;
            };
            let hotkey = HotKey::new(to_modifiers(&parsed), code);
            match manager.register(hotkey) {
                Ok(()) => registered.push((hotkey.id(), action, hotkey)),
                Err(err) => problems.push(format!(
                    "{label} ({}) could not be registered. Another app may use it. Use the button in the app instead. Details: {err}",
                    parsed.canonical()
                )),
            }
        }
        (
            Some(Self {
                manager,
                registered,
            }),
            problems,
        )
    }

    /// Take the next pressed hotkey action, if any.
    pub fn poll(&self) -> Option<&'static str> {
        let ids: Vec<u32> = PENDING
            .lock()
            .map(|mut pending| pending.drain(..).collect())
            .unwrap_or_default();
        let mut found = None;
        for id in ids {
            if let Some((_, action, _)) = self.registered.iter().find(|(rid, _, _)| *rid == id) {
                found = Some(*action);
            }
        }
        found
    }
}

impl Drop for HotkeyManager {
    fn drop(&mut self) {
        for (_, _, hotkey) in &self.registered {
            let _ = self.manager.unregister(*hotkey);
        }
    }
}

fn value_for<'a>(hotkeys: &'a Hotkeys, action: &str) -> Option<&'a str> {
    match action {
        "toggle_panel" => Some(&hotkeys.toggle_panel),
        "push_to_talk" => Some(&hotkeys.push_to_talk),
        "end_answer" => Some(&hotkeys.end_answer),
        "open_settings" => Some(&hotkeys.open_settings),
        _ => None,
    }
}

fn to_modifiers(parsed: &ParsedHotkey) -> Option<Modifiers> {
    let mut mods = Modifiers::empty();
    if parsed.ctrl {
        mods |= Modifiers::CONTROL;
    }
    if parsed.shift {
        mods |= Modifiers::SHIFT;
    }
    if parsed.alt {
        mods |= Modifiers::ALT;
    }
    if parsed.win {
        mods |= Modifiers::META;
    }
    if mods.is_empty() {
        None
    } else {
        Some(mods)
    }
}

fn to_code(key: &str) -> Option<Code> {
    Some(match key {
        "Space" => Code::Space,
        "Comma" => Code::Comma,
        "Period" => Code::Period,
        "Slash" => Code::Slash,
        "Semicolon" => Code::Semicolon,
        "Minus" => Code::Minus,
        "Equal" => Code::Equal,
        "Escape" => Code::Escape,
        "Enter" => Code::Enter,
        "Tab" => Code::Tab,
        "Backspace" => Code::Backspace,
        "Delete" => Code::Delete,
        "Insert" => Code::Insert,
        "Home" => Code::Home,
        "End" => Code::End,
        "PageUp" => Code::PageUp,
        "PageDown" => Code::PageDown,
        "Up" => Code::ArrowUp,
        "Down" => Code::ArrowDown,
        "Left" => Code::ArrowLeft,
        "Right" => Code::ArrowRight,
        "F1" => Code::F1,
        "F2" => Code::F2,
        "F3" => Code::F3,
        "F4" => Code::F4,
        "F5" => Code::F5,
        "F6" => Code::F6,
        "F7" => Code::F7,
        "F8" => Code::F8,
        "F9" => Code::F9,
        "F10" => Code::F10,
        "F11" => Code::F11,
        "F12" => Code::F12,
        other => {
            let mut chars = other.chars();
            let ch = chars.next()?;
            if chars.next().is_some() {
                return None;
            }
            match ch {
                'A' => Code::KeyA,
                'B' => Code::KeyB,
                'C' => Code::KeyC,
                'D' => Code::KeyD,
                'E' => Code::KeyE,
                'F' => Code::KeyF,
                'G' => Code::KeyG,
                'H' => Code::KeyH,
                'I' => Code::KeyI,
                'J' => Code::KeyJ,
                'K' => Code::KeyK,
                'L' => Code::KeyL,
                'M' => Code::KeyM,
                'N' => Code::KeyN,
                'O' => Code::KeyO,
                'P' => Code::KeyP,
                'Q' => Code::KeyQ,
                'R' => Code::KeyR,
                'S' => Code::KeyS,
                'T' => Code::KeyT,
                'U' => Code::KeyU,
                'V' => Code::KeyV,
                'W' => Code::KeyW,
                'X' => Code::KeyX,
                'Y' => Code::KeyY,
                'Z' => Code::KeyZ,
                '0' => Code::Digit0,
                '1' => Code::Digit1,
                '2' => Code::Digit2,
                '3' => Code::Digit3,
                '4' => Code::Digit4,
                '5' => Code::Digit5,
                '6' => Code::Digit6,
                '7' => Code::Digit7,
                '8' => Code::Digit8,
                '9' => Code::Digit9,
                _ => return None,
            }
        }
    })
}
