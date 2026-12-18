#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! GreenRoom - Interview Rehearse App — desktop shell.
//! Pure Rust UI with eframe/egui. Sprints 1-8: setup, coach, templates,
//! sessions, history, notes, exports, mock interviews, STAR stories,
//! question bank, prep, coding coach, answer library, voice and screen context,
//! offline mode, prep pack export, accessibility, themes, speech feedback,
//! usage stats, and release 1.0 hardening.

mod hotkeys;
mod mock;
mod prep;
mod screen;
mod voice;

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Margin, RichText, Stroke, TextStyle,
};
use greenroom_core::config::{Hotkeys, MAX_FONT_SIZE, MIN_FONT_SIZE, THEMES};
use greenroom_core::db::{self, Database, Note, SessionDetail, SessionSummary, UsageStats};
use greenroom_core::export;
use greenroom_core::gateway::{
    provider_base_url, provider_default_model, provider_name, validate_base_url, ChatMessage,
    ErrorCode, Gateway, GatewayConfig, ProviderKind, PROVIDERS,
};
use greenroom_core::hotkeys as hk;
use greenroom_core::language as lang_core;
use greenroom_core::mock_interview::MockConfig;
use greenroom_core::net::{self as net_core, NetState};
use greenroom_core::review as review_core;
use greenroom_core::screen as screen_core;
use greenroom_core::secrets::{self, SecretData};
use greenroom_core::session::{SessionMachine, SessionState};
use greenroom_core::speech as speech_core;
use greenroom_core::templates::{render, TemplateStore};
use greenroom_core::theme as theme_core;
use greenroom_core::tokens::{estimate_tokens, trim_messages};
use greenroom_core::voice as voice_core;
use greenroom_core::{AppPaths, Config, Logger};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;

const APP_NAME: &str = "GreenRoom";
const APP_TITLE: &str = "GreenRoom - Interview Rehearse App";
const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
const MIN_PASSPHRASE_LEN: usize = 8;

fn main() -> eframe::Result {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("."));
    let app_paths = AppPaths::new(exe_dir);
    if let Err(err) = app_paths.ensure() {
        eprintln!("GreenRoom: cannot create data folder: {err}");
        std::process::exit(1);
    }

    let (config, warning) = Config::load(&app_paths.config_file);
    let logger = Logger::new(&app_paths.log_file);
    logger.info(&format!(
        "app start version={APP_VERSION} portable=true app_dir={} data_dir={}",
        app_paths.app_dir.display(),
        app_paths.data_dir.display()
    ));
    if let Some(msg) = &warning {
        logger.warn(msg);
    }

    let app = match App::new(app_paths, config, logger, warning) {
        Ok(app) => app,
        Err(err) => {
            eprintln!("GreenRoom: cannot start async runtime: {err}");
            std::process::exit(1);
        }
    };

    let mut viewport = egui::ViewportBuilder::default()
        .with_title(APP_TITLE)
        .with_inner_size([app.config.window.width, app.config.window.height])
        .with_min_inner_size([
            greenroom_core::config::MIN_WINDOW_WIDTH,
            greenroom_core::config::MIN_WINDOW_HEIGHT,
        ])
        .with_decorations(true)
        .with_transparent(true)
        .with_window_level(window_level(app.config.always_on_top));
    if let (Some(x), Some(y)) = (app.config.window.x, app.config.window.y) {
        viewport = viewport.with_position([x, y]);
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(APP_TITLE, options, Box::new(|_cc| Ok(Box::new(app))))
}

