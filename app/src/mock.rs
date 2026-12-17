//! Mock interview, STAR story builder, question bank, and review state.

use crate::{card, App, ConfirmAction, Page, Palette};
use eframe::egui::{self, RichText};
use greenroom_core::db::Story;
use greenroom_core::mock_interview::{
    self, MockReport, QuestionTimer, ReportInput, MOCK_LENGTHS, TIMER_MAX_SECONDS,
    TIMER_MIN_SECONDS,
};
use greenroom_core::question_bank::{CATEGORIES, DIFFICULTIES, ROLE_GROUPS};
use greenroom_core::review::SessionReview;
use greenroom_core::star::{self, StarAnswers, StarFlow};
use serde_json::Value;

pub fn score_from_meta(meta: &str) -> Option<u8> {
    if meta.trim().is_empty() {
        return None;
    }
    let value: Value = serde_json::from_str(meta).ok()?;
    value
        .get("score")
        .and_then(|s| s.as_u64())
        .filter(|n| (1..=5).contains(n))
        .map(|n| n as u8)
}

pub fn reason_from_meta(meta: &str) -> String {
    if meta.trim().is_empty() {
        return String::new();
    }
    serde_json::from_str::<Value>(meta)
        .ok()
        .and_then(|v| v.get("reason").and_then(|r| r.as_str()).map(str::to_string))
        .unwrap_or_default()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MockPhase {
    #[default]
    Setup,
    Asking,
    Scoring,
    FollowUp,
    Report,
}

pub struct MockState {
    pub active: bool,
    pub session_id: Option<String>,
    pub questions: Vec<String>,
    pub index: usize,
    pub phase: MockPhase,
    pub answer_input: String,
    pub current_question: String,
    pub follow_up_used: bool,
    pub pending_answer: String,
    pub pending_kind: String,
    pub pending_message_id: Option<String>,
    pub scores: Vec<Option<u8>>,
    pub reasons: Vec<String>,
    pub report_inputs: Vec<ReportInput>,
    pub report: Option<MockReport>,
    pub timer: QuestionTimer,
    pub timer_alert: bool,
    pub loading: bool,
    pub error: Option<String>,
    pub attached_story: Option<String>,
    pub note: Option<String>,
}

impl Default for MockState {
    fn default() -> Self {
        Self {
            active: false,
            session_id: None,
            questions: Vec::new(),
            index: 0,
            phase: MockPhase::Setup,
            answer_input: String::new(),
            current_question: String::new(),
            follow_up_used: false,
            pending_answer: String::new(),
            pending_kind: String::new(),
            pending_message_id: None,
            scores: Vec::new(),
            reasons: Vec::new(),
            report_inputs: Vec::new(),
            report: None,
            timer: QuestionTimer::new(120),
            timer_alert: false,
            loading: false,
            error: None,
            attached_story: None,
            note: None,
        }
    }
}

pub struct StarState {
    pub flow: StarFlow,
    pub answers: StarAnswers,
    pub title: String,
    pub tags: String,
    pub draft: String,
    pub editing_id: Option<String>,
    pub loading: bool,
    pub note: Option<String>,
    pub stories: Vec<Story>,
    pub search: String,
    pub tag_filter: String,
    pub all_tags: Vec<String>,
}

impl Default for StarState {
    fn default() -> Self {
        Self {
            flow: StarFlow::new(),
            answers: StarAnswers::default(),
            title: String::new(),
            tags: String::new(),
            draft: String::new(),
            editing_id: None,
            loading: false,
            note: None,
            stories: Vec::new(),
            search: String::new(),
            tag_filter: String::new(),
            all_tags: Vec::new(),
        }
    }
}

pub struct QuestionBankState {
    pub search: String,
    pub category: String,
    pub role_group: String,
    pub difficulty: String,
    pub favorites_only: bool,
    pub new_text: String,
    pub new_category: String,
    pub new_role: String,
    pub new_difficulty: String,
    pub note: Option<String>,
}

impl Default for QuestionBankState {
    fn default() -> Self {
        Self {
            search: String::new(),
            category: String::new(),
            role_group: String::new(),
            difficulty: String::new(),
            favorites_only: false,
            new_text: String::new(),
            new_category: "behavioral".to_string(),
            new_role: "General".to_string(),
            new_difficulty: "medium".to_string(),
            note: None,
        }
    }
}

#[derive(Default)]
pub struct ReviewState {
    pub loading: bool,
    pub result: Option<SessionReview>,
    pub note: Option<String>,
}

impl App {
    // ---------- Mock interview ----------

    pub(crate) fn start_mock(&mut self, _ctx: &egui::Context) {
        let cfg = mock_interview::normalize_mock_config(self.mock_cfg.clone());
        self.mock_cfg = cfg.clone();
        let Some(db) = self.db.as_ref() else {
            self.mock.error = Some("The database is not open.".to_string());
            return;
        };
        let all = db.all_questions().unwrap_or_default();
        let selected =
            mock_interview::select_questions(&all, &cfg.category, &cfg.role_group, cfg.length);
        if selected.is_empty() {
            self.mock.error = Some("No questions were found for this filter.".to_string());
            return;
        }
        let questions: Vec<String> = selected.iter().map(|q| q.text.clone()).collect();
        let ids: Vec<String> = selected.iter().map(|q| q.id.clone()).collect();
        let title = format!("Mock: {} ({})", cfg.role, cfg.category);
        let Some(sid) = self.start_session("mock", &title) else {
            return;
        };
        if let Some(db) = self.db.as_ref() {
            for id in &ids {
                let _ = db.mark_question_used(id);
            }
        }
        let first = questions[0].clone();
        self.mock = MockState {
            active: true,
            session_id: Some(sid.clone()),
            questions,
            index: 0,
            phase: MockPhase::Asking,
            current_question: first.clone(),
            timer: QuestionTimer::new(cfg.timer_seconds),
            attached_story: self.mock.attached_story.clone(),
            ..Default::default()
        };
        self.mock.timer.start(cfg.timer_seconds);
        if let Some(db) = self.db.as_ref() {
            let _ = db.add_message(&sid, "assistant", &first, "{\"kind\":\"question\"}");
        }
        self.mock.note = Some(format!(
            "Mock started with {} question(s). Answer each question in your own words.",
            self.mock.questions.len()
        ));
    }

    pub(crate) fn start_mock_with_question(&mut self, ctx: &egui::Context, question: &str) {
        let question = question.trim().to_string();
        if question.is_empty() {
            return;
        }
        if self.machine.is_active() || self.machine.is_paused() {
            self.end_session();
        }
        let Some(sid) = self.start_session("mock", "Mock: practice question") else {
            return;
        };
        let cfg = mock_interview::normalize_mock_config(self.mock_cfg.clone());
        self.mock_cfg = cfg.clone();
        self.mock = MockState {
            active: true,
            session_id: Some(sid.clone()),
            questions: vec![question.clone()],
            index: 0,
            phase: MockPhase::Asking,
            current_question: question.clone(),
            timer: QuestionTimer::new(cfg.timer_seconds),
            attached_story: self.mock.attached_story.clone(),
            ..Default::default()
        };
        self.mock.timer.start(cfg.timer_seconds);
        if let Some(db) = self.db.as_ref() {
            let _ = db.add_message(&sid, "assistant", &question, "{\"kind\":\"question\"}");
        }
        self.page = Page::Mock;
        self.mock.note = Some("Practice session started from a weak question.".to_string());
        ctx.request_repaint();
    }

    fn attached_story_context(&self) -> Option<String> {
        let id = self.mock.attached_story.as_deref()?;
        let db = self.db.as_ref()?;
        let story = db.get_story(id).ok().flatten()?;
        Some(star::story_context(&story))
    }

    pub(crate) fn submit_mock_answer(&mut self, ctx: &egui::Context) {
        if self.mock.loading {
            return;
        }
        if !matches!(self.mock.phase, MockPhase::Asking | MockPhase::FollowUp) {
            return;
        }
        let answer = self.mock.answer_input.trim().to_string();
        if answer.is_empty() {
            return;
        }
        let kind = if self.mock.phase == MockPhase::FollowUp {
            "followup_answer"
        } else {
            "answer"
        };
        let question = self.mock.current_question.clone();
        let sid = self.mock.session_id.clone();
        let mut message_id = None;
        if let (Some(db), Some(sid)) = (self.db.as_ref(), sid.as_deref()) {
            let meta = format!("{{\"kind\":\"{kind}\"}}");
            if let Ok(msg) = db.add_message(sid, "user", &answer, &meta) {
                message_id = Some(msg.id);
            }
        }
        self.mock.pending_answer = answer.clone();
        self.mock.pending_kind = kind.to_string();
        self.mock.pending_message_id = message_id;
        self.mock.answer_input.clear();
        self.mock.loading = true;
        self.mock.phase = MockPhase::Scoring;
        self.mock.timer.pause();
        self.mock.timer_alert = false;
        let story = self.attached_story_context();
        let messages = mock_interview::build_scoring_prompt(
            &self.mock_cfg.role,
            &question,
            &answer,
            story.as_deref(),
            &self.config.answer_language,
        );
        self.spawn_complete(ctx, "mock_score", messages);
    }

    pub(crate) fn handle_mock_complete(
        &mut self,
        ctx: &egui::Context,
        tag: &str,
        result: Result<String, String>,
    ) {
        match tag {
            "mock_score" => {
                self.mock.loading = false;
                let (score, reason) = match result {
                    Ok(raw) => {
                        let parsed = mock_interview::parse_score_response(&raw);
                        (
                            parsed.score,
                            if parsed.reason.is_empty() {
                                parsed.raw
                            } else {
                                parsed.reason
                            },
                        )
                    }
                    Err(msg) => (None, format!("Not scored: {msg}")),
                };
                let kind = self.mock.pending_kind.clone();
                let question = self.mock.current_question.clone();
                let answer = self.mock.pending_answer.clone();
                if let (Some(db), Some(id)) =
                    (self.db.as_ref(), self.mock.pending_message_id.clone())
                {
                    let meta = serde_json::json!({
                        "kind": kind,
                        "score": score,
                        "reason": reason,
                    })
                    .to_string();
                    let _ = db.set_message_meta(&id, &meta);
                }
                self.mock.scores.push(score);
                self.mock.reasons.push(reason.clone());
                self.mock.report_inputs.push(ReportInput {
                    question,
                    answer: answer.clone(),
                    score,
                    reason,
                });
                if kind == "answer" && self.mock_cfg.follow_ups && !self.mock.follow_up_used {
                    self.mock.loading = true;
                    let story = self.attached_story_context();
                    let messages = mock_interview::build_follow_up_prompt(
                        &self.mock_cfg.role,
                        &self.mock_cfg.category,
                        &self.mock.current_question,
                        &answer,
                        story.as_deref(),
                        &self.config.answer_language,
                    );
                    self.spawn_complete(ctx, "mock_followup", messages);
                } else {
                    self.advance_mock_question(ctx);
                }
            }
            "mock_followup" => {
                self.mock.loading = false;
                let follow_up = match result {
                    Ok(raw) => mock_interview::sanitize_follow_up(&raw),
                    Err(_) => None,
                }
                .unwrap_or_else(|| {
                    mock_interview::fallback_follow_up(&self.mock_cfg.category, self.mock.index)
                });
                self.mock.follow_up_used = true;
                self.mock.current_question = follow_up.clone();
                self.mock.phase = MockPhase::FollowUp;
                self.mock.timer_alert = false;
                if self.mock_cfg.timer_enabled {
                    self.mock.timer.start(self.mock_cfg.timer_seconds);
                }
                if let (Some(db), Some(sid)) = (self.db.as_ref(), self.mock.session_id.clone()) {
                    let _ =
                        db.add_message(&sid, "assistant", &follow_up, "{\"kind\":\"follow_up\"}");
                }
            }
            "mock_report" => {
                self.mock.loading = false;
                let report = match result {
                    Ok(raw) => mock_interview::parse_report_response(&raw, &self.mock.scores),
                    Err(_) => mock_interview::local_report(&self.mock.scores),
                };
                let avg = mock_interview::average_score(&self.mock.scores);
                if let (Some(db), Some(sid)) = (self.db.as_ref(), self.mock.session_id.clone()) {
                    let _ = db.save_review(
                        &sid,
                        &report.summary,
                        &report.strengths,
                        &report.gaps,
                        &report.plan,
                        avg,
                    );
                    let _ = db.end_session(&sid);
                }
                let _ = self.machine.end();
                self.current_session = None;
                self.mock.active = false;
                self.mock.phase = MockPhase::Report;
                self.mock.report = Some(report);
                self.mock.timer.pause();
                self.refresh_history();
            }
            _ => {}
        }
    }

    fn advance_mock_question(&mut self, ctx: &egui::Context) {
        self.mock.index += 1;
        if self.mock.index >= self.mock.questions.len() {
            self.finish_mock_report(ctx);
            return;
        }
        let next = self.mock.questions[self.mock.index].clone();
        self.mock.current_question = next.clone();
        self.mock.phase = MockPhase::Asking;
        self.mock.follow_up_used = false;
        self.mock.answer_input.clear();
        self.mock.timer_alert = false;
        if self.mock_cfg.timer_enabled {
            self.mock.timer.start(self.mock_cfg.timer_seconds);
        }
        if let (Some(db), Some(sid)) = (self.db.as_ref(), self.mock.session_id.clone()) {
            let _ = db.add_message(&sid, "assistant", &next, "{\"kind\":\"question\"}");
        }
    }

    fn finish_mock_report(&mut self, ctx: &egui::Context) {
        self.mock.loading = true;
        self.mock.phase = MockPhase::Scoring;
        let messages = mock_interview::build_report_prompt(
            &self.mock_cfg.role,
            &self.mock_cfg.category,
            &self.mock.report_inputs,
            &self.config.answer_language,
        );
        self.spawn_complete(ctx, "mock_report", messages);
    }

    pub(crate) fn mock_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, p: &Palette) {
        ui.heading(RichText::new("Mock interview").color(p.text));
        ui.add_space(4.0);

        if self.mock.phase == MockPhase::Setup {
            card(ui, p, "Set up your mock interview", |ui| {
                ui.label(RichText::new("Role").color(p.muted));
                ui.add(
                    egui::TextEdit::singleline(&mut self.mock_cfg.role)
                        .desired_width(f32::INFINITY)
                        .hint_text("Software Engineer"),
                );
                ui.label(RichText::new("Role group").color(p.muted));
                egui::ComboBox::from_id_salt("mock_role_group")
                    .selected_text(self.mock_cfg.role_group.clone())
                    .show_ui(ui, |ui| {
                        for group in ROLE_GROUPS {
                            ui.selectable_value(
                                &mut self.mock_cfg.role_group,
                                group.to_string(),
                                group,
                            );
                        }
                    });
                ui.label(RichText::new("Interview type").color(p.muted));
                egui::ComboBox::from_id_salt("mock_category")
                    .selected_text(self.mock_cfg.category.clone())
                    .show_ui(ui, |ui| {
                        for cat in CATEGORIES {
                            ui.selectable_value(&mut self.mock_cfg.category, cat.to_string(), cat);
                        }
                    });
                ui.label(RichText::new("Length").color(p.muted));
                ui.horizontal(|ui| {
                    for len in MOCK_LENGTHS {
                        ui.selectable_value(
                            &mut self.mock_cfg.length,
                            len,
                            format!("{len} questions"),
                        );
                    }
                });
                ui.checkbox(&mut self.mock_cfg.timer_enabled, "Question timer");
                if self.mock_cfg.timer_enabled {
                    ui.add(
                        egui::Slider::new(
                            &mut self.mock_cfg.timer_seconds,
                            TIMER_MIN_SECONDS..=TIMER_MAX_SECONDS,
                        )
                        .text("Seconds per question"),
                    );
                }
                ui.checkbox(&mut self.mock_cfg.follow_ups, "Ask follow-up questions");
                ui.label(RichText::new("Attach a STAR story as context (optional)").color(p.muted));
                let stories = self.star.stories.clone();
                let selected_name = self
                    .mock
                    .attached_story
                    .as_ref()
                    .and_then(|id| stories.iter().find(|s| &s.id == id))
                    .map(|s| s.title.clone())
                    .unwrap_or_else(|| "None".to_string());
                egui::ComboBox::from_id_salt("mock_story_combo")
                    .selected_text(selected_name)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.mock.attached_story, None, "None");
                        for story in &stories {
                            ui.selectable_value(
                                &mut self.mock.attached_story,
                                Some(story.id.clone()),
                                &story.title,
                            );
                        }
                    });
                ui.add_space(4.0);
                if ui.button("Start mock interview").clicked() {
                    self.start_mock(ctx);
                }
                if let Some(err) = &self.mock.error {
                    ui.label(RichText::new(err).color(p.accent));
                }
            });
            return;
        }

        if self.mock.phase == MockPhase::Report {
            if let Some(report) = self.mock.report.clone() {
                card(ui, p, "End report", |ui| {
                    if let Some(avg) = mock_interview::average_score(&self.mock.scores) {
                        ui.label(
                            RichText::new(format!("Average score: {avg:.1} / 5"))
                                .strong()
                                .color(p.text),
                        );
                    }
                    ui.label(RichText::new("Summary").strong().color(p.text));
                    ui.label(RichText::new(&report.summary).color(p.text));
                    ui.label(RichText::new("Strengths").strong().color(p.text));
                    for s in &report.strengths {
                        ui.label(RichText::new(format!("• {s}")).color(p.text));
                    }
                    ui.label(RichText::new("Top 3 gaps").strong().color(p.text));
                    for g in &report.gaps {
                        ui.label(RichText::new(format!("• {g}")).color(p.text));
                    }
                    ui.label(RichText::new("3-step plan").strong().color(p.text));
                    for (i, step) in report.plan.iter().enumerate() {
                        ui.label(RichText::new(format!("{}. {step}", i + 1)).color(p.text));
                    }
                    if !report.parsed && !report.raw.is_empty() {
                        ui.label(RichText::new("Raw reply:").small().color(p.muted));
                        ui.label(RichText::new(&report.raw).color(p.text));
                    }
                    ui.add_space(4.0);
                    if ui.button("Start a new mock interview").clicked() {
                        self.mock = MockState {
                            attached_story: self.mock.attached_story.clone(),
                            ..Default::default()
                        };
                    }
                });
                ui.add_space(8.0);
                ui.label(
                    RichText::new("The report is saved with this session. Open History to export it or start a new session from a weak question.")
                        .small()
                        .color(p.muted),
                );
            }
            return;
        }

        // Active mock session
        let total = self.mock.questions.len();
        let current = (self.mock.index + 1).min(total);
        card(ui, p, &format!("Question {current} of {total}"), |ui| {
            ui.label(
                RichText::new(format!(
                    "{} · {} · {}",
                    self.mock_cfg.role,
                    self.mock_cfg.category,
                    self.machine.state().as_str()
                ))
                .small()
                .color(p.muted),
            );
            if self.mock_cfg.timer_enabled {
                let remaining = self.mock.timer.remaining_ms() / 1000;
                ui.label(RichText::new(format!("Time left: {remaining} s")).color(
                    if self.mock.timer_alert {
                        p.accent
                    } else {
                        p.muted
                    },
                ));
                if self.mock.timer_alert {
                    ui.label(
                        RichText::new("Time is up. Finish your answer or continue when ready.")
                            .color(p.accent),
                    );
                }
            }
            ui.horizontal_wrapped(|ui| {
                if self.machine.is_active() && ui.button("Pause").clicked() {
                    self.pause_session();
                    self.mock.timer.pause();
                }
                if self.machine.is_paused() && ui.button("Resume").clicked() {
                    self.resume_session();
                    if self.mock_cfg.timer_enabled {
                        self.mock.timer.resume();
                    }
                }
                if ui.button("End session").clicked() {
                    self.end_session();
                    self.mock = MockState {
                        attached_story: self.mock.attached_story.clone(),
                        ..Default::default()
                    };
                }
            });
            if let Some(note) = &self.mock.note {
                ui.label(RichText::new(note).small().color(p.muted));
            }
        });
        ui.add_space(8.0);

        card(ui, p, "Question", |ui| {
            ui.label(RichText::new(&self.mock.current_question).color(p.text));
            if self.mock.phase == MockPhase::FollowUp {
                ui.label(RichText::new("Follow-up question").small().color(p.accent));
            }
        });
        ui.add_space(8.0);

        if self.mock.phase == MockPhase::Scoring {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(RichText::new("Scoring your answer...").color(p.muted));
            });
            return;
        }

        card(ui, p, "Your answer", |ui| {
            ui.add(
                egui::TextEdit::multiline(&mut self.mock.answer_input)
                    .desired_rows(5)
                    .desired_width(f32::INFINITY)
                    .hint_text("Type your answer here. Use the STAR steps if it helps."),
            );
            ui.horizontal_wrapped(|ui| {
                let can_submit = !self.mock.loading && !self.mock.answer_input.trim().is_empty();
                if ui
                    .add_enabled(can_submit, egui::Button::new("Submit answer"))
                    .clicked()
                {
                    self.submit_mock_answer(ctx);
                }
                ui.label(
                    RichText::new(format!(
                        "Shortcut {} ends and submits the answer.",
                        self.config.hotkeys.end_answer
                    ))
                    .small()
                    .color(p.muted),
                );
            });
        });

        if !self.mock.scores.is_empty() {
            ui.add_space(8.0);
            card(ui, p, "Scores so far", |ui| {
                for (i, score) in self.mock.scores.iter().enumerate() {
                    let text = match score {
                        Some(s) => format!("Answer {}: {s}/5", i + 1),
                        None => format!("Answer {}: not scored", i + 1),
                    };
                    ui.label(RichText::new(text).color(p.text));
                    if let Some(reason) = self.mock.reasons.get(i) {
                        if !reason.is_empty() {
                            ui.label(RichText::new(reason).small().color(p.muted));
                        }
                    }
                }
            });
        }
    }

    // ---------- STAR builder and story library ----------

    pub(crate) fn star_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, p: &Palette) {
        ui.heading(RichText::new("STAR stories").color(p.text));
        ui.add_space(2.0);
        ui.label(
            RichText::new("Build a story one step at a time: Situation, Task, Action, Result. The final draft is 120 to 200 words in your answer language.")
                .small()
                .color(p.muted),
        );
        ui.add_space(6.0);

        card(ui, p, "Story builder", |ui| {
            let step = self.star.flow.step();
            ui.label(
                RichText::new(format!(
                    "Step {} of 4: {}",
                    self.star.flow.position(),
                    step.label()
                ))
                .strong()
                .color(p.accent),
            );
            ui.label(RichText::new(step.prompt()).small().color(p.muted));
            ui.label(RichText::new("Topic or interview question").color(p.muted));
            ui.add(
                egui::TextEdit::singleline(&mut self.star.answers.topic)
                    .desired_width(f32::INFINITY)
                    .hint_text("Tell me about a time you solved a hard problem."),
            );
            ui.label(RichText::new(step.label()).color(p.muted));
            ui.add(
                egui::TextEdit::multiline(self.star.answers.get_mut(step))
                    .desired_rows(4)
                    .desired_width(f32::INFINITY),
            );
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(!self.star.flow.is_last(), egui::Button::new("Next"))
                    .clicked()
                {
                    self.star.flow.next();
                }
                if ui.button("Back").clicked() {
                    self.star.flow.back();
                }
                if ui.button("Reset").clicked() {
                    self.star.flow.reset();
                    self.star.answers = StarAnswers::default();
                    self.star.title.clear();
                    self.star.tags.clear();
                    self.star.draft.clear();
                    self.star.editing_id = None;
                    self.star.note = None;
                }
            });
            if self.star.flow.is_last() {
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    let can_generate = self.star.answers.is_complete() && !self.star.loading;
                    if ui
                        .add_enabled(can_generate, egui::Button::new("Generate draft"))
                        .clicked()
                    {
                        self.star.loading = true;
                        self.star.note = None;
                        let messages = star::build_story_prompt(
                            &self.star.answers,
                            &self.config.answer_language,
                        );
                        self.spawn_complete(ctx, "star_draft", messages);
                    }
                    if self.star.loading {
                        ui.spinner();
                        ui.label(RichText::new("Writing the draft...").color(p.muted));
                    }
                    if !self.star.answers.is_complete() {
                        ui.label(
                            RichText::new("Fill in all four steps first.")
                                .small()
                                .color(p.muted),
                        );
                    }
                });
            }
            ui.add_space(4.0);
            ui.label(RichText::new("Final draft (edit before you save)").color(p.muted));
            ui.add(
                egui::TextEdit::multiline(&mut self.star.draft)
                    .desired_rows(6)
                    .desired_width(f32::INFINITY)
                    .hint_text("The draft appears here. You can edit it."),
            );
            let words = self.star.draft.split_whitespace().count();
            ui.label(
                RichText::new(format!("{words} words (target 120 to 200)"))
                    .small()
                    .color(p.muted),
            );
            ui.label(RichText::new("Title").color(p.muted));
            ui.add(
                egui::TextEdit::singleline(&mut self.star.title)
                    .desired_width(f32::INFINITY)
                    .hint_text("Release conflict story"),
            );
            ui.label(RichText::new("Tags (comma separated)").color(p.muted));
            ui.add(
                egui::TextEdit::singleline(&mut self.star.tags)
                    .desired_width(f32::INFINITY)
                    .hint_text("conflict, teamwork, deadline"),
            );
            ui.horizontal_wrapped(|ui| {
                let can_save = !self.star.draft.trim().is_empty();
                if ui
                    .add_enabled(can_save, egui::Button::new("Save story"))
                    .clicked()
                {
                    let tags = star::parse_tags(&self.star.tags);
                    let title = self.star.title.clone();
                    let answers = self.star.answers.clone();
                    let draft = self.star.draft.clone();
                    let editing = self.star.editing_id.clone();
                    if let Some(db) = self.db.as_ref() {
                        match db.save_story(
                            editing.as_deref(),
                            &title,
                            &tags,
                            &answers.situation,
                            &answers.task,
                            &answers.action,
                            &answers.result,
                            &draft,
                        ) {
                            Ok(story) => {
                                self.star.editing_id = Some(story.id);
                                self.star.note = Some("Story saved.".to_string());
                                self.refresh_stories();
                            }
                            Err(err) => {
                                self.star.note = Some(format!("Could not save the story: {err}"))
                            }
                        }
                    }
                }
                if ui.button("New story").clicked() {
                    self.star.flow.reset();
                    self.star.answers = StarAnswers::default();
                    self.star.title.clear();
                    self.star.tags.clear();
                    self.star.draft.clear();
                    self.star.editing_id = None;
                    self.star.note = None;
                }
            });
            if let Some(note) = &self.star.note {
                ui.label(RichText::new(note).small().color(p.muted));
            }
        });
        ui.add_space(8.0);

        card(ui, p, "Story library", |ui| {
            ui.horizontal_wrapped(|ui| {
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.star.search)
                        .desired_width(200.0)
                        .hint_text("Search stories"),
                );
                if resp.changed() {
                    self.refresh_stories();
                }
                let selected_tag = if self.star.tag_filter.is_empty() {
                    "All tags".to_string()
                } else {
                    self.star.tag_filter.clone()
                };
                let mut changed = false;
                egui::ComboBox::from_id_salt("story_tag_filter")
                    .selected_text(selected_tag)
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_label(self.star.tag_filter.is_empty(), "All tags")
                            .clicked()
                        {
                            self.star.tag_filter.clear();
                            changed = true;
                        }
                        for tag in self.star.all_tags.clone() {
                            if ui
                                .selectable_label(self.star.tag_filter == tag, &tag)
                                .clicked()
                            {
                                self.star.tag_filter = tag;
                                changed = true;
                            }
                        }
                    });
                if changed {
                    self.refresh_stories();
                }
            });
            let stories = self.star.stories.clone();
            if stories.is_empty() {
                ui.label(RichText::new("No stories yet.").color(p.muted));
            }
            for story in &stories {
                ui.separator();
                ui.label(RichText::new(&story.title).strong().color(p.text));
                if !story.tags.is_empty() {
                    ui.label(
                        RichText::new(format!("Tags: {}", story.tags.join(", ")))
                            .small()
                            .color(p.muted),
                    );
                }
                let preview: String = story.draft.chars().take(180).collect();
                if !preview.is_empty() {
                    ui.label(RichText::new(preview).small().color(p.muted));
                }
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Edit").clicked() {
                        self.star.answers = StarAnswers {
                            topic: String::new(),
                            situation: story.situation.clone(),
                            task: story.task.clone(),
                            action: story.action.clone(),
                            result: story.result.clone(),
                        };
                        self.star.title = story.title.clone();
                        self.star.tags = star::join_tags(&story.tags);
                        self.star.draft = story.draft.clone();
                        self.star.editing_id = Some(story.id.clone());
                        self.star.flow.reset();
                        self.star.note = Some("Editing a saved story.".to_string());
                    }
                    if ui.button("Use in mock").clicked() {
                        self.mock.attached_story = Some(story.id.clone());
                        self.star.note = Some(format!(
                            "'{}' is attached to the next mock answer.",
                            story.title
                        ));
                    }
                    if ui.button("Delete").clicked() {
                        self.confirm = Some(ConfirmAction::DeleteStory(story.id.clone()));
                    }
                });
            }
        });
    }

    // ---------- Question bank ----------

    pub(crate) fn questions_page(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.heading(RichText::new("Question bank").color(p.text));
        ui.add_space(4.0);

        card(ui, p, "Add a custom question", |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.qb.new_text)
                    .desired_width(f32::INFINITY)
                    .hint_text("Type your own interview question"),
            );
            ui.horizontal_wrapped(|ui| {
                egui::ComboBox::from_id_salt("qb_new_cat")
                    .selected_text(self.qb.new_category.clone())
                    .show_ui(ui, |ui| {
                        for cat in CATEGORIES {
                            ui.selectable_value(&mut self.qb.new_category, cat.to_string(), cat);
                        }
                    });
                egui::ComboBox::from_id_salt("qb_new_role")
                    .selected_text(self.qb.new_role.clone())
                    .show_ui(ui, |ui| {
                        for group in ROLE_GROUPS {
                            ui.selectable_value(&mut self.qb.new_role, group.to_string(), group);
                        }
                    });
                egui::ComboBox::from_id_salt("qb_new_diff")
                    .selected_text(self.qb.new_difficulty.clone())
                    .show_ui(ui, |ui| {
                        for diff in DIFFICULTIES {
                            ui.selectable_value(
                                &mut self.qb.new_difficulty,
                                diff.to_string(),
                                diff,
                            );
                        }
                    });
                if ui.button("Add question").clicked() {
                    if let Some(db) = self.db.as_ref() {
                        match db.add_custom_question(
                            &self.qb.new_text,
                            &self.qb.new_category,
                            &self.qb.new_role,
                            &self.qb.new_difficulty,
                        ) {
                            Ok(_) => {
                                self.qb.new_text.clear();
                                self.qb.note = Some("Custom question added.".to_string());
                            }
                            Err(err) => {
                                self.qb.note = Some(format!("Could not add the question: {err}"))
                            }
                        }
                    }
                }
            });
            if let Some(note) = &self.qb.note {
                ui.label(RichText::new(note).small().color(p.muted));
            }
        });
        ui.add_space(8.0);

        card(ui, p, "Search and filter", |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.qb.search)
                    .desired_width(f32::INFINITY)
                    .hint_text("Search questions"),
            );
            ui.horizontal_wrapped(|ui| {
                let cat_label = if self.qb.category.is_empty() {
                    "All types".to_string()
                } else {
                    self.qb.category.clone()
                };
                egui::ComboBox::from_id_salt("qb_cat")
                    .selected_text(cat_label)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.qb.category, String::new(), "All types");
                        for cat in CATEGORIES {
                            ui.selectable_value(&mut self.qb.category, cat.to_string(), cat);
                        }
                    });
                let role_label = if self.qb.role_group.is_empty() {
                    "All roles".to_string()
                } else {
                    self.qb.role_group.clone()
                };
                egui::ComboBox::from_id_salt("qb_role")
                    .selected_text(role_label)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.qb.role_group, String::new(), "All roles");
                        for group in ROLE_GROUPS {
                            ui.selectable_value(&mut self.qb.role_group, group.to_string(), group);
                        }
                    });
                let diff_label = if self.qb.difficulty.is_empty() {
                    "All levels".to_string()
                } else {
                    self.qb.difficulty.clone()
                };
                egui::ComboBox::from_id_salt("qb_diff")
                    .selected_text(diff_label)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.qb.difficulty, String::new(), "All levels");
                        for diff in DIFFICULTIES {
                            ui.selectable_value(&mut self.qb.difficulty, diff.to_string(), diff);
                        }
                    });
                ui.checkbox(&mut self.qb.favorites_only, "Favorites only");
            });
        });
        ui.add_space(8.0);

        let filter = greenroom_core::question_bank::QuestionFilter {
            search: self.qb.search.clone(),
            category: if self.qb.category.is_empty() {
                None
            } else {
                Some(self.qb.category.clone())
            },
            role_group: if self.qb.role_group.is_empty() {
                None
            } else {
                Some(self.qb.role_group.clone())
            },
            difficulty: if self.qb.difficulty.is_empty() {
                None
            } else {
                Some(self.qb.difficulty.clone())
            },
            favorites_only: self.qb.favorites_only,
        };
        let questions = self
            .db
            .as_ref()
            .and_then(|db| db.list_questions(&filter).ok())
            .unwrap_or_default();
        ui.label(
            RichText::new(format!("{} question(s)", questions.len()))
                .small()
                .color(p.muted),
        );
        let mut toggle_fav: Option<String> = None;
        let mut mark_used: Option<String> = None;
        let mut practice: Option<String> = None;
        for q in questions.iter().take(200) {
            card(ui, p, &q.text, |ui| {
                ui.label(
                    RichText::new(format!(
                        "{} · {} · {} · used {} time(s){}",
                        q.category,
                        q.role_group,
                        q.difficulty,
                        q.used_count,
                        if q.custom { " · custom" } else { "" }
                    ))
                    .small()
                    .color(p.muted),
                );
                ui.horizontal_wrapped(|ui| {
                    let fav_label = if q.favorite {
                        "Remove favorite"
                    } else {
                        "Favorite"
                    };
                    if ui.button(fav_label).clicked() {
                        toggle_fav = Some(q.id.clone());
                    }
                    if ui.button("Mark used").clicked() {
                        mark_used = Some(q.id.clone());
                    }
                    if ui.button("Practice this question").clicked() {
                        practice = Some(q.text.clone());
                    }
                });
            });
            ui.add_space(4.0);
        }
        if let Some(id) = toggle_fav {
            if let Some(db) = self.db.as_ref() {
                let _ = db.toggle_favorite(&id);
            }
        }
        if let Some(id) = mark_used {
            if let Some(db) = self.db.as_ref() {
                let _ = db.mark_question_used(&id);
            }
        }
        if let Some(text) = practice {
            self.start_mock_with_question(ui.ctx(), &text);
        }
    }
}
