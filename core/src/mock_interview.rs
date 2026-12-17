//! Mock interview engine: question selection, scoring prompt and parser,
//! follow-up helpers, report prompt and parser, and the question timer.

use crate::db::Question;
use crate::gateway::ChatMessage;
use crate::question_bank::CATEGORIES;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const MOCK_LENGTHS: [usize; 3] = [3, 5, 10];
pub const TIMER_MIN_SECONDS: u32 = 30;
pub const TIMER_MAX_SECONDS: u32 = 300;

#[derive(Debug, Clone, PartialEq)]
pub struct MockConfig {
    /// Role name shown in prompts (e.g. "Software Engineer").
    pub role: String,
    /// One of `ROLE_GROUPS`.
    pub role_group: String,
    /// behavioral, technical, or situational.
    pub category: String,
    /// 3, 5, or 10.
    pub length: usize,
    pub timer_enabled: bool,
    pub timer_seconds: u32,
    pub follow_ups: bool,
}

impl Default for MockConfig {
    fn default() -> Self {
        Self {
            role: "Software Engineer".to_string(),
            role_group: "Software Engineering".to_string(),
            category: "behavioral".to_string(),
            length: 3,
            timer_enabled: false,
            timer_seconds: 120,
            follow_ups: true,
        }
    }
}

pub fn normalize_mock_config(mut cfg: MockConfig) -> MockConfig {
    cfg.role = cfg.role.trim().to_string();
    cfg.role_group = cfg.role_group.trim().to_string();
    if cfg.role_group.is_empty() {
        cfg.role_group = "General".to_string();
    }
    if cfg.role.is_empty() {
        cfg.role = cfg.role_group.clone();
    }
    if !CATEGORIES.contains(&cfg.category.as_str()) {
        cfg.category = "behavioral".to_string();
    }
    if !MOCK_LENGTHS.contains(&cfg.length) {
        cfg.length = 3;
    }
    cfg.timer_seconds = cfg
        .timer_seconds
        .clamp(TIMER_MIN_SECONDS, TIMER_MAX_SECONDS);
    cfg
}

/// Pick questions for a mock session. Prefer the chosen role group, then
/// General, then other groups. Unused questions come before used ones.
pub fn select_questions(
    all: &[Question],
    category: &str,
    role_group: &str,
    count: usize,
) -> Vec<Question> {
    let mut pool: Vec<Question> = all
        .iter()
        .filter(|q| q.category == category)
        .cloned()
        .collect();
    pool.sort_by(|a, b| {
        let rank = |q: &Question| -> (u8, u8) {
            let group_rank = if q.role_group == role_group {
                0
            } else if q.role_group == "General" {
                1
            } else {
                2
            };
            let used_rank = u8::from(q.used_count > 0);
            (group_rank, used_rank)
        };
        rank(a).cmp(&rank(b)).then_with(|| a.id.cmp(&b.id))
    });
    pool.truncate(count);
    pool
}

pub const SCORING_RUBRIC: &str = "Fixed rubric: Structure (clear flow), Relevance (answers the question), Clarity (easy to follow), Depth (specific detail), Examples (real evidence).";