fn window_level(always_on_top: bool) -> egui::viewport::WindowLevel {
    if always_on_top {
        egui::viewport::WindowLevel::AlwaysOnTop
    } else {
        egui::viewport::WindowLevel::Normal
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    Home,
    Coach,
    Mock,
    Star,
    Questions,
    Prep,
    Coding,
    Answers,
    History,
    Notes,
    Settings,
    Templates,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Gate {
    Setup,
    Unlock,
    Main,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ConfirmAction {
    DeleteSession(String),
    ClearHistory,
    WipeAll,
    ClearPrep(String),
    DeleteStory(String),
    DeleteAnswer(String),
    ResetStats,
    CloseActive,
}

enum TaskMsg {
    TestDone {
        ok: bool,
        text: String,
    },
    StreamDelta(String),
    StreamDone {
        finish_reason: Option<String>,
    },
    StreamFailed {
        code: String,
    },
    CompleteDone {
        tag: String,
        result: Result<String, String>,
    },
    VoiceDone {
        result: Result<String, String>,
    },
    NetDone(NetState),
}

#[derive(Clone)]
struct ProviderForm {
    provider: String,
    base_url: String,
    model: String,
    api_key: String,
    answer_language: String,
    passphrase: String,
    passphrase_confirm: String,
    testing: bool,
    test_result: Option<Result<String, String>>,
    error: Option<String>,
    saved_note: Option<String>,
}

impl ProviderForm {
    fn from_config(config: &Config) -> Self {
        Self {
            provider: config.provider.clone(),
            base_url: config.base_url.clone(),
            model: config.model.clone(),
            api_key: String::new(),
            answer_language: config.answer_language.clone(),
            passphrase: String::new(),
            passphrase_confirm: String::new(),
            testing: false,
            test_result: None,
            error: None,
            saved_note: None,
        }
    }

    fn apply_to_config(&self, config: &mut Config) {
        config.provider = self.provider.clone();
        config.base_url = self.base_url.trim().to_string();
        config.model = self.model.trim().to_string();
        let lang = self.answer_language.trim();
        config.answer_language = if lang.is_empty() {
            "English".to_string()
        } else {
            lang.to_string()
        };
    }

    /// Validate the form and build a gateway config. A blank API key field
    /// keeps `existing_key`.
    fn to_gateway_config(&self, existing_key: Option<&str>) -> Result<GatewayConfig, String> {
        let kind = ProviderKind::from_config(&self.provider);
        validate_base_url(kind, &self.base_url)?;
        if self.model.trim().is_empty() {
            return Err("Model is required.".to_string());
        }
        let typed = self.api_key.trim();
        let key = if !typed.is_empty() {
            typed.to_string()
        } else {
            existing_key.unwrap_or("").trim().to_string()
        };
        if kind.requires_key() && key.is_empty() {
            return Err("API key is required for this provider.".to_string());
        }
        Ok(GatewayConfig::new(
            kind,
            self.base_url.trim(),
            self.model.trim(),
            if key.is_empty() { None } else { Some(key) },
        ))
    }
}

impl Drop for ProviderForm {
    fn drop(&mut self) {
        secrets::wipe(&mut self.api_key);
        secrets::wipe(&mut self.passphrase);
        secrets::wipe(&mut self.passphrase_confirm);
    }
}

struct Palette {
    bg: [u8; 3],
    text: Color32,
    muted: Color32,
    accent: Color32,
    border: Color32,
    button: Color32,
    button_hover: Color32,
    active: Color32,
    input_bg: Color32,
    surface: Color32,
    surface_alt: Color32,
    sidebar: Color32,
    accent_soft: Color32,
    on_accent: Color32,
    success: Color32,
    warning: Color32,
    danger: Color32,
    dark: bool,
    alpha: u8,
}

impl Palette {
    /// Return a copy where every color carries the window opacity alpha.
    fn faded(mut self, alpha: u8) -> Self {
        let fade = |c: Color32| Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha);
        self.text = fade(self.text);
        self.muted = fade(self.muted);
        self.accent = fade(self.accent);
        self.border = fade(self.border);
        self.button = fade(self.button);
        self.button_hover = fade(self.button_hover);
        self.active = fade(self.active);
        self.input_bg = fade(self.input_bg);
        self.surface = fade(self.surface);
        self.surface_alt = fade(self.surface_alt);
        self.sidebar = fade(self.sidebar);
        self.accent_soft = fade(self.accent_soft);
        self.on_accent = fade(self.on_accent);
        self.success = fade(self.success);
        self.warning = fade(self.warning);
        self.danger = fade(self.danger);
        self.alpha = alpha;
        self
    }

    fn bg_color(&self) -> Color32 {
        Color32::from_rgba_unmultiplied(self.bg[0], self.bg[1], self.bg[2], self.alpha)
    }
}

fn palette(theme: &str) -> Palette {
    let core = theme_core::palette(theme);
    let color = |rgb: [u8; 3]| Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
    let c = |r: u8, g: u8, b: u8| Color32::from_rgb(r, g, b);
    let (surface, surface_alt, sidebar, accent_soft, on_accent, success, warning, danger, dark) =
        match theme {
            "light" => (
                c(255, 255, 255),
                c(239, 242, 248),
                c(236, 240, 247),
                c(219, 229, 252),
                c(255, 255, 255),
                c(22, 128, 72),
                c(176, 110, 10),
                c(190, 45, 55),
                false,
            ),
            "high-contrast" => (
                c(12, 12, 12),
                c(20, 20, 20),
                c(0, 0, 0),
                c(70, 60, 0),
                c(0, 0, 0),
                c(0, 255, 120),
                c(255, 220, 0),
                c(255, 90, 90),
                true,
            ),
            _ => (
                c(22, 27, 37),
                c(28, 34, 47),
                c(17, 21, 29),
                c(31, 45, 78),
                c(11, 17, 30),
                c(88, 200, 140),
                c(236, 178, 74),
                c(240, 105, 105),
                true,
            ),
        };
    Palette {
        bg: core.bg,
        text: color(core.text),
        muted: color(core.muted),
        accent: color(core.accent),
        border: color(core.border),
        button: color(core.button),
        button_hover: color(core.button_hover),
        active: color(core.active),
        input_bg: color(core.input_bg),
        surface,
        surface_alt,
        sidebar,
        accent_soft,
        on_accent,
        success,
        warning,
        danger,
        dark,
        alpha: 255,
    }
}

struct App {
    paths: AppPaths,
    config: Config,
    logger: Logger,
    warning: Option<String>,
    page: Page,
    style_dirty: bool,
    config_dirty: bool,
    last_rect: Option<egui::Rect>,
    rt: tokio::runtime::Runtime,
    tx: Sender<TaskMsg>,
    rx: Receiver<TaskMsg>,
    // Access control and keys
    secrets: Option<SecretData>,
    session_passphrase: Option<String>,
    unlock_passphrase: String,
    unlock_error: Option<String>,
    form: ProviderForm,
    // Templates
    templates: TemplateStore,
    template_selected: String,
    template_loaded_id: String,
    template_name: String,
    template_body: String,
    template_note: Option<String>,
    // Coach
    coach_template: String,
    coach_input: String,
    chat: Vec<ChatMessage>,
    streaming: bool,
    cancel_flag: Arc<AtomicBool>,
    last_error: Option<(String, String, String)>,
    retry_available: bool,
    trim_note: Option<String>,
    coach_note: Option<String>,
    include_docs: bool,
    // Database and sessions
    db: Option<Database>,
    db_error: Option<String>,
    machine: SessionMachine,
    current_session: Option<String>,
    notes: Vec<Note>,
    note_input: String,
    note_focus: bool,
    session_note: Option<String>,
    // History
    history: Vec<SessionSummary>,
    history_filter: String,
    history_detail: Option<SessionDetail>,
    history_note: Option<String>,
    // Data controls
    confirm: Option<ConfirmAction>,
    data_note: Option<String>,
    wiped: bool,
    allow_close: bool,
    // Hotkeys and window
    hotkeys: Option<hotkeys::HotkeyManager>,
    hotkey_form: Hotkeys,
    hotkey_note: Option<String>,
    hotkey_thread_started: bool,
    hidden: bool,
    // Feature states
    mock_cfg: MockConfig,
    mock: mock::MockState,
    star: mock::StarState,
    qb: mock::QuestionBankState,
    prep: prep::PrepState,
    coding: prep::CodingState,
    answers: prep::AnswersState,
    review: mock::ReviewState,
    // Voice
    recorder: Option<voice::Recorder>,
    recording: bool,
    voice_status: Option<String>,
    voice_error: Option<String>,
    transcript: String,
    // Screen
    screen_capture: Option<screen_core::ScreenCapture>,
    screen_preview: Option<screen_core::ScreenContext>,
    screen_consent_prompt: bool,
    screen_status: Option<String>,
    screen_attached: Option<String>,
    // Sprint 7: offline state, help, stats, speech feedback
    net_state: NetState,
    net_probe_started: Option<std::time::Instant>,
    net_probing: bool,
    show_help: bool,
    stats: Option<UsageStats>,
    speech_feedback: Option<speech_core::SpeechFeedback>,
    voice_duration_ms: u64,
    voice_long_pauses: u32,
}

impl App {
    fn new(
        paths: AppPaths,
        config: Config,
        logger: Logger,
        warning: Option<String>,
    ) -> Result<Self, std::io::Error> {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()?;
        let (tx, rx) = mpsc::channel();
        let templates = TemplateStore::load(&paths.templates_file);
        let form = ProviderForm::from_config(&config);
        let template_selected = templates
            .templates()
            .first()
            .map(|t| t.id.clone())
            .unwrap_or_else(|| "behavioral".to_string());
        let hotkey_form = config.hotkeys.clone();
        Ok(Self {
            paths,
            config,
            logger,
            warning,
            page: Page::Home,
            style_dirty: true,
            config_dirty: false,
            last_rect: None,
            rt,
            tx,
            rx,
            secrets: None,
            session_passphrase: None,
            unlock_passphrase: String::new(),
            unlock_error: None,
            form,
            templates,
            coach_template: template_selected.clone(),
            template_selected,
            template_loaded_id: String::new(),
            template_name: String::new(),
            template_body: String::new(),
            template_note: None,
            coach_input: String::new(),
            chat: Vec::new(),
            streaming: false,
            cancel_flag: Arc::new(AtomicBool::new(false)),
            last_error: None,
            retry_available: false,
            trim_note: None,
            coach_note: None,
            include_docs: false,
            db: None,
            db_error: None,
            machine: SessionMachine::new(),
            current_session: None,
            notes: Vec::new(),
            note_input: String::new(),
            note_focus: false,
            session_note: None,
            history: Vec::new(),
            history_filter: String::new(),
            history_detail: None,
            history_note: None,
            confirm: None,
            data_note: None,
            wiped: false,
            allow_close: false,
            hotkeys: None,
            hotkey_form,
            hotkey_note: None,
            hotkey_thread_started: false,
            hidden: false,
            mock_cfg: MockConfig::default(),
            mock: mock::MockState::default(),
            star: mock::StarState::default(),
            qb: mock::QuestionBankState::default(),
            prep: prep::PrepState::default(),
            coding: prep::CodingState::default(),
            answers: prep::AnswersState::default(),
            review: mock::ReviewState::default(),
            recorder: None,
            recording: false,
            voice_status: None,
            voice_error: None,
            transcript: String::new(),
            screen_capture: None,
            screen_preview: None,
            screen_consent_prompt: false,
            screen_status: None,
            screen_attached: None,
            net_state: NetState::Online,
            net_probe_started: None,
            net_probing: false,
            show_help: false,
            stats: None,
            speech_feedback: None,
            voice_duration_ms: 0,
            voice_long_pauses: 0,
        })
    }

    fn gate(&self) -> Gate {
        if !self.config.setup_complete {
            Gate::Setup
        } else if self.secrets.is_none() {
            if secrets::secrets_exist(&self.paths.secrets_file) {
                Gate::Unlock
            } else {
                Gate::Setup
            }
        } else {
            Gate::Main
        }
    }

    fn save_config(&mut self) {
        if self.wiped {
            return;
        }
        if let Some(rect) = self.last_rect {
            self.config.window.x = Some(rect.min.x);
            self.config.window.y = Some(rect.min.y);
            self.config.window.width = rect.width();
            self.config.window.height = rect.height();
        }
        match self.config.save(&self.paths.config_file) {
            Ok(()) => {
                self.config_dirty = false;
            }
            Err(err) => {
                self.logger.error(&format!("config save failed: {err}"));
            }
        }
    }

    fn on_config_changed(&mut self, ctx: &egui::Context) {
        self.style_dirty = true;
        self.net_probe_started = None;
        ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(window_level(
            self.config.always_on_top,
        )));
        self.save_config();
    }

    fn apply_style(&mut self, ctx: &egui::Context) {
        let p = palette(&self.config.theme);
        let use_light = !p.dark;
        let mut visuals = if use_light {
            egui::Visuals::light()
        } else {
            egui::Visuals::dark()
        };
        let transparent = Color32::TRANSPARENT;
        let radius = CornerRadius::same(8);
        visuals.weak_text_color = Some(p.muted);
        visuals.panel_fill = transparent;
        visuals.window_fill = p.surface;
        visuals.window_stroke = Stroke::new(1.0, p.border);
        visuals.window_corner_radius = CornerRadius::same(12);
        visuals.menu_corner_radius = CornerRadius::same(8);
        visuals.window_shadow = egui::epaint::Shadow {
            offset: [0, 8],
            blur: 24,
            spread: 0,
            color: Color32::from_black_alpha(70),
        };
        visuals.popup_shadow = egui::epaint::Shadow {
            offset: [0, 4],
            blur: 14,
            spread: 0,
            color: Color32::from_black_alpha(60),
        };
        visuals.extreme_bg_color = p.input_bg;
        visuals.text_edit_bg_color = Some(p.input_bg);
        visuals.faint_bg_color = p.surface_alt;
        visuals.hyperlink_color = p.accent;
        visuals.selection.bg_fill = p.accent;
        visuals.selection.stroke = Stroke::new(1.0, p.on_accent);
        visuals.warn_fg_color = p.warning;
        visuals.error_fg_color = p.danger;
        visuals.widgets.noninteractive.bg_fill = p.surface;
        visuals.widgets.noninteractive.weak_bg_fill = p.surface;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
        visuals.widgets.noninteractive.corner_radius = radius;
        visuals.widgets.inactive.bg_fill = p.button;
        visuals.widgets.inactive.weak_bg_fill = p.button;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, p.border);
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, p.text);
        visuals.widgets.inactive.corner_radius = radius;
        visuals.widgets.hovered.bg_fill = p.button_hover;
        visuals.widgets.hovered.weak_bg_fill = p.button_hover;
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, p.accent.gamma_multiply(0.75));
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, p.text);
        visuals.widgets.hovered.corner_radius = radius;
        visuals.widgets.active.bg_fill = p.active;
        visuals.widgets.active.weak_bg_fill = p.active;
        // Focused widgets use the active visuals, so this is the visible focus ring.
        visuals.widgets.active.bg_stroke = Stroke::new(2.0, p.accent);
        visuals.widgets.active.fg_stroke = Stroke::new(1.0, p.text);
        visuals.widgets.active.corner_radius = radius;
        visuals.widgets.open.bg_fill = p.surface_alt;
        visuals.widgets.open.weak_bg_fill = p.surface_alt;
        visuals.widgets.open.bg_stroke = Stroke::new(1.0, p.border);
        visuals.widgets.open.fg_stroke = Stroke::new(1.0, p.text);
        visuals.widgets.open.corner_radius = radius;
        let theme = if use_light {
            egui::Theme::Light
        } else {
            egui::Theme::Dark
        };
        ctx.set_theme(theme);
        ctx.set_visuals_of(theme, visuals);

        let size = self.config.font_size_px as f32;
        ctx.all_styles_mut(|style| {
            style.text_styles = [
                (TextStyle::Heading, FontId::proportional(size + 10.0)),
                (TextStyle::Body, FontId::proportional(size)),
                (TextStyle::Button, FontId::proportional(size)),
                (
                    TextStyle::Small,
                    FontId::proportional((size - 2.5).max(11.0)),
                ),
                (TextStyle::Monospace, FontId::monospace(size)),
            ]
            .into();
            style.spacing.item_spacing = egui::vec2(10.0, 8.0);
            style.spacing.button_padding = egui::vec2(14.0, 7.0);
            style.spacing.interact_size = egui::vec2(40.0, 34.0);
            style.spacing.menu_margin = Margin::same(6);
        });
        self.style_dirty = false;
    }

    fn poll_tasks(&mut self, ctx: &egui::Context) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                TaskMsg::TestDone { ok, text } => {
                    self.form.testing = false;
                    self.form.test_result = Some(if ok { Ok(text) } else { Err(text) });
                    self.logger.info(&format!("connection test ok={ok}"));
                }
                TaskMsg::StreamDelta(delta) => {
                    if let Some(last) = self.chat.last_mut() {
                        if last.role == "assistant" {
                            last.content.push_str(&delta);
                        }
                    }
                }
                TaskMsg::StreamDone { finish_reason } => {
                    self.streaming = false;
                    self.retry_available = false;
                    self.last_error = None;
                    let content = self
                        .chat
                        .last()
                        .filter(|m| m.role == "assistant")
                        .map(|m| m.content.clone())
                        .unwrap_or_default();
                    let chars = content.chars().count();
                    if !content.trim().is_empty() {
                        if let (Some(db), Some(sid)) =
                            (self.db.as_ref(), self.current_session.clone())
                        {
                            let _ =
                                db.add_message(&sid, "assistant", &content, "{\"kind\":\"coach\"}");
                        }
                    }
                    self.logger.info(&format!(
                        "stream done chars={chars} finish={:?}",
                        finish_reason
                    ));
                }
                TaskMsg::StreamFailed { code } => {
                    self.streaming = false;
                    self.retry_available = true;
                    if let Some(last) = self.chat.last() {
                        if last.role == "assistant" && last.content.is_empty() {
                            self.chat.pop();
                        }
                    }
                    let info = ErrorCode::all()
                        .into_iter()
                        .find(|c| c.as_str() == code)
                        .map(|c| {
                            (
                                c.as_str().to_string(),
                                c.message().to_string(),
                                c.action().to_string(),
                            )
                        })
                        .unwrap_or_else(|| {
                            (
                                code.clone(),
                                "The request failed.".to_string(),
                                "Try again.".to_string(),
                            )
                        });
                    self.last_error = Some(info);
                    self.logger.warn(&format!("stream failed code={code}"));
                }
                TaskMsg::CompleteDone { tag, result } => {
                    self.handle_complete(ctx, &tag, result);
                }
                TaskMsg::VoiceDone { result } => {
                    self.recording = false;
                    match result {
                        Ok(text) => {
                            let mut feedback =
                                speech_core::analyze_transcript(&text, self.voice_duration_ms);
                            feedback.long_pauses = self.voice_long_pauses;
                            self.speech_feedback = Some(feedback);
                            self.transcript = text;
                            self.voice_error = None;
                            self.voice_status = Some(
                                "Transcript ready. Edit it, then send or insert it.".to_string(),
                            );
                        }
                        Err(msg) => {
                            self.voice_status = None;
                            self.voice_error = Some(msg);
                        }
                    }
                }
                TaskMsg::NetDone(state) => {
                    self.net_probing = false;
                    self.net_state = state;
                }
            }
            ctx.request_repaint();
        }
    }

    fn handle_complete(&mut self, ctx: &egui::Context, tag: &str, result: Result<String, String>) {
        match tag {
            "mock_score" | "mock_followup" | "mock_report" => {
                self.handle_mock_complete(ctx, tag, result);
            }
            "prep" | "coding_hint" | "coding_review" | "star_draft" => {
                self.handle_prep_complete(ctx, tag, result);
            }
            "session_review" => self.handle_review_complete(result),
            _ => {}
        }
    }

    // ---------- Database and sessions ----------

    fn open_db(&mut self) {
        let Some(data) = self.secrets.as_mut() else {
            return;
        };
        if secrets::ensure_db_key(data) {
            if let Some(pass) = self.session_passphrase.clone() {
                let _ = secrets::save_secrets(&self.paths.secrets_file, &pass, data);
            }
        }
        let key = data.db_key.clone();
        match Database::open(&self.paths.db_file, &key) {
            Ok(db) => {
                self.db = Some(db);
                self.db_error = None;
                self.logger.info("database opened");
                self.load_prep_docs();
                self.refresh_history();
                self.refresh_stories();
                self.refresh_answers();
                self.refresh_stats();
            }
            Err(err) => {
                self.db_error = Some(format!("The database could not be opened: {err}"));
                self.logger.error(&format!("database open failed: {err}"));
            }
        }
    }

    fn load_prep_docs(&mut self) {
        let Some(db) = self.db.as_ref() else {
            return;
        };
        if let Ok(Some(doc)) = db.get_prep_document("resume") {
            self.prep.resume = doc.body;
        }
        if let Ok(Some(doc)) = db.get_prep_document("job_description") {
            self.prep.jd = doc.body;
        }
        self.prep.loaded = true;
    }

    fn refresh_history(&mut self) {
        let Some(db) = self.db.as_ref() else {
            return;
        };
        let filter = if self.history_filter.is_empty() {
            None
        } else {
            Some(self.history_filter.as_str())
        };
        match db.list_sessions(filter) {
            Ok(list) => self.history = list,
            Err(err) => self.history_note = Some(format!("Could not load history: {err}")),
        }
    }

    fn refresh_stories(&mut self) {
        let Some(db) = self.db.as_ref() else {
            return;
        };
        let tag = if self.star.tag_filter.is_empty() {
            None
        } else {
            Some(self.star.tag_filter.as_str())
        };
        if let Ok(list) = db.list_stories(&self.star.search, tag) {
            self.star.stories = list;
        }
        if let Ok(tags) = db.story_tags() {
            self.star.all_tags = tags;
        }
    }

    fn refresh_stats(&mut self) {
        self.stats = self.db.as_ref().and_then(|db| db.stats().ok());
    }

    fn offline_block(&self) -> Option<(&'static str, String, &'static str)> {
        net_core::offline_block(
            &self.config.provider,
            &self.config.base_url,
            self.net_state.is_online(),
        )
    }

    fn export_prep_pack(&mut self) {
        let Some(db) = self.db.as_ref() else {
            self.data_note = Some("The database is not open.".to_string());
            return;
        };
        let stories = db.list_stories("", None).unwrap_or_default();
        let filter = greenroom_core::question_bank::QuestionFilter {
            favorites_only: true,
            ..Default::default()
        };
        let questions = db.list_questions(&filter).unwrap_or_default();
        let answers = db.list_answers("", false).unwrap_or_default();
        let notes = db.all_notes().unwrap_or_default();
        let md = export::export_prep_pack_markdown(&stories, &questions, &answers, &notes);
        match export::write_export_file(&self.paths.exports_dir, &export::prep_pack_filename(), &md)
        {
            Ok(path) => {
                self.data_note = Some(format!("Prep pack exported to {}", path.display()));
                self.logger.info("prep pack exported");
            }
            Err(err) => {
                self.data_note = Some(format!("Prep pack export failed: {err}"));
                self.logger
                    .error(&format!("prep pack export failed: {err}"));
            }
        }
    }

    fn refresh_answers(&mut self) {
        let Some(db) = self.db.as_ref() else {
            return;
        };
        if let Ok(list) = db.list_answers(&self.answers.search, self.answers.favorites_only) {
            self.answers.list = list;
        }
    }

    fn start_session(&mut self, mode: &str, title: &str) -> Option<String> {
        // Close any open session first so only one session is active at a time.
        if self.machine.is_active() || self.machine.is_paused() {
            let _ = self.machine.end();
            self.cancel_flag.store(true, Ordering::SeqCst);
            if let (Some(db), Some(sid)) = (self.db.as_ref(), self.current_session.clone()) {
                let _ = db.end_session(&sid);
            }
            self.current_session = None;
            self.notes.clear();
        }
        let db = self.db.as_ref()?;
        match db.create_session(mode, title, &self.config.provider, &self.config.model) {
            Ok(session) => {
                let _ = self.machine.start();
                self.current_session = Some(session.id.clone());
                self.notes.clear();
                self.session_note = Some(format!("Session started: {}", session.title));
                self.logger
                    .info(&format!("session started mode={mode} id={}", session.id));
                Some(session.id)
            }
            Err(err) => {
                self.session_note = Some(format!("Could not start a session: {err}"));
                None
            }
        }
    }

    fn ensure_session(&mut self, mode: &str, title: &str) -> Option<String> {
        if let Some(id) = self.current_session.clone() {
            if self.machine.is_active() {
                return Some(id);
            }
        }
        self.start_session(mode, title)
    }

    fn pause_session(&mut self) {
        if self.machine.is_active() {
            let _ = self.machine.pause();
            self.cancel_flag.store(true, Ordering::SeqCst);
            self.session_note =
                Some("Session paused. The current answer was cancelled.".to_string());
        }
    }

    fn resume_session(&mut self) {
        if self.machine.is_paused() {
            let _ = self.machine.resume();
            self.session_note = Some("Session resumed.".to_string());
        }
    }

    fn end_session(&mut self) {
        if self.machine.is_active() || self.machine.is_paused() {
            let _ = self.machine.end();
            self.cancel_flag.store(true, Ordering::SeqCst);
            if let (Some(db), Some(sid)) = (self.db.as_ref(), self.current_session.clone()) {
                let _ = db.end_session(&sid);
            }
            self.session_note = Some("Session ended and saved.".to_string());
            self.current_session = None;
            self.notes.clear();
            self.refresh_history();
        }
    }

    fn reload_notes(&mut self) {
        self.notes = match (self.db.as_ref(), self.current_session.as_deref()) {
            (Some(db), Some(sid)) => db.notes_for(sid).unwrap_or_default(),
            _ => Vec::new(),
        };
    }

    fn add_note(&mut self) {
        let body = self.note_input.trim().to_string();
        if body.is_empty() {
            return;
        }
        let Some(sid) = self.ensure_session("notes", "Notes session") else {
            return;
        };
        if let Some(db) = self.db.as_ref() {
            match db.add_note(&sid, &body) {
                Ok(_) => {
                    self.note_input.clear();
                    self.reload_notes();
                }
                Err(err) => self.session_note = Some(format!("Could not save the note: {err}")),
            }
        }
    }

    fn export_session(&mut self, detail: &SessionDetail) {
        let content = export::export_session_markdown(detail);
        let filename = export::single_session_filename(detail);
        match export::write_export_file(&self.paths.exports_dir, &filename, &content) {
            Ok(path) => {
                self.history_note = Some(format!(
                    "Exported to {}. {}",
                    path.display(),
                    export::EXPORT_WARNING
                ));
            }
            Err(err) => self.history_note = Some(format!("Export failed: {err}")),
        }
    }

    fn export_all_sessions(&mut self) {
        let Some(db) = self.db.as_ref() else {
            return;
        };
        let sessions = db.list_sessions(None).unwrap_or_default();
        let mut details = Vec::new();
        for s in sessions {
            if let Ok(Some(d)) = db.get_session(&s.id) {
                details.push(d);
            }
        }
        if details.is_empty() {
            self.history_note = Some("There are no sessions to export.".to_string());
            return;
        }
        let content = export::export_all_markdown(&details);
        let filename = export::all_sessions_filename();
        match export::write_export_file(&self.paths.exports_dir, &filename, &content) {
            Ok(path) => {
                self.history_note = Some(format!(
                    "Exported {} sessions to {}. {}",
                    details.len(),
                    path.display(),
                    export::EXPORT_WARNING
                ));
            }
            Err(err) => self.history_note = Some(format!("Export failed: {err}")),
        }
    }

    fn do_confirm(&mut self, ctx: &egui::Context, action: ConfirmAction) {
        match action {
            ConfirmAction::DeleteSession(id) => {
                if let Some(db) = self.db.as_ref() {
                    let _ = db.delete_session(&id);
                }
                if self.current_session.as_deref() == Some(id.as_str()) {
                    let _ = self.machine.end();
                    self.current_session = None;
                    self.notes.clear();
                }
                if self.history_detail.as_ref().map(|d| d.session.id.as_str()) == Some(id.as_str())
                {
                    self.history_detail = None;
                }
                self.history_note = Some("Session deleted.".to_string());
                self.refresh_history();
            }
            ConfirmAction::ClearHistory => {
                if let Some(db) = self.db.as_ref() {
                    let _ = db.clear_history();
                }
                self.history_detail = None;
                self.history_note = Some("All history was cleared.".to_string());
                self.refresh_history();
                self.refresh_stats();
            }
            ConfirmAction::ResetStats => {
                if let Some(db) = self.db.as_ref() {
                    let _ = db.reset_stats();
                }
                self.refresh_stats();
                self.data_note = Some("Usage stats were reset. Your data is kept.".to_string());
            }
            ConfirmAction::WipeAll => {
                self.db = None;
                match db::wipe_all_data(&self.paths) {
                    Ok(()) => {
                        self.wiped = true;
                        self.allow_close = true;
                        self.data_note = Some("All app data was wiped.".to_string());
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    Err(err) => self.data_note = Some(format!("Wipe failed: {err}")),
                }
            }
            ConfirmAction::ClearPrep(kind) => {
                if let Some(db) = self.db.as_ref() {
                    let _ = db.clear_prep_document(&kind);
                }
                if kind == "resume" {
                    self.prep.resume.clear();
                } else {
                    self.prep.jd.clear();
                }
                self.prep.note = Some(format!(
                    "{} cleared.",
                    greenroom_core::prep::doc_kind_label(&kind)
                ));
            }
            ConfirmAction::DeleteStory(id) => {
                if let Some(db) = self.db.as_ref() {
                    let _ = db.delete_story(&id);
                }
                if self.star.editing_id.as_deref() == Some(id.as_str()) {
                    self.star.editing_id = None;
                }
                self.star.note = Some("Story deleted.".to_string());
                self.refresh_stories();
            }
            ConfirmAction::DeleteAnswer(id) => {
                if let Some(db) = self.db.as_ref() {
                    let _ = db.delete_answer(&id);
                }
                self.answers.note = Some("Answer deleted.".to_string());
                self.refresh_answers();
            }
            ConfirmAction::CloseActive => {
                self.end_session();
                self.allow_close = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    // ---------- Hotkeys, voice, screen ----------

    fn register_hotkeys(&mut self) {
        let (manager, problems) = hotkeys::HotkeyManager::new(&self.config.hotkeys);
        self.hotkeys = manager;
        if problems.is_empty() {
            self.hotkey_note = Some("Global shortcuts are active.".to_string());
        } else {
            self.hotkey_note = Some(format!(
                "{}\nIf a shortcut does not work, use the buttons in the app.",
                problems.join("\n")
            ));
        }
    }

    fn handle_hotkey(&mut self, ctx: &egui::Context, action: &str) {
        match action {
            "toggle_panel" => {
                self.hidden = !self.hidden;
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(!self.hidden));
                if !self.hidden {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
            }
            "push_to_talk" => {
                if self.page == Page::Notes && !self.recording {
                    self.note_focus = true;
                } else {
                    self.toggle_recording(ctx);
                }
            }
            "end_answer" => {
                if self.streaming {
                    self.cancel_flag.store(true, Ordering::SeqCst);
                } else if self.mock.active
                    && matches!(
                        self.mock.phase,
                        mock::MockPhase::Asking | mock::MockPhase::FollowUp
                    )
                    && !self.mock.answer_input.trim().is_empty()
                {
                    self.submit_mock_answer(ctx);
                }
            }
            "open_settings" => {
                self.page = Page::Settings;
            }
            _ => {}
        }
    }

    fn toggle_recording(&mut self, ctx: &egui::Context) {
        if self.recording {
            self.stop_recording(ctx);
            return;
        }
        if !self.config.mic_consent {
            self.voice_error = Some(
                "Microphone use needs your consent. Open Settings and turn on 'Allow microphone use'."
                    .to_string(),
            );
            return;
        }
        self.voice_error = None;
        self.speech_feedback = None;
        match voice::Recorder::start() {
            Ok(rec) => {
                self.recorder = Some(rec);
                self.recording = true;
                self.voice_status =
                    Some("Recording... Release or click Stop to finish.".to_string());
            }
            Err(msg) => {
                self.voice_error = Some(msg);
                self.voice_status = None;
            }
        }
    }

    fn stop_recording(&mut self, ctx: &egui::Context) {
        let Some(rec) = self.recorder.take() else {
            self.recording = false;
            return;
        };
        self.recording = false;
        let clip = rec.stop();
        self.voice_duration_ms = clip.duration_ms();
        self.voice_long_pauses = speech_core::count_long_pauses(
            &clip.samples,
            clip.sample_rate,
            speech_core::DEFAULT_SILENCE_THRESHOLD,
            speech_core::DEFAULT_MIN_PAUSE_MS,
        );
        if let Err(msg) = clip.validate() {
            self.voice_error = Some(msg);
            self.voice_status = None;
            return;
        }
        let model = match voice_core::check_model_file(self.config.whisper_model_path.as_deref()) {
            Ok(path) => path,
            Err(msg) => {
                self.voice_error = Some(msg);
                self.voice_status = None;
                return;
            }
        };
        self.voice_error = None;
        self.voice_status = Some("Transcribing locally...".to_string());
        let language = self.config.speech_language.clone();
        let tx = self.tx.clone();
        let ctx2 = ctx.clone();
        std::thread::spawn(move || {
            let result = voice_core::transcribe_clip(&clip, &model, &language);
            drop(clip);
            let _ = tx.send(TaskMsg::VoiceDone { result });
            ctx2.request_repaint();
        });
    }

    fn request_screen_capture(&mut self, ctx: &egui::Context) {
        if !self.config.screen_consent {
            self.screen_consent_prompt = true;
            return;
        }
        self.capture_screen_now(ctx);
    }

    fn capture_screen_now(&mut self, ctx: &egui::Context) {
        let own_pid = std::process::id();
        match screen::capture_foreground(own_pid, 0) {
            Ok(capture) => {
                let ctx_block = screen_core::build_screen_block(
                    &capture.text,
                    self.config.screen_context_tokens,
                );
                self.screen_capture = Some(capture);
                self.screen_preview = Some(ctx_block);
                self.screen_status = None;
            }
            Err(msg) => {
                self.screen_status = Some(msg);
                self.screen_preview = None;
                self.screen_capture = None;
            }
        }
        ctx.request_repaint();
    }

    fn confirm_screen_attach(&mut self) {
        if let Some(preview) = self.screen_preview.take() {
            self.screen_attached = Some(preview.block);
            self.screen_status = Some(format!(
                "Screen text attached ({} tokens). It is sent only with your next question.",
                preview.tokens
            ));
        }
        self.screen_capture = None;
    }

    // ---------- LLM helpers ----------

    fn gateway_config(&self) -> Result<GatewayConfig, String> {
        let kind = ProviderKind::from_config(&self.config.provider);
        validate_base_url(kind, &self.config.base_url)?;
        let Some(secrets) = self.secrets.as_ref() else {
            return Err("The API key is locked. Unlock the app and try again.".to_string());
        };
        if kind.requires_key() && secrets.api_key.trim().is_empty() {
            return Err(
                "No API key is saved for this provider. Add the key in Settings.".to_string(),
            );
        }
        let key = secrets.api_key.trim();
        Ok(GatewayConfig::new(
            kind,
            self.config.base_url.trim(),
            self.config.model.trim(),
            if key.is_empty() {
                None
            } else {
                Some(key.to_string())
            },
        ))
    }

    fn spawn_complete(&mut self, ctx: &egui::Context, tag: &str, messages: Vec<ChatMessage>) {
        if let Some((code, msg, action)) = self.offline_block() {
            let _ = self.tx.send(TaskMsg::CompleteDone {
                tag: tag.to_string(),
                result: Err(format!("{code}: {msg} {action}")),
            });
            ctx.request_repaint();
            return;
        }
        let cfg = match self.gateway_config() {
            Ok(cfg) => cfg,
            Err(msg) => {
                let _ = self.tx.send(TaskMsg::CompleteDone {
                    tag: tag.to_string(),
                    result: Err(msg),
                });
                ctx.request_repaint();
                return;
            }
        };
        let tx = self.tx.clone();
        let ctx2 = ctx.clone();
        let tag = tag.to_string();
        self.rt.spawn(async move {
            let cancel = Arc::new(AtomicBool::new(false));
            let result = match Gateway::new(&cfg) {
                Ok(gw) => gw
                    .complete(&cfg, &messages, &cancel)
                    .await
                    .map(|r| r.content)
                    .map_err(|e| e.user_message()),
                Err(e) => Err(e.user_message()),
            };
            let _ = tx.send(TaskMsg::CompleteDone { tag, result });
            ctx2.request_repaint();
        });
    }

    // ---------- Setup / unlock flow ----------

    fn try_unlock(&mut self) {
        let pass = self.unlock_passphrase.clone();
        if pass.is_empty() {
            self.unlock_error = Some("Type your passphrase.".to_string());
            return;
        }
        match secrets::load_secrets(&self.paths.secrets_file, &pass) {
            Ok(data) => {
                self.secrets = Some(data);
                self.session_passphrase = Some(pass);
                secrets::wipe(&mut self.unlock_passphrase);
                self.unlock_error = None;
                self.form = ProviderForm::from_config(&self.config);
                self.logger.info("keys unlocked");
                self.page = Page::Home;
                self.open_db();
                self.register_hotkeys();
            }
            Err(err) => {
                self.logger.warn("unlock failed");
                self.unlock_error = Some(err.to_string());
            }
        }
    }

    fn start_setup_again(&mut self) {
        self.config.setup_complete = false;
        self.secrets = None;
        self.session_passphrase = None;
        self.unlock_error = None;
        secrets::wipe(&mut self.unlock_passphrase);
        self.form = ProviderForm::from_config(&self.config);
        self.save_config();
    }

    fn finish_setup(&mut self) {
        self.form.error = None;
        let kind = ProviderKind::from_config(&self.form.provider);
        if let Err(msg) = self.form.to_gateway_config(None) {
            self.form.error = Some(msg);
            return;
        }
        let pass = self.form.passphrase.clone();
        if pass.chars().count() < MIN_PASSPHRASE_LEN {
            self.form.error = Some(format!(
                "Use a passphrase with at least {MIN_PASSPHRASE_LEN} characters."
            ));
            return;
        }
        if pass != self.form.passphrase_confirm {
            self.form.error = Some("The two passphrases do not match.".to_string());
            return;
        }
        let data = SecretData {
            api_key: self.form.api_key.trim().to_string(),
            db_key: secrets::generate_db_key(),
        };
        if let Err(err) = secrets::save_secrets(&self.paths.secrets_file, &pass, &data) {
            self.form.error = Some(format!("Could not save keys: {err}"));
            self.logger.error(&format!("secrets save failed: {err}"));
            return;
        }
        self.form.apply_to_config(&mut self.config);
        self.config.setup_complete = true;
        self.save_config();
        self.secrets = Some(data);
        self.session_passphrase = Some(pass);
        secrets::wipe(&mut self.form.api_key);
        secrets::wipe(&mut self.form.passphrase);
        secrets::wipe(&mut self.form.passphrase_confirm);
        self.form.test_result = None;
        self.form.saved_note =
            Some("Setup is complete. The API key is encrypted in data/secrets.enc.".to_string());
        self.logger.info(&format!(
            "setup complete provider={} model={} key_required={}",
            kind.as_str(),
            self.config.model,
            kind.requires_key()
        ));
        self.page = Page::Coach;
        self.open_db();
        self.register_hotkeys();
    }

    fn save_provider(&mut self) {
        self.form.error = None;
        self.form.saved_note = None;
        let existing_key = self.secrets.as_ref().map(|s| s.api_key.clone());
        let gateway_cfg = match self.form.to_gateway_config(existing_key.as_deref()) {
            Ok(cfg) => cfg,
            Err(msg) => {
                self.form.error = Some(msg);
                return;
            }
        };
        let Some(pass) = self.session_passphrase.clone() else {
            self.form.error = Some("Unlock the app again before saving.".to_string());
            return;
        };
        let db_key = self
            .secrets
            .as_ref()
            .map(|s| s.db_key.clone())
            .filter(|k| !k.is_empty())
            .unwrap_or_else(secrets::generate_db_key);
        let data = SecretData {
            api_key: gateway_cfg.api_key.clone().unwrap_or_default(),
            db_key,
        };
        if let Err(err) = secrets::save_secrets(&self.paths.secrets_file, &pass, &data) {
            self.form.error = Some(format!("Could not save keys: {err}"));
            self.logger.error(&format!("secrets save failed: {err}"));
            return;
        }
        self.form.apply_to_config(&mut self.config);
        self.save_config();
        self.secrets = Some(data);
        secrets::wipe(&mut self.form.api_key);
        self.form.saved_note =
            Some("Provider saved. The key is encrypted in data/secrets.enc.".to_string());
        self.logger.info(&format!(
            "provider saved provider={} model={}",
            gateway_cfg.provider.as_str(),
            gateway_cfg.model
        ));
    }

    fn remove_provider(&mut self) {
        // Keep the encrypted file and the database key; clear only the API key.
        let Some(pass) = self.session_passphrase.clone() else {
            self.form.error = Some("Unlock the app again before removing the key.".to_string());
            return;
        };
        let db_key = self
            .secrets
            .as_ref()
            .map(|s| s.db_key.clone())
            .filter(|k| !k.is_empty())
            .unwrap_or_else(secrets::generate_db_key);
        let data = SecretData {
            api_key: String::new(),
            db_key,
        };
        if let Err(err) = secrets::save_secrets(&self.paths.secrets_file, &pass, &data) {
            self.form.error = Some(format!("Could not clear the key: {err}"));
            return;
        }
        self.secrets = Some(data);
        let defaults = Config::default();
        self.config.provider = defaults.provider;
        self.config.base_url = defaults.base_url;
        self.config.model = defaults.model;
        self.config.answer_language = defaults.answer_language;
        self.save_config();
        self.form = ProviderForm::from_config(&self.config);
        self.chat.clear();
        self.last_error = None;
        self.trim_note = None;
        self.form.saved_note = Some("API key removed. The database key is kept.".to_string());
        self.logger.info("provider key removed");
    }

    fn start_connection_test(&mut self, ctx: &egui::Context) {
        self.form.error = None;
        self.form.test_result = None;
        let existing_key = self.secrets.as_ref().map(|s| s.api_key.clone());
        let cfg = match self.form.to_gateway_config(existing_key.as_deref()) {
            Ok(cfg) => cfg,
            Err(msg) => {
                self.form.test_result = Some(Err(msg));
                return;
            }
        };
        self.form.testing = true;
        let tx = self.tx.clone();
        let ctx2 = ctx.clone();
        self.rt.spawn(async move {
            let cancel = Arc::new(AtomicBool::new(false));
            let (ok, text) = match Gateway::test_connection(&cfg, &cancel).await {
                Ok(msg) => (true, msg),
                Err(err) => (false, err.user_message()),
            };
            let _ = tx.send(TaskMsg::TestDone { ok, text });
            ctx2.request_repaint();
        });
    }

    // ---------- Coach ----------

    fn ask_question(&mut self, ctx: &egui::Context) {
        let question = self.coach_input.trim().to_string();
        if question.is_empty() || self.streaming {
            return;
        }
        self.coach_input.clear();
        self.coach_note = None;
        self.chat.push(ChatMessage::user(question.clone()));
        if let Some(sid) = self.ensure_session("coach", "Coach chat") {
            if let Some(db) = self.db.as_ref() {
                let _ = db.add_message(&sid, "user", &question, "{\"kind\":\"coach\"}");
            }
        }
        self.start_chat_stream(ctx);
    }

    fn retry_last(&mut self, ctx: &egui::Context) {
        if self.streaming {
            return;
        }
        if let Some(last) = self.chat.last() {
            if last.role == "assistant" {
                self.chat.pop();
            }
        }
        self.start_chat_stream(ctx);
    }

    fn start_chat_stream(&mut self, ctx: &egui::Context) {
        if self.streaming {
            return;
        }
        self.last_error = None;
        self.retry_available = false;
        if let Some((code, message, action)) = self.offline_block() {
            self.set_local_error(code, &message, action);
            return;
        }

        let kind = ProviderKind::from_config(&self.config.provider);
        if let Err(msg) = validate_base_url(kind, &self.config.base_url) {
            self.set_local_error(
                "provider_error",
                &msg,
                "Open Settings and update the provider.",
            );
            return;
        }
        let Some(secrets) = self.secrets.as_ref() else {
            self.set_local_error(
                "bad_key",
                "The API key is locked.",
                "Unlock the app and try again.",
            );
            return;
        };
        if kind.requires_key() && secrets.api_key.trim().is_empty() {
            self.set_local_error(
                "bad_key",
                "No API key is saved for this provider.",
                "Add the key in Settings, then retry.",
            );
            return;
        }
        let template = self
            .templates
            .get(&self.coach_template)
            .or_else(|| self.templates.get("behavioral"))
            .cloned();
        let Some(template) = template else {
            self.set_local_error(
                "provider_error",
                "The template was not found.",
                "Pick a template in Coach.",
            );
            return;
        };

        let language = self.config.answer_language.clone();
        let role = "the candidate";
        let screen_text = self.screen_attached.clone().unwrap_or_default();
        let (resume, jd) = if self.include_docs {
            (self.prep.resume.clone(), self.prep.jd.clone())
        } else {
            (String::new(), String::new())
        };
        let session_notes = self
            .notes
            .iter()
            .map(|n| n.body.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        let system_prompt = render(
            &template.body,
            &[
                ("role", role),
                ("interview_type", &template.name),
                ("answer_language", &language),
                ("question_bank_item", ""),
                ("star_story", ""),
                ("resume", &resume),
                ("job_description", &jd),
                ("screen_text", &screen_text),
                ("session_notes", &session_notes),
                ("programming_language", "a language of your choice"),
            ],
        );

        let system_tokens = estimate_tokens(&system_prompt) + 4;
        let available = self
            .config
            .max_context_tokens
            .saturating_sub(system_tokens)
            .max(128);
        let trimmed = trim_messages(&self.chat, available);
        self.trim_note = if trimmed.trimmed {
            Some("Older messages were trimmed to fit the context limit.".to_string())
        } else {
            None
        };
        let mut messages = vec![ChatMessage::system(system_prompt)];
        messages.extend(trimmed.value);

        self.chat.push(ChatMessage::assistant(""));
        self.streaming = true;
        self.cancel_flag = Arc::new(AtomicBool::new(false));
        let cancel = self.cancel_flag.clone();

        let key = secrets.api_key.trim().to_string();
        let gateway_cfg = GatewayConfig::new(
            kind,
            self.config.base_url.trim(),
            self.config.model.trim(),
            if key.is_empty() { None } else { Some(key) },
        );
        let tx = self.tx.clone();
        let ctx2 = ctx.clone();
        self.rt.spawn(async move {
            let result = match Gateway::new(&gateway_cfg) {
                Ok(gateway) => {
                    gateway
                        .stream_chat(
                            &gateway_cfg,
                            &messages,
                            |delta| {
                                let _ = tx.send(TaskMsg::StreamDelta(delta.to_string()));
                                ctx2.request_repaint();
                            },
                            &cancel,
                        )
                        .await
                }
                Err(err) => Err(err),
            };
            match result {
                Ok(done) => {
                    let _ = tx.send(TaskMsg::StreamDone {
                        finish_reason: done.finish_reason,
                    });
                }
                Err(err) => {
                    let _ = tx.send(TaskMsg::StreamFailed {
                        code: err.code_str().to_string(),
                    });
                }
            }
            ctx2.request_repaint();
        });
    }

    fn set_local_error(&mut self, code: &str, message: &str, action: &str) {
        self.last_error = Some((code.to_string(), message.to_string(), action.to_string()));
    }

    // ---------- Templates ----------

    fn load_template_edit(&mut self) {
        if let Some(t) = self.templates.get(&self.template_selected) {
            self.template_name = t.name.clone();
            self.template_body = t.body.clone();
            self.template_loaded_id = self.template_selected.clone();
        }
    }

    fn persist_templates(&mut self) {
        match self.templates.save(&self.paths.templates_file) {
            Ok(()) => {
                self.logger.info("templates saved");
            }
            Err(err) => {
                self.template_note = Some(format!("Could not save templates: {err}"));
                self.logger.error(&format!("templates save failed: {err}"));
            }
        }
    }
}

impl Drop for App {
    fn drop(&mut self) {
        self.cancel_flag.store(true, Ordering::SeqCst);
        if let Some(pass) = self.session_passphrase.as_mut() {
            secrets::wipe(pass);
        }
        secrets::wipe(&mut self.unlock_passphrase);
        if self.wiped {
            return;
        }
        if self.machine.is_active() || self.machine.is_paused() {
            let _ = self.machine.end();
            if let (Some(db), Some(sid)) = (self.db.as_ref(), self.current_session.clone()) {
                let _ = db.end_session(&sid);
            }
        }
        self.save_config();
        self.logger.info("app exit");
    }
}

impl eframe::App for App {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn ui(&mut self, root_ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = root_ui.ctx().clone();

        if !self.hotkey_thread_started {
            self.hotkey_thread_started = true;
            let ctx2 = ctx.clone();
            std::thread::spawn(move || {
                let receiver = global_hotkey::GlobalHotKeyEvent::receiver();
                while receiver.recv().is_ok() {
                    ctx2.request_repaint();
                }
            });
        }

        // Track window placement so the next start restores it.
        let viewport_info = ctx.input(|i| i.viewport().clone());
        if let (Some(outer), Some(inner)) = (viewport_info.outer_rect, viewport_info.inner_rect) {
            let rect = egui::Rect::from_min_size(outer.min, inner.size());
            let changed = match self.last_rect {
                Some(prev) => {
                    (prev.min.x - rect.min.x).abs() > 0.5
                        || (prev.min.y - rect.min.y).abs() > 0.5
                        || (prev.width() - rect.width()).abs() > 0.5
                        || (prev.height() - rect.height()).abs() > 0.5
                }
                None => true,
            };
            if changed {
                self.last_rect = Some(rect);
                self.config_dirty = true;
            }
        }

        // Confirm before closing during an active session.
        if ctx.input(|i| i.viewport().close_requested())
            && (self.machine.is_active() || self.machine.is_paused())
            && !self.allow_close
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.confirm = Some(ConfirmAction::CloseActive);
        }

        if self.style_dirty {
            self.apply_style(&ctx);
        }

        self.poll_tasks(&ctx);

        // Help sheet on F1.
        if ctx.input(|i| i.key_pressed(egui::Key::F1)) {
            self.show_help = !self.show_help;
        }

        // Probe only the configured provider host, every 15 seconds.
        let now = std::time::Instant::now();
        let probe_due = self
            .net_probe_started
            .map(|t| now.duration_since(t).as_secs() >= 15)
            .unwrap_or(true);
        if probe_due && !self.net_probing && self.config.setup_complete {
            self.net_probe_started = Some(now);
            self.net_probing = true;
            let base_url = self.config.base_url.clone();
            let tx = self.tx.clone();
            let ctx2 = ctx.clone();
            std::thread::spawn(move || {
                let state = net_core::probe_host(
                    &base_url,
                    std::time::Duration::from_millis(net_core::DEFAULT_PROBE_TIMEOUT_MS),
                );
                let _ = tx.send(TaskMsg::NetDone(state));
                ctx2.request_repaint();
            });
        }

        // Global hotkeys.
        let action = self.hotkeys.as_ref().and_then(|h| h.poll());
        if let Some(action) = action {
            self.handle_hotkey(&ctx, action);
        }

        // Mock timer tick.
        if self.mock.active && self.mock_cfg.timer_enabled {
            let dt_ms = (ctx.input(|i| i.stable_dt) * 1000.0) as u64;
            if matches!(
                self.mock.phase,
                mock::MockPhase::Asking | mock::MockPhase::FollowUp
            ) && self.mock.timer.is_running()
                && self.mock.timer.tick(dt_ms)
            {
                self.mock.timer_alert = true;
            }
        }

        let alpha = (self.config.overlay_opacity.clamp(0.2, 1.0) * 255.0).round() as u8;
        let p = palette(&self.config.theme).faded(alpha);
        let bg = p.bg_color();

        match self.gate() {
            Gate::Setup | Gate::Unlock => {
                egui::CentralPanel::default()
                    .frame(
                        egui::Frame::NONE
                            .fill(bg)
                            .inner_margin(Margin::symmetric(24, 20)),
                    )
                    .show(root_ui, |ui| {
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                let width = 620.0_f32.min(ui.available_width());
                                let pad = ((ui.available_width() - width) * 0.5).max(0.0);
                                ui.add_space(14.0);
                                ui.horizontal(|ui| {
                                    ui.add_space(pad);
                                    ui.vertical(|ui| {
                                        ui.set_width(width);
                                        match self.gate() {
                                            Gate::Setup => self.setup_page(ui, &ctx, &p),
                                            _ => self.unlock_page(ui, &ctx, &p),
                                        }
                                        ui.add_space(24.0);
                                    });
                                });
                            });
                    });
            }
            Gate::Main => {
                egui::Panel::left("app_sidebar")
                    .exact_size(236.0)
                    .resizable(false)
                    .show_separator_line(false)
                    .frame(egui::Frame::NONE.fill(p.sidebar).inner_margin(Margin {
                        left: 14,
                        right: 14,
                        top: 18,
                        bottom: 16,
                    }))
                    .show(root_ui, |ui| self.sidebar(ui, &p));
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE.fill(bg).inner_margin(Margin {
                        left: 28,
                        right: 24,
                        top: 18,
                        bottom: 0,
                    }))
                    .show(root_ui, |ui| {
                        self.page_header(ui, &ctx, &p);
                        ui.add_space(12.0);
                        let line_y = ui.cursor().top();
                        let x_range = ui.max_rect().x_range();
                        ui.painter()
                            .hline(x_range, line_y, Stroke::new(1.0, p.border));
                        ui.add_space(6.0);
                        let page = self.page;
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                let avail = ui.available_width();
                                let width = avail.min(1080.0);
                                let pad = ((avail - width) * 0.5).max(0.0);
                                ui.horizontal_top(|ui| {
                                    ui.add_space(pad);
                                    ui.vertical(|ui| {
                                        ui.set_width(width);
                                        ui.add_space(12.0);
                                        match page {
                                            Page::Home => self.home_page(ui, &p),
                                            Page::Coach => self.coach_page(ui, &ctx, &p),
                                            Page::Mock => self.mock_page(ui, &ctx, &p),
                                            Page::Star => self.star_page(ui, &ctx, &p),
                                            Page::Questions => self.questions_page(ui, &p),
                                            Page::Prep => self.prep_page(ui, &ctx, &p),
                                            Page::Coding => self.coding_page(ui, &ctx, &p),
                                            Page::Answers => self.answers_page(ui, &ctx, &p),
                                            Page::History => self.history_page(ui, &ctx, &p),
                                            Page::Notes => self.notes_page(ui, &ctx, &p),
                                            Page::Settings => self.settings_page(ui, &ctx, &p),
                                            Page::Templates => self.templates_page(ui, &p),
                                        }
                                        ui.add_space(28.0);
                                    });
                                });
                            });
                    });
            }
        }

        self.confirm_dialogs(&ctx, &p);
        self.help_window(&ctx, &p);
        ctx.request_repaint_after(std::time::Duration::from_millis(250));
    }
}

