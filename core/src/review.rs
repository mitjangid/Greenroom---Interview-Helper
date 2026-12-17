//! Post-interview review: prompt, parser, and weak-question extraction.

use crate::db::SessionDetail;
use crate::gateway::ChatMessage;
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SessionReview {
    pub summary: String,
    pub strengths: Vec<String>,
    pub gaps: Vec<String>,
    pub plan: Vec<String>,
    pub raw: String,
    pub parsed: bool,
}

fn score_from_meta(meta: &str) -> Option<u8> {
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

fn meta_kind(meta: &str) -> String {
    if meta.trim().is_empty() {
        return String::new();
    }
    serde_json::from_str::<Value>(meta)
        .ok()
        .and_then(|v| v.get("kind").and_then(|k| k.as_str()).map(str::to_string))
        .unwrap_or_default()
}

/// Build the review prompt from a stored session.
pub fn build_review_prompt(detail: &SessionDetail, language: &str) -> Vec<ChatMessage> {
    let system = format!(
        "You are GreenRoom, an interview coach. Review the practice session below. Use these headings exactly:\nSUMMARY: <two short sentences>\nSTRENGTHS:\n- <point>\nGAPS:\n- <point>\nPLAN:\n1. <step>\nGive 2 to 4 strengths, the top 3 gaps, and a 3-step practice plan. Be specific and kind. Answer in language: {language}. Do not invent facts."
    );
    let mut user = format!(
        "Session: {}\nMode: {}\n\nTranscript:\n",
        detail.session.title, detail.session.mode
    );
    for msg in &detail.messages {
        let who = match msg.role.as_str() {
            "assistant" => "Coach",
            "user" => "Candidate",
            other => other,
        };
        user.push_str(&format!("\n{who}: {}\n", msg.content.trim()));
        if let Some(score) = score_from_meta(&msg.meta) {
            user.push_str(&format!("[Score: {score}/5]\n"));
        }
    }
    if !detail.notes.is_empty() {
        user.push_str("\nNotes:\n");
        for note in &detail.notes {
            user.push_str(&format!("- {}\n", note.body.trim()));
        }
    }
    vec![ChatMessage::system(system), ChatMessage::user(user)]
}

fn strip_item(line: &str) -> String {
    let trimmed = line.trim().trim_start_matches(['-', '*', '•', ' ']).trim();
    let digits: String = trimmed.chars().take_while(|c| c.is_ascii_digit()).collect();
    if !digits.is_empty() {
        let rest = &trimmed[digits.len()..];
        if let Some(r) = rest.strip_prefix('.').or_else(|| rest.strip_prefix(')')) {
            return r.trim().to_string();
        }
    }
    trimmed.to_string()
}

/// Parse a review reply. If the four sections are missing, keep the raw text
/// and mark `parsed = false`.
pub fn parse_review_response(raw: &str) -> SessionReview {
    let trimmed = raw.trim();
    let mut section = "";
    let mut summary = String::new();
    let mut strengths: Vec<String> = Vec::new();
    let mut gaps: Vec<String> = Vec::new();
    let mut plan: Vec<String> = Vec::new();

    for line in trimmed.lines() {
        let clean = line.trim().trim_start_matches(['#', '*', '_', ' ']).trim();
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
                    "strengths" => strengths.push(strip_item(after)),
                    "gaps" => gaps.push(strip_item(after)),
                    "plan" => plan.push(strip_item(after)),
                    _ => {}
                }
            }
            continue;
        }
        if clean.is_empty() {
            continue;
        }
        let item = strip_item(line);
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
            "strengths" => strengths.push(item),
            "gaps" => gaps.push(item),
            "plan" => plan.push(item),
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
    let parsed =
        !summary.is_empty() && !strengths.is_empty() && !gaps.is_empty() && !plan.is_empty();
    SessionReview {
        summary,
        strengths,
        gaps,
        plan,
        raw: trimmed.to_string(),
        parsed,
    }
}

/// Average score of all scored answers in a session, rounded to two decimals.
pub fn average_score(detail: &SessionDetail) -> Option<f64> {
    let scores: Vec<u8> = detail
        .messages
        .iter()
        .filter(|m| m.role == "user")
        .filter_map(|m| score_from_meta(&m.meta))
        .collect();
    if scores.is_empty() {
        return None;
    }
    let sum: u32 = scores.iter().map(|s| u32::from(*s)).sum();
    let avg = f64::from(sum) / scores.len() as f64;
    Some((avg * 100.0).round() / 100.0)
}

