#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! GreenRoom - Interview Rehearse App — desktop shell (Sprint 1).
//! Pure Rust UI with eframe/egui. No network code in the UI.

use eframe::egui::{self, Color32, FontId, RichText, Stroke};
use greenroom_core::config::{MAX_FONT_SIZE, MIN_FONT_SIZE, THEMES};
use greenroom_core::{AppPaths, Config, Logger};
use std::path::PathBuf;

const APP_NAME: &str = "GreenRoom";
const APP_TITLE: &str = "GreenRoom - Interview Rehearse App";
const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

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

    let app = App::new(app_paths, config, logger, warning);

    let mut viewport = egui::ViewportBuilder::default()
        .with_title(APP_TITLE)
        .with_inner_size([app.config.window.width, app.config.window.height])
        .with_min_inner_size([
            greenroom_core::config::MIN_WINDOW_WIDTH,
            greenroom_core::config::MIN_WINDOW_HEIGHT,
        ])
        .with_decorations(false)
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
    Settings,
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
}

fn palette(theme: &str) -> Palette {
    let color = |r, g, b| Color32::from_rgb(r, g, b);
    match theme {
        "light" => Palette {
            bg: [245, 247, 250],
            text: color(24, 28, 36),
            muted: color(90, 98, 112),
            accent: color(37, 99, 235),
            border: color(205, 212, 222),
            button: color(228, 232, 238),
            button_hover: color(212, 219, 229),
            active: color(190, 205, 230),
            input_bg: color(255, 255, 255),
        },
        "high-contrast" => Palette {
            bg: [0, 0, 0],
            text: color(255, 255, 255),
            muted: color(225, 225, 225),
            accent: color(255, 220, 0),
            border: color(255, 255, 255),
            button: color(20, 20, 20),
            button_hover: color(60, 60, 60),
            active: color(90, 80, 0),
            input_bg: color(10, 10, 10),
        },
        // "dark" is the default for any unknown value (config is sanitized).
        _ => Palette {
            bg: [24, 28, 36],
            text: color(230, 233, 239),
            muted: color(150, 158, 172),
            accent: color(79, 140, 255),
            border: color(58, 66, 82),
            button: color(38, 45, 58),
            button_hover: color(52, 62, 80),
            active: color(60, 84, 130),
            input_bg: color(18, 21, 28),
        },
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
}

impl App {
    fn new(
        paths: AppPaths,
        config: Config,
        logger: Logger,
        warning: Option<String>,
    ) -> Self {
        Self {
            paths,
            config,
            logger,
            warning,
            page: Page::Home,
            style_dirty: true,
            config_dirty: false,
            last_rect: None,
        }
    }

    fn save_config(&mut self) {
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
        ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(window_level(
            self.config.always_on_top,
        )));
        self.save_config();
    }

    fn apply_style(&mut self, ctx: &egui::Context) {
        let p = palette(&self.config.theme);
        let use_light = self.config.theme == "light";
        let mut visuals = if use_light {
            egui::Visuals::light()
        } else {
            egui::Visuals::dark()
        };
        let transparent = Color32::TRANSPARENT;
        visuals.override_text_color = Some(p.text);
        visuals.panel_fill = transparent;
        visuals.window_fill = transparent;
        visuals.window_stroke = Stroke::new(1.0, p.border);
        visuals.extreme_bg_color = p.input_bg;
        visuals.faint_bg_color = p.button;
        visuals.hyperlink_color = p.accent;
        visuals.selection.bg_fill = p.accent;
        visuals.selection.stroke = Stroke::new(1.0, p.text);
        visuals.widgets.noninteractive.bg_fill = p.button;
        visuals.widgets.noninteractive.weak_bg_fill = p.button;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
        visuals.widgets.inactive.bg_fill = p.button;
        visuals.widgets.inactive.weak_bg_fill = p.button;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, p.border);
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, p.text);
        visuals.widgets.hovered.bg_fill = p.button_hover;
        visuals.widgets.hovered.weak_bg_fill = p.button_hover;
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, p.accent);
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, p.text);
        visuals.widgets.active.bg_fill = p.active;
        visuals.widgets.active.weak_bg_fill = p.active;
        visuals.widgets.active.bg_stroke = Stroke::new(1.0, p.accent);
        visuals.widgets.active.fg_stroke = Stroke::new(1.0, p.text);
        visuals.widgets.open.bg_fill = p.button_hover;
        visuals.widgets.open.weak_bg_fill = p.button_hover;
        visuals.widgets.open.bg_stroke = Stroke::new(1.0, p.border);
        visuals.widgets.open.fg_stroke = Stroke::new(1.0, p.text);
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
                (egui::TextStyle::Heading, FontId::proportional(size + 6.0)),
                (egui::TextStyle::Body, FontId::proportional(size)),
                (egui::TextStyle::Button, FontId::proportional(size)),
                (egui::TextStyle::Small, FontId::proportional((size - 2.0).max(10.0))),
                (egui::TextStyle::Monospace, FontId::monospace(size)),
            ]
            .into();
            style.spacing.item_spacing = egui::vec2(8.0, 8.0);
            style.spacing.button_padding = egui::vec2(10.0, 5.0);
            style.spacing.interact_size.y = 26.0;
        });
        self.style_dirty = false;
    }
}