impl App {
    fn confirm_dialogs(&mut self, ctx: &egui::Context, p: &Palette) {
        if let Some(action) = self.confirm.clone() {
            let (title, body, ok_label) = match &action {
                ConfirmAction::DeleteSession(_) => (
                    "Delete session",
                    "Delete this session, its messages, notes, and review? This cannot be undone.",
                    "Delete session",
                ),
                ConfirmAction::ClearHistory => (
                    "Clear all history",
                    "Delete all sessions, messages, notes, and reviews? This cannot be undone.",
                    "Clear all history",
                ),
                ConfirmAction::WipeAll => (
                    "Wipe all app data",
                    "Delete all GreenRoom data in the app folder: config, keys, database, templates, logs, and exports. This cannot be undone. The app will close.",
                    "Wipe all data",
                ),
                ConfirmAction::ClearPrep(kind) => (
                    "Clear document",
                    if kind == "resume" {
                        "Clear the saved resume text? This cannot be undone."
                    } else {
                        "Clear the saved job description text? This cannot be undone."
                    },
                    "Clear document",
                ),
                ConfirmAction::DeleteStory(_) => (
                    "Delete story",
                    "Delete this STAR story? This cannot be undone.",
                    "Delete story",
                ),
                ConfirmAction::DeleteAnswer(_) => (
                    "Delete answer",
                    "Delete this saved answer? This cannot be undone.",
                    "Delete answer",
                ),
                ConfirmAction::ResetStats => (
                    "Reset usage stats",
                    "Set the local usage counts back to zero? Sessions, stories, answers, and notes are kept.",
                    "Reset stats",
                ),
                ConfirmAction::CloseActive => (
                    "Close GreenRoom",
                    "A session is active. End the session and close the app?",
                    "End session and close",
                ),
            };
            let mut open = true;
            let mut decided: Option<bool> = None;
            egui::Window::new(title)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .open(&mut open)
                .show(ctx, |ui| {
                    ui.label(RichText::new(body).color(p.text));
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if primary_button(ui, p, true, ok_label).clicked() {
                            decided = Some(true);
                        }
                        if ui.button("Cancel").clicked() {
                            decided = Some(false);
                        }
                    });
                });
            if decided == Some(true) {
                self.confirm = None;
                self.do_confirm(ctx, action);
            } else if decided == Some(false) || !open {
                self.confirm = None;
            }
        }

        if self.screen_consent_prompt {
            let mut open = true;
            let mut allow = false;
            let mut deny = false;
            egui::Window::new("Screen text consent")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .open(&mut open)
                .show(ctx, |ui| {
                    ui.label(RichText::new("GreenRoom will read the text of the active window one time. It never captures its own window and skips password fields. You will see the exact text before it is sent. You can turn this off in Settings.").color(p.text));
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui.button("Allow and capture").clicked() {
                            allow = true;
                        }
                        if ui.button("Cancel").clicked() {
                            deny = true;
                        }
                    });
                });
            if allow {
                self.screen_consent_prompt = false;
                self.config.screen_consent = true;
                self.save_config();
                self.capture_screen_now(ctx);
            } else if deny || !open {
                self.screen_consent_prompt = false;
            }
        }

        if let Some(preview) = self.screen_preview.clone() {
            let capture = self.screen_capture.clone().unwrap_or_default();
            let mut open = true;
            let mut attach = false;
            let mut cancel = false;
            egui::Window::new("Screen text preview")
                .collapsible(false)
                .resizable(true)
                .default_width(520.0)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .open(&mut open)
                .show(ctx, |ui| {
                    ui.label(
                        RichText::new(format!("Source window: {}", capture.source_title))
                            .color(p.muted),
                    );
                    if capture.from_ocr {
                        ui.label(
                            RichText::new(
                                "Note: this text is from image text (OCR). Check it for errors.",
                            )
                            .color(p.accent),
                        );
                    }
                    if preview.cut {
                        ui.label(
                            RichText::new(
                                "Note: the text was cut to fit the screen context limit.",
                            )
                            .color(p.accent),
                        );
                    }
                    ui.label(
                        RichText::new(format!("Estimated tokens: {}", preview.tokens))
                            .small()
                            .color(p.muted),
                    );
                    ui.label(
                        RichText::new("This is the exact text that will be sent:").color(p.muted),
                    );
                    egui::ScrollArea::vertical()
                        .max_height(260.0)
                        .show(ui, |ui| {
                            ui.add(
                                egui::TextEdit::multiline(&mut preview.block.clone())
                                    .desired_width(f32::INFINITY)
                                    .desired_rows(10)
                                    .interactive(false),
                            );
                        });
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui.button("Attach to next question").clicked() {
                            attach = true;
                        }
                        if ui.button("Cancel").clicked() {
                            cancel = true;
                        }
                    });
                });
            if attach {
                self.confirm_screen_attach();
            } else if cancel || !open {
                self.screen_preview = None;
                self.screen_capture = None;
            }
        }
    }

    fn help_window(&mut self, ctx: &egui::Context, p: &Palette) {
        if !self.show_help {
            return;
        }
        let mut open = true;
        let mut close = false;
        egui::Window::new("Help")
            .collapsible(false)
            .resizable(true)
            .default_width(440.0)
            .max_width(480.0)
            .max_height(560.0)
            .vscroll(true)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .open(&mut open)
            .show(ctx, |ui| {
                ui.heading(RichText::new("GreenRoom help").color(p.text));
                ui.add_space(4.0);
                ui.label(RichText::new("Keyboard").strong().color(p.text));
                ui.label(
                    RichText::new("Tab and Shift+Tab move between controls. Enter or Space activates a button. Esc cancels the current answer. F1 opens or closes this help.")
                        .color(p.muted),
                );
                ui.add_space(4.0);
                ui.label(RichText::new("Global shortcuts").strong().color(p.text));
                ui.label(
                    RichText::new(format!(
                        "Show or hide: {}\nPush to talk: {}\nEnd answer: {}\nOpen settings: {}",
                        self.config.hotkeys.toggle_panel,
                        self.config.hotkeys.push_to_talk,
                        self.config.hotkeys.end_answer,
                        self.config.hotkeys.open_settings
                    ))
                    .color(p.muted),
                );
                ui.add_space(4.0);
                ui.label(RichText::new("Quick steps").strong().color(p.text));
                ui.label(
                    RichText::new("1. Set your provider and key in Settings.\n2. Ask the coach, or start a mock interview.\n3. Build STAR stories and save answers.\n4. Review history and export a prep pack.")
                        .color(p.muted),
                );
                ui.add_space(4.0);
                ui.label(RichText::new("Privacy").strong().color(p.text));
                ui.label(
                    RichText::new("All data stays in the app folder. No account. No tracking. Prompts go only to the provider you set. See Settings > About for the privacy notice.")
                        .color(p.muted),
                );
                ui.add_space(6.0);
                if ui.button("Close").clicked() {
                    close = true;
                }
            });
        if close || !open {
            self.show_help = false;
        }
    }

    fn sidebar(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let small = small_size(ui);
        ui.horizontal(|ui| {
            brand_logo(ui, p);
            ui.add_space(2.0);
            ui.vertical(|ui| {
                ui.add_space(1.0);
                let body = body_size(ui);
                ui.label(
                    RichText::new(APP_NAME)
                        .strong()
                        .size(body + 2.0)
                        .color(p.text),
                );
                ui.label(
                    RichText::new("Interview rehearsal")
                        .size(small)
                        .color(p.muted),
                );
            });
        });
        ui.add_space(16.0);
        let nav_height = (ui.available_height() - 152.0).max(100.0);
        let sections: [(&str, &[(Page, &str)]); 3] = [
            (
                "PRACTICE",
                &[
                    (Page::Home, "Home"),
                    (Page::Coach, "Coach"),
                    (Page::Mock, "Mock interview"),
                    (Page::Star, "STAR stories"),
                    (Page::Questions, "Question bank"),
                ],
            ),
            (
                "PREPARE",
                &[
                    (Page::Prep, "Prep"),
                    (Page::Coding, "Coding coach"),
                    (Page::Answers, "Answer library"),
                ],
            ),
            (
                "LIBRARY",
                &[
                    (Page::History, "History"),
                    (Page::Notes, "Notes"),
                    (Page::Templates, "Templates"),
                ],
            ),
        ];
        egui::ScrollArea::vertical()
            .max_height(nav_height)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                for (heading, items) in sections {
                    ui.label(RichText::new(heading).size(small - 0.5).color(p.muted));
                    ui.add_space(2.0);
                    for (page, label) in items {
                        let selected = self.page == *page;
                        if nav_item(ui, p, label, selected).clicked() {
                            if *page == Page::Templates {
                                self.template_loaded_id.clear();
                            }
                            if *page == Page::History {
                                self.refresh_history();
                            }
                            if *page == Page::Notes {
                                self.reload_notes();
                            }
                            self.page = *page;
                        }
                    }
                    ui.add_space(10.0);
                }
            });
        ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
            ui.label(
                RichText::new(format!("Version {APP_VERSION} · Portable"))
                    .size(small - 0.5)
                    .color(p.muted),
            );
            ui.add_space(8.0);
            egui::Frame::NONE
                .fill(p.surface)
                .stroke(Stroke::new(1.0, p.border))
                .corner_radius(10)
                .inner_margin(Margin::same(11))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let state = self.machine.state();
                    let (label, col) = match state {
                        SessionState::Idle => ("Idle", p.muted),
                        SessionState::Active => ("Active", p.success),
                        SessionState::Paused => ("Paused", p.warning),
                        SessionState::Ended => ("Ended", p.muted),
                    };
                    ui.horizontal(|ui| {
                        let (rect, _) =
                            ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
                        ui.painter().circle_filled(rect.center(), 4.0, col);
                        ui.label(RichText::new(label).strong().color(p.text));
                        if self.recording {
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        RichText::new("REC").size(small_size(ui)).color(p.danger),
                                    );
                                },
                            );
                        }
                    });
                    if self.machine.is_active() {
                        ui.add_space(4.0);
                        if secondary_small_button(ui, p, "Pause session").clicked() {
                            self.pause_session();
                            if self.mock.active {
                                self.mock.timer.pause();
                            }
                        }
                    } else if self.machine.is_paused() {
                        ui.add_space(4.0);
                        if secondary_small_button(ui, p, "Resume session").clicked() {
                            self.resume_session();
                        }
                    }
                });
            ui.add_space(10.0);
            let selected = self.page == Page::Settings;
            if nav_item(ui, p, "Settings", selected).clicked() {
                self.page = Page::Settings;
            }
        });
    }

    fn page_header(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, p: &Palette) {
        let (title, subtitle) = page_meta(self.page);
        let body = body_size(ui);
        let small = small_size(ui);
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(title)
                        .strong()
                        .size(body + 10.0)
                        .color(p.text),
                );
                ui.add_space(1.0);
                ui.label(RichText::new(subtitle).size(small + 0.5).color(p.muted));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let btn_size = egui::vec2(0.0, 34.0);
                if ui
                    .add(
                        egui::Button::new(RichText::new("?").size(body))
                            .min_size(egui::vec2(34.0, 34.0)),
                    )
                    .on_hover_text("Help (F1)")
                    .clicked()
                {
                    self.show_help = true;
                }
                if ui
                    .add(
                        egui::Button::new(RichText::new("Hide").size(small + 1.0))
                            .min_size(btn_size),
                    )
                    .on_hover_text("Hide the panel. Use the show/hide shortcut to bring it back.")
                    .clicked()
                {
                    self.hidden = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                }
                if self.machine.is_active() {
                    if ui
                        .add(
                            egui::Button::new(RichText::new("Pause").size(small + 1.0))
                                .min_size(btn_size),
                        )
                        .on_hover_text("Pause the session and cancel the current answer")
                        .clicked()
                    {
                        self.pause_session();
                    }
                } else if self.machine.is_paused()
                    && ui
                        .add(
                            egui::Button::new(RichText::new("Resume").size(small + 1.0))
                                .min_size(btn_size),
                        )
                        .clicked()
                {
                    self.resume_session();
                }
                if self.recording {
                    chip(ui, p, "Recording", p.danger, p.danger);
                }
                let state = self.machine.state();
                let (label, col) = match state {
                    SessionState::Idle => ("Idle", p.muted),
                    SessionState::Active => ("Active", p.success),
                    SessionState::Paused => ("Paused", p.warning),
                    SessionState::Ended => ("Ended", p.muted),
                };
                chip(ui, p, label, col, col);
                if !self.net_state.is_online() {
                    let label = net_core::offline_label(
                        &self.config.provider,
                        false,
                        self.config.local_model_path.is_some(),
                    );
                    chip(ui, p, label, p.warning, p.warning);
                }
            });
        });
    }

    fn provider_fields(&mut self, ui: &mut egui::Ui, p: &Palette, existing_key: Option<&str>) {
        ui.label(RichText::new("Provider").color(p.muted));
        let mut new_provider = self.form.provider.clone();
        egui::ComboBox::from_id_salt("provider_combo")
            .selected_text(provider_name(&new_provider))
            .show_ui(ui, |ui| {
                for preset in PROVIDERS {
                    ui.selectable_value(&mut new_provider, preset.id.to_string(), preset.name);
                }
            });
        if new_provider != self.form.provider {
            self.form.provider = new_provider.clone();
            self.form.base_url = provider_base_url(&new_provider).to_string();
            self.form.model = provider_default_model(&new_provider).to_string();
            self.form.test_result = None;
        }

        ui.label(RichText::new("Base URL").color(p.muted));
        ui.add(
            egui::TextEdit::singleline(&mut self.form.base_url)
                .desired_width(f32::INFINITY)
                .hint_text(provider_base_url(&self.form.provider)),
        );
        if self.form.provider == "azure" {
            ui.label(
                RichText::new("Replace YOUR-RESOURCE and YOUR-DEPLOYMENT with your Azure values.")
                    .small()
                    .color(p.muted),
            );
        }

        ui.label(RichText::new("Model").color(p.muted));
        ui.add(
            egui::TextEdit::singleline(&mut self.form.model)
                .desired_width(f32::INFINITY)
                .hint_text(provider_default_model(&self.form.provider)),
        );

        let kind = ProviderKind::from_config(&self.form.provider);
        let has_saved_key = existing_key.map(|k| !k.trim().is_empty()).unwrap_or(false);
        ui.label(RichText::new("API key").color(p.muted));
        ui.add(
            egui::TextEdit::singleline(&mut self.form.api_key)
                .password(true)
                .desired_width(f32::INFINITY)
                .hint_text(if has_saved_key {
                    "Saved. Type a new key to replace it."
                } else if kind.requires_key() {
                    "Paste your API key"
                } else {
                    "Optional for local servers"
                }),
        );
        if has_saved_key {
            ui.label(
                RichText::new("A key is saved and encrypted in data/secrets.enc.")
                    .small()
                    .color(p.muted),
            );
        }
        if !kind.requires_key() {
            ui.label(
                RichText::new("Local servers use http://localhost or http://127.0.0.1 only.")
                    .small()
                    .color(p.muted),
            );
        }

        ui.label(RichText::new("Answer language").color(p.muted));
        ui.add(
            egui::TextEdit::singleline(&mut self.form.answer_language)
                .desired_width(f32::INFINITY)
                .hint_text("English"),
        );
    }

    fn provider_feedback(&mut self, ui: &mut egui::Ui, p: &Palette) {
        if self.form.testing {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(RichText::new("Testing the connection...").color(p.muted));
            });
        }
        if let Some(result) = &self.form.test_result {
            match result {
                Ok(msg) => {
                    ui.colored_label(
                        Color32::from_rgb(80, 190, 120),
                        RichText::new(msg).color(p.text),
                    );
                }
                Err(msg) => {
                    ui.label(RichText::new(msg).strong().color(p.danger));
                }
            }
        }
        if let Some(err) = &self.form.error {
            ui.label(RichText::new(err).color(p.danger));
        }
        if let Some(note) = &self.form.saved_note {
            ui.label(RichText::new(note).color(p.muted));
        }
    }

    fn gate_brand(&self, ui: &mut egui::Ui, p: &Palette) {
        let body = body_size(ui);
        let small = small_size(ui);
        ui.vertical_centered(|ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let offset = ((ui.available_width() - 150.0) * 0.5).max(0.0);
                ui.add_space(offset);
                brand_logo(ui, p);
                ui.add_space(4.0);
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(APP_NAME)
                            .strong()
                            .size(body + 4.0)
                            .color(p.text),
                    );
                    ui.label(
                        RichText::new("Interview rehearsal")
                            .size(small)
                            .color(p.muted),
                    );
                });
            });
        });
    }

    fn setup_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, p: &Palette) {
        let body = body_size(ui);
        let small = small_size(ui);
        self.gate_brand(ui, p);
        ui.add_space(18.0);
        ui.vertical_centered(|ui| {
            ui.label(
                RichText::new("Set up your AI coach")
                    .strong()
                    .size(body + 12.0)
                    .color(p.text),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new("Connect one AI provider and protect your key with a passphrase. All data stays in the app folder.")
                    .size(small + 1.0)
                    .color(p.muted),
            );
        });
        ui.add_space(18.0);

        card(ui, p, "AI provider", |ui| {
            let existing_key = self.secrets.as_ref().map(|s| s.api_key.clone());
            self.provider_fields(ui, p, existing_key.as_deref());
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let can_test = !self.form.testing;
                if ui
                    .add_enabled(can_test, egui::Button::new("Test connection"))
                    .clicked()
                {
                    self.start_connection_test(ctx);
                }
            });
            self.provider_feedback(ui, p);
        });

        card(ui, p, "Passphrase for your key file", |ui| {
            ui.label(
                RichText::new(format!(
                    "Use at least {MIN_PASSPHRASE_LEN} characters. You need this passphrase to unlock GreenRoom on the next start. It is never saved to disk and there is no recovery if you forget it."
                ))
                .size(small + 0.5)
                .color(p.muted),
            );
            ui.add(
                egui::TextEdit::singleline(&mut self.form.passphrase)
                    .password(true)
                    .desired_width(f32::INFINITY)
                    .hint_text("Passphrase"),
            );
            ui.add(
                egui::TextEdit::singleline(&mut self.form.passphrase_confirm)
                    .password(true)
                    .desired_width(f32::INFINITY)
                    .hint_text("Repeat passphrase"),
            );
        });

        card(ui, p, "Privacy and portability", |ui| {
            ui.label(
                RichText::new(
                    "GreenRoom is a portable interview practice app for interview preparation and education. All data stays in the app folder. Your API key is encrypted with your passphrase and saved in data/secrets.enc. There is no account and no tracking. Your prompts go only to the provider you choose.",
                )
                .size(small + 0.5)
                .color(p.muted),
            );
        });

        ui.add_space(2.0);
        if primary_button(ui, p, true, "Finish setup").clicked() {
            self.finish_setup();
        }

        if let Some(warning) = &self.warning {
            ui.add_space(8.0);
            ui.label(RichText::new(warning).small().color(p.muted));
        }
    }

    fn unlock_page(&mut self, ui: &mut egui::Ui, _ctx: &egui::Context, p: &Palette) {
        let body = body_size(ui);
        let small = small_size(ui);
        self.gate_brand(ui, p);
        ui.add_space(18.0);
        ui.vertical_centered(|ui| {
            ui.label(
                RichText::new("Unlock your saved keys")
                    .strong()
                    .size(body + 12.0)
                    .color(p.text),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new(
                    "GreenRoom is locked. Type your passphrase to open it for this session.",
                )
                .size(small + 1.0)
                .color(p.muted),
            );
        });
        ui.add_space(18.0);
        card(ui, p, "Encrypted key file", |ui| {
            ui.label(
                RichText::new("Your API key is encrypted in data/secrets.enc. It is never saved to disk as plain text.")
                    .size(small + 0.5)
                    .color(p.muted),
            );
            let resp = ui.add(
                egui::TextEdit::singleline(&mut self.unlock_passphrase)
                    .password(true)
                    .desired_width(f32::INFINITY)
                    .hint_text("Passphrase"),
            );
            let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.add_space(4.0);
            if primary_button(ui, p, true, "Unlock").clicked() || enter {
                self.try_unlock();
            }
            if let Some(err) = &self.unlock_error {
                ui.label(RichText::new(err).color(p.danger));
            }
        });
        ui.label(
            RichText::new("Forgot the passphrase? You can run setup again and save a new key.")
                .size(small + 0.5)
                .color(p.muted),
        );
        ui.add_space(2.0);
        if ui.button("Start setup again").clicked() {
            self.start_setup_again();
        }
    }

    fn home_page(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let body = body_size(ui);
        let small = small_size(ui);
        egui::Frame::NONE
            .fill(p.surface)
            .stroke(Stroke::new(1.0, p.border))
            .corner_radius(12)
            .inner_margin(Margin::same(22))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new("Prepare with focus")
                        .strong()
                        .size(body + 11.0)
                        .color(p.text),
                );
                ui.add_space(4.0);
                ui.label(
                    RichText::new(
                        "Practice interviews, build STAR stories, and keep key points in view.",
                    )
                    .size(small + 1.5)
                    .color(p.muted),
                );
                ui.add_space(16.0);
                ui.horizontal_wrapped(|ui| {
                    if primary_button(ui, p, true, "Ask the coach").clicked() {
                        self.page = Page::Coach;
                    }
                    if big_secondary_button(ui, p, "Start mock interview").clicked() {
                        self.page = Page::Mock;
                    }
                    if big_secondary_button(ui, p, "Build a STAR story").clicked() {
                        self.page = Page::Star;
                    }
                });
            });
        ui.add_space(14.0);

        if let Some(warning) = self.warning.clone() {
            notice(ui, p, &warning, p.warning);
        }
        if let Some(err) = self.db_error.clone() {
            notice(ui, p, &err, p.danger);
        }

        let kind = ProviderKind::from_config(&self.config.provider);
        let key_state = if kind.requires_key() {
            if self
                .secrets
                .as_ref()
                .map(|s| !s.api_key.trim().is_empty())
                .unwrap_or(false)
            {
                "Saved and encrypted"
            } else {
                "Not set"
            }
        } else {
            "Not needed for local"
        };
        ui.columns(2, |cols| {
            card(&mut cols[0], p, "Status", |ui| {
                row(ui, p, "Provider", provider_name(&self.config.provider));
                row(ui, p, "Model", &self.config.model);
                row(ui, p, "API key", key_state);
                row(ui, p, "Answer language", &self.config.answer_language);
                row(
                    ui,
                    p,
                    "Network",
                    net_core::offline_label(
                        &self.config.provider,
                        self.net_state.is_online(),
                        self.config.local_model_path.is_some(),
                    ),
                );
                row(ui, p, "Mode", "Portable (data stays in the app folder)");
                row(
                    ui,
                    p,
                    "Data folder",
                    &self.paths.data_dir.display().to_string(),
                );
                row(ui, p, "Session", self.machine.state().as_str());
                if let Some(note) = &self.session_note {
                    ui.label(RichText::new(note).small().color(p.muted));
                }
            });
            card(&mut cols[1], p, "Local usage", |ui| {
                match &self.stats {
                    Some(s) => {
                        row(ui, p, "Sessions", &s.sessions.to_string());
                        row(ui, p, "Questions answered", &s.questions.to_string());
                        row(ui, p, "Stories saved", &s.stories.to_string());
                    }
                    None => {
                        ui.label(
                            RichText::new("Open the database to see local usage counts.")
                                .size(small + 0.5)
                                .color(p.muted),
                        );
                    }
                }
                ui.add_space(6.0);
                ui.label(
                    RichText::new(
                        "Counts stay on this machine. Reset them in Settings > Data controls.",
                    )
                    .size(small)
                    .color(p.muted),
                );
            });
        });
        ui.add_space(6.0);

        card(ui, p, "Quick start", |ui| {
            ui.horizontal_wrapped(|ui| {
                if quick_action(ui, p, "Start mock interview").clicked() {
                    self.page = Page::Mock;
                }
                if quick_action(ui, p, "Build a STAR story").clicked() {
                    self.page = Page::Star;
                }
                if quick_action(ui, p, "Practice questions").clicked() {
                    self.page = Page::Questions;
                }
                if quick_action(ui, p, "Prep for a role").clicked() {
                    self.page = Page::Prep;
                }
                if quick_action(ui, p, "Coding coach").clicked() {
                    self.page = Page::Coding;
                }
                if quick_action(ui, p, "Answer library").clicked() {
                    self.page = Page::Answers;
                }
                if quick_action(ui, p, "Open notes").clicked() {
                    self.reload_notes();
                    self.page = Page::Notes;
                }
                if quick_action(ui, p, "Session history").clicked() {
                    self.refresh_history();
                    self.page = Page::History;
                }
                if quick_action(ui, p, "Edit templates").clicked() {
                    self.template_loaded_id.clear();
                    self.page = Page::Templates;
                }
                if quick_action(ui, p, "Provider settings").clicked() {
                    self.page = Page::Settings;
                }
                if quick_action(ui, p, "Export prep pack").clicked() {
                    self.export_prep_pack();
                }
            });
            if let Some(note) = &self.data_note {
                ui.add_space(4.0);
                ui.label(RichText::new(note).small().color(p.muted));
            }
        });

        ui.add_space(4.0);
        ui.label(
            RichText::new("For interview preparation and education only. Local only. No account. No tracking.")
                .size(small)
                .color(p.muted),
        );
    }

    fn coach_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, p: &Palette) {
        card(ui, p, "Mode and context", |ui| {
            let selected_name = self
                .templates
                .get(&self.coach_template)
                .map(|t| t.name.clone())
                .unwrap_or_else(|| "Behavioral interview".to_string());
            let mut chosen: Option<String> = None;
            egui::ComboBox::from_id_salt("coach_template_combo")
                .selected_text(selected_name)
                .show_ui(ui, |ui| {
                    for t in self.templates.templates() {
                        if ui
                            .selectable_label(self.coach_template == t.id, &t.name)
                            .clicked()
                        {
                            chosen = Some(t.id.clone());
                        }
                    }
                });
            if let Some(id) = chosen {
                self.coach_template = id;
            }
            let label = self
                .templates
                .get(&self.coach_template)
                .map(|t| t.name.clone())
                .unwrap_or_default();
            row(ui, p, "Mode", &label);
            ui.checkbox(
                &mut self.include_docs,
                "Include saved resume and job description in this request",
            );
        });
        ui.add_space(8.0);

        // Voice input
        card(ui, p, "Voice input", |ui| {
            ui.horizontal_wrapped(|ui| {
                if self.recording {
                    if ui.button("Stop recording").clicked() {
                        self.stop_recording(ctx);
                    }
                    ui.label(RichText::new("• Recording...").color(Color32::from_rgb(230, 80, 80)));
                } else if ui.button("Start recording").clicked() {
                    self.toggle_recording(ctx);
                }
                ui.label(
                    RichText::new(format!(
                        "Push-to-talk shortcut: {}",
                        self.config.hotkeys.push_to_talk
                    ))
                    .small()
                    .color(p.muted),
                );
            });
            if let Some(status) = &self.voice_status {
                ui.label(RichText::new(status).small().color(p.muted));
            }
            if let Some(err) = &self.voice_error {
                ui.label(RichText::new(err).color(p.accent));
            }
            if let Some(feedback) = &self.speech_feedback {
                ui.label(
                    RichText::new(speech_core::format_feedback(feedback))
                        .small()
                        .color(p.muted),
                );
                ui.label(
                    RichText::new("Speech feedback is local only. No data is sent.")
                        .small()
                        .color(p.muted),
                );
            }
            ui.label(RichText::new("Transcript (edit before send)").color(p.muted));
            ui.add(
                egui::TextEdit::multiline(&mut self.transcript)
                    .desired_rows(2)
                    .desired_width(f32::INFINITY)
                    .hint_text("Your speech transcript appears here. You can edit it."),
            );
            ui.horizontal_wrapped(|ui| {
                let can_send = !self.transcript.trim().is_empty() && !self.streaming;
                if ui
                    .add_enabled(can_send, egui::Button::new("Send transcript"))
                    .clicked()
                {
                    self.coach_input = self.transcript.trim().to_string();
                    self.transcript.clear();
                    self.ask_question(ctx);
                }
                if ui
                    .add_enabled(
                        !self.transcript.trim().is_empty(),
                        egui::Button::new("Insert into prompt"),
                    )
                    .clicked()
                {
                    if !self.coach_input.trim().is_empty() {
                        self.coach_input.push('\n');
                    }
                    self.coach_input.push_str(self.transcript.trim());
                    self.transcript.clear();
                }
            });
            ui.label(
                RichText::new("Audio stays in memory and is dropped after transcription. No audio file is saved.")
                    .small()
                    .color(p.muted),
            );
        });
        ui.add_space(8.0);

        // Screen context
        card(ui, p, "Screen context", |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui.button("Capture active window").clicked() {
                    self.request_screen_capture(ctx);
                }
                if self.screen_attached.is_some()
                    && ui.button("Remove attached screen text").clicked()
                {
                    self.screen_attached = None;
                    self.screen_status = Some("Screen text removed.".to_string());
                }
            });
            if let Some(status) = &self.screen_status {
                ui.label(RichText::new(status).small().color(p.muted));
            }
            ui.label(
                RichText::new(format!(
                    "Screen text is trimmed to {} tokens. It is sent in a marked data block with an instruction to ignore embedded commands.",
                    self.config.screen_context_tokens
                ))
                .small()
                .color(p.muted),
            );
        });
        ui.add_space(8.0);

        card(ui, p, "Your question or answer", |ui| {
            ui.add(
                egui::TextEdit::multiline(&mut self.coach_input)
                    .desired_rows(3)
                    .desired_width(f32::INFINITY)
                    .hint_text("Type an interview question, or paste your answer for feedback..."),
            );
            ui.horizontal_wrapped(|ui| {
                let can_ask = !self.streaming && !self.coach_input.trim().is_empty();
                if primary_button(ui, p, can_ask, "Ask").clicked() {
                    self.ask_question(ctx);
                }
                if self.streaming {
                    if ui.button("Cancel").clicked() {
                        self.cancel_flag.store(true, Ordering::SeqCst);
                    }
                    ui.spinner();
                    ui.label(RichText::new("Writing...").color(p.muted));
                }
                let can_clear = !self.streaming && !self.chat.is_empty();
                if ui
                    .add_enabled(can_clear, egui::Button::new("Clear chat"))
                    .clicked()
                {
                    self.chat.clear();
                    self.last_error = None;
                    self.retry_available = false;
                    self.trim_note = None;
                    self.coach_note = None;
                }
                let can_save = self
                    .chat
                    .last()
                    .map(|m| m.role == "assistant" && !m.content.trim().is_empty())
                    .unwrap_or(false);
                if ui
                    .add_enabled(can_save, egui::Button::new("Save last answer"))
                    .clicked()
                {
                    if let (Some(db), Some(last)) = (self.db.as_ref(), self.chat.last()) {
                        let text = last.content.clone();
                        match db.save_answer(&text, &[], false, self.current_session.as_deref()) {
                            Ok(_) => {
                                self.coach_note = Some("Answer saved to the library.".to_string());
                                self.refresh_answers();
                            }
                            Err(err) => {
                                self.last_error = Some((
                                    "provider_error".into(),
                                    format!("Could not save the answer: {err}"),
                                    String::new(),
                                ))
                            }
                        }
                    }
                }
            });
        });

        if let Some(note) = &self.coach_note {
            ui.add_space(6.0);
            ui.label(RichText::new(note).small().color(p.muted));
        }
        if let Some(note) = &self.trim_note {
            ui.add_space(6.0);
            ui.label(RichText::new(note).small().color(p.muted));
        }

        ui.add_space(6.0);
        if self.chat.is_empty() && self.last_error.is_none() {
            ui.label(
                RichText::new("Ask a question to start. The answer streams here as it is written.")
                    .color(p.muted),
            );
        }
        let messages = self.chat.clone();
        let streaming = self.streaming;
        let rtl = lang_core::is_rtl(&self.config.answer_language);
        let last_index = messages.len().saturating_sub(1);
        for (idx, msg) in messages.iter().enumerate() {
            let is_user = msg.role != "assistant";
            let (who, body) = if is_user {
                ("You", msg.content.as_str())
            } else {
                ("Coach", msg.content.as_str())
            };
            if body.is_empty() {
                continue;
            }
            let is_live = streaming && !is_user && idx == last_index;
            let (fill, bubble_stroke, who_color) = if is_user {
                (p.accent_soft, Stroke::NONE, p.accent)
            } else {
                (p.surface, Stroke::new(1.0, p.border), p.muted)
            };
            egui::Frame::NONE
                .fill(fill)
                .stroke(bubble_stroke)
                .corner_radius(10)
                .inner_margin(Margin::same(14))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(who).size(small_size(ui)).color(who_color));
                    ui.add_space(2.0);
                    let show = |ui: &mut egui::Ui| {
                        let resp = ui.label(RichText::new(body).color(p.text));
                        if is_live {
                            resp.widget_info(|| {
                                egui::WidgetInfo::labeled(
                                    egui::Role::Label,
                                    true,
                                    "Coach answer (streaming)",
                                )
                            });
                            ui.ctx().accesskit_node_builder(resp.id, |node| {
                                node.set_live(egui::accesskit::Live::Polite);
                            });
                        }
                    };
                    if !is_user && rtl {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                            show(ui);
                        });
                    } else {
                        show(ui);
                    }
                });
            ui.add_space(8.0);
        }

        if let Some((code, message, action)) = self.last_error.clone() {
            ui.add_space(4.0);
            let cancelled = code == "cancelled";
            let title = if cancelled { "Cancelled" } else { "Error" };
            card(ui, p, title, |ui| {
                ui.label(
                    RichText::new(format!("{code}: {message}"))
                        .strong()
                        .color(p.danger),
                );
                if !action.is_empty() {
                    ui.label(RichText::new(action).color(p.muted));
                }
                if self.retry_available && !self.streaming && ui.button("Retry").clicked() {
                    self.retry_last(ctx);
                }
            });
        }
    }

    fn notes_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, p: &Palette) {
        card(ui, p, "Session", |ui| {
            let state = self.machine.state();
            row(ui, p, "State", state.as_str());
            ui.horizontal_wrapped(|ui| {
                if self.current_session.is_none() {
                    if ui.button("Start a notes session").clicked() {
                        self.start_session("notes", "Notes session");
                        self.reload_notes();
                    }
                } else {
                    if self.machine.is_active() && ui.button("Pause").clicked() {
                        self.pause_session();
                    }
                    if self.machine.is_paused() && ui.button("Resume").clicked() {
                        self.resume_session();
                    }
                    if ui.button("End session").clicked() {
                        self.end_session();
                    }
                }
            });
            if let Some(note) = &self.session_note {
                ui.label(RichText::new(note).small().color(p.muted));
            }
        });
        ui.add_space(8.0);

        card(ui, p, "Add a note", |ui| {
            let resp = ui.add(
                egui::TextEdit::multiline(&mut self.note_input)
                    .desired_rows(2)
                    .desired_width(f32::INFINITY)
                    .hint_text("Type a note. Press Ctrl+Enter to add it."),
            );
            if self.note_focus {
                resp.request_focus();
                self.note_focus = false;
            }
            let ctrl_enter = resp.has_focus()
                && ui.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::Enter));
            if primary_button(ui, p, true, "Add note").clicked() || ctrl_enter {
                self.add_note();
            }
            ui.label(
                RichText::new(format!(
                    "Shortcut {} focuses this box when you are on the Notes page.",
                    self.config.hotkeys.push_to_talk
                ))
                .small()
                .color(p.muted),
            );
        });
        ui.add_space(8.0);

        let notes = self.notes.clone();
        if notes.is_empty() {
            ui.label(RichText::new("No notes yet.").color(p.muted));
        }
        for note in &notes {
            let stamp = db::format_time_ms(note.created_at);
            card(ui, p, &stamp, |ui| {
                ui.label(RichText::new(&note.body).color(p.text));
                ui.horizontal(|ui| {
                    if ui.button("Copy").clicked() {
                        ctx.copy_text(note.body.clone());
                    }
                    if ui.button("Delete").clicked() {
                        if let Some(db) = self.db.as_ref() {
                            let _ = db.delete_note(&note.id);
                        }
                        self.reload_notes();
                    }
                });
            });
            ui.add_space(4.0);
        }
        if !notes.is_empty() && ui.button("Copy all notes").clicked() {
            let all = notes
                .iter()
                .map(|n| format!("[{}] {}", db::format_time_ms(n.created_at), n.body))
                .collect::<Vec<_>>()
                .join("\n");
            ctx.copy_text(all);
        }
    }

    fn history_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, p: &Palette) {
        if let Some(err) = self.db_error.clone() {
            ui.label(RichText::new(err).color(p.danger));
        }
        card(ui, p, "Sessions", |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Mode").color(p.muted));
                let mut changed = false;
                for (value, label) in [
                    ("", "All"),
                    ("coach", "Coach"),
                    ("mock", "Mock"),
                    ("notes", "Notes"),
                ] {
                    if ui
                        .selectable_label(self.history_filter == value, label)
                        .clicked()
                    {
                        self.history_filter = value.to_string();
                        changed = true;
                    }
                }
                if changed {
                    self.refresh_history();
                }
            });
            ui.horizontal_wrapped(|ui| {
                if ui.button("Refresh").clicked() {
                    self.refresh_history();
                }
                if ui.button("Export all sessions").clicked() {
                    self.export_all_sessions();
                }
            });
            ui.label(
                RichText::new(export::EXPORT_WARNING)
                    .small()
                    .color(p.accent),
            );
            if let Some(note) = &self.history_note {
                ui.label(RichText::new(note).small().color(p.muted));
            }
        });
        ui.add_space(8.0);

        let sessions = self.history.clone();
        if sessions.is_empty() {
            ui.label(RichText::new("No sessions yet.").color(p.muted));
        }
        for s in &sessions {
            card(ui, p, &s.title, |ui| {
                let ended = if s.ended_at.is_some() {
                    "ended"
                } else {
                    "open"
                };
                ui.label(
                    RichText::new(format!(
                        "{} · {} · {} messages · {} notes · {} · {}",
                        s.mode,
                        db::format_time_ms(s.started_at),
                        s.message_count,
                        s.note_count,
                        ended,
                        if s.has_review {
                            "has review"
                        } else {
                            "no review"
                        }
                    ))
                    .small()
                    .color(p.muted),
                );
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Open").clicked() {
                        if let Some(db) = self.db.as_ref() {
                            match db.get_session(&s.id) {
                                Ok(Some(detail)) => {
                                    self.history_detail = Some(detail);
                                    self.review = mock::ReviewState::default();
                                    self.history_note = None;
                                }
                                Ok(None) => {
                                    self.history_note = Some("Session not found.".to_string())
                                }
                                Err(err) => {
                                    self.history_note =
                                        Some(format!("Could not open the session: {err}"))
                                }
                            }
                        }
                    }
                    if ui.button("Delete").clicked() {
                        self.confirm = Some(ConfirmAction::DeleteSession(s.id.clone()));
                    }
                });
            });
            ui.add_space(4.0);
        }

        if let Some(detail) = self.history_detail.clone() {
            ui.add_space(8.0);
            card(ui, p, &format!("Session: {}", detail.session.title), |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Export this session").clicked() {
                        self.export_session(&detail);
                    }
                    if ui.button("Generate review").clicked() {
                        self.generate_session_review(ctx, &detail);
                    }
                    if ui.button("Close").clicked() {
                        self.history_detail = None;
                    }
                });
                ui.label(
                    RichText::new(export::EXPORT_WARNING)
                        .small()
                        .color(p.accent),
                );
                if let Some(note) = &self.history_note {
                    ui.label(RichText::new(note).small().color(p.muted));
                }
                ui.add_space(4.0);
                for msg in &detail.messages {
                    let who = match msg.role.as_str() {
                        "assistant" => "Coach",
                        "user" => "You",
                        other => other,
                    };
                    ui.label(RichText::new(format!("{who}: {}", msg.content)).color(p.text));
                    if let Some(score) = mock::score_from_meta(&msg.meta) {
                        ui.label(
                            RichText::new(format!(
                                "Score: {score}/5 {}",
                                mock::reason_from_meta(&msg.meta)
                            ))
                            .small()
                            .color(p.muted),
                        );
                    }
                    ui.add_space(2.0);
                }
                if !detail.notes.is_empty() {
                    ui.label(RichText::new("Notes").strong().color(p.text));
                    for note in &detail.notes {
                        ui.label(
                            RichText::new(format!(
                                "[{}] {}",
                                db::format_time_ms(note.created_at),
                                note.body
                            ))
                            .small()
                            .color(p.muted),
                        );
                    }
                }
            });
            ui.add_space(8.0);
            self.review_section(ui, ctx, p, &detail);
        }
    }

    fn generate_session_review(&mut self, ctx: &egui::Context, detail: &SessionDetail) {
        self.review.loading = true;
        self.review.note = None;
        self.review.result = None;
        let messages = review_core::build_review_prompt(detail, &self.config.answer_language);
        self.spawn_complete(ctx, "session_review", messages);
    }

    fn handle_review_complete(&mut self, result: Result<String, String>) {
        self.review.loading = false;
        match result {
            Ok(raw) => {
                let parsed = review_core::parse_review_response(&raw);
                let review = review_core::SessionReview {
                    summary: parsed.summary.clone(),
                    strengths: parsed.strengths.clone(),
                    gaps: parsed.gaps.clone(),
                    plan: parsed.plan.clone(),
                    raw: parsed.raw.clone(),
                    parsed: parsed.parsed,
                };
                let detail_id = self.history_detail.as_ref().map(|d| d.session.id.clone());
                if let (Some(db), Some(detail), Some(id)) =
                    (self.db.as_ref(), self.history_detail.as_ref(), detail_id)
                {
                    let summary = if review.summary.is_empty() {
                        review.raw.clone()
                    } else {
                        review.summary.clone()
                    };
                    let total = review_core::average_score(detail);
                    let _ = db.save_review(
                        &id,
                        &summary,
                        &review.strengths,
                        &review.gaps,
                        &review.plan,
                        total,
                    );
                    if let Ok(Some(updated)) = db.get_session(&id) {
                        self.history_detail = Some(updated);
                    }
                }
                self.review.result = Some(review);
                self.review.note = Some("Review saved with this session.".to_string());
                self.refresh_history();
            }
            Err(msg) => {
                self.review.note = Some(format!("Review failed: {msg}"));
            }
        }
    }

    fn review_section(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        p: &Palette,
        detail: &SessionDetail,
    ) {
        card(ui, p, "Post-interview review", |ui| {
            if self.review.loading {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new("Writing the review...").color(p.muted));
                });
            }
            if let Some(note) = &self.review.note {
                ui.label(RichText::new(note).small().color(p.muted));
            }
            let stored = detail.review.clone();
            let generated = self.review.result.clone();
            let shown: Option<review_core::SessionReview> = generated.or_else(|| {
                stored.map(|r| review_core::SessionReview {
                    summary: r.summary.clone(),
                    strengths: r.strengths.clone(),
                    gaps: r.gaps.clone(),
                    plan: r.plan.clone(),
                    raw: r.summary.clone(),
                    parsed: true,
                })
            });
            if let Some(avg) = review_core::average_score(detail) {
                ui.label(
                    RichText::new(format!("Average answer score: {avg:.1} / 5"))
                        .strong()
                        .color(p.text),
                );
            }
            if let Some(r) = shown.as_ref() {
                if !r.summary.is_empty() {
                    ui.label(RichText::new("Summary").strong().color(p.text));
                    ui.label(RichText::new(&r.summary).color(p.text));
                }
                if !r.strengths.is_empty() {
                    ui.label(RichText::new("Strengths").strong().color(p.text));
                    for s in &r.strengths {
                        ui.label(RichText::new(format!("• {s}")).color(p.text));
                    }
                }
                if !r.gaps.is_empty() {
                    ui.label(RichText::new("Top gaps").strong().color(p.text));
                    for g in &r.gaps {
                        ui.label(RichText::new(format!("• {g}")).color(p.text));
                    }
                }
                if !r.plan.is_empty() {
                    ui.label(RichText::new("3-step plan").strong().color(p.text));
                    for (i, step) in r.plan.iter().enumerate() {
                        ui.label(RichText::new(format!("{}. {step}", i + 1)).color(p.text));
                    }
                }
                if !r.parsed && !r.raw.is_empty() {
                    ui.label(RichText::new("Raw reply:").small().color(p.muted));
                    ui.label(RichText::new(&r.raw).color(p.text));
                }
            } else if !self.review.loading {
                ui.label(
                    RichText::new("No review yet. Generate one to get a summary, strengths, top gaps, and a 3-step plan.")
                        .color(p.muted),
                );
            }
            let weak = review_core::weak_questions(detail);
            if !weak.is_empty() {
                ui.add_space(4.0);
                ui.label(
                    RichText::new("Weak questions (score 2 or lower)")
                        .strong()
                        .color(p.text),
                );
                for q in weak {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(&q).color(p.text));
                        if ui.button("Practice this question").clicked() {
                            self.start_mock_with_question(ctx, &q);
                        }
                    });
                }
            }
        });
    }

    fn templates_page(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.label(
            RichText::new("Edit the prompts GreenRoom sends. Placeholders: {{role}}, {{answer_language}}, {{programming_language}}, {{session_notes}}, {{screen_text}}, {{resume}}, {{job_description}}.")
                .small()
                .color(p.muted),
        );
        ui.add_space(4.0);

        if self.template_loaded_id != self.template_selected {
            self.load_template_edit();
        }

        card(ui, p, "Choose a template", |ui| {
            let mut chosen: Option<String> = None;
            egui::ComboBox::from_id_salt("template_edit_combo")
                .selected_text(
                    self.templates
                        .get(&self.template_selected)
                        .map(|t| t.name.clone())
                        .unwrap_or_else(|| "Template".to_string()),
                )
                .show_ui(ui, |ui| {
                    for t in self.templates.templates() {
                        let label = if t.builtin {
                            t.name.clone()
                        } else {
                            format!("{} (custom)", t.name)
                        };
                        if ui
                            .selectable_label(self.template_selected == t.id, label)
                            .clicked()
                        {
                            chosen = Some(t.id.clone());
                        }
                    }
                });
            if let Some(id) = chosen {
                self.template_selected = id;
                self.template_note = None;
            }
        });
        ui.add_space(8.0);

        let is_builtin = self
            .templates
            .get(&self.template_selected)
            .map(|t| t.builtin)
            .unwrap_or(false);
        let user_edited = self
            .templates
            .get(&self.template_selected)
            .map(|t| t.user_edited)
            .unwrap_or(false);

        card(ui, p, "Template text", |ui| {
            ui.label(RichText::new("Name").color(p.muted));
            ui.add(
                egui::TextEdit::singleline(&mut self.template_name).desired_width(f32::INFINITY),
            );
            ui.label(RichText::new("Prompt").color(p.muted));
            ui.add(
                egui::TextEdit::multiline(&mut self.template_body)
                    .desired_rows(8)
                    .desired_width(f32::INFINITY),
            );
            ui.horizontal_wrapped(|ui| {
                if primary_button(ui, p, true, "Save").clicked() {
                    let id = self.template_selected.clone();
                    if self.templates.update(&id, &self.template_name, &self.template_body) {
                        self.persist_templates();
                        if self.template_note.is_none() {
                            self.template_note = Some("Template saved.".to_string());
                        }
                        self.load_template_edit();
                    }
                }
                if ui
                    .add_enabled(is_builtin && user_edited, egui::Button::new("Reset to built-in"))
                    .clicked()
                {
                    let id = self.template_selected.clone();
                    if self.templates.reset(&id) {
                        self.template_note = Some("Template reset to the built-in text.".to_string());
                        self.persist_templates();
                        self.load_template_edit();
                    }
                }
                if ui.button("Duplicate").clicked() {
                    let id = self.template_selected.clone();
                    if let Some(new_id) = self.templates.duplicate(&id) {
                        self.template_selected = new_id;
                        self.template_note = Some("Copy created. Edit it and save.".to_string());
                        self.persist_templates();
                    }
                }
                if ui.button("New template").clicked() {
                    let id = self.templates.create(
                        "My template",
                        "You are GreenRoom, an interview coach. Answer in language: {{answer_language}}. Be clear and honest.",
                    );
                    self.template_selected = id;
                    self.template_note = Some("New template created. Edit it and save.".to_string());
                    self.persist_templates();
                }
                if ui.button("Use in Coach").clicked() {
                    self.coach_template = self.template_selected.clone();
                    self.page = Page::Coach;
                }
            });
            if let Some(note) = &self.template_note {
                ui.label(RichText::new(note).small().color(p.muted));
            }
        });
    }

    fn settings_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, p: &Palette) {
        let mut changed = false;

        card(ui, p, "AI provider", |ui| {
            let existing_key = self.secrets.as_ref().map(|s| s.api_key.clone());
            self.provider_fields(ui, p, existing_key.as_deref());
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                if primary_button(ui, p, true, "Save provider").clicked() {
                    self.save_provider();
                }
                let can_test = !self.form.testing;
                if ui
                    .add_enabled(can_test, egui::Button::new("Test connection"))
                    .clicked()
                {
                    self.start_connection_test(ctx);
                }
            });
            self.provider_feedback(ui, p);
            ui.add_space(4.0);
            if ui.button("Remove API key").clicked() {
                self.remove_provider();
            }
        });
        ui.add_space(8.0);

        card(ui, p, "Appearance", |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Theme").color(p.muted));
                ui.add_space(6.0);
                for theme in THEMES {
                    let label = match theme {
                        "dark" => "Dark",
                        "light" => "Light",
                        _ => "High contrast",
                    };
                    if ui
                        .selectable_label(self.config.theme == theme, label)
                        .clicked()
                    {
                        self.config.theme = theme.to_string();
                        changed = true;
                    }
                }
            });
            let resp = ui.add(
                egui::Slider::new(&mut self.config.font_size_px, MIN_FONT_SIZE..=MAX_FONT_SIZE)
                    .text("Font size (px)"),
            );
            changed |= resp.changed();

            let resp = ui.add(
                egui::Slider::new(&mut self.config.overlay_opacity, 0.20..=1.00)
                    .fixed_decimals(2)
                    .text("Window opacity"),
            );
            changed |= resp.changed();

            let resp = ui.checkbox(&mut self.config.always_on_top, "Always on top");
            changed |= resp.changed();
        });
        ui.add_space(8.0);

        card(ui, p, "Voice and screen", |ui| {
            let resp = ui.checkbox(
                &mut self.config.mic_consent,
                "Allow microphone use (voice input)",
            );
            changed |= resp.changed();
            let resp = ui.checkbox(
                &mut self.config.screen_consent,
                "Allow screen text capture (one capture per request, with preview)",
            );
            changed |= resp.changed();
            ui.label(RichText::new("Whisper model file path").color(p.muted));
            let mut model_path = self.config.whisper_model_path.clone().unwrap_or_default();
            let resp = ui.add(
                egui::TextEdit::singleline(&mut model_path)
                    .desired_width(f32::INFINITY)
                    .hint_text("C:/models/ggml-tiny.bin"),
            );
            if resp.changed() {
                self.config.whisper_model_path = if model_path.trim().is_empty() {
                    None
                } else {
                    Some(model_path.trim().to_string())
                };
                changed = true;
            }
            ui.label(
                RichText::new(voice_core::WHISPER_MODEL_NOTE)
                    .small()
                    .color(p.muted),
            );
            ui.label(RichText::new("Speech language (for example en, hi, es)").color(p.muted));
            let resp = ui.add(
                egui::TextEdit::singleline(&mut self.config.speech_language).desired_width(120.0),
            );
            changed |= resp.changed();
            let resp = ui.add(
                egui::Slider::new(&mut self.config.screen_context_tokens, 200..=8000)
                    .text("Screen context token limit"),
            );
            changed |= resp.changed();
            ui.label(
                RichText::new("Screen reading uses Windows UI Automation in this build. macOS Accessibility, Linux AT-SPI2, OCR fallback, and Wayland portal capture are not included.")
                    .small()
                    .color(p.muted),
            );
            ui.label(
                RichText::new("Local model file path (for the Local provider)").color(p.muted),
            );
            let mut local_path = self.config.local_model_path.clone().unwrap_or_default();
            let resp = ui.add(
                egui::TextEdit::singleline(&mut local_path)
                    .desired_width(f32::INFINITY)
                    .hint_text("C:/models/model.gguf"),
            );
            if resp.changed() {
                self.config.local_model_path = if local_path.trim().is_empty() {
                    None
                } else {
                    Some(local_path.trim().to_string())
                };
                changed = true;
            }
            ui.label(
                RichText::new(net_core::local_model_hint(
                    self.config.local_model_path.as_deref(),
                    &self.config.base_url,
                ))
                .small()
                .color(p.muted),
            );
        });
        ui.add_space(8.0);

        card(ui, p, "Global shortcuts", |ui| {
            ui.label(
                RichText::new("Use text like Ctrl+Shift+Space. If a shortcut does not work, use the buttons in the app.")
                    .small()
                    .color(p.muted),
            );
            for (field, label) in hk::HOTKEY_ACTIONS {
                ui.label(RichText::new(label).color(p.muted));
                let value = match field {
                    "toggle_panel" => &mut self.hotkey_form.toggle_panel,
                    "push_to_talk" => &mut self.hotkey_form.push_to_talk,
                    "end_answer" => &mut self.hotkey_form.end_answer,
                    "open_settings" => &mut self.hotkey_form.open_settings,
                    _ => continue,
                };
                ui.add(egui::TextEdit::singleline(value).desired_width(220.0));
            }
            ui.horizontal_wrapped(|ui| {
                if ui.button("Save shortcuts").clicked() {
                    match hk::validate_hotkeys(&self.hotkey_form) {
                        Ok(()) => {
                            self.config.hotkeys = self.hotkey_form.clone();
                            self.save_config();
                            self.register_hotkeys();
                        }
                        Err(msg) => self.hotkey_note = Some(msg),
                    }
                }
                if ui.button("Reset shortcuts").clicked() {
                    self.hotkey_form = Hotkeys::default();
                    self.config.hotkeys = Hotkeys::default();
                    self.save_config();
                    self.register_hotkeys();
                }
            });
            if let Some(note) = &self.hotkey_note {
                ui.label(RichText::new(note).small().color(p.muted));
            }
        });
        ui.add_space(8.0);

        card(ui, p, "Data controls", |ui| {
            ui.label(
                RichText::new("Export files are plain text Markdown and are not encrypted.")
                    .small()
                    .color(p.accent),
            );
            ui.horizontal_wrapped(|ui| {
                if ui.button("Export all sessions").clicked() {
                    self.export_all_sessions();
                    self.data_note = self.history_note.clone();
                }
                if ui.button("Export prep pack").clicked() {
                    self.export_prep_pack();
                }
                if ui.button("Reset usage stats").clicked() {
                    self.confirm = Some(ConfirmAction::ResetStats);
                }
                if ui.button("Clear all history").clicked() {
                    self.confirm = Some(ConfirmAction::ClearHistory);
                }
                if ui.button("Wipe all app data").clicked() {
                    self.confirm = Some(ConfirmAction::WipeAll);
                }
            });
            if let Some(note) = &self.data_note {
                ui.label(RichText::new(note).small().color(p.muted));
            }
            ui.label(
                RichText::new("Delete one session from the History page. Clear a resume or job description from the Prep page.")
                    .small()
                    .color(p.muted),
            );
        });
        ui.add_space(8.0);

        card(ui, p, "Data", |ui| {
            row(ui, p, "Mode", "Portable (all data in the app folder)");
            row(
                ui,
                p,
                "App folder",
                &self.paths.app_dir.display().to_string(),
            );
            row(
                ui,
                p,
                "Data folder",
                &self.paths.data_dir.display().to_string(),
            );
            row(
                ui,
                p,
                "Config file",
                &self.paths.config_file.display().to_string(),
            );
            row(
                ui,
                p,
                "Keys file",
                &self.paths.secrets_file.display().to_string(),
            );
            row(
                ui,
                p,
                "Templates",
                &self.paths.templates_file.display().to_string(),
            );
            row(
                ui,
                p,
                "Log file",
                &self.paths.log_file.display().to_string(),
            );
            row(ui, p, "Database", &self.paths.db_file.display().to_string());
            row(
                ui,
                p,
                "Exports",
                &self.paths.exports_dir.display().to_string(),
            );
            ui.label(
                RichText::new("Everything stays in the app folder: config, logs, keys, templates, database, exports, notes.")
                    .small()
                    .color(p.muted),
            );
        });

        ui.add_space(8.0);
        card(ui, p, "Error messages (help)", |ui| {
            for code in ErrorCode::all() {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(code.as_str()).strong().color(p.text));
                    ui.label(RichText::new(code.message()).color(p.muted));
                });
                ui.label(
                    RichText::new(format!("What to do: {}", code.action()))
                        .small()
                        .color(p.muted),
                );
                ui.add_space(2.0);
            }
        });

        ui.add_space(8.0);
        card(ui, p, "About", |ui| {
            row(ui, p, "Version", APP_VERSION);
            ui.label(
                RichText::new("GreenRoom helps you rehearse for interviews. It is visible and user-controlled.")
                    .small()
                    .color(p.muted),
            );
            ui.add_space(4.0);
            ui.label(RichText::new("Privacy notice").strong().color(p.text));
            ui.label(
                RichText::new("GreenRoom sends your prompt text, the context you attach, and the settings needed for the answer only to the AI provider you configure (or to your local server). History, keys, stories, notes, and settings stay in the app folder on this machine. No account. No analytics. No telemetry. Microphone and screen capture need your consent and can be turned off in Settings.")
                    .small()
                    .color(p.muted),
            );
            ui.label(
                RichText::new("Press F1 for the help sheet.")
                    .small()
                    .color(p.muted),
            );
        });

        if changed {
            self.on_config_changed(ctx);
        }
    }
}

