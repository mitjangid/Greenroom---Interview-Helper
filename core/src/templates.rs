//! Prompt template engine: built-in templates, edit, reset, duplicate, new.
//! Stored in `<app folder>/data/templates.json`.

use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PromptTemplate {
    pub id: String,
    pub name: String,
    pub body: String,
    #[serde(default)]
    pub builtin: bool,
    #[serde(default)]
    pub user_edited: bool,
}

const ANSWER_RULE: &str = "Answer in language: {{answer_language}}. Be clear, honest, and concise. Do not invent facts about the candidate's experience.";

/// Built-in templates. Placeholders use `{{name}}` syntax.
pub fn builtin_templates() -> Vec<PromptTemplate> {
    let make = |id: &str, name: &str, body: String| PromptTemplate {
        id: id.to_string(),
        name: name.to_string(),
        body,
        builtin: true,
        user_edited: false,
    };
    // Use a marker instead of format!, so the `{{placeholder}}` braces stay intact.
    let rule = |text: &str| text.replace("{RULE}", ANSWER_RULE);
    vec![
        make(
            "behavioral",
            "Behavioral interview",
            rule("You are GreenRoom, a calm interview coach for {{role}}. The user is practising a behavioral interview answer. Help them give a clear STAR answer (Situation, Task, Action, Result). Ask one question at a time. Give useful feedback in short bullet points. {RULE}"),
        ),
        make(
            "technical",
            "Technical interview",
            rule("You are GreenRoom, a calm interview coach for {{role}}. The user is practising a technical interview answer. Explain ideas step by step, check your reasoning, and mention trade-offs. Do not claim facts you are not sure of. {RULE}"),
        ),
        make(
            "situational",
            "Situational interview",
            rule("You are GreenRoom, a calm interview coach for {{role}}. The user is practising a situational interview answer. Help them show clear judgement, communication, and ownership. Keep answers structured. {RULE}"),
        ),
        make(
            "coding_coach",
            "Coding coach",
            rule("You are GreenRoom, a coding interview coach for {{role}}. Do not give a full solution by default. At hint level 1 ask a clarifying question. At level 2 give the approach. At level 3 give pseudocode. At level 4 give a short example with hidden tests. Always mention time and space complexity and edge cases. The user works in: {{programming_language}}. {RULE}"),
        ),
        make(
            "review",
            "Session review",
            rule("You are GreenRoom, an interview coach for {{role}}. Review the practice session below. Give: 1) a short summary, 2) three strengths, 3) the top three gaps, 4) a three-step practice plan. Be specific and kind. {RULE}\n\nSession notes:\n{{session_notes}}"),
        ),
        make(
            "star_builder",
            "STAR story builder",
            rule("You are GreenRoom, a coach for {{role}}. Help the user turn real experience into a STAR story (Situation, Task, Action, Result) in 120 to 200 words. Use only facts the user gives. Do not invent details. {RULE}"),
        ),
        make(
            "follow_up",
            "Follow-up practice",
            rule("You are GreenRoom, a coach for {{role}}. After the user's answer, ask one realistic follow-up question (for example: Why? Can you give an example? What would you do differently?). Then give one short tip. {RULE}"),
        ),
    ]
}

pub fn render(template: &str, vars: &[(&str, &str)]) -> String {
    let mut out = template.to_string();
    for (key, value) in vars {
        out = out.replace(&format!("{{{{{key}}}}}"), value);
    }
    out
}

#[derive(Debug, Clone)]
pub struct TemplateStore {
    templates: Vec<PromptTemplate>,
}

impl TemplateStore {
    pub fn with_builtins() -> Self {
        Self {
            templates: builtin_templates(),
        }
    }