/// Build the one-call scoring prompt for one answer.
pub fn build_scoring_prompt(
    role: &str,
    question: &str,
    answer: &str,
    story_context: Option<&str>,
    language: &str,
) -> Vec<ChatMessage> {
    let system = format!(
        "You are GreenRoom, a fair interview coach. Score one interview answer. {SCORING_RUBRIC} Give a score from 1 to 5 and one short reason. Reply in exactly this format:\nSCORE: <number 1 to 5>\nREASON: <one short sentence>\nAnswer in language: {language}. Do not invent facts."
    );
    let mut user = format!("Role: {role}\nQuestion: {question}\n\nCandidate answer:\n{answer}");
    if let Some(story) = story_context.map(str::trim).filter(|s| !s.is_empty()) {
        user.push_str("\n\nContext from the candidate's attached STAR story (background only, do not score it as part of the answer):\n");
        user.push_str(story);
    }
    vec![ChatMessage::system(system), ChatMessage::user(user)]
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScoreResult {
    /// None when the reply could not be parsed.
    pub score: Option<u8>,
    pub reason: String,
    pub raw: String,
}

fn score_from_digit_text(text: &str) -> Option<u8> {
    text.chars()
        .find(|c| c.is_ascii_digit())
        .and_then(|c| c.to_digit(10))
        .and_then(|n| {
            if (1..=5).contains(&n) {
                Some(n as u8)
            } else {
                None
            }
        })
}

/// Parse a model score reply defensively. Accepts "SCORE: 4 / REASON: ...",
/// JSON replies, and "4/5" forms. Never panics. On failure the score is None
/// and the reason holds the raw text.
pub fn parse_score_response(raw: &str) -> ScoreResult {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return ScoreResult {
            score: None,
            reason: String::new(),
            raw: String::new(),
        };
    }
    // JSON reply: {"score": 4, "reason": "..."}
    if let Ok(value) = serde_json::from_str::<Value>(trimmed) {
        let score = value
            .get("score")
            .and_then(|s| {
                s.as_u64()
                    .or_else(|| s.as_str().and_then(|t| t.trim().parse().ok()))
            })
            .filter(|n| (1..=5).contains(n))
            .map(|n| n as u8);
        let reason = value
            .get("reason")
            .and_then(|r| r.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        if score.is_some() {
            return ScoreResult {
                score,
                reason: if reason.is_empty() {
                    trimmed.to_string()
                } else {
                    reason
                },
                raw: trimmed.to_string(),
            };
        }
    }

    let mut score: Option<u8> = None;
    let mut reason = String::new();
    for line in trimmed.lines() {
        let clean = line
            .trim()
            .trim_start_matches(['#', '*', '-', '•', ' '])
            .trim();
        if clean.is_empty() {
            continue;
        }
        let lower = clean.to_ascii_lowercase();
        if score.is_none() && (lower.starts_with("score") || lower.starts_with("rating")) {
            let after = clean
                .split_once(':')
                .or_else(|| clean.split_once('='))
                .map(|(_, v)| v)
                .unwrap_or(clean);
            score = score_from_digit_text(after);
        } else if reason.is_empty() && lower.starts_with("reason") {
            let after = clean
                .split_once(':')
                .or_else(|| clean.split_once('='))
                .map(|(_, v)| v)
                .unwrap_or("");
            reason = after
                .trim()
                .trim_start_matches(['*', '_', ' '])
                .trim()
                .trim_matches('"')
                .trim()
                .to_string();
        }
    }
    if score.is_none() {
        // Look for "4/5" or "4 out of 5" anywhere.
        for token in trimmed.split_whitespace() {
            let cleaned = token.trim_matches(|c: char| !c.is_ascii_digit() && c != '/');
            if let Some((a, b)) = cleaned.split_once('/') {
                if b == "5" {
                    if let Ok(n) = a.parse::<u8>() {
                        if (1..=5).contains(&n) {
                            score = Some(n);
                            break;
                        }
                    }
                }
            }
        }
    }
    if score.is_some() && reason.is_empty() {
        for line in trimmed.lines() {
            let clean = line.trim();
            let lower = clean.to_ascii_lowercase();
            if clean.is_empty()
                || lower.starts_with("score")
                || lower.starts_with("reason")
                || lower.starts_with("rating")
            {
                continue;
            }
            let cleaned = clean.trim_start_matches(['#', '*', '-', '•', ' ']).trim();
            if !cleaned.is_empty() {
                reason = cleaned.to_string();
                break;
            }
        }
    }
    if score.is_none() {
        reason = trimmed.to_string();
    }
    ScoreResult {
        score,
        reason: reason.trim().to_string(),
        raw: trimmed.to_string(),
    }
}

pub fn build_follow_up_prompt(
    role: &str,
    category: &str,
    question: &str,
    answer: &str,
    story_context: Option<&str>,
    language: &str,
) -> Vec<ChatMessage> {
    let system = format!(
        "You are GreenRoom, an interview coach. Ask one short, realistic follow-up question about the candidate's answer. One question only. No feedback, no answer, no greeting. Answer in language: {language}."
    );
    let mut user = format!(
        "Role: {role}\nInterview type: {category}\nQuestion: {question}\n\nCandidate answer:\n{answer}"
    );
    if let Some(story) = story_context.map(str::trim).filter(|s| !s.is_empty()) {
        user.push_str("\n\nContext from the candidate's attached STAR story:\n");
        user.push_str(story);
    }
    vec![ChatMessage::system(system), ChatMessage::user(user)]
}

/// Clean one model follow-up reply. Returns None when the reply is empty.
pub fn sanitize_follow_up(raw: &str) -> Option<String> {
    let line = raw
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())?
        .trim_start_matches(['-', '*', '•', ' '])
        .trim();
    let mut text = line.trim_matches('"').trim();
    for prefix in ["follow-up:", "follow up:", "question:"] {
        if text.to_ascii_lowercase().starts_with(prefix) {
            text = text[prefix.len()..].trim();
        }
    }
    let text = text.trim_matches('"').trim();
    if text.is_empty() {
        return None;
    }
    let shortened: String = text.chars().take(240).collect();
    Some(shortened)
}