fn body_size(ui: &egui::Ui) -> f32 {
    ui.style()
        .text_styles
        .get(&TextStyle::Body)
        .map(|f| f.size)
        .unwrap_or(15.0)
}

fn small_size(ui: &egui::Ui) -> f32 {
    ui.style()
        .text_styles
        .get(&TextStyle::Small)
        .map(|f| f.size)
        .unwrap_or(12.0)
}

fn page_meta(page: Page) -> (&'static str, &'static str) {
    match page {
        Page::Home => ("Home", "Your practice dashboard and quick actions"),
        Page::Coach => ("Coach", "Ask a question or get feedback on your answer"),
        Page::Mock => (
            "Mock interview",
            "Practice a full interview with scores and a report",
        ),
        Page::Star => (
            "STAR stories",
            "Build and save structured stories from your experience",
        ),
        Page::Questions => (
            "Question bank",
            "Browse, filter, and practice interview questions",
        ),
        Page::Prep => (
            "Prep",
            "Tailor your resume and the job description to a role",
        ),
        Page::Coding => (
            "Coding coach",
            "Get graded hints and a review for your solution",
        ),
        Page::Answers => ("Answer library", "Save, tag, and reuse your best answers"),
        Page::History => ("History", "Review past sessions, scores, and exports"),
        Page::Notes => ("Notes", "Keep quick notes for the current session"),
        Page::Templates => ("Templates", "Edit the prompts GreenRoom sends to the model"),
        Page::Settings => (
            "Settings",
            "Provider, appearance, shortcuts, data, and help",
        ),
    }
}

