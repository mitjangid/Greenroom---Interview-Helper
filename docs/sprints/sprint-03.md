# Sprint 3 — Sessions, Hotkeys, and History

- Length: 2 weeks
- Goal: Every coach use is a saved session. The user controls the app by hotkey. All data is encrypted and can be deleted.
- Requirements: FR-04, FR-06, FR-18, FR-22, FR-05 (polish).

## Tasks

- [x] Session manager: states `idle -> active -> paused -> ended`, autosave per message, cancel on pause/end, confirm on close.
- [x] SQLCipher database: schema v1, migrations with `rusqlite_migration`, WAL mode, key from the config module.
- [x] History screen: list sessions, filter by mode, open one, delete one.
- [x] Data controls in Settings: delete session, clear all history, wipe all app data, with confirm dialogs.
- [x] Export one session and all sessions to Markdown, with a plain-text warning.
- [x] Notes panel mode: plain text notes with timestamps, saved per session, copy to clipboard, works offline, hotkey focuses the note field.
- [x] Global hotkeys: show/hide panel, push-to-talk (placeholder action), end answer, open settings. Changeable in Settings. Conflict check.
- [x] Hotkey fallback: when global registration fails, use in-app shortcuts and show a note (Wayland case).
- [x] Overlay polish: pause/hide action, state indicator (active, paused), readable at low opacity.
- [ ] Crash and restart test: kill the app mid-session, restart, verify saved data and no loss.

## Deliverables

- Live notes flow: start session, ask, stream answer, save note, pause, hide, end, reopen from History.
- Encrypted DB with delete and export paths.
- Hotkey settings screen.

## Acceptance checklist

- [x] Session saves every message in one transaction.
- [x] Pause stops provider calls and the timer. Resume continues.
- [x] Close during an active session asks for confirmation.
- [x] Delete one session cascades messages, notes, and reviews.
- [x] Clear history removes all session data. Usage stats reset.
- [x] Wipe all removes history, stories, answers, documents, config, and secrets, then exits.
- [x] DB file is unreadable without the passphrase/key.
- [x] Export file is valid Markdown and shows the plain-text warning before export.
- [ ] Each default hotkey works while another app has focus, on all 3 OS where the OS allows it.
- [ ] A hotkey conflict shows a clear message.
- [ ] Crash test: no lost messages.

## Demo script

1. Start a notes session. Ask a question. Stream an answer. Add a note.
2. Hide and show the panel by hotkey. Pause and resume.
3. End the session. Reopen it in History. Export it.
4. Delete the session. Show it is gone from the DB.

## Risks and notes

- Global hotkeys on Wayland are limited. The fallback must work and be explained in Settings.
- SQLCipher adds build time. Verify the bundled build on all 3 OS early in the sprint.

## Status notes (2026-12-17)

- Core modules are implemented and covered by unit tests: `session.rs` (FSM), `db.rs` (SQLCipher, schema v1, WAL, cascade delete, wipe), `hotkeys.rs` (parse, conflict check), `export.rs` (Markdown export and warning).
- App UI is implemented and compiles with clippy clean. The app starts, creates `data/`, and writes the log.
- Not verified in this session: visual UI, global hotkeys while another app has focus, and the kill/restart crash test. The app window rendered white in this remote session; a bare eframe example did the same, so this is an environment limit, not app code.
- `scripts/cargo.sh` now needs a C compiler and OpenSSL for SQLCipher on Windows GNU. `tools/gcc` (portable MinGW-w64) and `tools/perl5` (Perl modules for OpenSSL) are used when present and are gitignored.
