//! Answer language helpers. The answer language is separate from the UI
//! language. Prompts include the chosen language.

/// True when the language is written right to left.
pub fn is_rtl(language: &str) -> bool {
    let lower = language.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return false;
    }
    let names = [
        "arabic", "hebrew", "persian", "farsi", "urdu", "pashto", "sindhi", "yiddish", "dari",
        "kurdish", "sorani",
    ];
    if names.iter().any(|name| lower.contains(name)) {
        return true;
    }
    lower
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|token| {
            matches!(
                token,
                "ar" | "he" | "fa" | "ur" | "ps" | "yi" | "sd" | "ckb"
            )
        })
}

/// Instruction text for prompts that names the answer language.
pub fn language_instruction(language: &str) -> String {
    let language = language.trim();
    let language = if language.is_empty() {
        "English"
    } else {
        language
    };
    format!("Write the full answer in {language}. Use {language} for all headings and lists.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rtl_languages_are_detected() {
        assert!(is_rtl("Arabic"));
        assert!(is_rtl("ar"));
        assert!(is_rtl("fa-IR"));
        assert!(is_rtl("Hebrew"));
        assert!(is_rtl("Urdu"));
        assert!(is_rtl("Persian"));
    }

    #[test]
    fn ltr_languages_are_not_rtl() {
        assert!(!is_rtl("English"));
        assert!(!is_rtl("Spanish"));
        assert!(!is_rtl("Hindi"));
        assert!(!is_rtl(""));
        assert!(!is_rtl("German"));
    }

    #[test]
    fn instruction_names_the_language() {
        let text = language_instruction("Hindi");
        assert!(text.contains("Hindi"));
        assert!(language_instruction("  ").contains("English"));
    }
}
