//! App config: defaults, load, sanitize, and atomic save.

use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::Path;

pub const SCHEMA_VERSION: u32 = 1;
pub const MIN_FONT_SIZE: u32 = 12;
pub const MAX_FONT_SIZE: u32 = 24;
pub const MIN_OPACITY: f32 = 0.20;
pub const MAX_OPACITY: f32 = 1.00;
pub const MIN_WINDOW_WIDTH: f32 = 340.0;
pub const MIN_WINDOW_HEIGHT: f32 = 280.0;
pub const MAX_WINDOW_SIZE: f32 = 4000.0;
pub const MAX_CONTEXT_MIN: u32 = 512;
pub const MAX_CONTEXT_MAX: u32 = 128_000;

pub const THEMES: [&str; 3] = ["dark", "light", "high-contrast"];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Hotkeys {
    pub toggle_panel: String,
    pub push_to_talk: String,
    pub end_answer: String,
    pub open_settings: String,
}

impl Default for Hotkeys {
    fn default() -> Self {
        Self {
            toggle_panel: "Ctrl+Shift+Space".into(),
            push_to_talk: "Ctrl+Shift+V".into(),
            end_answer: "Esc".into(),
            open_settings: "Ctrl+Shift+Comma".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct WindowState {
    pub x: Option<f32>,
    pub y: Option<f32>,
    pub width: f32,
    pub height: f32,
}

impl Default for WindowState {
    fn default() -> Self {
        Self {
            x: None,
            y: None,
            width: 420.0,
            height: 620.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Config {
    pub schema_version: u32,
    pub provider: String,
    pub base_url: String,
    pub model: String,
    pub answer_language: String,
    pub ui_language: String,
    pub theme: String,
    pub font_size_px: u32,
    pub overlay_opacity: f32,
    pub always_on_top: bool,
    pub auto_save_history: bool,
    pub max_context_tokens: u32,
    pub local_model_path: Option<String>,
    pub data_dir: Option<String>,
    pub hotkeys: Hotkeys,
    pub window: WindowState,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            provider: "openrouter".into(),
            base_url: "https://openrouter.ai/api/v1".into(),
            model: "openai/gpt-4o-mini".into(),
            answer_language: "en".into(),
            ui_language: "en".into(),
            theme: "dark".into(),
            font_size_px: 15,
            overlay_opacity: 0.92,
            always_on_top: true,
            auto_save_history: true,
            max_context_tokens: 4000,
            local_model_path: None,
            data_dir: None,
            hotkeys: Hotkeys::default(),
            window: WindowState::default(),
        }
    }
}

impl Config {
    /// Clamp every field to a valid range. Bad values become safe defaults.
    pub fn sanitize(&mut self) {
        self.schema_version = SCHEMA_VERSION;
        if !THEMES.contains(&self.theme.as_str()) {
            self.theme = "dark".into();
        }
        self.font_size_px = self.font_size_px.clamp(MIN_FONT_SIZE, MAX_FONT_SIZE);
        if !self.overlay_opacity.is_finite() {
            self.overlay_opacity = 0.92;
        }
        self.overlay_opacity = self.overlay_opacity.clamp(MIN_OPACITY, MAX_OPACITY);
        self.max_context_tokens = self
            .max_context_tokens
            .clamp(MAX_CONTEXT_MIN, MAX_CONTEXT_MAX);
        if !self.window.width.is_finite() {
            self.window.width = WindowState::default().width;
        }
        if !self.window.height.is_finite() {
            self.window.height = WindowState::default().height;
        }
        self.window.width = self
            .window
            .width
            .clamp(MIN_WINDOW_WIDTH, MAX_WINDOW_SIZE);
        self.window.height = self
            .window
            .height
            .clamp(MIN_WINDOW_HEIGHT, MAX_WINDOW_SIZE);
        if let Some(x) = self.window.x {
            if !x.is_finite() {
                self.window.x = None;
            }
        }
        if let Some(y) = self.window.y {
            if !y.is_finite() {
                self.window.y = None;
            }
        }
    }

    /// Load config from a file. A missing or broken file returns defaults
    /// plus a warning message. The app never fails to start because of config.
    pub fn load(path: &Path) -> (Config, Option<String>) {
        match fs::read_to_string(path) {
            Ok(text) => match serde_json::from_str::<Config>(&text) {
                Ok(mut cfg) => {
                    cfg.sanitize();
                    (cfg, None)
                }
                Err(err) => (
                    Config::default(),
                    Some(format!(
                        "config.json is not valid. Defaults are used. ({err})"
                    )),
                ),
            },
            Err(err) if err.kind() == io::ErrorKind::NotFound => (Config::default(), None),
            Err(err) => (
                Config::default(),
                Some(format!("config.json could not be read. Defaults are used. ({err})")),
            ),
        }
    }

    /// Save config as pretty JSON. Writes a temp file first, then renames it.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        let mut cfg = self.clone();
        cfg.sanitize();
        let text = serde_json::to_string_pretty(&cfg)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, text)?;
        fs::rename(&tmp, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_file(name: &str) -> std::path::PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir()
            .join(format!("interview-shield-test-{nanos}"))
            .join(name)
    }

    #[test]
    fn defaults_are_valid() {
        let mut cfg = Config::default();
        let before = cfg.clone();
        cfg.sanitize();
        assert_eq!(cfg, before);
        assert_eq!(cfg.schema_version, SCHEMA_VERSION);
        assert!((MIN_OPACITY..=MAX_OPACITY).contains(&cfg.overlay_opacity));
        assert!((MIN_FONT_SIZE..=MAX_FONT_SIZE).contains(&cfg.font_size_px));
        assert!(THEMES.contains(&cfg.theme.as_str()));
    }

    #[test]
    fn sanitize_clamps_bad_values() {
        let mut cfg = Config::default();
        cfg.theme = "neon".into();
        cfg.font_size_px = 999;
        cfg.overlay_opacity = f32::NAN;
        cfg.window.width = 10.0;
        cfg.window.height = -5.0;
        cfg.window.x = Some(f32::INFINITY);
        cfg.max_context_tokens = 1;
        cfg.sanitize();
        assert_eq!(cfg.theme, "dark");
        assert_eq!(cfg.font_size_px, MAX_FONT_SIZE);
        assert!(cfg.overlay_opacity.is_finite());
        assert!((MIN_OPACITY..=MAX_OPACITY).contains(&cfg.overlay_opacity));
        assert_eq!(cfg.window.width, MIN_WINDOW_WIDTH);
        assert_eq!(cfg.window.height, MIN_WINDOW_HEIGHT);
        assert_eq!(cfg.window.x, None);
        assert_eq!(cfg.max_context_tokens, MAX_CONTEXT_MIN);
    }

    #[test]
    fn save_and_load_round_trip() {
        let path = temp_file("config.json");
        let mut cfg = Config::default();
        cfg.theme = "light".into();
        cfg.font_size_px = 18;
        cfg.overlay_opacity = 0.75;
        cfg.always_on_top = false;
        cfg.window.x = Some(120.0);
        cfg.window.y = Some(80.0);
        cfg.window.width = 500.0;
        cfg.window.height = 700.0;
        cfg.save(&path).unwrap();

        let (loaded, warning) = Config::load(&path);
        assert!(warning.is_none());
        assert_eq!(loaded, cfg);
        // Atomic save leaves no temp file behind.
        assert!(!path.with_extension("json.tmp").exists());
    }

    #[test]
    fn missing_file_gives_defaults_without_warning() {
        let path = temp_file("missing.json");
        let (cfg, warning) = Config::load(&path);
        assert_eq!(cfg, Config::default());
        assert!(warning.is_none());
    }

    #[test]
    fn broken_file_gives_defaults_with_warning() {
        let path = temp_file("broken.json");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "{ not json").unwrap();
        let (cfg, warning) = Config::load(&path);
        assert_eq!(cfg, Config::default());
        assert!(warning.is_some());
    }

    #[test]
    fn unknown_fields_are_ignored() {
        let path = temp_file("future.json");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, r#"{"theme":"light","future_field":123}"#).unwrap();
        let (cfg, warning) = Config::load(&path);
        assert!(warning.is_none());
        assert_eq!(cfg.theme, "light");
        assert_eq!(cfg.font_size_px, Config::default().font_size_px);
    }
}
