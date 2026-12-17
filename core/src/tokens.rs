//! Token estimate and context trimming.
//! Estimate rule: about 4 characters per token. This is a safety heuristic,
//! not an exact tokenizer.

use crate::gateway::ChatMessage;

pub fn estimate_tokens(text: &str) -> u32 {
    if text.trim().is_empty() {
        return 0;
    }
    let chars = text.chars().count() as u32;
    chars.div_ceil(4).max(1)
}

pub fn estimate_messages_tokens(messages: &[ChatMessage]) -> u32 {
    messages
        .iter()
        .map(|m| estimate_tokens(&m.content) + 4)
        .sum()
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrimResult<T> {
    pub value: T,
    pub trimmed: bool,
    pub dropped: usize,
}

/// Cut text to a character budget (about `max_tokens * 4`). Keeps the start.
pub fn trim_text(text: &str, max_tokens: u32) -> TrimResult<String> {
    let max_chars = (max_tokens as usize).saturating_mul(4).max(1);
    let char_count = text.chars().count();
    if char_count <= max_chars {
        return TrimResult {
            value: text.to_string(),
            trimmed: false,
            dropped: 0,
        };
    }
    let kept: String = text.chars().take(max_chars).collect();
    TrimResult {
        value: kept,
        trimmed: true,
        dropped: 1,
    }
}

/// Keep the newest messages that fit in `max_tokens`. The newest message is
/// always kept; if it alone is too big, its text is cut from the end.
pub fn trim_messages(messages: &[ChatMessage], max_tokens: u32) -> TrimResult<Vec<ChatMessage>> {
    if messages.is_empty() {
        return TrimResult {
            value: Vec::new(),
            trimmed: false,
            dropped: 0,
        };
    }
    let budget = max_tokens.max(64);
    let mut kept_rev: Vec<ChatMessage> = Vec::new();
    let mut used = 0u32;
    let mut dropped = 0usize;

    for msg in messages.iter().rev() {
        let cost = estimate_tokens(&msg.content) + 4;
        if kept_rev.is_empty() {
            if cost > budget {
                let allowed = budget.saturating_sub(4).max(1);
                let cut = trim_text(&msg.content, allowed);
                kept_rev.push(ChatMessage {
                    role: msg.role.clone(),
                    content: cut.value,
                });
                if cut.trimmed {
                    dropped += 1;
                }
            } else {
                kept_rev.push(msg.clone());
                used += cost;
            }
        } else if used + cost <= budget {
            kept_rev.push(msg.clone());
            used += cost;
        } else {
            dropped += 1;
        }
    }
    kept_rev.reverse();
    TrimResult {
        value: kept_rev,
        trimmed: dropped > 0,
        dropped,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn msg(role: &str, content: &str) -> ChatMessage {
        ChatMessage {
            role: role.into(),
            content: content.into(),
        }
    }

    #[test]
    fn token_estimate_basics() {
        assert_eq!(estimate_tokens(""), 0);
        assert_eq!(estimate_tokens("   "), 0);
        assert_eq!(estimate_tokens("a"), 1);
        assert_eq!(estimate_tokens("abcdefgh"), 2);
        assert!(estimate_tokens("hello world") >= 2);
    }

    #[test]
    fn trim_text_keeps_short_text() {
        let r = trim_text("hello", 100);
        assert!(!r.trimmed);
        assert_eq!(r.value, "hello");
    }

    #[test]
    fn trim_text_cuts_long_text() {
        let long = "a".repeat(1000);
        let r = trim_text(&long, 10);
        assert!(r.trimmed);
        assert_eq!(r.value.chars().count(), 40);
    }

    #[test]
    fn trim_messages_keeps_newest_within_budget() {
        let messages = vec![
            msg("user", &"old ".repeat(200)),
            msg("assistant", &"mid ".repeat(200)),
            msg("user", "new question"),
        ];
        let r = trim_messages(&messages, 64);
        assert!(r.trimmed);
        assert_eq!(r.value.last().unwrap().content, "new question");
        assert!(r.value.len() < 3);
    }

    #[test]
    fn trim_messages_no_trim_when_it_fits() {
        let messages = vec![msg("user", "hi"), msg("assistant", "hello")];
        let r = trim_messages(&messages, 1000);
        assert!(!r.trimmed);
        assert_eq!(r.value, messages);
        assert_eq!(r.dropped, 0);
    }

    #[test]
    fn oversized_last_message_is_cut_not_dropped() {
        let messages = vec![msg("user", &"x".repeat(4000))];
        let r = trim_messages(&messages, 100);
        assert!(r.trimmed);
        assert_eq!(r.value.len(), 1);
        assert!(r.value[0].content.chars().count() <= 400);
    }
}