/// Backup follow-up questions when the model call fails or returns nothing.
pub fn fallback_follow_up(category: &str, index: usize) -> String {
    let list: &[&str] = match category {
        "technical" => &[
            "Can you give a simple example of that in practice?",
            "What is the main trade-off in your approach?",
            "How would you test that idea?",
            "What would you do differently if the scale was much larger?",
            "Can you name one edge case to watch for?",
        ],
        "situational" => &[
            "What would you do first, and why?",
            "Who would you tell, and what would you say?",
            "What would you do if that did not work?",
            "How would you know the problem is fixed?",
            "What is the main risk in your plan?",
        ],
        _ => &[
            "Can you give a specific example?",
            "Why did you choose that approach?",
            "What was the result, in numbers if you can?",
            "What would you do differently next time?",
            "What was your own part in that?",
        ],
    };
    list[index % list.len()].to_string()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportInput {
    pub question: String,
    pub answer: String,
    pub score: Option<u8>,
    pub reason: String,
}

pub fn build_report_prompt(
    role: &str,
    category: &str,
    answers: &[ReportInput],
    language: &str,
) -> Vec<ChatMessage> {
    let system = format!(
        "You are GreenRoom, an interview coach. Write a short end report for a mock interview. Use these headings exactly:\nSUMMARY: <two short sentences>\nSTRENGTHS:\n- <point>\nGAPS:\n- <point>\nPLAN:\n1. <step>\nGive 2 to 4 strengths, the top 3 gaps, and a 3-step practice plan. Be specific and kind. Answer in language: {language}. Do not invent facts."
    );
    let mut user = format!("Role: {role}\nInterview type: {category}\n\nAnswers:\n");
    for (i, a) in answers.iter().enumerate() {
        let score_text = a
            .score
            .map(|s| format!("{s}/5"))
            .unwrap_or_else(|| "not scored".to_string());
        user.push_str(&format!(
            "\n{}. Question: {}\nScore: {}\nReason: {}\nAnswer: {}\n",
            i + 1,
            a.question,
            score_text,
            a.reason,
            a.answer
        ));
    }
    vec![ChatMessage::system(system), ChatMessage::user(user)]
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct MockReport {
    pub summary: String,
    pub strengths: Vec<String>,
    pub gaps: Vec<String>,
    pub plan: Vec<String>,
    /// Raw model reply (useful when `parsed` is false).
    pub raw: String,
    pub parsed: bool,
}

pub fn average_score(scores: &[Option<u8>]) -> Option<f64> {
    let scored: Vec<u8> = scores.iter().flatten().copied().collect();
    if scored.is_empty() {
        None
    } else {
        Some(scored.iter().map(|s| *s as f64).sum::<f64>() / scored.len() as f64)
    }
}

fn strip_bullet(line: &str) -> &str {
    let trimmed = line.trim_start_matches(['-', '*', '•', ' ']).trim();
    // Remove leading "1. ", "2) ", etc.
    let digits: String = trimmed.chars().take_while(|c| c.is_ascii_digit()).collect();
    if !digits.is_empty() {
        let rest = &trimmed[digits.len()..];
        if let Some(r) = rest.strip_prefix('.').or_else(|| rest.strip_prefix(')')) {
            return r.trim();
        }
    }
    trimmed
}

/// Report built locally from scores when the model report is missing or
/// cannot be parsed.
pub fn local_report(scores: &[Option<u8>]) -> MockReport {
    let total = scores.len();
    let scored: Vec<u8> = scores.iter().flatten().copied().collect();
    let summary = match average_score(scores) {
        Some(avg) => format!("You completed {total} answer(s). Average score: {avg:.1} / 5."),
        None => format!("You completed {total} answer(s). No scores are available."),
    };
    let strengths = if scored.iter().any(|s| *s >= 4) {
        vec!["You gave at least one strong answer (4 or 5 out of 5).".to_string()]
    } else if !scored.is_empty() {
        vec!["You finished the answers. That is a good base to build on.".to_string()]
    } else {
        Vec::new()
    };
    let gaps = if scored.iter().any(|s| *s <= 2) {
        vec!["At least one answer scored low. Add a clear example and a result.".to_string()]
    } else {
        vec!["Add more specific examples and numbers to each answer.".to_string()]
    };
    let plan = vec![
        "Rewrite your lowest-scoring answer with the STAR steps.".to_string(),
        "Practice each answer aloud with a two-minute timer.".to_string(),
        "Ask the coach for one follow-up on your weakest story.".to_string(),
    ];
    MockReport {
        summary,
        strengths,
        gaps,
        plan,
        raw: String::new(),
        parsed: false,
    }
}

/// Parse a model report defensively. If the structure is missing, return a
/// local report and keep the raw reply in `raw`. `scores` is used for the
/// local fallback summary.
pub fn parse_report_response(raw: &str, scores: &[Option<u8>]) -> MockReport {
    let trimmed = raw.trim();
    let mut section = "";
    let mut summary = String::new();
    let mut strengths: Vec<String> = Vec::new();
    let mut gaps: Vec<String> = Vec::new();
    let mut plan: Vec<String> = Vec::new();

    for line in trimmed.lines() {
        let clean = line
            .trim()
            .trim_start_matches(['#', '*', '_', '-', ' '])
            .trim();
        let lower = clean.to_ascii_lowercase();
        let heading = if lower.starts_with("summary") {
            Some("summary")
        } else if lower.starts_with("strengths") {
            Some("strengths")
        } else if lower.starts_with("gaps")
            || lower.starts_with("areas to improve")
            || lower.starts_with("weaknesses")
        {
            Some("gaps")
        } else if lower.starts_with("practice plan") || lower.starts_with("plan") {
            Some("plan")
        } else {
            None
        };
        if let Some(h) = heading {
            let after = clean.split_once(':').map(|(_, v)| v.trim()).unwrap_or("");
            section = h;
            if !after.is_empty() {
                match h {
                    "summary" => {
                        if !summary.is_empty() {
                            summary.push(' ');
                        }
                        summary.push_str(after);
                    }
                    "strengths" => strengths.push(strip_bullet(after).to_string()),
                    "gaps" => gaps.push(strip_bullet(after).to_string()),
                    "plan" => plan.push(strip_bullet(after).to_string()),
                    _ => {}
                }
            }
            continue;
        }
        if clean.is_empty() {
            continue;
        }
        // Remove the first bullet marker now that the section is known.
        let item = line.trim().trim_start_matches(['-', '*', '•', ' ']).trim();
        let item = strip_bullet(item);
        if item.is_empty() {
            continue;
        }
        match section {
            "summary" => {
                if !summary.is_empty() {
                    summary.push(' ');
                }
                summary.push_str(clean);
            }
            "strengths" => strengths.push(item.to_string()),
            "gaps" => gaps.push(item.to_string()),
            "plan" => plan.push(item.to_string()),
            _ => {}
        }
    }

    let summary = summary.trim().to_string();
    let strengths: Vec<String> = strengths
        .into_iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .take(5)
        .collect();
    let gaps: Vec<String> = gaps
        .into_iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .take(3)
        .collect();
    let plan: Vec<String> = plan
        .into_iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .take(3)
        .collect();

    if !summary.is_empty() && !strengths.is_empty() && !gaps.is_empty() && !plan.is_empty() {
        MockReport {
            summary,
            strengths,
            gaps,
            plan,
            raw: trimmed.to_string(),
            parsed: true,
        }
    } else {
        let mut report = local_report(scores);
        report.raw = if trimmed.is_empty() {
            "The coach did not send a report.".to_string()
        } else {
            trimmed.to_string()
        };
        report
    }
}

/// Optional per-question timer with pause/resume and a soft alert.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestionTimer {
    limit_ms: u64,
    elapsed_ms: u64,
    running: bool,
    alert_fired: bool,
}

impl QuestionTimer {
    pub fn new(limit_secs: u32) -> Self {
        let secs = limit_secs.clamp(TIMER_MIN_SECONDS, TIMER_MAX_SECONDS);
        Self {
            limit_ms: secs as u64 * 1000,
            elapsed_ms: 0,
            running: false,
            alert_fired: false,
        }
    }

    pub fn start(&mut self, limit_secs: u32) {
        let secs = limit_secs.clamp(TIMER_MIN_SECONDS, TIMER_MAX_SECONDS);
        self.limit_ms = secs as u64 * 1000;
        self.elapsed_ms = 0;
        self.alert_fired = false;
        self.running = true;
    }

    /// Add time. Returns true only on the tick where the alert fires.
    pub fn tick(&mut self, delta_ms: u64) -> bool {
        if !self.running || self.alert_fired {
            return false;
        }
        self.elapsed_ms = self.elapsed_ms.saturating_add(delta_ms);
        if self.elapsed_ms >= self.limit_ms {
            self.alert_fired = true;
            return true;
        }
        false
    }

    pub fn pause(&mut self) {
        self.running = false;
    }

    pub fn resume(&mut self) {
        self.running = true;
    }

    pub fn is_running(&self) -> bool {
        self.running
    }

    pub fn elapsed_ms(&self) -> u64 {
        self.elapsed_ms
    }

    pub fn limit_ms(&self) -> u64 {
        self.limit_ms
    }

    pub fn remaining_ms(&self) -> u64 {
        self.limit_ms.saturating_sub(self.elapsed_ms)
    }

    pub fn is_up(&self) -> bool {
        self.elapsed_ms >= self.limit_ms
    }

    pub fn alert_fired(&self) -> bool {
        self.alert_fired
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_question(id: &str, cat: &str, group: &str, used: i64) -> Question {
        Question {
            id: id.into(),
            text: format!("Question {id}?"),
            category: cat.into(),
            role_group: group.into(),
            difficulty: "medium".into(),
            custom: false,
            favorite: false,
            used_count: used,
        }
    }

    #[test]
    fn config_is_normalized() {
        let cfg = normalize_mock_config(MockConfig {
            role: "  ".into(),
            role_group: "".into(),
            category: "weird".into(),
            length: 4,
            timer_enabled: true,
            timer_seconds: 5,
            follow_ups: false,
        });
        assert_eq!(cfg.role, "General");
        assert_eq!(cfg.role_group, "General");
        assert_eq!(cfg.category, "behavioral");
        assert_eq!(cfg.length, 3);
        assert_eq!(cfg.timer_seconds, 30);
        assert!(!cfg.follow_ups);
        let cfg = normalize_mock_config(MockConfig {
            timer_seconds: 9999,
            length: 10,
            ..Default::default()
        });
        assert_eq!(cfg.timer_seconds, 300);
        assert_eq!(cfg.length, 10);
    }

    #[test]
    fn question_selection_prefers_role_then_general_and_unused() {
        let all = vec![
            sample_question("q1", "behavioral", "Other", 0),
            sample_question("q2", "behavioral", "General", 0),
            sample_question("q3", "behavioral", "Software Engineering", 1),
            sample_question("q4", "behavioral", "Software Engineering", 0),
            sample_question("q5", "technical", "Software Engineering", 0),
        ];
        let picked = select_questions(&all, "behavioral", "Software Engineering", 3);
        let ids: Vec<&str> = picked.iter().map(|q| q.id.as_str()).collect();
        assert_eq!(ids, vec!["q4", "q3", "q2"]);
        assert!(picked.iter().all(|q| q.category == "behavioral"));
        let picked = select_questions(&all, "behavioral", "Software Engineering", 10);
        assert_eq!(picked.len(), 4);
        let none = select_questions(&all, "situational", "General", 3);
        assert!(none.is_empty());
    }

    #[test]
    fn score_parse_standard_format() {
        let r = parse_score_response("SCORE: 4\nREASON: Clear story with a strong result.");
        assert_eq!(r.score, Some(4));
        assert_eq!(r.reason, "Clear story with a strong result.");
    }

    #[test]
    fn score_parse_accepts_loose_formats() {
        let r = parse_score_response("**Score:** 3/5\n**Reason:** Good start, needs more detail.");
        assert_eq!(r.score, Some(3));
        assert_eq!(r.reason, "Good start, needs more detail.");

        let r = parse_score_response("{\"score\": 5, \"reason\": \"Excellent examples.\"}");
        assert_eq!(r.score, Some(5));
        assert_eq!(r.reason, "Excellent examples.");

        let r = parse_score_response("I would give this 4/5 because the example is specific.");
        assert_eq!(r.score, Some(4));
        assert!(r.reason.contains("4/5"));

        let r = parse_score_response("Score: 2\nNeeds a real example.");
        assert_eq!(r.score, Some(2));
        assert_eq!(r.reason, "Needs a real example.");
    }

    #[test]
    fn score_parse_is_defensive() {
        let r = parse_score_response("I liked your answer a lot!");
        assert_eq!(r.score, None);
        assert_eq!(r.reason, "I liked your answer a lot!");
        let r = parse_score_response("SCORE: 9\nREASON: Out of range");
        assert_eq!(r.score, None);
        let r = parse_score_response("{\"score\": 9, \"reason\": \"bad\"}");
        assert_eq!(r.score, None);
        let r = parse_score_response("");
        assert_eq!(r.score, None);
        assert!(r.reason.is_empty());
    }

    #[test]
    fn scoring_prompt_has_rubric_and_story_context() {
        let msgs = build_scoring_prompt(
            "Software Engineer",
            "Tell me about a conflict.",
            "I listened first and agreed on next steps.",
            Some("STAR story: At Acme we shipped a feature 2 weeks early."),
            "English",
        );
        let all = format!("{} {}", msgs[0].content, msgs[1].content);
        assert!(all.contains(SCORING_RUBRIC));
        assert!(all.contains("SCORE:"));
        assert!(all.contains("Answer in language: English"));
        assert!(all.contains("shipped a feature 2 weeks early"));
        let msgs_no_story = build_scoring_prompt("Dev", "Q", "A", None, "Hindi");
        assert!(!msgs_no_story[1].content.contains("STAR story"));
        assert!(msgs_no_story[0].content.contains("Hindi"));
    }

    #[test]
    fn follow_up_helpers() {
        let msgs = build_follow_up_prompt(
            "Dev",
            "behavioral",
            "Q?",
            "A",
            Some("Story context ABC"),
            "English",
        );
        assert!(msgs[1].content.contains("Story context ABC"));
        assert_eq!(
            sanitize_follow_up("\"Follow-up: Can you give a number?\""),
            Some("Can you give a number?".to_string())
        );
        assert_eq!(sanitize_follow_up("   \n "), None);
        let long = "x".repeat(500);
        assert_eq!(sanitize_follow_up(&long).unwrap().len(), 240);
        assert!(!fallback_follow_up("technical", 0).is_empty());
        assert!(!fallback_follow_up("situational", 3).is_empty());
        assert!(!fallback_follow_up("behavioral", 7).is_empty());
    }

    #[test]
    fn report_parse_valid_markdown() {
        let raw = "## SUMMARY: You gave clear answers with good examples.\n\n**STRENGTHS**\n- Clear structure\n- Good use of numbers\n- Calm tone\n\n## GAPS\n- Add more detail on trade-offs\n- Shorten the opening\n- Mention the result sooner\n- Extra gap\n\n## PLAN\n1. Rewrite answer one with STAR.\n2. Practice with a two minute timer.\n3. Record yourself once.";
        let report = parse_report_response(raw, &[Some(4), Some(3)]);
        assert!(report.parsed);
        assert!(report.summary.contains("clear answers"));
        assert_eq!(report.strengths.len(), 3);
        assert_eq!(report.gaps.len(), 3);
        assert_eq!(report.plan.len(), 3);
        assert_eq!(report.plan[0], "Rewrite answer one with STAR.");
    }

    #[test]
    fn report_parse_falls_back_and_keeps_raw() {
        let raw = "You did great overall, keep practising!";
        let report = parse_report_response(raw, &[Some(4), Some(2)]);
        assert!(!report.parsed);
        assert_eq!(report.raw, raw);
        assert!(report.summary.contains("2 answer(s)"));
        assert!(report.summary.contains("3.0 / 5"));
        assert_eq!(report.gaps.len(), 1);
        assert_eq!(report.plan.len(), 3);
        // Missing sections also fall back.
        let partial = parse_report_response("SUMMARY: Only a summary.", &[Some(5)]);
        assert!(!partial.parsed);
        assert_eq!(partial.raw, "SUMMARY: Only a summary.");
    }

    #[test]
    fn local_report_and_average() {
        assert_eq!(average_score(&[]), None);
        assert_eq!(average_score(&[None, None]), None);
        assert_eq!(average_score(&[Some(5), None, Some(3)]), Some(4.0));
        let r = local_report(&[Some(5), Some(1)]);
        assert!(!r.parsed);
        assert!(r.summary.contains("3.0 / 5"));
        assert!(r.plan.len() == 3);
    }

    #[test]
    fn report_prompt_lists_scores() {
        let msgs = build_report_prompt(
            "Dev",
            "behavioral",
            &[ReportInput {
                question: "Q1?".into(),
                answer: "My answer".into(),
                score: Some(4),
                reason: "Clear".into(),
            }],
            "English",
        );
        let text = format!("{} {}", msgs[0].content, msgs[1].content);
        assert!(text.contains("Q1?"));
        assert!(text.contains("4/5"));
        assert!(text.contains("GAPS:"));
        assert!(text.contains("PLAN:"));
    }

    #[test]
    fn timer_alerts_at_limit_and_stops_on_pause() {
        let mut t = QuestionTimer::new(60);
        assert!(!t.is_running());
        assert!(!t.tick(1000));
        t.start(30);
        assert!(t.is_running());
        assert!(!t.tick(10_000));
        t.pause();
        assert!(!t.is_running());
        assert!(!t.tick(60_000));
        assert_eq!(t.elapsed_ms(), 10_000);
        t.resume();
        assert!(!t.tick(19_000));
        assert!(!t.alert_fired());
        assert!(t.tick(1_000), "alert should fire at the limit");
        assert!(t.alert_fired());
        assert!(t.is_up());
        assert_eq!(t.remaining_ms(), 0);
        assert!(!t.tick(5_000), "alert fires only once");
    }
}