impl Drop for App {
    fn drop(&mut self) {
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
        // Track window placement so the next start restores it.
        if let Some(rect) = ctx.input(|i| i.viewport().outer_rect) {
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

        if self.style_dirty {
            self.apply_style(&ctx);
        }

        let p = palette(&self.config.theme);
        let alpha = (self.config.overlay_opacity.clamp(0.2, 1.0) * 255.0).round() as u8;
        let bg = Color32::from_rgba_unmultiplied(p.bg[0], p.bg[1], p.bg[2], alpha);

        let frame = egui::Frame::NONE
            .fill(bg)
            .stroke(Stroke::new(1.0, p.border))
            .corner_radius(14)
            .inner_margin(egui::Margin::same(14));

        egui::CentralPanel::default().frame(frame).show(root_ui, |ui| {
            // Drag anywhere on the background moves the frameless window.
            let bg_rect = ui.max_rect();
            let drag = ui.interact(
                bg_rect,
                ui.scope_id().with("window_drag"),
                egui::Sense::click_and_drag(),
            );
            if drag.drag_started() {
                ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }

            self.title_bar(ui, &ctx, &p);
            ui.add_space(4.0);
            self.nav_bar(ui, &ctx, &p);
            ui.separator();
            ui.add_space(4.0);

            let page = self.page;
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| match page {
                    Page::Home => self.home_page(ui, &p),
                    Page::Settings => self.settings_page(ui, &ctx, &p),
                });
        });
    }
}

