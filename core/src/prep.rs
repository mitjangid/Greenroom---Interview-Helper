//! Resume and job description input: size cap, tailored prep prompt, parser,
//! and preview of the exact text sent.

use crate::gateway::ChatMessage;

pub const MAX_DOC_CHARS: usize = 50_000;
pub const DOC_KINDS: [&str; 2] = ["resume", "job_description"];

pub fn doc_kind_label(kind: &str) -> &'static str {
    match kind {
        "resume" => "Resume",
        "job_description" => "Job description",
        _ => "Document",
    }
}

/// Cap a document to the size limit. Returns the text and whether it was cut.
pub fn cap_document(text: &str) -> (String, bool) {
    let char_count = text.chars().count();
    if char_count <= MAX_DOC_CHARS {
        (text.to_string(), false)
    } else {
        let cut: String = text.chars().take(MAX_DOC_CHARS).collect();
        (cut, true)
    }
}

/// The exact user text sent for tailored prep. The UI shows this as a preview.
pub fn preview_text(resume: &str, job_description: &str) -> String {
    let (resume, _) = cap_document(resume.trim());
    let (jd, _) = cap_document(job_description.trim());
    format!(
        "RESUME:\n{}\n\nJOB DESCRIPTION:\n{}",
        if resume.is_empty() { "(none)" } else { &resume },
        if jd.is_empty() { "(none)" } else { &jd }
    )
}

pub fn build_tailored_prompt(
    resume: &str,
    job_description: &str,
    role: &str,
    language: &str,
) -> Vec<ChatMessage> {
    let role = role.trim();
    let role = if role.is_empty() {
        "the candidate"
    } else {
        role
    };
    let system = format!(
        "You are GreenRoom, an interview coach. Based only on the resume and job description below, write 3 likely interview questions and 3 talking points for {role}. Use these headings exactly:\nQUESTIONS:\n1. <question>\nTALKING POINTS:\n1. <point>\nDo not invent facts that are not in the text. Answer in language: {language}."
    );
    vec![
        ChatMessage::system(system),
        ChatMessage::user(preview_text(resume, job_description)),
    ]
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TailoredPrep {
    pub questions: Vec<String>,
    pub talking_points: Vec<String>,
    pub raw: String,
    pub parsed: bool,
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

/// Parse the tailored prep reply. If the headings are missing, keep the raw
/// text and mark `parsed = false`.
pub fn parse_tailored_response(raw: &str) -> TailoredPrep {
    let trimmed = raw.trim();
    let mut section = "";
    let mut questions: Vec<String> = Vec::new();
    let mut talking_points: Vec<String> = Vec::new();
    for line in trimmed.lines() {
        let clean = line.trim().trim_start_matches(['#', '*', '_', ' ']).trim();
        let lower = clean.to_ascii_lowercase();
        if lower.starts_with("questions") {
            section = "questions";
            let after = clean.split_once(':').map(|(_, v)| v.trim()).unwrap_or("");
            if !after.is_empty() {
                questions.push(strip_item(after));
            }
            continue;
        }
        if lower.starts_with("talking points") || lower.starts_with("talking_points") {
            section = "points";
            let after = clean.split_once(':').map(|(_, v)| v.trim()).unwrap_or("");
            if !after.is_empty() {
                talking_points.push(strip_item(after));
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
            "questions" => questions.push(item),
            "points" => talking_points.push(item),
            _ => {}
        }
    }
    questions.retain(|q| !q.is_empty());
    talking_points.retain(|p| !p.is_empty());
    let parsed = !questions.is_empty() && !talking_points.is_empty();
    TailoredPrep {
        questions: questions.into_iter().take(6).collect(),
        talking_points: talking_points.into_iter().take(6).collect(),
        raw: trimmed.to_string(),
        parsed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cap_document_cuts_at_limit() {
        let short = "a".repeat(100);
        let (text, cut) = cap_document(&short);
        assert!(!cut);
        assert_eq!(text.len(), 100);
        let long = "b".repeat(MAX_DOC_CHARS + 500);
        let (text, cut) = cap_document(&long);
        assert!(cut);
        assert_eq!(text.chars().count(), MAX_DOC_CHARS);
    }

    #[test]
    fn prompt_contains_text_and_language() {
        let msgs = build_tailored_prompt(
            "Five years of Rust and SQL.",
            "Looking for a backend engineer with Rust.",
            "Backend Engineer",
            "English",
        );
        assert!(msgs[0].content.contains("QUESTIONS:"));
        assert!(msgs[0].content.contains("TALKING POINTS:"));
        assert!(msgs[0].content.contains("English"));
        assert!(msgs[0].content.contains("Backend Engineer"));
        assert!(msgs[1].content.contains("Five years of Rust and SQL."));
        assert!(msgs[1].content.contains("Looking for a backend engineer"));
        assert_eq!(
            msgs[1].content,
            preview_text(
                "Five years of Rust and SQL.",
                "Looking for a backend engineer with Rust."
            )
        );
    }

    #[test]
    fn preview_handles_empty_documents() {
        let preview = preview_text("", "  ");
        assert!(preview.contains("(none)"));
        let msgs = build_tailored_prompt("", "", "", "Hindi");
        assert_eq!(msgs[1].content, preview);
        assert!(msgs[0].content.contains("Hindi"));
    }

    #[test]
    fn parse_valid_tailored_reply() {
        let raw = "## QUESTIONS:\n1. How did you use Rust in production?\n2. Tell me about a hard SQL problem.\n3. Why this role?\n\n## TALKING POINTS\n- Link your Rust work to the backend role.\n- Mention the SQL tuning result.\n- Ask about the team roadmap.";
        let prep = parse_tailored_response(raw);
        assert!(prep.parsed);
        assert_eq!(prep.questions.len(), 3);
        assert_eq!(prep.questions[0], "How did you use Rust in production?");
        assert_eq!(prep.talking_points.len(), 3);
        assert_eq!(prep.talking_points[2], "Ask about the team roadmap.");
    }

    #[test]
    fn parse_malformed_keeps_raw() {
        let raw = "Here are some ideas: talk about Rust and SQL.";
        let prep = parse_tailored_response(raw);
        assert!(!prep.parsed);
        assert_eq!(prep.raw, raw);
        assert!(prep.questions.is_empty());
        assert!(prep.talking_points.is_empty());
    }
}