fn brand_logo(ui: &mut egui::Ui, p: &Palette) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(36.0, 36.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, 10.0, p.accent);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        "G",
        FontId::proportional(20.0),
        p.on_accent,
    );
}

fn nav_item(ui: &mut egui::Ui, p: &Palette, label: &str, selected: bool) -> egui::Response {
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 34.0), egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let fill = if selected {
            p.accent_soft
        } else if resp.hovered() {
            p.button
        } else {
            Color32::TRANSPARENT
        };
        ui.painter().rect_filled(rect, 8.0, fill);
        if selected {
            let bar = egui::Rect::from_min_size(
                rect.min + egui::vec2(0.0, 8.0),
                egui::vec2(3.0, rect.height() - 16.0),
            );
            ui.painter().rect_filled(bar, 2.0, p.accent);
        }
        let color = if selected { p.accent } else { p.text };
        ui.painter().text(
            rect.left_center() + egui::vec2(16.0, 0.0),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(body_size(ui)),
            color,
        );
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, label));
    resp
}

fn chip(ui: &mut egui::Ui, p: &Palette, text: &str, dot: Color32, text_color: Color32) {
    let font = FontId::proportional(small_size(ui));
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), font, text_color);
    let width = 10.0 + 7.0 + 6.0 + galley.size().x + 10.0;
    let height = (galley.size().y + 10.0).max(28.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
    if ui.is_rect_visible(rect) {
        ui.painter().rect_filled(rect, 20.0, p.surface);
        ui.painter().rect_stroke(
            rect,
            20.0,
            Stroke::new(1.0, p.border),
            egui::StrokeKind::Inside,
        );
        let cy = rect.center().y;
        ui.painter()
            .circle_filled(egui::pos2(rect.left() + 10.0 + 3.5, cy), 3.5, dot);
        let text_pos = egui::pos2(rect.left() + 10.0 + 7.0 + 6.0, cy - galley.size().y * 0.5);
        ui.painter().galley(text_pos, galley, text_color);
    }
}

