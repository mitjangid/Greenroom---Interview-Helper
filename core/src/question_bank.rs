//! Question bank helpers: role groups, role detection, filtering.
//! Seed data lives in `question_seeds.rs`. The DB module stores and queries it.

use crate::db::Question;
use crate::question_seeds::SEED_QUESTIONS;

pub const CATEGORIES: [&str; 3] = ["behavioral", "technical", "situational"];
pub const DIFFICULTIES: [&str; 3] = ["easy", "medium", "hard"];
pub const ROLE_GROUPS: [&str; 12] = [
    "General",
    "Software Engineering",
    "Data & Analytics",
    "Product Management",
    "Design",
    "Marketing",
    "Sales",
    "Customer Success",
    "Finance",
    "HR & People",
    "Operations",
    "Project Management",
];

/// Map a free-text role name to one of the role groups.
pub fn role_group_for_role(role: &str) -> &'static str {
    let r = role.to_ascii_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| r.contains(w));
    if has(&[
        "data",
        "analytics",
        "machine learning",
        "ml ",
        "scientist",
        "statistic",
    ]) {
        "Data & Analytics"
    } else if has(&[
        "software",
        "developer",
        "programmer",
        "engineer",
        "devops",
        "sre",
        "qa",
        "tester",
    ]) {
        "Software Engineering"
    } else if has(&["product manager", "product owner", "product"]) {
        "Product Management"
    } else if has(&["design", "ux", "ui "]) {
        "Design"
    } else if has(&["marketing", "growth", "brand"]) {
        "Marketing"
    } else if has(&["sales", "account executive"]) {
        "Sales"
    } else if has(&["customer", "support", "success"]) {
        "Customer Success"
    } else if has(&["financ", "account", "audit"]) {
        "Finance"
    } else if has(&["hr", "human resource", "people", "recruit", "talent"]) {
        "HR & People"
    } else if has(&["operation", "supply", "logistics"]) {
        "Operations"
    } else if has(&["project", "program manager", "scrum"]) {
        "Project Management"
    } else {
        "General"
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct QuestionFilter {
    pub search: String,
    pub category: Option<String>,
    pub role_group: Option<String>,
    pub difficulty: Option<String>,
    pub favorites_only: bool,
}

/// Filter a list of questions (used by the UI and tests).
pub fn filter_questions(questions: &[Question], filter: &QuestionFilter) -> Vec<Question> {
    let search = filter.search.trim().to_ascii_lowercase();
    questions
        .iter()
        .filter(|q| {
            if let Some(cat) = &filter.category {
                if !cat.is_empty() && &q.category != cat {
                    return false;
                }
            }
            if let Some(group) = &filter.role_group {
                if !group.is_empty() && &q.role_group != group {
                    return false;
                }
            }
            if let Some(diff) = &filter.difficulty {
                if !diff.is_empty() && &q.difficulty != diff {
                    return false;
                }
            }
            if filter.favorites_only && !q.favorite {
                return false;
            }
            if !search.is_empty() {
                let hay = format!(
                    "{} {} {} {}",
                    q.text, q.category, q.role_group, q.difficulty
                )
                .to_ascii_lowercase();
                if !hay.contains(&search) {
                    return false;
                }
            }
            true
        })
        .cloned()
        .collect()
}

/// Number of seed questions in the build.
pub fn seed_count() -> usize {
    SEED_QUESTIONS.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(text: &str, category: &str, group: &str, difficulty: &str, favorite: bool) -> Question {
        Question {
            id: "x".into(),
            text: text.into(),
            category: category.into(),
            role_group: group.into(),
            difficulty: difficulty.into(),
            custom: false,
            favorite,
            used_count: 0,
        }
    }

    #[test]
    fn seeds_are_at_least_150_and_valid() {
        assert!(
            seed_count() >= 150,
            "question bank needs 150+ seeds, got {}",
            seed_count()
        );
        for (i, (cat, group, diff, text)) in SEED_QUESTIONS.iter().enumerate() {
            assert!(CATEGORIES.contains(cat), "bad category at row {i}: {cat}");
            assert!(
                ROLE_GROUPS.contains(group),
                "bad role group at row {i}: {group}"
            );
            assert!(
                DIFFICULTIES.contains(diff),
                "bad difficulty at row {i}: {diff}"
            );
            assert!(text.chars().count() >= 15, "short question at row {i}");
            assert!(
                text.ends_with('?') || text.ends_with('.'),
                "row {i} has no ending"
            );
        }
        // Every category and role group is represented.
        for cat in CATEGORIES {
            assert!(SEED_QUESTIONS.iter().filter(|r| r.0 == cat).count() >= 20);
        }
        for group in ROLE_GROUPS {
            assert!(
                SEED_QUESTIONS.iter().any(|r| r.1 == group),
                "no seed for {group}"
            );
        }
    }

    #[test]
    fn role_detection() {
        assert_eq!(
            role_group_for_role("Software Engineer"),
            "Software Engineering"
        );
        assert_eq!(role_group_for_role("Data Analyst"), "Data & Analytics");
        assert_eq!(role_group_for_role("Product Manager"), "Product Management");
        assert_eq!(role_group_for_role("UX Designer"), "Design");
        assert_eq!(role_group_for_role("Marketing Manager"), "Marketing");
        assert_eq!(role_group_for_role("Sales Representative"), "Sales");
        assert_eq!(
            role_group_for_role("Customer Support Specialist"),
            "Customer Success"
        );
        assert_eq!(role_group_for_role("Financial Analyst"), "Finance");
        assert_eq!(role_group_for_role("HR Business Partner"), "HR & People");
        assert_eq!(role_group_for_role("Operations Manager"), "Operations");
        assert_eq!(role_group_for_role("Project Manager"), "Project Management");
        assert_eq!(role_group_for_role("Astronaut"), "General");
    }

    #[test]
    fn filter_search_category_difficulty_favorite() {
        let list = vec![
            q(
                "Explain caching",
                "technical",
                "Software Engineering",
                "easy",
                true,
            ),
            q(
                "Tell me about a conflict",
                "behavioral",
                "General",
                "hard",
                false,
            ),
            q(
                "A deadline is at risk. What do you do?",
                "situational",
                "General",
                "medium",
                false,
            ),
        ];
        let f = QuestionFilter {
            search: "cach".into(),
            ..Default::default()
        };
        let out = filter_questions(&list, &f);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].text, "Explain caching");

        let f = QuestionFilter {
            category: Some("behavioral".into()),
            ..Default::default()
        };
        assert_eq!(filter_questions(&list, &f).len(), 1);

        let f = QuestionFilter {
            favorites_only: true,
            ..Default::default()
        };
        assert_eq!(filter_questions(&list, &f)[0].category, "technical");

        let f = QuestionFilter {
            difficulty: Some("medium".into()),
            role_group: Some("General".into()),
            ..Default::default()
        };
        assert_eq!(filter_questions(&list, &f).len(), 1);

        let out = filter_questions(&list, &QuestionFilter::default());
        assert_eq!(out.len(), 3);
    }
}
