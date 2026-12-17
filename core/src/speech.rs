//! Local speech feedback: pace (words per minute), long pauses, and filler
//! words. Everything runs on this machine. No data leaves the app.

pub const DEFAULT_SILENCE_THRESHOLD: f32 = 0.01;
pub const DEFAULT_MIN_PAUSE_MS: u64 = 1500;

const FILLER_WORDS: [&str; 10] = [
    "um",
    "uh",
    "erm",
    "ah",
    "like",
    "actually",
    "basically",
    "literally",
    "so",
    "right",
];
const FILLER_PHRASES: [&str; 4] = ["you know", "i mean", "sort of", "kind of"];

#[derive(Debug, Clone, PartialEq)]
pub struct SpeechFeedback {
    pub words: u32,
    pub duration_ms: u64,
    pub wpm: f64,
    pub long_pauses: u32,
    pub filler_count: u32,
    pub fillers: Vec<(String, u32)>,
}

fn tokenize(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    for ch in text.chars() {
        if ch.is_alphanumeric() || ch == '\'' {
            current.push(ch.to_ascii_lowercase());
        } else if !current.is_empty() {
            out.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}

/// Analyze a transcript and its duration. Local only.
pub fn analyze_transcript(text: &str, duration_ms: u64) -> SpeechFeedback {
    let tokens = tokenize(text);
    let words = tokens.len() as u32;
    let wpm = if duration_ms > 0 {
        words as f64 / (duration_ms as f64 / 60_000.0)
    } else {
        0.0
    };

    let mut counts: Vec<(String, u32)> = Vec::new();
    let mut add = |name: &str| {
        if let Some(entry) = counts.iter_mut().find(|(n, _)| n == name) {
            entry.1 += 1;
        } else {
            counts.push((name.to_string(), 1));
        }
    };

    let mut i = 0;
    while i < tokens.len() {
        let mut matched_phrase = false;
        if i + 1 < tokens.len() {
            let pair = format!("{} {}", tokens[i], tokens[i + 1]);
            if FILLER_PHRASES.contains(&pair.as_str()) {
                add(&pair);
                i += 2;
                matched_phrase = true;
            }
        }
        if matched_phrase {
            continue;
        }
        if FILLER_WORDS.contains(&tokens[i].as_str()) {
            add(&tokens[i]);
        }
        i += 1;
    }

    let filler_count: u32 = counts.iter().map(|(_, c)| *c).sum();
    SpeechFeedback {
        words,
        duration_ms,
        wpm,
        long_pauses: 0,
        filler_count,
        fillers: counts,
    }
}

/// Count long pauses in a mono audio clip. A pause is a run of samples below
/// the silence threshold that lasts at least `min_pause_ms` and has speech
/// before and after it.
pub fn count_long_pauses(
    samples: &[f32],
    sample_rate: u32,
    silence_threshold: f32,
    min_pause_ms: u64,
) -> u32 {
    if sample_rate == 0 || samples.is_empty() {
        return 0;
    }
    let min_samples = (sample_rate as u64 * min_pause_ms / 1000).max(1) as usize;
    let mut pauses = 0u32;
    let mut seen_speech = false;
    let mut silence_run = 0usize;
    for &sample in samples {
        if sample.abs() < silence_threshold {
            if seen_speech {
                silence_run += 1;
            }
        } else {
            if seen_speech && silence_run >= min_samples {
                pauses += 1;
            }
            seen_speech = true;
            silence_run = 0;
        }
    }
    // A trailing silence is not a pause in the answer.
    pauses
}

/// One-line summary for the UI.
pub fn format_feedback(feedback: &SpeechFeedback) -> String {
    let seconds = feedback.duration_ms as f64 / 1000.0;
    let mut text = format!(
        "Pace: {:.0} words per minute ({} words in {:.1} s). Long pauses: {}. Filler words: {}.",
        feedback.wpm, feedback.words, seconds, feedback.long_pauses, feedback.filler_count
    );
    if !feedback.fillers.is_empty() {
        let list: Vec<String> = feedback
            .fillers
            .iter()
            .map(|(name, count)| format!("{name} x{count}"))
            .collect();
        text.push_str(&format!(" ({})", list.join(", ")));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sixty_second_clip_numbers_are_sane() {
        // 150 words in 60 seconds = 150 words per minute.
        let words: Vec<String> = (0..150).map(|i| format!("word{i}")).collect();
        let text = words.join(" ");
        let feedback = analyze_transcript(&text, 60_000);
        assert_eq!(feedback.words, 150);
        assert!((feedback.wpm - 150.0).abs() < 0.01);
        assert_eq!(feedback.filler_count, 0);
        assert_eq!(feedback.long_pauses, 0);
    }

    #[test]
    fn counts_filler_words_and_phrases() {
        let text = "Um, I think, you know, like, this is basically fine. Actually, um, you know.";
        let feedback = analyze_transcript(text, 10_000);
        assert_eq!(feedback.filler_count, 7);
        let get = |name: &str| {
            feedback
                .fillers
                .iter()
                .find(|(n, _)| n == name)
                .map(|(_, c)| *c)
                .unwrap_or(0)
        };
        assert_eq!(get("um"), 2);
        assert_eq!(get("you know"), 2);
        assert_eq!(get("like"), 1);
        assert_eq!(get("basically"), 1);
        assert_eq!(get("actually"), 1);
    }

    #[test]
    fn zero_duration_gives_zero_wpm() {
        let feedback = analyze_transcript("hello there", 0);
        assert_eq!(feedback.words, 2);
        assert_eq!(feedback.wpm, 0.0);
    }

    #[test]
    fn counts_long_pauses_only_between_speech() {
        let rate = 1000u32;
        let speech = vec![0.5f32; 1000];
        let short_pause = vec![0.0f32; 500];
        let long_pause = vec![0.0f32; 2000];
        // Leading and trailing silence must not count.
        let mut clip = vec![0.0f32; 3000];
        clip.extend_from_slice(&speech);
        clip.extend_from_slice(&short_pause);
        clip.extend_from_slice(&speech);
        clip.extend_from_slice(&long_pause);
        clip.extend_from_slice(&speech);
        clip.extend_from_slice(&long_pause);
        clip.extend_from_slice(&speech);
        clip.extend_from_slice(&vec![0.0f32; 3000]);
        let pauses =
            count_long_pauses(&clip, rate, DEFAULT_SILENCE_THRESHOLD, DEFAULT_MIN_PAUSE_MS);
        assert_eq!(pauses, 2);
    }

    #[test]
    fn format_feedback_has_all_numbers() {
        let mut feedback = analyze_transcript("um hello world", 30_000);
        feedback.long_pauses = 1;
        let text = format_feedback(&feedback);
        assert!(text.contains("words per minute"));
        assert!(text.contains("Long pauses: 1"));
        assert!(text.contains("Filler words: 1"));
        assert!(text.contains("um x1"));
    }
}
