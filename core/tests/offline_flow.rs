//! Offline flow test: local features work with no network, and answer
//! requests show a clear offline message.

use greenroom_core::db::Database;
use greenroom_core::net::{offline_block, offline_label, NetState};
use greenroom_core::question_bank::QuestionFilter;
use greenroom_core::templates::TemplateStore;
use greenroom_core::AppPaths;
use std::time::{SystemTime, UNIX_EPOCH};

const KEY: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";

fn temp_paths(tag: &str) -> AppPaths {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    AppPaths::new(std::env::temp_dir().join(format!("greenroom-offline-{tag}-{nanos}")))
}

#[test]
fn local_features_work_offline_and_answers_show_a_clear_message() {
    let paths = temp_paths("flow");
    paths.ensure().unwrap();
    let db = Database::open(&paths.db_file, KEY).unwrap();

    // Notes, question bank, STAR stories, templates, and history work offline.
    let session = db.create_session("coach", "Offline notes", "", "").unwrap();
    db.add_note(&session.id, "Remember the project metric")
        .unwrap();
    db.add_message(&session.id, "user", "Tell me about a conflict", "{}")
        .unwrap();
    let story = db
        .save_story(
            None,
            "Offline story",
            &["teamwork".into()],
            "S",
            "T",
            "A",
            "R",
            "Draft",
        )
        .unwrap();
    assert_eq!(
        db.list_stories("", Some("teamwork")).unwrap()[0].id,
        story.id
    );
    let questions = db
        .list_questions(&QuestionFilter {
            favorites_only: true,
            ..Default::default()
        })
        .unwrap();
    assert!(questions.is_empty());
    assert!(db.question_count().unwrap() >= 150);
    assert_eq!(db.list_sessions(None).unwrap().len(), 1);
    assert_eq!(db.notes_for(&session.id).unwrap().len(), 1);

    let templates = TemplateStore::with_builtins();
    assert!(!templates.templates().is_empty());

    // Offline state and labels.
    assert_eq!(
        offline_label("openrouter", NetState::Offline.is_online(), false),
        "Offline"
    );
    assert_eq!(
        offline_label("local", NetState::Offline.is_online(), true),
        "Offline — local model"
    );

    // Without a local model, an answer request shows a clear offline message.
    let (code, message, action) =
        offline_block("openrouter", "https://openrouter.ai/api/v1", false).unwrap();
    assert_eq!(code, "no_internet");
    assert!(message.contains("You are offline"));
    assert!(message.contains("local model"));
    assert!(!action.is_empty());

    // With the local provider and no server, the message names the address.
    let (_, message, _) = offline_block("local", "http://127.0.0.1:8787/v1", false).unwrap();
    assert!(message.contains("http://127.0.0.1:8787/v1"));

    // Online requests are not blocked.
    assert!(offline_block("openrouter", "https://openrouter.ai/api/v1", true).is_none());
}