impl App {
    fn title_bar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, p: &Palette) {
        ui.horizontal(|ui| {
            let btn_space = 64.0;
            let drag_width = (ui.available_width() - btn_space).max(0.0);
            let (rect, resp) = ui.allocate_exact_size(
                egui::vec2(drag_width, 24.0),
                egui::Sense::click_and_drag(),
            );
            if resp.drag_started() {
                ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
            ui.painter().text(
                rect.left_center() + egui::vec2(2.0, 0.0),
                egui::Align2::LEFT_CENTER,
                APP_NAME,
                FontId::proportional(ui.style().text_styles[&egui::TextStyle::Button].size),
                p.muted,
            );
            if ui.small_button("—").on_hover_text("Minimize").clicked() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
            }
            if ui.small_button("✕").on_hover_text("Close").clicked() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        });
    }

    fn nav_bar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, p: &Palette) {
        ui.horizontal(|ui| {
            for (page, label) in [(Page::Home, "Home"), (Page::Settings, "Settings")] {
                let selected = self.page == page;
                let text = RichText::new(label).color(if selected { p.accent } else { p.text });
                let button = egui::Button::new(text).fill(if selected { p.active } else { p.button });
                if ui.add(button).clicked() {
                    self.page = page;
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(format!("v{APP_VERSION}")).small().color(p.muted));
            });
        });
        let _ = ctx;
    }

    fn home_page(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.label(
            RichText::new("GreenRoom - Interview Rehearse App")
                .small()
                .color(p.accent),
        );
        ui.heading(RichText::new("Prepare with focus.").color(p.text));
        ui.add_space(2.0);
        ui.label(
            RichText::new("Practice interviews, build STAR stories, and keep key points in view.")
                .color(p.muted),
        );
        ui.add_space(10.0);

        if let Some(warning) = &self.warning {
            ui.colored_label(p.accent, RichText::new(warning).color(p.accent));
            ui.add_space(6.0);
        }

        card(ui, p, "Status", |ui| {
            row(ui, p, "Provider", "Not set up yet (Sprint 2)");
            row(ui, p, "Mode", "Portable (all data in the app folder)");
            row(ui, p, "Data folder", &self.paths.data_dir.display().to_string());
        });

        ui.add_space(8.0);
        card(ui, p, "Quick start", |ui| {
            ui.label(RichText::new("Available in later sprints:").color(p.muted));
            ui.add_enabled(false, egui::Button::new("Start mock interview (Sprint 4)"));
            ui.add_enabled(false, egui::Button::new("Build a STAR story (Sprint 4)"));
            ui.add_enabled(false, egui::Button::new("Open notes panel (Sprint 3)"));
        });

        ui.add_space(8.0);
        ui.label(
            RichText::new("Local only. No account. No tracking. Prompts go only to the provider you choose.")
                .small()
                .color(p.muted),
        );
    }

    fn settings_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, p: &Palette) {
        ui.heading(RichText::new("Settings").color(p.text));
        ui.add_space(6.0);

        let mut changed = false;

        card(ui, p, "Appearance", |ui| {
            ui.horizontal(|ui| {
                ui.label("Theme");
                egui::ComboBox::from_id_salt("theme_combo")
                    .selected_text(self.config.theme.clone())
                    .show_ui(ui, |ui| {
                        for theme in THEMES {
                            let resp = ui.selectable_value(
                                &mut self.config.theme,
                                theme.to_string(),
                                theme,
                            );
                            changed |= resp.changed();
                        }
                    });
            });
            let resp = ui.add(
                egui::Slider::new(
                    &mut self.config.font_size_px,
                    MIN_FONT_SIZE..=MAX_FONT_SIZE,
                )
                .text("Font size (px)"),
            );
            changed |= resp.changed();

            let resp = ui.add(
                egui::Slider::new(&mut self.config.overlay_opacity, 0.20..=1.00)
                    .fixed_decimals(2)
                    .text("Opacity"),
            );
            changed |= resp.changed();

            let resp = ui.checkbox(&mut self.config.always_on_top, "Always on top");
            changed |= resp.changed();
        });

        ui.add_space(8.0);
        card(ui, p, "Data", |ui| {
            row(ui, p, "Mode", "Portable (all data in the app folder)");
            row(ui, p, "App folder", &self.paths.app_dir.display().to_string());
            row(ui, p, "Data folder", &self.paths.data_dir.display().to_string());
            row(ui, p, "Config file", &self.paths.config_file.display().to_string());
            row(ui, p, "Log file", &self.paths.log_file.display().to_string());
            row(ui, p, "Database", &self.paths.db_file.display().to_string());
            row(ui, p, "Exports", &self.paths.exports_dir.display().to_string());
            ui.label(
                RichText::new("Everything stays in the app folder: config, logs, database, exports, notes.")
                    .small()
                    .color(p.muted),
            );
        });

        ui.add_space(8.0);
        card(ui, p, "About", |ui| {
            row(ui, p, "Version", APP_VERSION);
            ui.label(
                RichText::new("GreenRoom helps you rehearse for interviews. It is visible and user-controlled.")
                    .small()
                    .color(p.muted),
            );
        });

        if changed {
            self.on_config_changed(ctx);
        }
    }
}

fn card(ui: &mut egui::Ui, p: &Palette, title: &str, add_contents: impl FnOnce(&mut egui::Ui)) {
    let frame = egui::Frame::NONE
        .fill(Color32::from_rgba_unmultiplied(0, 0, 0, 0))
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(10)
        .inner_margin(egui::Margin::same(10));
    frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new(title).strong().color(p.text));
        ui.add_space(4.0);
        add_contents(ui);
    });
}

fn row(ui: &mut egui::Ui, p: &Palette, label: &str, value: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(format!("{label}:")).color(p.muted));
        ui.label(RichText::new(value).color(p.text));
    });
}
