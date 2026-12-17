//! Prep (resume and job description), coding coach, and answer library.

use crate::{card, App, ConfirmAction, Page, Palette};
use eframe::egui::{self, RichText};
use greenroom_core::coding::{self, CodeReview};
use greenroom_core::db::Answer;
use greenroom_core::prep::{self, TailoredPrep, MAX_DOC_CHARS};
use greenroom_core::star;

#[derive(Default)]
pub struct PrepState {
    pub resume: String,
    pub jd: String,
    pub role: String,
    pub loaded: bool,
    pub loading: bool,
    pub result: Option<TailoredPrep>,
    pub note: Option<String>,
    pub doc_note: Option<String>,
}

pub struct CodingState {
    pub language: String,
    pub problem: String,
    pub level: u8,
    pub hint: Option<String>,
    pub hint_loading: bool,
    pub code: String,
    pub review: Option<CodeReview>,
    pub review_loading: bool,
    pub note: Option<String>,
    pub hint_note: Option<String>,
}

impl Default for CodingState {
    fn default() -> Self {
        Self {
            language: "Python".to_string(),
            problem: String::new(),
            level: 2,
            hint: None,
            hint_loading: false,
            code: String::new(),
            review: None,
            review_loading: false,
            note: None,
            hint_note: None,
        }
    }
}

#[derive(Default)]
pub struct AnswersState {
    pub search: String,
    pub favorites_only: bool,
    pub new_text: String,
    pub new_tags: String,
    pub note: Option<String>,
    pub list: Vec<Answer>,
}

impl App {
    pub(crate) fn handle_prep_complete(
        &mut self,
        _ctx: &egui::Context,
        tag: &str,
        result: Result<String, String>,
    ) {
        match tag {
            "prep" => {
                self.prep.loading = false;
                match result {
                    Ok(raw) => {
                        let parsed = prep::parse_tailored_response(&raw);
                        if parsed.parsed {
                            self.prep.note = Some("Tailored prep is ready.".to_string());
                        } else {
                            self.prep.note = Some(
                                "The reply did not use the expected headings. The raw text is shown."
                                    .to_string(),
                            );
                        }
                        self.prep.result = Some(parsed);
                    }
                    Err(msg) => self.prep.note = Some(format!("Tailored prep failed: {msg}")),
                }
            }
            "coding_hint" => {
                self.coding.hint_loading = false;
                match result {
                    Ok(raw) => {
                        self.coding.hint = Some(raw.trim().to_string());
                        self.coding.hint_note = None;
                    }
                    Err(msg) => self.coding.hint_note = Some(format!("Hint failed: {msg}")),
                }
            }
            "coding_review" => {
                self.coding.review_loading = false;
                match result {
                    Ok(raw) => {
                        self.coding.review = Some(coding::parse_code_review(&raw));
                        self.coding.note = None;
                    }
                    Err(msg) => self.coding.note = Some(format!("Code review failed: {msg}")),
                }
            }
            "star_draft" => {
                self.star.loading = false;
                match result {
                    Ok(raw) if !raw.trim().is_empty() => {
                        self.star.draft = raw.trim().to_string();
                        self.star.note = Some("Draft ready. Edit it before you save.".to_string());
                    }
                    _ => {
                        self.star.draft = star::fallback_draft(&self.star.answers);
                        self.star.note = Some(
                            "The model was not available. A local draft was made from your steps. Edit it before you save."
                                .to_string(),
                        );
                    }
                }
            }
            _ => {}
        }
    }

