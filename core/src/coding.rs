//! Coding coach: hint levels 1-4 and code review prompt/parser.

use crate::gateway::ChatMessage;

pub const HINT_LEVELS: [u8; 4] = [1, 2, 3, 4];

pub fn hint_level_label(level: u8) -> &'static str {
    match level {
        1 => "1 - Clarifying question",
        2 => "2 - Approach",
        3 => "3 - Pseudocode",
        4 => "4 - Full example",
        _ => "2 - Approach",
    }
}

/// The rule for each hint level. Level 1 must not give the approach; level 2
/// gives the approach without code; level 4 gives a full example.
pub fn hint_level_rule(level: u8) -> &'static str {
    match level {
        1 => "Ask one clarifying question about the problem. Do NOT give the approach, hints, pseudocode, or code.",
        2 => "Explain the approach in 2 to 4 sentences. Do NOT give code or pseudocode. Mention time complexity, space complexity, and one edge case.",
        3 => "Give clear pseudocode for the approach. Do NOT give a full solution in a real programming language. Mention time complexity, space complexity, and edge cases.",
        _ => "Give a short working example in the chosen language with a brief explanation. Mention time complexity, space complexity, and edge cases. Label it as a draft to verify.",
    }
}

pub fn build_hint_prompt(
    language: &str,
    level: u8,
    problem: &str,
    answer_language: &str,
) -> Vec<ChatMessage> {
    let level = if HINT_LEVELS.contains(&level) {
        level
    } else {
        2
    };
    let language = language.trim();
    let language = if language.is_empty() {
        "a language of your choice"
    } else {
        language
    };
    let system = format!(
        "You are GreenRoom, a coding interview coach. The user works in: {language}. Hint level {level}: {}. Answer in language: {answer_language}. Be clear and honest. Do not invent facts.",
        hint_level_rule(level)
    );
    let user = format!("Coding problem:\n{}", problem.trim());
    vec![ChatMessage::system(system), ChatMessage::user(user)]
}

