//! Markdown export for sessions and all history.
//! Export files are plain text and are NOT encrypted. The UI shows a warning
//! before export.

use crate::db::{Answer, Message, Note, Question, Review, SessionDetail, Story};
use chrono::{Local, TimeZone};
use serde_json::Value;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub const EXPORT_WARNING: &str =
    "Export files are plain text Markdown. They are not encrypted. Anyone who can open the file can read the session. Keep it in a safe place.";

fn format_time(ms: i64) -> String {
    match Local.timestamp_millis_opt(ms).single() {
        Some(dt) => dt.format("%Y-%m-%d %H:%M").to_string(),
        None => format!("time {ms}"),
    }
}

fn short_time(ms: i64) -> String {
    match Local.timestamp_millis_opt(ms).single() {
        Some(dt) => dt.format("%H:%M").to_string(),
        None => format!("{ms}"),
    }
}

fn meta_field(meta: &str, key: &str) -> Option<String> {
    if meta.trim().is_empty() {
        return None;
    }
    let value: Value = serde_json::from_str(meta).ok()?;
    match value.get(key)? {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

fn render_message(msg: &Message, out: &mut String) {
    let who = match msg.role.as_str() {
        "assistant" => "Coach",
        "user" => "You",
        other => other,
    };
    let kind = meta_field(&msg.meta, "kind").unwrap_or_default();
    let heading = if kind == "question" {
        format!("### Coach question ({})", format_time(msg.created_at))
    } else if kind == "follow_up" {
        format!("### Coach follow-up ({})", format_time(msg.created_at))
    } else {
        format!("### {who} ({})", format_time(msg.created_at))
    };
    out.push_str(&heading);
    out.push_str("\n\n");
    out.push_str(msg.content.trim());
    out.push_str("\n\n");
    if let Some(score) = meta_field(&msg.meta, "score") {
        let reason = meta_field(&msg.meta, "reason").unwrap_or_default();
        out.push_str(&format!("**Score: {score} / 5**"));
        if !reason.is_empty() {
            out.push_str(&format!(" — {reason}"));
        }
        out.push_str("\n\n");
    } else if kind == "answer" {
        let reason = meta_field(&msg.meta, "reason").unwrap_or_default();
        out.push_str("**Score: not available.**");
        if !reason.is_empty() {
            out.push_str(&format!(" {reason}"));
        }
        out.push_str("\n\n");
    }
}

fn render_review(review: &Review, out: &mut String) {
    out.push_str("## Report\n\n");
    if let Some(total) = review.total_score {
        out.push_str(&format!("**Average score: {total:.1} / 5**\n\n"));
    }
    if !review.summary.trim().is_empty() {
        out.push_str(review.summary.trim());
        out.push_str("\n\n");
    }
    let section = |title: &str, items: &[String], out: &mut String| {
        if items.is_empty() {
            return;
        }
        out.push_str(&format!("**{title}**\n\n"));
        for item in items {
            out.push_str(&format!("- {item}\n"));
        }
        out.push('\n');
    };
    section("Strengths", &review.strengths, out);
    section("Top gaps", &review.gaps, out);
    section("Practice plan", &review.plan, out);
}

/// Render one session as Markdown.
pub fn export_session_markdown(detail: &SessionDetail) -> String {
    let s = &detail.session;
    let mut out = String::new();
    out.push_str(&format!("# GreenRoom session: {}\n\n", s.title.trim()));
    out.push_str(&format!("- Mode: {}\n", s.mode));
    out.push_str(&format!("- Started: {}\n", format_time(s.started_at)));
    match s.ended_at {
        Some(end) => out.push_str(&format!("- Ended: {}\n", format_time(end))),
        None => out.push_str("- Ended: not ended\n"),
    }
    out.push_str(&format!("- Provider: {}\n", s.provider));
    out.push_str(&format!("- Model: {}\n", s.model));
    if let Some(total) = meta_field(&s.meta, "total_score") {
        out.push_str(&format!("- Total score: {total} / 5\n"));
    }
    out.push('\n');

    out.push_str("## Transcript\n\n");
    if detail.messages.is_empty() {
        out.push_str("_No messages._\n\n");
    } else {
        for msg in &detail.messages {
            render_message(msg, &mut out);
        }
    }

    out.push_str("## Notes\n\n");
    if detail.notes.is_empty() {
        out.push_str("_No notes._\n\n");
    } else {
        for note in &detail.notes {
            let body = note.body.replace('\n', "  \n  ");
            out.push_str(&format!("- [{}] {}\n", short_time(note.created_at), body));
        }
        out.push('\n');
    }

    if let Some(review) = &detail.review {
        render_review(review, &mut out);
    }

    out.push_str("---\n\n");
    out.push_str(&format!("> **Warning:** {EXPORT_WARNING}\n"));
    out
}

/// Render all sessions as one Markdown file.
pub fn export_all_markdown(details: &[SessionDetail]) -> String {
    let mut out = String::new();
    out.push_str("# GreenRoom session export\n\n");
    out.push_str(&format!(
        "- Exported: {}\n- Sessions: {}\n\n",
        Local::now().format("%Y-%m-%d %H:%M"),
        details.len()
    ));
    out.push_str(&format!("> **Warning:** {EXPORT_WARNING}\n\n"));
    out.push_str("---\n\n");
    if details.is_empty() {
        out.push_str("_No sessions yet._\n");
    } else {
        for (i, detail) in details.iter().enumerate() {
            out.push_str(&export_session_markdown(detail));
            if i + 1 < details.len() {
                out.push_str("\n---\n\n");
            }
        }
    }
    out
}

fn safe_slug(text: &str, max_len: usize) -> String {
    let mut out = String::new();
    let mut last_dash = false;
    for ch in text.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash && !out.is_empty() {
            out.push('-');
            last_dash = true;
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    trimmed.chars().take(max_len).collect()
}

pub fn single_session_filename(detail: &SessionDetail) -> String {
    let s = &detail.session;
    let stamp = Local::now().format("%Y%m%d-%H%M%S");
    let slug = safe_slug(&s.title, 40);
    let safe_id: String =
        s.id.chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .take(16)
            .collect();
    if slug.is_empty() {
        format!("session-{safe_id}-{stamp}.md")
    } else {
        format!("session-{slug}-{safe_id}-{stamp}.md")
    }
}

pub fn all_sessions_filename() -> String {
    format!(
        "greenroom-sessions-{}.md",
        Local::now().format("%Y%m%d-%H%M%S")
    )
}

/// Write a Markdown file into the exports folder and return its path.
pub fn write_export_file(dir: &Path, filename: &str, content: &str) -> io::Result<PathBuf> {
    fs::create_dir_all(dir)?;
    let name = Path::new(filename)
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_else(|| "export.md".into());
    let path = dir.join(PathBuf::from(name));
    fs::write(&path, content)?;
    Ok(path)
}

/// Render a prep pack: stories, favorite questions, saved answers, and notes.
pub fn export_prep_pack_markdown(
    stories: &[Story],
    favorite_questions: &[Question],
    answers: &[Answer],
    notes: &[Note],
) -> String {
    let mut out = String::new();
    out.push_str("# GreenRoom prep pack\n\n");
    out.push_str(&format!(
        "- Exported: {}\n- Stories: {}\n- Favorite questions: {}\n- Saved answers: {}\n- Notes: {}\n\n",
        Local::now().format("%Y-%m-%d %H:%M"),
        stories.len(),
        favorite_questions.len(),
        answers.len(),
        notes.len()
    ));
    out.push_str(&format!("> **Warning:** {EXPORT_WARNING}\n\n"));

    out.push_str("## STAR stories\n\n");
    if stories.is_empty() {
        out.push_str("_No stories saved._\n\n");
    } else {
        for s in stories {
            out.push_str(&format!("### {}\n\n", s.title.trim()));
            if !s.tags.is_empty() {
                out.push_str(&format!("Tags: {}\n\n", s.tags.join(", ")));
            }
            if !s.draft.trim().is_empty() {
                out.push_str(s.draft.trim());
            } else {
                out.push_str(&format!(
                    "Situation: {}\n\nTask: {}\n\nAction: {}\n\nResult: {}",
                    s.situation.trim(),
                    s.task.trim(),
                    s.action.trim(),
                    s.result.trim()
                ));
            }
            out.push_str("\n\n");
        }
    }

    out.push_str("## Favorite questions\n\n");
    if favorite_questions.is_empty() {
        out.push_str("_No favorite questions._\n\n");
    } else {
        for q in favorite_questions {
            out.push_str(&format!(
                "- [{} / {} / {}] {}\n",
                q.category,
                q.role_group,
                q.difficulty,
                q.text.trim()
            ));
        }
        out.push('\n');
    }

    out.push_str("## Saved answers\n\n");
    if answers.is_empty() {
        out.push_str("_No saved answers._\n\n");
    } else {
        for a in answers {
            out.push_str(&format!("### Answer ({})\n\n", format_time(a.created_at)));
            if !a.tags.is_empty() {
                out.push_str(&format!("Tags: {}\n\n", a.tags.join(", ")));
            }
            out.push_str(a.text.trim());
            out.push_str("\n\n");
        }
    }

    out.push_str("## Notes\n\n");
    if notes.is_empty() {
        out.push_str("_No notes._\n\n");
    } else {
        for note in notes {
            let body = note.body.replace('\n', "  \n  ");
            out.push_str(&format!("- [{}] {}\n", format_time(note.created_at), body));
        }
        out.push('\n');
    }

    out.push_str("---\n\n");
    out.push_str(&format!("> **Warning:** {EXPORT_WARNING}\n"));
    out
}

pub fn prep_pack_filename() -> String {
    format!(
        "greenroom-prep-pack-{}.md",
        Local::now().format("%Y%m%d-%H%M%S")
    )
}

/// Render stories as Markdown (used by prep-pack export and tests).
pub fn stories_markdown(stories: &[Story]) -> String {
    let mut out = String::from("# GreenRoom STAR stories\n\n");
    for s in stories {
        out.push_str(&format!("## {}\n\n", s.title.trim()));
        if !s.tags.is_empty() {
            out.push_str(&format!("Tags: {}\n\n", s.tags.join(", ")));
        }
        if !s.draft.trim().is_empty() {
            out.push_str(s.draft.trim());
        } else {
            out.push_str(&format!(
                "Situation: {}\n\nTask: {}\n\nAction: {}\n\nResult: {}",
                s.situation.trim(),
                s.task.trim(),
                s.action.trim(),
                s.result.trim()
            ));
        }
        out.push_str("\n\n");
    }
    out.push_str(&format!("> **Warning:** {EXPORT_WARNING}\n"));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn detail(id: &str, title: &str) -> SessionDetail {
        SessionDetail {
            session: crate::db::Session {
                id: id.into(),
                mode: "mock".into(),
                title: title.into(),
                started_at: 1_700_000_000_000,
                ended_at: Some(1_700_000_600_000),
                provider: "local".into(),
                model: "mock-coach".into(),
                meta: "{\"total_score\":3.5,\"role\":\"Dev\"}".into(),
                updated_at: 1_700_000_600_000,
            },
            messages: vec![
                Message {
                    id: "m1".into(),
                    session_id: id.into(),
                    role: "assistant".into(),
                    content: "Tell me about a conflict.".into(),
                    created_at: 1_700_000_000_000,
                    tokens: 6,
                    meta: "{\"kind\":\"question\"}".into(),
                },
                Message {
                    id: "m2".into(),
                    session_id: id.into(),
                    role: "user".into(),
                    content: "I listened and split the work.".into(),
                    created_at: 1_700_000_100_000,
                    tokens: 8,
                    meta: "{\"kind\":\"answer\",\"score\":4,\"reason\":\"Clear and specific.\"}"
                        .into(),
                },
            ],
            notes: vec![crate::db::Note {
                id: "n1".into(),
                session_id: id.into(),
                body: "Remember the release date".into(),
                created_at: 1_700_000_200_000,
            }],
            review: Some(Review {
                id: "r1".into(),
                session_id: id.into(),
                summary: "Solid answers.".into(),
                strengths: vec!["Clear examples".into()],
                gaps: vec!["More numbers".into()],
                plan: vec!["Practice with a timer".into()],
                total_score: Some(4.0),
                created_at: 1_700_000_600_000,
            }),
        }
    }

    #[test]
    fn single_session_export_is_markdown_with_warning() {
        let md = export_session_markdown(&detail("s_abc123", "Mock: Dev"));
        assert!(md.starts_with("# GreenRoom session: Mock: Dev"));
        assert!(md.contains("## Transcript"));
        assert!(md.contains("### Coach question"));
        assert!(md.contains("Tell me about a conflict."));
        assert!(md.contains("**Score: 4 / 5** — Clear and specific."));
        assert!(md.contains("## Notes"));
        assert!(md.contains("Remember the release date"));
        assert!(md.contains("## Report"));
        assert!(md.contains("**Average score: 4.0 / 5**"));
        assert!(md.contains("**Strengths**"));
        assert!(md.contains("**Top gaps**"));
        assert!(md.contains("**Practice plan**"));
        assert!(md.contains(EXPORT_WARNING));
    }

    #[test]
    fn all_sessions_export_has_every_session() {
        let md = export_all_markdown(&[detail("s_1", "First"), detail("s_2", "Second")]);
        assert!(md.contains("# GreenRoom session export"));
        assert!(md.contains("- Sessions: 2"));
        assert!(md.contains("# GreenRoom session: First"));
        assert!(md.contains("# GreenRoom session: Second"));
        assert!(md.contains(EXPORT_WARNING));
        assert!(export_all_markdown(&[]).contains("No sessions yet"));
    }

    #[test]
    fn filenames_are_safe() {
        let d = detail("s_abc123", "Mock: Dev / Role? *weird*");
        let name = single_session_filename(&d);
        assert!(name.starts_with("session-mock-dev-role-weird-s_abc123-"));
        assert!(name.ends_with(".md"));
        assert!(!name.contains('/') && !name.contains('*') && !name.contains('?'));
        assert!(all_sessions_filename().starts_with("greenroom-sessions-"));
    }

    #[test]
    fn write_export_creates_file_in_dir() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir()
            .join(format!("greenroom-export-{nanos}"))
            .join("exports");
        let path = write_export_file(&dir, "../../evil.md", "# Hello\n").unwrap();
        assert_eq!(path.parent().unwrap(), dir);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "# Hello\n");
        assert!(path.starts_with(&dir));
    }

    #[test]
    fn prep_pack_has_all_four_sections() {
        let story = Story {
            id: "st1".into(),
            title: "Deadline story".into(),
            tags: vec!["teamwork".into()],
            situation: "S".into(),
            task: "T".into(),
            action: "A".into(),
            result: "R".into(),
            draft: "Final draft.".into(),
            created_at: 1,
            updated_at: 1,
        };
        let question = Question {
            id: "q1".into(),
            text: "Tell me about a conflict.".into(),
            category: "behavioral".into(),
            role_group: "general".into(),
            difficulty: "medium".into(),
            custom: false,
            favorite: true,
            used_count: 2,
        };
        let answer = Answer {
            id: "a1".into(),
            text: "I listened first and then split the work.".into(),
            tags: vec!["conflict".into()],
            favorite: true,
            source_session_id: None,
            created_at: 1_700_000_000_000,
        };
        let note = Note {
            id: "n1".into(),
            session_id: "s1".into(),
            body: "Ask about the team size".into(),
            created_at: 1_700_000_000_000,
        };
        let md = export_prep_pack_markdown(&[story], &[question], &[answer], &[note]);
        assert!(md.starts_with("# GreenRoom prep pack"));
        assert!(md.contains("## STAR stories"));
        assert!(md.contains("### Deadline story"));
        assert!(md.contains("Final draft."));
        assert!(md.contains("## Favorite questions"));
        assert!(md.contains("Tell me about a conflict."));
        assert!(md.contains("## Saved answers"));
        assert!(md.contains("I listened first and then split the work."));
        assert!(md.contains("## Notes"));
        assert!(md.contains("Ask about the team size"));
        assert!(md.contains(EXPORT_WARNING));
        assert!(prep_pack_filename().starts_with("greenroom-prep-pack-"));
        assert!(prep_pack_filename().ends_with(".md"));
    }

    #[test]
    fn empty_prep_pack_is_valid_markdown() {
        let md = export_prep_pack_markdown(&[], &[], &[], &[]);
        assert!(md.contains("## STAR stories"));
        assert!(md.contains("## Favorite questions"));
        assert!(md.contains("## Saved answers"));
        assert!(md.contains("## Notes"));
        assert!(md.contains("_No stories saved._"));
        assert!(md.contains("_No favorite questions._"));
        assert!(md.contains("_No saved answers._"));
        assert!(md.contains("_No notes._"));
    }

    #[test]
    fn stories_export_contains_text() {
        let story = Story {
            id: "st1".into(),
            title: "Deadline story".into(),
            tags: vec!["teamwork".into()],
            situation: "S".into(),
            task: "T".into(),
            action: "A".into(),
            result: "R".into(),
            draft: "Final draft.".into(),
            created_at: 1,
            updated_at: 1,
        };
        let md = stories_markdown(&[story]);
        assert!(md.contains("## Deadline story"));
        assert!(md.contains("Tags: teamwork"));
        assert!(md.contains("Final draft."));
        assert!(md.contains(EXPORT_WARNING));
    }
}