    pub(crate) fn prep_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, p: &Palette) {
        ui.heading(RichText::new("Prep").color(p.text));
        ui.add_space(2.0);
        ui.label(
            RichText::new("Paste your resume and the job description. They are saved locally in the app folder and can be cleared separately. Text is capped at 50,000 characters.")
                .small()
                .color(p.muted),
        );
        if let Some(note) = &self.prep.doc_note {
            ui.label(RichText::new(note).small().color(p.muted));
        }
        ui.add_space(6.0);

        let resume_chars = self.prep.resume.chars().count();
        card(ui, p, "Resume", |ui| {
            ui.add(
                egui::TextEdit::multiline(&mut self.prep.resume)
                    .desired_rows(6)
                    .desired_width(f32::INFINITY)
                    .hint_text("Paste your resume text here"),
            );
            ui.label(
                RichText::new(format!("{resume_chars} / {MAX_DOC_CHARS} characters"))
                    .small()
                    .color(if resume_chars > MAX_DOC_CHARS {
                        p.accent
                    } else {
                        p.muted
                    }),
            );
            if resume_chars > MAX_DOC_CHARS {
                ui.label(
                    RichText::new("The text is longer than 50,000 characters. It will be cut to 50,000 when saved or sent.")
                        .small()
                        .color(p.accent),
                );
            }
            ui.horizontal_wrapped(|ui| {
                if ui.button("Save resume").clicked() {
                    if let Some(db) = self.db.as_ref() {
                        match db.save_prep_document("resume", &self.prep.resume) {
                            Ok(doc) => {
                                self.prep.resume = doc.body;
                                self.prep.doc_note = Some("Resume saved locally.".to_string());
                            }
                            Err(err) => {
                                self.prep.doc_note =
                                    Some(format!("Could not save the resume: {err}"))
                            }
                        }
                    }
                }
                if ui.button("Clear resume").clicked() {
                    self.confirm = Some(ConfirmAction::ClearPrep("resume".to_string()));
                }
            });
        });
        ui.add_space(8.0);

        let jd_chars = self.prep.jd.chars().count();
        card(ui, p, "Job description", |ui| {
            ui.add(
                egui::TextEdit::multiline(&mut self.prep.jd)
                    .desired_rows(6)
                    .desired_width(f32::INFINITY)
                    .hint_text("Paste the job description here"),
            );
            ui.label(
                RichText::new(format!("{jd_chars} / {MAX_DOC_CHARS} characters"))
                    .small()
                    .color(if jd_chars > MAX_DOC_CHARS {
                        p.accent
                    } else {
                        p.muted
                    }),
            );
            if jd_chars > MAX_DOC_CHARS {
                ui.label(
                    RichText::new("The text is longer than 50,000 characters. It will be cut to 50,000 when saved or sent.")
                        .small()
                        .color(p.accent),
                );
            }
            ui.horizontal_wrapped(|ui| {
                if ui.button("Save job description").clicked() {
                    if let Some(db) = self.db.as_ref() {
                        match db.save_prep_document("job_description", &self.prep.jd) {
                            Ok(doc) => {
                                self.prep.jd = doc.body;
                                self.prep.doc_note =
                                    Some("Job description saved locally.".to_string());
                            }
                            Err(err) => {
                                self.prep.doc_note =
                                    Some(format!("Could not save the job description: {err}"))
                            }
                        }
                    }
                }
                if ui.button("Clear job description").clicked() {
                    self.confirm = Some(ConfirmAction::ClearPrep("job_description".to_string()));
                }
            });
        });
        ui.add_space(8.0);

        card(ui, p, "Tailored prep", |ui| {
            ui.label(RichText::new("Role (optional)").color(p.muted));
            ui.add(
                egui::TextEdit::singleline(&mut self.prep.role)
                    .desired_width(f32::INFINITY)
                    .hint_text("Backend Engineer"),
            );
            let preview = prep::preview_text(&self.prep.resume, &self.prep.jd);
            ui.label(
                RichText::new("The resume and job description are sent only when you click Generate. This is the exact text that will be sent:")
                    .small()
                    .color(p.muted),
            );
            egui::CollapsingHeader::new("Show text to send")
                .default_open(false)
                .show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .max_height(180.0)
                        .show(ui, |ui| {
                            ui.add(
                                egui::TextEdit::multiline(&mut preview.clone())
                                    .desired_width(f32::INFINITY)
                                    .desired_rows(8)
                                    .interactive(false),
                            );
                        });
                });
            ui.horizontal_wrapped(|ui| {
                let has_text =
                    !self.prep.resume.trim().is_empty() || !self.prep.jd.trim().is_empty();
                let can_generate = has_text && !self.prep.loading;
                if ui
                    .add_enabled(can_generate, egui::Button::new("Generate tailored prep"))
                    .clicked()
                {
                    if let Some(db) = self.db.as_ref() {
                        let _ = db.save_prep_document("resume", &self.prep.resume);
                        let _ = db.save_prep_document("job_description", &self.prep.jd);
                    }
                    self.prep.loading = true;
                    self.prep.note = None;
                    self.prep.result = None;
                    let messages = prep::build_tailored_prompt(
                        &self.prep.resume,
                        &self.prep.jd,
                        &self.prep.role,
                        &self.config.answer_language,
                    );
                    self.spawn_complete(ctx, "prep", messages);
                }
                if self.prep.loading {
                    ui.spinner();
                    ui.label(
                        RichText::new("Writing questions and talking points...").color(p.muted),
                    );
                }
            });
            if let Some(note) = &self.prep.note {
                ui.label(RichText::new(note).small().color(p.muted));
            }
            if let Some(result) = self.prep.result.clone() {
                ui.add_space(4.0);
                if result.parsed {
                    ui.label(RichText::new("Likely questions").strong().color(p.text));
                    for (i, q) in result.questions.iter().enumerate() {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(format!("{}. {q}", i + 1)).color(p.text));
                            if ui.button("Practice").clicked() {
                                self.start_mock_with_question(ctx, q);
                            }
                        });
                    }
                    ui.label(RichText::new("Talking points").strong().color(p.text));
                    for (i, point) in result.talking_points.iter().enumerate() {
                        ui.label(RichText::new(format!("{}. {point}", i + 1)).color(p.text));
                    }
                } else {
                    ui.label(RichText::new("Raw reply").strong().color(p.text));
                    ui.label(RichText::new(&result.raw).color(p.text));
                }
            }
        });
    }

    pub(crate) fn coding_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, p: &Palette) {
        ui.heading(RichText::new("Coding coach").color(p.text));
        ui.add_space(4.0);

        card(ui, p, "Language and problem", |ui| {
            ui.label(RichText::new("Programming language").color(p.muted));
            ui.add(
                egui::TextEdit::singleline(&mut self.coding.language)
                    .desired_width(220.0)
                    .hint_text("Python"),
            );
            ui.label(RichText::new("Problem").color(p.muted));
            ui.add(
                egui::TextEdit::multiline(&mut self.coding.problem)
                    .desired_rows(4)
                    .desired_width(f32::INFINITY)
                    .hint_text("Paste or type the coding problem"),
            );
            ui.label(RichText::new("Hint level").color(p.muted));
            ui.horizontal_wrapped(|ui| {
                for level in coding::HINT_LEVELS {
                    ui.selectable_value(
                        &mut self.coding.level,
                        level,
                        coding::hint_level_label(level),
                    );
                }
            });
            ui.label(
                RichText::new(format!(
                    "Level {} rule: {}",
                    self.coding.level,
                    coding::hint_level_rule(self.coding.level)
                ))
                .small()
                .color(p.muted),
            );
            ui.horizontal_wrapped(|ui| {
                let can_ask = !self.coding.problem.trim().is_empty() && !self.coding.hint_loading;
                if ui
                    .add_enabled(can_ask, egui::Button::new("Get hint"))
                    .clicked()
                {
                    self.coding.hint_loading = true;
                    self.coding.hint_note = None;
                    self.coding.hint = None;
                    let messages = coding::build_hint_prompt(
                        &self.coding.language,
                        self.coding.level,
                        &self.coding.problem,
                        &self.config.answer_language,
                    );
                    self.spawn_complete(ctx, "coding_hint", messages);
                }
                if self.coding.hint_loading {
                    ui.spinner();
                    ui.label(RichText::new("Thinking...").color(p.muted));
                }
            });
            if let Some(note) = &self.coding.hint_note {
                ui.label(RichText::new(note).small().color(p.muted));
            }
            if let Some(hint) = &self.coding.hint {
                ui.add_space(4.0);
                ui.label(RichText::new("Hint").strong().color(p.text));
                ui.label(RichText::new(hint).color(p.text));
            }
        });
        ui.add_space(8.0);

        card(ui, p, "Code review", |ui| {
            ui.label(RichText::new("Your code").color(p.muted));
            ui.add(
                egui::TextEdit::multiline(&mut self.coding.code)
                    .desired_rows(6)
                    .desired_width(f32::INFINITY)
                    .hint_text("Paste your solution here"),
            );
            ui.horizontal_wrapped(|ui| {
                let can_review = !self.coding.code.trim().is_empty() && !self.coding.review_loading;
                if ui
                    .add_enabled(can_review, egui::Button::new("Review code"))
                    .clicked()
                {
                    self.coding.review_loading = true;
                    self.coding.note = None;
                    self.coding.review = None;
                    let messages = coding::build_code_review_prompt(
                        &self.coding.language,
                        &self.coding.code,
                        &self.config.answer_language,
                    );
                    self.spawn_complete(ctx, "coding_review", messages);
                }
                if self.coding.review_loading {
                    ui.spinner();
                    ui.label(RichText::new("Reviewing...").color(p.muted));
                }
            });
            if let Some(note) = &self.coding.note {
                ui.label(RichText::new(note).small().color(p.muted));
            }
            if let Some(review) = self.coding.review.clone() {
                ui.add_space(4.0);
                ui.label(
                    RichText::new("Draft - verify this review before you trust it.")
                        .strong()
                        .color(p.accent),
                );
                if review.parsed {
                    ui.label(RichText::new("Correctness").strong().color(p.text));
                    if review.correctness.is_empty() {
                        ui.label(
                            RichText::new("No correctness issues were listed.").color(p.muted),
                        );
                    }
                    for item in &review.correctness {
                        ui.label(RichText::new(format!("• {item}")).color(p.text));
                    }
                    ui.label(
                        RichText::new(format!("Time complexity: {}", review.time_complexity))
                            .color(p.text),
                    );
                    ui.label(
                        RichText::new(format!("Space complexity: {}", review.space_complexity))
                            .color(p.text),
                    );
                    ui.label(RichText::new("Edge cases").strong().color(p.text));
                    for item in &review.edge_cases {
                        ui.label(RichText::new(format!("• {item}")).color(p.text));
                    }
                    ui.label(RichText::new("One improvement").strong().color(p.text));
                    ui.label(RichText::new(&review.improvement).color(p.text));
                } else {
                    ui.label(RichText::new("Raw reply").strong().color(p.text));
                    ui.label(RichText::new(&review.raw).color(p.text));
                }
            }
        });
    }

    pub(crate) fn answers_page(&mut self, ui: &mut egui::Ui, _ctx: &egui::Context, p: &Palette) {
        ui.heading(RichText::new("Answer library").color(p.text));
        ui.add_space(2.0);
        ui.label(
            RichText::new("Save strong answers, tag them, and insert a snippet into the Coach prompt box without sending it.")
                .small()
                .color(p.muted),
        );
        ui.add_space(6.0);

        card(ui, p, "Save an answer", |ui| {
            ui.add(
                egui::TextEdit::multiline(&mut self.answers.new_text)
                    .desired_rows(3)
                    .desired_width(f32::INFINITY)
                    .hint_text("Paste or type the answer you want to keep"),
            );
            ui.add(
                egui::TextEdit::singleline(&mut self.answers.new_tags)
                    .desired_width(f32::INFINITY)
                    .hint_text("Tags (comma separated): conflict, teamwork"),
            );
            if ui.button("Save answer").clicked() {
                let tags = star::parse_tags(&self.answers.new_tags);
                if let Some(db) = self.db.as_ref() {
                    match db.save_answer(&self.answers.new_text, &tags, false, None) {
                        Ok(_) => {
                            self.answers.new_text.clear();
                            self.answers.new_tags.clear();
                            self.answers.note = Some("Answer saved.".to_string());
                            self.refresh_answers();
                        }
                        Err(err) => {
                            self.answers.note = Some(format!("Could not save the answer: {err}"))
                        }
                    }
                }
            }
            if let Some(note) = &self.answers.note {
                ui.label(RichText::new(note).small().color(p.muted));
            }
        });
        ui.add_space(8.0);

        card(ui, p, "Search", |ui| {
            ui.horizontal_wrapped(|ui| {
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.answers.search)
                        .desired_width(240.0)
                        .hint_text("Search answers and tags"),
                );
                if resp.changed() {
                    self.refresh_answers();
                }
                let resp = ui.checkbox(&mut self.answers.favorites_only, "Favorites only");
                if resp.changed() {
                    self.refresh_answers();
                }
            });
        });
        ui.add_space(8.0);

        let answers = self.answers.list.clone();
        if answers.is_empty() {
            ui.label(RichText::new("No saved answers yet.").color(p.muted));
        }
        let mut toggle_fav: Option<String> = None;
        let mut delete: Option<String> = None;
        let mut insert: Option<String> = None;
        for answer in &answers {
            card(ui, p, "Saved answer", |ui| {
                ui.label(RichText::new(&answer.text).color(p.text));
                if !answer.tags.is_empty() {
                    ui.label(
                        RichText::new(format!("Tags: {}", answer.tags.join(", ")))
                            .small()
                            .color(p.muted),
                    );
                }
                ui.horizontal_wrapped(|ui| {
                    let fav_label = if answer.favorite {
                        "Remove favorite"
                    } else {
                        "Favorite"
                    };
                    if ui.button(fav_label).clicked() {
                        toggle_fav = Some(answer.id.clone());
                    }
                    if ui.button("Insert into prompt").clicked() {
                        insert = Some(answer.text.clone());
                    }
                    if ui.button("Delete").clicked() {
                        delete = Some(answer.id.clone());
                    }
                });
            });
            ui.add_space(4.0);
        }
        if let Some(id) = toggle_fav {
            if let Some(db) = self.db.as_ref() {
                let _ = db.toggle_answer_favorite(&id);
            }
            self.refresh_answers();
        }
        if let Some(id) = delete {
            self.confirm = Some(ConfirmAction::DeleteAnswer(id));
        }
        if let Some(text) = insert {
            if !self.coach_input.trim().is_empty() {
                self.coach_input.push('\n');
            }
            self.coach_input.push_str(&text);
            self.coach_note =
                Some("Snippet inserted into the Coach prompt box. It was not sent.".to_string());
            self.page = Page::Coach;
        }
    }
}
