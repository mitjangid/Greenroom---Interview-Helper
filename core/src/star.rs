//! STAR story builder flow: Situation, Task, Action, Result, then a final
//! 120-200 word draft in the chosen language.

use crate::db::Story;
use crate::gateway::ChatMessage;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StarStep {
    Situation,
    Task,
    Action,
    Result,
}

impl StarStep {
    pub fn all() -> [StarStep; 4] {
        [
            StarStep::Situation,
            StarStep::Task,
            StarStep::Action,
            StarStep::Result,
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Situation => "Situation",
            Self::Task => "Task",
            Self::Action => "Action",
            Self::Result => "Result",
        }
    }

    pub fn prompt(self) -> &'static str {
        match self {
            Self::Situation => {
                "What was the situation? Describe the place, the people, and what was at stake."
            }
            Self::Task => {
                "What was your task? What were you asked to do, or what did you decide to do?"
            }
            Self::Action => "What action did you take? List the steps you took and why.",
            Self::Result => "What was the result? Give numbers or clear outcomes if you can.",
        }
    }

    pub fn index(self) -> usize {
        match self {
            Self::Situation => 0,
            Self::Task => 1,
            Self::Action => 2,
            Self::Result => 3,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StarAnswers {
    pub topic: String,
    pub situation: String,
    pub task: String,
    pub action: String,
    pub result: String,
}

impl StarAnswers {
    pub fn get(&self, step: StarStep) -> &str {
        match step {
            StarStep::Situation => &self.situation,
            StarStep::Task => &self.task,
            StarStep::Action => &self.action,
            StarStep::Result => &self.result,
        }
    }

    pub fn get_mut(&mut self, step: StarStep) -> &mut String {
        match step {
            StarStep::Situation => &mut self.situation,
            StarStep::Task => &mut self.task,
            StarStep::Action => &mut self.action,
            StarStep::Result => &mut self.result,
        }
    }

    pub fn is_complete(&self) -> bool {
        StarStep::all()
            .iter()
            .all(|step| !self.get(*step).trim().is_empty())
    }
}

/// Stepwise flow: one step at a time in the order S, T, A, R.
#[derive(Debug, Clone)]
pub struct StarFlow {
    step: StarStep,
}

impl Default for StarFlow {
    fn default() -> Self {
        Self::new()
    }
}

impl StarFlow {
    pub fn new() -> Self {
        Self {
            step: StarStep::Situation,
        }
    }

    pub fn step(&self) -> StarStep {
        self.step
    }

    pub fn position(&self) -> usize {
        self.step.index() + 1
    }

    pub fn is_last(&self) -> bool {
        self.step == StarStep::Result
    }

    /// Move to the next step. Returns false when already on Result.
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> bool {
        let idx = self.step.index();
        if idx >= 3 {
            false
        } else {
            self.step = StarStep::all()[idx + 1];
            true
        }
    }

    /// Move back one step. Returns false when already on Situation.
    pub fn back(&mut self) -> bool {
        let idx = self.step.index();
        if idx == 0 {
            false
        } else {
            self.step = StarStep::all()[idx - 1];
            true
        }
    }

    pub fn reset(&mut self) {
        self.step = StarStep::Situation;
    }
}

/// Prompt for the final 120-200 word story draft.
pub fn build_story_prompt(answers: &StarAnswers, language: &str) -> Vec<ChatMessage> {
    let system = format!(
        "You are GreenRoom, an interview coach. Write one clear STAR story (Situation, Task, Action, Result) in 120 to 200 words. Use only facts the user gives. Do not invent details, numbers, or names. Use the first person. Answer in language: {language}. Return the story text only."
    );
    let user = format!(
        "Topic or interview question: {}\n\nSituation: {}\nTask: {}\nAction: {}\nResult: {}",
        answers.topic.trim(),
        answers.situation.trim(),
        answers.task.trim(),
        answers.action.trim(),
        answers.result.trim()
    );
    vec![ChatMessage::system(system), ChatMessage::user(user)]
}

/// Local draft used when the model is not available. The user can edit it.
pub fn fallback_draft(answers: &StarAnswers) -> String {
    format!(
        "Situation: {}\n\nTask: {}\n\nAction: {}\n\nResult: {}",
        answers.situation.trim(),
        answers.task.trim(),
        answers.action.trim(),
        answers.result.trim()
    )
}

/// Format a saved story as context for a mock answer or prompt.
pub fn story_context(story: &Story) -> String {
    let body = if !story.draft.trim().is_empty() {
        story.draft.trim().to_string()
    } else {
        format!(
            "Situation: {}\nTask: {}\nAction: {}\nResult: {}",
            story.situation.trim(),
            story.task.trim(),
            story.action.trim(),
            story.result.trim()
        )
    };
    format!("{}: {}", story.title.trim(), body)
}

pub fn parse_tags(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for raw in text.split(',') {
        let tag = raw.trim().trim_start_matches('#').trim();
        if tag.is_empty() {
            continue;
        }
        if !out.iter().any(|t| t.eq_ignore_ascii_case(tag)) {
            out.push(tag.to_string());
        }
    }
    out
}

pub fn join_tags(tags: &[String]) -> String {
    tags.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_story() -> Story {
        Story {
            id: "st_1".into(),
            title: "Conflict on a deadline".into(),
            tags: vec!["conflict".into(), "teamwork".into()],
            situation: "Two teams wanted the same release slot.".into(),
            task: "I had to find a plan both teams could accept.".into(),
            action: "I ran a short meeting and split the release.".into(),
            result: "Both shipped on time.".into(),
            draft: String::new(),
            created_at: 1,
            updated_at: 1,
        }
    }

    #[test]
    fn star_flow_goes_in_order() {
        let mut flow = StarFlow::new();
        assert_eq!(flow.step(), StarStep::Situation);
        assert_eq!(flow.position(), 1);
        assert!(!flow.back());
        assert!(flow.next());
        assert_eq!(flow.step(), StarStep::Task);
        assert!(flow.next());
        assert_eq!(flow.step(), StarStep::Action);
        assert!(flow.next());
        assert_eq!(flow.step(), StarStep::Result);
        assert!(flow.is_last());
        assert_eq!(flow.position(), 4);
        assert!(!flow.next());
        assert!(flow.back());
        assert_eq!(flow.step(), StarStep::Action);
        flow.reset();
        assert_eq!(flow.step(), StarStep::Situation);
    }

    #[test]
    fn answers_complete_only_when_all_steps_filled() {
        let mut a = StarAnswers::default();
        assert!(!a.is_complete());
        for step in StarStep::all() {
            *a.get_mut(step) = format!("{} text", step.label());
        }
        assert!(a.is_complete());
        a.result = "  ".into();
        assert!(!a.is_complete());
    }

    #[test]
    fn story_prompt_uses_facts_and_language() {
        let answers = StarAnswers {
            topic: "Tell me about a conflict".into(),
            situation: "S1".into(),
            task: "T1".into(),
            action: "A1".into(),
            result: "R1".into(),
        };
        let msgs = build_story_prompt(&answers, "Spanish");
        assert!(msgs[0].content.contains("120 to 200 words"));
        assert!(msgs[0].content.contains("Spanish"));
        assert!(msgs[0].content.contains("Do not invent"));
        assert!(msgs[1].content.contains("S1"));
        assert!(msgs[1].content.contains("R1"));
        assert!(msgs[1].content.contains("Tell me about a conflict"));
    }

    #[test]
    fn fallback_draft_contains_all_parts() {
        let answers = StarAnswers {
            situation: "S".into(),
            task: "T".into(),
            action: "A".into(),
            result: "R".into(),
            ..Default::default()
        };
        let draft = fallback_draft(&answers);
        assert!(draft.contains("Situation: S"));
        assert!(draft.contains("Result: R"));
    }

    #[test]
    fn story_context_prefers_draft() {
        let s = sample_story();
        let ctx = story_context(&s);
        assert!(ctx.contains("Conflict on a deadline"));
        assert!(ctx.contains("Two teams wanted the same release slot."));
        let mut s2 = s.clone();
        s2.draft = "Final edited story.".into();
        assert!(story_context(&s2).ends_with("Final edited story."));
    }

    #[test]
    fn tags_parse_and_join() {
        assert_eq!(
            parse_tags(" conflict, teamwork , #conflict, , deadline "),
            vec![
                "conflict".to_string(),
                "teamwork".to_string(),
                "deadline".to_string()
            ]
        );
        assert_eq!(join_tags(&["a".into(), "b".into()]), "a, b");
        assert!(parse_tags(" , ").is_empty());
    }
}
