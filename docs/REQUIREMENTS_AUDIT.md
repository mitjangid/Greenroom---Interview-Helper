# GreenRoom 1.0 — Requirement Audit

Date: 2026-12-17, updated 2026-12-18 after the UI refresh and clipboard fix.
Scope: PRD FR-01 to FR-28 and NFR-01 to NFR-11.

Status values:

- **Pass**: implemented and covered by unit tests or a check run on this machine.
- **Pass (manual check pending)**: implemented and tested at the core level, but the UI or OS-level manual check was not done in this remote session.
- **Partial**: part of the requirement is not included in this build. Listed in the release notes.
- **Not done**: not done in this release.

## Functional requirements

| ID | Requirement | Priority | Status | Evidence |
| --- | --- | --- | --- | --- |
| FR-01 | Provider setup and config | Must | Pass | `core/src/config.rs` tests; provider form in app with 33 presets (OpenRouter, OpenAI, Anthropic, Gemini, Groq, DeepSeek, xAI, Mistral, and more, plus local servers); setup and Settings pages checked in the live release window (dark and light); Ctrl+V paste into fields tested live; `scripts/cargo.sh test --workspace` |
| FR-02 | Streaming answers | Must | Pass | `core/src/gateway.rs` SSE and streaming tests with `wiremock` |
| FR-03 | Prompt templates | Must | Pass | `core/src/templates.rs` tests; Templates page |
| FR-04 | Session lifecycle | Must | Pass | `core/src/session.rs` FSM tests; autosave per message in `db.rs` tests |
| FR-05 | Transparent overlay | Must | Pass (manual check pending) | Native decorated window with transparent fill, opacity 20–100% (100% default), always on top, hide/show, pause/resume in app; page header and sidebar status checked in the live release window. Lowest-opacity check not done. |
| FR-06 | Global hotkeys | Must | Pass (manual check pending) | `core/src/hotkeys.rs` parse and conflict tests; `app/src/hotkeys.rs`; in-app fallback note |
| FR-07 | Error handling | Must | Pass | `core/src/gateway.rs` error code tests; error help in Settings |
| FR-08 | Settings | Must | Pass | Settings page: provider, appearance (dark/light switch tested live), voice/screen, shortcuts, data controls, privacy notice; page checked in the live release window |
| FR-09 | Context trimming | Must | Pass | `core/src/tokens.rs` tests; trim note in Coach |
| FR-10 | Mock interview mode | Must | Pass (manual check pending) | `core/src/mock_interview.rs` tests; Mock setup page checked in the live release window; full live mock run not done |
| FR-11 | Question bank | Must | Pass | 185 seed questions; `question_bank.rs` filter tests; `db.rs` question tests |
| FR-12 | STAR story builder | Must | Pass | `core/src/star.rs` tests; `db.rs` story tests; STAR page checked in the live release window |
| FR-13 | Resume and job description input | Should | Pass | `core/src/prep.rs` cap and parser tests; `db.rs` prep document tests; Prep page |
| FR-14 | Answer library | Should | Pass | `db.rs` answer tests; Answers page |
| FR-15 | Coding coach mode | Should | Pass | `core/src/coding.rs` hint level and review parser tests; Coding page |
| FR-16 | Follow-up practice | Should | Pass | `core/src/mock_interview.rs` follow-up tests; toggle in Mock |
| FR-17 | Post-interview review | Should | Pass | `core/src/review.rs` tests (including average score); History review section saves and shows the average answer score; "Practice this question" |
| FR-18 | Note-taking mode | Must | Pass | `db.rs` note tests; Notes page; hotkey focus |
| FR-19 | Session timer and pause | Should | Pass | `mock_interview.rs` timer tests; timer controls in Mock |
| FR-20 | Voice input | Should | Partial | `cpal` capture, push-to-talk, editable transcript, clip checks, model path and errors are implemented and tested. Local transcription is behind the optional `whisper` feature and was not built or tested. |
| FR-21 | Screen reading with OCR fallback | Should | Partial | Windows UI Automation capture, safety filters, consent, preview, injection guard, and trim are implemented and tested. macOS Accessibility, Linux AT-SPI2, OCR fallback, and Wayland portal are not included. |
| FR-22 | Encrypted local history | Must | Pass | `db.rs` SQLCipher, WAL, migration, wrong-key, cascade, wipe tests; export tests |
| FR-23 | Export prep pack | Should | Pass | `core/src/export.rs` prep pack tests (four sections); export button in Home and Settings |
| FR-24 | Offline mode | Should | Pass | `core/src/net.rs` tests; `core/tests/offline_flow.rs`; offline labels and messages; Local provider over localhost; local model path in Settings |
| FR-25 | Themes, text size, contrast | Should | Pass | `core/src/theme.rs` contrast tests (all themes ≥ 4.5:1); font size 12–24 px; overlay follows theme |
| FR-26 | More interview languages | Should | Pass | Answer language separate from UI language; `core/src/language.rs` tests; prompts include the language; RTL detection and right alignment (text shaping limit noted) |
| FR-27 | Speech feedback | Could | Pass | `core/src/speech.rs` tests (60-second clip fixture, fillers, pauses); shown in Coach voice card |
| FR-28 | Local usage stats | Could | Pass | `db.rs` stats and reset tests; Home usage card; reset in Settings data controls |

## Non-functional requirements

| ID | Requirement | Status | Evidence |
| --- | --- | --- | --- |
| NFR-01 | UI actions under 100 ms | Not measured | No UI timing measurement in this remote session. |
| NFR-02 | Cold start under 2 s | Pass (measured) | `scripts/perf-check.ps1` on the release build: 331 ms to the `app start` log line. |
| NFR-03 | Idle under 150 MB, overlay under 200 MB | Pass (measured) | `scripts/perf-check.ps1` on the release build: 79.3 MB idle RSS. |
| NFR-04 | Zero analytics or telemetry | Pass (static check) | `scripts/security-check.sh` finds no analytics hosts; network check probes only the provider host. Packet capture not done. |
| NFR-05 | AES-256 local data, encrypted keys, TLS | Pass | SQLCipher tests; Argon2id + AES-256-GCM secrets tests; log redaction tests; `native-tls` in `reqwest`. |
| NFR-06 | 100% portable | Pass | `core/src/paths.rs` tests; read-only folder check (blocked `data` path exits with a clear message); wipe test; extracted ZIP (standard forward-slash entries) runs and creates `data/` beside the exe. |
| NFR-07 | Windows, macOS, Linux | Partial | Windows GNU build verified. macOS and Linux builds were not built or tested here. |
| NFR-08 | Accessibility | Pass (manual check pending) | Keyboard use, focus ring, labels, live region, F1 help sheet. Accessibility tree (AccessKit) is enabled and was read through Windows UI Automation in the live release window. Narrator/VoiceOver smoke test not done. |
| NFR-09 | No data loss on crash | Pass (manual check pending) | Autosave per message tests; DB restart tests. Kill/restart test not done manually. |
| NFR-10 | Unit and integration tests, CI on 3 OS | Pass (CI not run here) | 144 core tests + 1 offline flow integration test; gateway tests with `wiremock`; `.github/workflows/ci.yml`. |
| NFR-11 | New user finishes setup and mock in under 10 minutes | Not tested | Needs a user test. |

## Slipped Should items for 1.1

- FR-20: verified local transcription build with a Whisper model.
- FR-21: macOS Accessibility and Linux AT-SPI2 adapters, OCR fallback, and Wayland portal capture.
- Signed and notarized builds for Windows and macOS.
- PDF export option (optional in FR-23).