/// Questions from the session where the candidate scored 2 or lower, lowest
/// first. Used by "Practice this question".
pub fn weak_questions(detail: &SessionDetail) -> Vec<String> {
    let mut scored: Vec<(u8, String)> = Vec::new();
    let mut last_question = String::new();
    for msg in &detail.messages {
        if msg.role == "assistant" {
            let kind = meta_kind(&msg.meta);
            if kind == "question" || kind == "follow_up" || kind.is_empty() {
                last_question = msg.content.trim().to_string();
            }
        } else if msg.role == "user" {
            if let Some(score) = score_from_meta(&msg.meta) {
                if score <= 2 && !last_question.is_empty() {
                    scored.push((score, last_question.clone()));
                }
            }
        }
    }
    scored.sort_by_key(|(score, _)| *score);
    let mut out: Vec<String> = Vec::new();
    for (_, q) in scored {
        if !out.contains(&q) {
            out.push(q);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{Message, Note, Review, Session};

    fn msg(role: &str, content: &str, meta: &str) -> Message {
        Message {
            id: "m".into(),
            session_id: "s".into(),
            role: role.into(),
            content: content.into(),
            created_at: 1,
            tokens: 1,
            meta: meta.into(),
        }
    }

    fn detail() -> SessionDetail {
        SessionDetail {
            session: Session {
                id: "s".into(),
                mode: "mock".into(),
                title: "Mock: Backend".into(),
                started_at: 1,
                ended_at: Some(2),
                provider: "local".into(),
                model: "mock".into(),
                meta: "{}".into(),
                updated_at: 2,
            },
            messages: vec![
                msg(
                    "assistant",
                    "Tell me about a conflict.",
                    "{\"kind\":\"question\"}",
                ),
                msg(
                    "user",
                    "I did not handle it well.",
                    "{\"kind\":\"answer\",\"score\":2,\"reason\":\"Vague.\"}",
                ),
                msg(
                    "assistant",
                    "Tell me about a deadline.",
                    "{\"kind\":\"question\"}",
                ),
                msg(
                    "user",
                    "We shipped on time by cutting scope.",
                    "{\"kind\":\"answer\",\"score\":4,\"reason\":\"Clear.\"}",
                ),
                msg(
                    "assistant",
                    "Why did you cut scope?",
                    "{\"kind\":\"follow_up\"}",
                ),
                msg(
                    "user",
                    "To protect quality.",
                    "{\"kind\":\"answer\",\"score\":1,\"reason\":\"Too short.\"}",
                ),
            ],
            notes: vec![Note {
                id: "n".into(),
                session_id: "s".into(),
                body: "Mention the release date".into(),
                created_at: 1,
            }],
            review: None::<Review>,
        }
    }

    #[test]
    fn review_prompt_has_transcript_scores_and_notes() {
        let msgs = build_review_prompt(&detail(), "English");
        assert!(msgs[0].content.contains("SUMMARY:"));
        assert!(msgs[0].content.contains("STRENGTHS:"));
        assert!(msgs[0].content.contains("GAPS:"));
        assert!(msgs[0].content.contains("PLAN:"));
        assert!(msgs[0].content.contains("English"));
        let user = &msgs[1].content;
        assert!(user.contains("Tell me about a conflict."));
        assert!(user.contains("[Score: 2/5]"));
        assert!(user.contains("Mention the release date"));
        assert!(user.contains("Mock: Backend"));
    }

    #[test]
    fn parse_valid_review() {
        let raw = "SUMMARY: You gave clear answers and stayed calm.\n\nSTRENGTHS\n- Clear structure\n- Good examples\n\nGAPS\n- Add numbers\n- Shorten the opening\n- Mention the result sooner\n- Extra\n\nPLAN\n1. Rewrite answer one.\n2. Practice with a timer.\n3. Record one answer.";
        let r = parse_review_response(raw);
        assert!(r.parsed);
        assert!(r.summary.contains("clear answers"));
        assert_eq!(r.strengths.len(), 2);
        assert_eq!(r.gaps.len(), 3);
        assert_eq!(r.plan.len(), 3);
        assert_eq!(r.plan[1], "Practice with a timer.");
    }

    #[test]
    fn parse_malformed_review_keeps_raw() {
        let raw = "Good job overall!";
        let r = parse_review_response(raw);
        assert!(!r.parsed);
        assert_eq!(r.raw, raw);
        assert!(r.summary.is_empty());
        let partial = parse_review_response("SUMMARY: ok\nSTRENGTHS:\n- a\nGAPS:\n- b");
        assert!(!partial.parsed);
        assert_eq!(partial.raw, "SUMMARY: ok\nSTRENGTHS:\n- a\nGAPS:\n- b");
    }

    #[test]
    fn average_score_uses_scored_answers_only() {
        let d = detail();
        // Scores are 2, 4, and 1.
        assert_eq!(average_score(&d), Some(2.33));
        let mut d2 = detail();
        d2.messages.retain(|m| m.role != "user");
        assert_eq!(average_score(&d2), None);
    }

    #[test]
    fn weak_questions_are_lowest_first_and_deduped() {
        let d = detail();
        let weak = weak_questions(&d);
        assert_eq!(weak.len(), 2);
        assert_eq!(weak[0], "Why did you cut scope?");
        assert_eq!(weak[1], "Tell me about a conflict.");
        // No low scores gives an empty list.
        let mut d2 = detail();
        d2.messages
            .retain(|m| !m.meta.contains("\"score\":1") && !m.meta.contains("\"score\":2"));
        assert!(weak_questions(&d2).is_empty());
    }
}
