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
pub const MIN_WINDOW_WIDTH: f32 = 880.0;
pub const MIN_WINDOW_HEIGHT: f32 = 560.0;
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
            width: 1160.0,
            height: 760.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Config {
    pub schema_version: u32,
    /// True after the first-run setup wizard is finished.
    pub setup_complete: bool,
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
    /// Token cap for screen text context (default 2,000).
    pub screen_context_tokens: u32,
    /// Path to a local Whisper ggml model file (optional).
    pub whisper_model_path: Option<String>,
    /// Speech language for voice input (for example "en").
    pub speech_language: String,
    /// Consent for microphone use. Can be revoked in Settings.
    pub mic_consent: bool,
    /// Consent for screen text capture. Can be revoked in Settings.
    pub screen_consent: bool,
    pub local_model_path: Option<String>,
    pub data_dir: Option<String>,
    pub hotkeys: Hotkeys,
    pub window: WindowState,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            setup_complete: false,
            provider: "openrouter".into(),
            base_url: "https://openrouter.ai/api/v1".into(),
            model: "openai/gpt-4o-mini".into(),
            answer_language: "English".into(),
            ui_language: "en".into(),
            theme: "dark".into(),
            font_size_px: 15,
            overlay_opacity: 1.0,
            always_on_top: true,
            auto_save_history: true,
            max_context_tokens: 4000,
            screen_context_tokens: 2000,
            whisper_model_path: None,
            speech_language: "en".into(),
            mic_consent: false,
            screen_consent: false,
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
        if !crate::gateway::is_known_provider(&self.provider) {
            self.provider = "openrouter".into();
        }
        self.base_url = self.base_url.trim().to_string();
        if self.base_url.is_empty() {
            self.base_url = crate::gateway::provider_base_url(&self.provider).into();
        }
        self.model = self.model.trim().to_string();
        if self.model.is_empty() {
            self.model = Config::default().model;
        }
        self.answer_language = self.answer_language.trim().to_string();
        if self.answer_language.is_empty() {
            self.answer_language = "English".into();
        }
        self.ui_language = self.ui_language.trim().to_string();
        if self.ui_language.is_empty() {
            self.ui_language = "en".into();
        }
        if !THEMES.contains(&self.theme.as_str()) {
            self.theme = "dark".into();
        }
        self.font_size_px = self.font_size_px.clamp(MIN_FONT_SIZE, MAX_FONT_SIZE);
        if !self.overlay_opacity.is_finite() {
            self.overlay_opacity = 1.0;
        }
        self.overlay_opacity = self.overlay_opacity.clamp(MIN_OPACITY, MAX_OPACITY);
        self.max_context_tokens = self
            .max_context_tokens
            .clamp(MAX_CONTEXT_MIN, MAX_CONTEXT_MAX);
        self.screen_context_tokens = self.screen_context_tokens.clamp(200, 8000);
        self.speech_language = self.speech_language.trim().to_string();
        if self.speech_language.is_empty() {
            self.speech_language = "en".into();
        }
        self.whisper_model_path = self
            .whisper_model_path
            .as_deref()
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .map(str::to_string);
        self.local_model_path = self
            .local_model_path
            .as_deref()
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .map(str::to_string);
        if !self.window.width.is_finite() {
            self.window.width = WindowState::default().width;
        }
        if !self.window.height.is_finite() {
            self.window.height = WindowState::default().height;
        }
        self.window.width = self.window.width.clamp(MIN_WINDOW_WIDTH, MAX_WINDOW_SIZE);
        self.window.height = self.window.height.clamp(MIN_WINDOW_HEIGHT, MAX_WINDOW_SIZE);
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
                Some(format!(
                    "config.json could not be read. Defaults are used. ({err})"
                )),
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
        let mut cfg = Config {
            theme: "neon".into(),
            font_size_px: 999,
            overlay_opacity: f32::NAN,
            max_context_tokens: 1,
            ..Default::default()
        };
        cfg.window.width = 10.0;
        cfg.window.height = -5.0;
        cfg.window.x = Some(f32::INFINITY);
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
        let mut cfg = Config {
            theme: "light".into(),
            font_size_px: 18,
            overlay_opacity: 0.75,
            always_on_top: false,
            ..Default::default()
        };
        cfg.window.x = Some(120.0);
        cfg.window.y = Some(80.0);
        cfg.window.width = 960.0;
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
    fn sanitize_accepts_all_providers() {
        for preset in crate::gateway::PROVIDERS {
            let mut cfg = Config {
                provider: preset.id.into(),
                base_url: String::new(),
                ..Default::default()
            };
            cfg.sanitize();
            assert_eq!(cfg.provider, preset.id);
            assert_eq!(cfg.base_url, preset.base_url);
        }
    }

    #[test]
    fn sanitize_fixes_provider_fields() {
        let mut cfg = Config {
            provider: "weird".into(),
            base_url: "  ".into(),
            model: " ".into(),
            answer_language: "".into(),
            setup_complete: true,
            ..Default::default()
        };
        cfg.sanitize();
        assert_eq!(cfg.provider, "openrouter");
        assert_eq!(cfg.base_url, "https://openrouter.ai/api/v1");
        assert_eq!(cfg.model, Config::default().model);
        assert_eq!(cfg.answer_language, "English");
        assert!(cfg.setup_complete);
    }

    #[test]
    fn sanitize_fixes_voice_and_screen_fields() {
        let mut cfg = Config {
            screen_context_tokens: 5,
            speech_language: "  ".into(),
            whisper_model_path: Some("   ".into()),
            ..Default::default()
        };
        cfg.sanitize();
        assert_eq!(cfg.screen_context_tokens, 200);
        assert_eq!(cfg.speech_language, "en");
        assert_eq!(cfg.whisper_model_path, None);
        cfg.screen_context_tokens = 99_999;
        cfg.whisper_model_path = Some(" C:/models/ggml-tiny.bin ".into());
        cfg.sanitize();
        assert_eq!(cfg.screen_context_tokens, 8000);
        assert_eq!(
            cfg.whisper_model_path.as_deref(),
            Some("C:/models/ggml-tiny.bin")
        );
    }

    #[test]
    fn sanitize_fixes_local_model_path() {
        let mut cfg = Config {
            local_model_path: Some("   ".into()),
            ..Default::default()
        };
        cfg.sanitize();
        assert_eq!(cfg.local_model_path, None);
        cfg.local_model_path = Some(" C:/models/qwen.gguf ".into());
        cfg.sanitize();
        assert_eq!(cfg.local_model_path.as_deref(), Some("C:/models/qwen.gguf"));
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