pub fn build_code_review_prompt(
    language: &str,
    code: &str,
    answer_language: &str,
) -> Vec<ChatMessage> {
    let language = language.trim();
    let language = if language.is_empty() {
        "a language of your choice"
    } else {
        language
    };
    let system = format!(
        "You are GreenRoom, a coding interview coach. Review the code below. Use these headings exactly:\nCORRECTNESS:\n- <issue>\nTIME COMPLEXITY: <big-O and why>\nSPACE COMPLEXITY: <big-O and why>\nEDGE CASES:\n- <case>\nIMPROVEMENT: <one improvement>\nReport correctness issues, time and space complexity, edge cases, and one improvement. Label the output as a draft to verify. Answer in language: {answer_language}."
    );
    let user = format!(
        "Language: {language}\n\nCode:\n```{language}\n{}\n```",
        code.trim()
    );
    vec![ChatMessage::system(system), ChatMessage::user(user)]
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CodeReview {
    pub correctness: Vec<String>,
    pub time_complexity: String,
    pub space_complexity: String,
    pub edge_cases: Vec<String>,
    pub improvement: String,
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

/// Parse a code review reply. If the required sections are missing, keep the
/// raw text and mark `parsed = false`.
pub fn parse_code_review(raw: &str) -> CodeReview {
    let trimmed = raw.trim();
    let mut section = "";
    let mut correctness: Vec<String> = Vec::new();
    let mut time_complexity = String::new();
    let mut space_complexity = String::new();
    let mut edge_cases: Vec<String> = Vec::new();
    let mut improvement = String::new();

    for line in trimmed.lines() {
        let clean = line.trim().trim_start_matches(['#', '*', '_', ' ']).trim();
        let lower = clean.to_ascii_lowercase();
        let heading = if lower.starts_with("correctness") {
            Some("correctness")
        } else if lower.starts_with("time complexity") {
            Some("time")
        } else if lower.starts_with("space complexity") {
            Some("space")
        } else if lower.starts_with("edge cases") {
            Some("edge")
        } else if lower.starts_with("improvement") {
            Some("improvement")
        } else {
            None
        };
        if let Some(h) = heading {
            let after = clean.split_once(':').map(|(_, v)| v.trim()).unwrap_or("");
            section = h;
            if !after.is_empty() {
                match h {
                    "correctness" => correctness.push(strip_item(after)),
                    "time" => time_complexity = after.to_string(),
                    "space" => space_complexity = after.to_string(),
                    "edge" => edge_cases.push(strip_item(after)),
                    "improvement" => improvement = after.to_string(),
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
            "correctness" => correctness.push(item),
            "time" => {
                if !time_complexity.is_empty() {
                    time_complexity.push(' ');
                }
                time_complexity.push_str(clean);
            }
            "space" => {
                if !space_complexity.is_empty() {
                    space_complexity.push(' ');
                }
                space_complexity.push_str(clean);
            }
            "edge" => edge_cases.push(item),
            "improvement" => {
                if !improvement.is_empty() {
                    improvement.push(' ');
                }
                improvement.push_str(&item);
            }
            _ => {}
        }
    }
    correctness.retain(|s| !s.is_empty());
    edge_cases.retain(|s| !s.is_empty());
    let parsed = !time_complexity.trim().is_empty()
        && !space_complexity.trim().is_empty()
        && !edge_cases.is_empty()
        && (!correctness.is_empty() || !improvement.trim().is_empty());
    CodeReview {
        correctness,
        time_complexity: time_complexity.trim().to_string(),
        space_complexity: space_complexity.trim().to_string(),
        edge_cases,
        improvement: improvement.trim().to_string(),
        raw: trimmed.to_string(),
        parsed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hint_level_rules_match_acceptance() {
        let l1 = build_hint_prompt("Python", 1, "Two Sum", "English");
        assert!(l1[0].content.contains("Do NOT give the approach"));
        assert!(l1[0].content.contains("Hint level 1"));
        let l2 = build_hint_prompt("Python", 2, "Two Sum", "English");
        assert!(l2[0].content.contains("Explain the approach"));
        assert!(l2[0].content.contains("Do NOT give code or pseudocode"));
        assert!(l2[0].content.contains("time complexity"));
        let l3 = build_hint_prompt("Python", 3, "Two Sum", "English");
        assert!(l3[0].content.contains("pseudocode"));
        assert!(l3[0].content.contains("Do NOT give a full solution"));
        let l4 = build_hint_prompt("Python", 4, "Two Sum", "English");
        assert!(l4[0]
            .content
            .contains("working example in the chosen language"));
        assert!(l4[0].content.contains("Python"));
        assert!(l4[1].content.contains("Two Sum"));
        // Unknown level falls back to 2.
        let bad = build_hint_prompt("", 9, "Q", "Hindi");
        assert!(bad[0].content.contains("Hint level 2"));
        assert!(bad[0].content.contains("Hindi"));
        assert!(bad[0].content.contains("a language of your choice"));
    }

    #[test]
    fn code_review_prompt_has_code_and_rules() {
        let msgs =
            build_code_review_prompt("Rust", "fn add(a: i32, b: i32) -> i32 { a + b }", "English");
        let all = format!("{} {}", msgs[0].content, msgs[1].content);
        assert!(all.contains("CORRECTNESS:"));
        assert!(all.contains("TIME COMPLEXITY:"));
        assert!(all.contains("SPACE COMPLEXITY:"));
        assert!(all.contains("EDGE CASES:"));
        assert!(all.contains("IMPROVEMENT:"));
        assert!(all.contains("draft"));
        assert!(all.contains("fn add(a: i32, b: i32) -> i32 { a + b }"));
        assert!(all.contains("Language: Rust"));
    }

    #[test]
    fn parse_valid_code_review() {
        let raw = "## CORRECTNESS\n- The loop skips the last item.\n- No input check for null.\n\n**TIME COMPLEXITY:** O(n) because it scans the list once.\n\n**SPACE COMPLEXITY:** O(1), only two variables.\n\n## EDGE CASES\n- Empty list\n- One item\n\n## IMPROVEMENT\nUse a single pass with two pointers.";
        let review = parse_code_review(raw);
        assert!(review.parsed, "{review:?}");
        assert_eq!(review.correctness.len(), 2);
        assert!(review.correctness[0].contains("skips the last item"));
        assert!(review.time_complexity.contains("O(n)"));
        assert!(review.space_complexity.contains("O(1)"));
        assert_eq!(
            review.edge_cases,
            vec!["Empty list".to_string(), "One item".to_string()]
        );
        assert!(review.improvement.contains("two pointers"));
    }

    #[test]
    fn parse_malformed_code_review_keeps_raw() {
        let raw = "Looks fine to me!";
        let review = parse_code_review(raw);
        assert!(!review.parsed);
        assert_eq!(review.raw, raw);
        assert!(review.time_complexity.is_empty());
        // Missing edge cases is not parsed.
        let partial = parse_code_review(
            "CORRECTNESS: ok\nTIME COMPLEXITY: O(1)\nSPACE COMPLEXITY: O(1)\nIMPROVEMENT: none",
        );
        assert!(!partial.parsed);
        assert_eq!(
            partial.raw,
            "CORRECTNESS: ok\nTIME COMPLEXITY: O(1)\nSPACE COMPLEXITY: O(1)\nIMPROVEMENT: none"
        );
    }
}