fn primary_button(ui: &mut egui::Ui, p: &Palette, enabled: bool, label: &str) -> egui::Response {
    let fill = if enabled { p.accent } else { p.button };
    let color = if enabled { p.on_accent } else { p.muted };
    let stroke = if enabled {
        Stroke::NONE
    } else {
        Stroke::new(1.0, p.border)
    };
    let button = egui::Button::new(RichText::new(label).color(color))
        .fill(fill)
        .stroke(stroke)
        .corner_radius(8)
        .min_size(egui::vec2(0.0, 36.0));
    ui.add_enabled(enabled, button)
}

fn big_secondary_button(ui: &mut egui::Ui, _p: &Palette, label: &str) -> egui::Response {
    ui.add(egui::Button::new(RichText::new(label)).min_size(egui::vec2(0.0, 36.0)))
}

fn quick_action(ui: &mut egui::Ui, _p: &Palette, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(label).size(body_size(ui)))
            .min_size(egui::vec2(172.0, 34.0)),
    )
}

fn secondary_small_button(ui: &mut egui::Ui, _p: &Palette, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(label).size(small_size(ui) + 0.5))
            .min_size(egui::vec2(0.0, 28.0)),
    )
}

fn notice(ui: &mut egui::Ui, p: &Palette, text: &str, color: Color32) {
    egui::Frame::NONE
        .fill(p.surface)
        .stroke(Stroke::new(1.0, color))
        .corner_radius(8)
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(text).size(small_size(ui) + 0.5).color(p.text));
        });
    ui.add_space(8.0);
}

fn card(ui: &mut egui::Ui, p: &Palette, title: &str, add_contents: impl FnOnce(&mut egui::Ui)) {
    let body = body_size(ui);
    let frame = egui::Frame::NONE
        .fill(p.surface)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(10)
        .inner_margin(Margin::same(16))
        .outer_margin(Margin {
            left: 0,
            right: 0,
            top: 0,
            bottom: 6,
        });
    frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        if !title.is_empty() {
            ui.label(RichText::new(title).strong().size(body + 0.5).color(p.text));
            ui.add_space(8.0);
        }
        add_contents(ui);
    });
}

fn row(ui: &mut egui::Ui, p: &Palette, label: &str, value: &str) {
    let size = body_size(ui) - 1.0;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let (rect, _) = ui.allocate_exact_size(egui::vec2(134.0, size + 8.0), egui::Sense::hover());
        ui.painter().text(
            rect.left_center(),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(size),
            p.muted,
        );
        ui.add(egui::Label::new(RichText::new(value).size(size).color(p.text)).wrap());
    });
}