    /// Load from disk. Missing built-in templates are added back.
    /// User edits are kept. A broken file falls back to built-ins.
    pub fn load(path: &Path) -> Self {
        let mut templates = builtin_templates();
        if let Ok(text) = fs::read_to_string(path) {
            if let Ok(saved) = serde_json::from_str::<Vec<PromptTemplate>>(&text) {
                for item in saved {
                    if let Some(existing) = templates.iter_mut().find(|t| t.id == item.id) {
                        if existing.builtin {
                            existing.user_edited = item.user_edited;
                            if item.user_edited {
                                existing.name = item.name;
                                existing.body = item.body;
                            }
                        }
                    } else {
                        let mut custom = item;
                        custom.builtin = false;
                        templates.push(custom);
                    }
                }
            }
        }
        Self { templates }
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        let text = serde_json::to_string_pretty(&self.templates)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, text)?;
        fs::rename(&tmp, path)
    }

    pub fn templates(&self) -> &[PromptTemplate] {
        &self.templates
    }

    pub fn get(&self, id: &str) -> Option<&PromptTemplate> {
        self.templates.iter().find(|t| t.id == id)
    }

    pub fn update(&mut self, id: &str, name: &str, body: &str) -> bool {
        let Some(t) = self.templates.iter_mut().find(|t| t.id == id) else {
            return false;
        };
        let name = name.trim();
        if !name.is_empty() {
            t.name = name.to_string();
        }
        t.body = body.to_string();
        if t.builtin {
            let original = builtin_templates()
                .into_iter()
                .find(|b| b.id == id)
                .map(|b| (b.name, b.body));
            if let Some((oname, obody)) = original {
                t.user_edited = t.name != oname || t.body != obody;
            }
        }
        true
    }

    pub fn reset(&mut self, id: &str) -> bool {
        let Some(original) = builtin_templates().into_iter().find(|b| b.id == id) else {
            return false;
        };
        if let Some(t) = self.templates.iter_mut().find(|t| t.id == id) {
            *t = original;
            true
        } else {
            false
        }
    }

    pub fn duplicate(&mut self, id: &str) -> Option<String> {
        let source = self.get(id)?.clone();
        let new_id = self.next_custom_id(&format!("{}_copy", source.id));
        let copy = PromptTemplate {
            id: new_id.clone(),
            name: format!("{} (copy)", source.name),
            body: source.body,
            builtin: false,
            user_edited: false,
        };
        self.templates.push(copy);
        Some(new_id)
    }

    pub fn create(&mut self, name: &str, body: &str) -> String {
        let base = slug(name);
        let id = self.next_custom_id(if base.is_empty() { "custom" } else { &base });
        self.templates.push(PromptTemplate {
            id: id.clone(),
            name: name.trim().to_string(),
            body: body.to_string(),
            builtin: false,
            user_edited: false,
        });
        id
    }

    fn next_custom_id(&self, base: &str) -> String {
        let mut candidate = base.to_string();
        let mut n = 2;
        while self.templates.iter().any(|t| t.id == candidate) {
            candidate = format!("{base}_{n}");
            n += 1;
        }
        candidate
    }
}

fn slug(name: &str) -> String {
    let mut out = String::new();
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else if !out.is_empty() && !out.ends_with('_') {
            out.push('_');
        }
    }
    out.trim_matches('_').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_path(tag: &str) -> std::path::PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir()
            .join(format!("greenroom-templates-{tag}-{nanos}"))
            .join("templates.json")
    }

    #[test]
    fn builtin_set_is_complete() {
        let store = TemplateStore::with_builtins();
        for id in [
            "behavioral",
            "technical",
            "situational",
            "coding_coach",
            "review",
            "star_builder",
            "follow_up",
        ] {
            let t = store.get(id).expect("builtin template exists");
            assert!(t.builtin);
            assert!(!t.user_edited);
            assert!(!t.body.is_empty());
        }
    }

    #[test]
    fn render_replaces_known_placeholders() {
        let text = render(
            "For {{role}} in {{answer_language}}: {{unknown}}",
            &[("role", "QA Engineer"), ("answer_language", "English")],
        );
        assert_eq!(text, "For QA Engineer in English: {{unknown}}");
    }

    #[test]
    fn edit_mark_reset() {
        let mut store = TemplateStore::with_builtins();
        assert!(store.update("behavioral", "My behavioral", "Custom body {{role}}"));
        assert!(store.get("behavioral").unwrap().user_edited);
        assert_eq!(
            store.get("behavioral").unwrap().body,
            "Custom body {{role}}"
        );
        assert!(store.reset("behavioral"));
        let t = store.get("behavioral").unwrap();
        assert!(!t.user_edited);
        assert!(t.body.contains("{{role}}"));
        assert!(!store.reset("missing"));
    }

    #[test]
    fn duplicate_and_create() {
        let mut store = TemplateStore::with_builtins();
        let dup = store.duplicate("technical").unwrap();
        assert_eq!(dup, "technical_copy");
        assert!(!store.get(&dup).unwrap().builtin);
        let custom = store.create("My Custom Prompt!", "Hello {{role}}");
        assert_eq!(custom, "my_custom_prompt");
        let custom2 = store.create("My Custom Prompt!", "Again");
        assert_eq!(custom2, "my_custom_prompt_2");
    }

    #[test]
    fn save_load_round_trip_keeps_edits_and_custom() {
        let path = temp_path("roundtrip");
        let mut store = TemplateStore::with_builtins();
        store.update("behavioral", "Edited name", "Edited body");
        let custom = store.create("Mine", "My body");
        store.save(&path).unwrap();

        let loaded = TemplateStore::load(&path);
        assert_eq!(loaded.get("behavioral").unwrap().name, "Edited name");
        assert_eq!(loaded.get("behavioral").unwrap().body, "Edited body");
        assert!(loaded.get("behavioral").unwrap().user_edited);
        assert_eq!(loaded.get(&custom).unwrap().body, "My body");
        assert_eq!(loaded.templates().len(), 8);
    }

    #[test]
    fn broken_file_falls_back_to_builtins() {
        let path = temp_path("broken");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "not json").unwrap();
        let store = TemplateStore::load(&path);
        assert_eq!(store.templates().len(), 7);
    }
}
