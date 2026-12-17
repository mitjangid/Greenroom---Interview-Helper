# GreenRoom — Technical Requirements Document (TRD)

- Version: 2.0
- Date: 2026-12-17
- Status: Draft for review
- Related: [PRD.md](PRD.md), [PLAN.md](PLAN.md)

## 1. Overview and constraints

GreenRoom is a native desktop app built with Rust and `eframe`/`egui` 0.38. The core and the UI run in one Rust process. There is no webview, no Node.js, and no JavaScript UI.

The app is 100% portable. All data (config, logs, database, exports, notes, keys) lives in a `data` folder inside the app folder. There is no OS app-data folder and no registry use.

Constraints:

- No telemetry, no analytics, no account.
- All user data stays local, except the prompt sent to the AI provider the user chose.
- No hidden-from-OS behavior. The app is a normal visible app.
- One codebase for Windows, macOS, and Linux.
- Low memory and fast startup (see Section 9).

## 2. Technology stack

| Layer | Choice | Notes |
| --- | --- | --- |
| App framework | `eframe` / `egui` 0.38 | Native Rust window and UI. One process, small toolchain, no webview. |
| Core language | Rust (stable, recent) | Shared logic in workspace crates (`core/`, `app/`). |
| UI | `egui` (immediate mode) | UI code in Rust inside `app/src/`. No TypeScript, no Vite. |
| Styling | egui visuals and palette | Dark, light, high-contrast themes in code. |
| HTTP client | `reqwest` with `rustls` | No OpenSSL dependency. |
| Async runtime | `tokio` | One runtime for network, timers, file I/O. |
| Serialization | `serde`, `serde_json` | Config, provider payloads. |
| Errors | `thiserror` (lib), `anyhow` (app boundary) | Typed errors mapped to UI messages. |
| Database | `rusqlite` with `bundled-sqlcipher` | AES-256 encrypted SQLite. |
| Crypto | `argon2`, `aes-gcm`, `zeroize`, `rand` | Key derivation, encrypted config, key wipe. |
| Global hotkeys | `global-hotkey` crate (Sprint 3) | Falls back to in-app shortcuts. |
| Voice | `whisper-rs`, `cpal` | Local transcription; audio never leaves the machine. |
| Screen reading | OS APIs, `tesseract` or Windows OCR | See Section 4.12. |
| Local model | `llama-cpp-rs` bindings (or `llama.cpp` HTTP local endpoint) | Optional offline answers. |
| PDF export (optional) | `printpdf` | Markdown export is required in 1.0. |
| Tests | `cargo test`, `wiremock` | Mock AI server for integration tests. |
| CI | GitHub Actions (or equivalent) | Matrix: Windows, macOS, Ubuntu. |

Versions are pinned in `Cargo.lock` and `package-lock.json` (or `pnpm-lock.yaml`) at Sprint 1.

## 3. Architecture

```
+--------------------------------------------------------------+
|             eframe/egui app (Rust core + UI, one process)      |
|                                                              |
|  +-------------+   +-----------+   +----------------------+  |
|  | Config &    |   | Session   |   | Interview engines    |  |
|  | key store   |   | manager   |   | (mock, STAR, review, |  |
|  | (encrypted) |   |           |   | coding coach, bank)  |  |
|  +------+------+   +-----+-----+   +----------+-----------+  |
|         |                |                    |              |
|  +------v----------------v--------------------v-----------+  |
|  |                 Context builder + templates            |  |
|  +----------------------------+---------------------------+  |
|                               |                              |
|  +----------------------------v---------------------------+  |
|  |                     AI gateway                          |  |
|  |  provider adapters | SSE stream | retry | rate limit  |  |
|  +----------------------------+---------------------------+  |
|                               |                              |
|  +----------------------------v---------------------------+  |
|  | Local store: SQLCipher (sessions, messages, stories,   |  |
|  | questions, answers, notes, usage stats)                |  |
|  +---------------------------------------------------------+  |
|                                                              |
|  Input modules: voice (whisper-rs) | screen (OS API + OCR)  |
|                                                              |
|  UI calls modules directly (no IPC, no webview, no JS)        |
+--------------------------------------------------------------+
        |                              |
        v                              v
  AI provider (HTTPS)          Local model (optional)
```

Rules:

- The UI holds no keys and makes no network calls. All network calls go through the AI gateway in Rust.
- Each module is a Rust library crate with unit tests. The `app/` crate is a thin `eframe`/`egui` shell.
- Commands return typed results. Errors become `{ code, message, action }` for the UI.

## 4. Modules

### 4.1 App shell and UI

- `eframe`/`egui` window: resizable, frameless, transparent background, opacity from 20% to 100%, always-on-top toggle, size and position saved in config.
- Pages: Home, Setup, Mock Interview, STAR Builder, Coding Coach, Review, History, Notes Panel, Settings.
- State in the `App` struct. No data is kept only in the UI.
- No webview and no remote content. All UI is Rust.
- The window is a normal visible window. It does not hide from the taskbar or Task Manager.

### 4.2 AI gateway

- Provider adapters: `openrouter`, `openai-compatible`, `local`.
- Chat completion request with `stream: true`. Parse server-sent events (`data:` lines, `[DONE]` marker).
- Cancellation with an abort token. Cancel must stop the request and the stream within 200 ms.
- Timeouts: connect 10 s, read idle 60 s, total per request 180 s (configurable).
- Retry only on 429 and 5xx, at most 2 times, with exponential backoff and jitter. No retry on 401/403/404.
- Map errors to codes: `no_internet`, `bad_key`, `rate_limited`, `timeout`, `model_not_found`, `provider_error`, `cancelled`.
- Token estimate before send: approximate with a tokenizer crate or a `chars / 4` heuristic. Show the trimmed note to the user.
- Cloud requests use HTTPS only. A custom `http://` base URL is allowed only for localhost (local model).

### 4.3 Config and key storage

- Config file: `config.json` for non-secret values, encrypted `secrets.enc` for keys.
- Encryption: AES-256-GCM. Key from user passphrase with Argon2id (memory 64 MB, iterations 3, parallelism 1), random salt stored in `<app folder>/data`.
- No OS keychain and no registry. On a USB drive the keys still work because everything is in `data/`.
- There is no plaintext key option.
- Keys are zeroized after use. Keys never appear in logs or error text.
- `config.json` schema:

```json
{
  "schema_version": 1,
  "provider": "openrouter",
  "base_url": "https://openrouter.ai/api/v1",
  "model": "openai/gpt-4o-mini",
  "answer_language": "en",
  "ui_language": "en",
  "theme": "dark",
  "font_size_px": 15,
  "overlay_opacity": 0.85,
  "always_on_top": true,
  "hotkeys": {
    "toggle_panel": "Ctrl+Shift+Space",
    "push_to_talk": "Ctrl+Shift+V",
    "end_answer": "Esc",
    "open_settings": "Ctrl+Shift+Comma"
  },
  "auto_save_history": true,
  "max_context_tokens": 4000,
  "local_model_path": null,
  "data_dir": null
}
```

- `data_dir` is fixed: `<app folder>/data`. It is not changed by the OS, environment variables, or a marker file.

### 4.4 Session manager

- Session object: `id`, `mode`, `started_at`, `ended_at`, `paused`, `provider`, `model`, `title`, `messages[]`, `meta`.
- States: `idle -> active -> paused -> ended`. Invalid transitions return an error.
- Autosave each message in one transaction.
- A running provider call is cancelled on pause or end.
- On app close with an active session, the UI shows a confirm dialog before exit.

### 4.5 Prompt templates

- Templates are text with placeholders: `{{role}}`, `{{interview_type}}`, `{{answer_language}}`, `{{question_bank_item}}`, `{{star_story}}`, `{{resume}}`, `{{job_description}}`, `{{screen_text}}`.
- Built-in set: behavioral, technical, situational, coding coach (hint levels 1-4), review, STAR builder, follow-up.
- Stored in the DB as rows with `builtin` and `user_edited` flags. Reset restores the built-in text.
- Export and import use a simple Markdown-with-front-matter or JSON file. JSON is simpler; use JSON.

### 4.6 Mock interview engine

- Inputs: role, interview type, number of questions, optional timer, follow-ups on/off.
- Flow: pick question (from bank or generated), send, wait for answer, score (1-5 + reason), optional follow-up, next.
- Question selection: filter bank by type and role; avoid questions marked used in this session; allow model-generated questions when the user asks for role-specific ones.
- Scoring runs as one model call with a fixed rubric prompt: structure, relevance, clarity, depth, examples.
- End report: total score, strengths, top 3 gaps, 3-step practice plan. Saved with the session.

### 4.7 STAR story builder

- Stepwise prompt flow: S, T, A, R. Each step asks for detail and a word limit.
- Final call writes a 120-200 word story from the user's text, in the chosen language.
- User edits before save. Story record: `title`, `tags[]`, `situation`, `task`, `action`, `result`, `created_at`, `updated_at`.
- Attach one or more stories to a mock question or a live prompt as context.

### 4.8 Resume and job description

- Plain text input with size cap (e.g., 50,000 characters) and a clear warning on cut.
- Stored only in the local DB as `prep_documents` rows. Can be deleted separately.
- Used to generate tailored questions and talking points; never sent unless the user starts a request that includes it.

### 4.9 Coding coach

- Language field (default from settings).
- Hint level controls the prompt: 1 ask a clarifying question, 2 approach, 3 pseudocode, 4 full example with tests.
- Code review mode: user pastes code; model reports correctness issues, time and space complexity, edge cases, and one improvement.
- The UI labels the output as a draft and reminds the user to verify code before use.

### 4.10 Review and answer library

- Review is a model call over a stored session transcript. Output saved as a `reviews` row linked to the session.
- Answer library: `answers` rows with `text`, `tags[]`, `favorite`, `source_session_id`.
- Snippet insert puts text into the prompt box; it does not send by itself.

### 4.11 Voice input

- Capture: `cpal` default input device. Push-to-talk hotkey starts and stops capture.
- Transcription: `whisper-rs` with a user-provided ggml model (tiny or base for speed). Language is a config field.
- Audio stays in memory, then is dropped. No audio is written to disk or sent to a provider.
- Recording indicator: always visible (tray icon or overlay dot) when the mic is active.
- Missing model file: clear error with the expected path and model size.
- Fallback: editable transcript box before send. If the user wants OS speech input, it can be added later. The doc does not depend on OS speech APIs in 1.0.
- Background noise: basic voice activity detection; if the clip is too short or silent, ask the user to retry.

### 4.12 Screen reading with OCR fallback

- Platform adapters:
  - Windows: UI Automation (TextPattern) via the `windows` crate. OCR fallback: Windows.Media.Ocr.
  - macOS: Accessibility API (AXUIElement) with user-granted Accessibility permission. OCR fallback: Vision framework.
  - Linux X11: AT-SPI2 via `atspi` crate. OCR fallback: Tesseract via `leptess` (bundled binary or user-installed).
  - Wayland: screen capture only through the xdg-desktop-portal ScreenCast/PipeWire flow with user consent. Text extraction may rely on OCR. Global shortcuts only where the desktop portal supports them; in-app shortcuts always work.
- Safety filters:
  - Never capture the app's own window.
  - Skip secure text fields and windows marked protected (e.g., password fields, incognito or secure prompts where the OS reports it).
  - Preview dialog shows the exact text to be sent. The user confirms before send.
  - Capture is one-shot per request, not continuous.
- Context trim: cap screen text by token budget (FR-09). Default cap: 2,000 tokens, user can change.

### 4.13 Overlay and hotkeys

- Overlay window: frameless, transparent background, optional always-on-top, remembered size and position per display.
- Click-through is not used. The panel is a normal interactive window so the user can type.
- Opacity slider: CSS background alpha plus window-level API where needed. Minimum 20% with readable text contrast.
- Hotkeys are registered through the `global-hotkey` crate (Sprint 3). On registration failure, the app falls back to in-app shortcuts and shows a note.
- Default bindings must avoid common OS conflicts. The Settings screen has a conflict check.

### 4.14 Local storage (SQLCipher)

- DB file: `data/greenroom.db`, SQLCipher with AES-256.
- Migration runner: `rusqlite_migration`. `PRAGMA user_version` tracks schema.
- Tables (v1):

```sql
sessions(id TEXT PRIMARY KEY, mode TEXT, title TEXT, started_at INTEGER,
         ended_at INTEGER, provider TEXT, model TEXT, meta TEXT)
messages(id TEXT PRIMARY KEY, session_id TEXT REFERENCES sessions(id) ON DELETE CASCADE,
         role TEXT, content TEXT, created_at INTEGER, tokens INTEGER)
notes(id TEXT PRIMARY KEY, session_id TEXT, body TEXT, created_at INTEGER)
reviews(id TEXT PRIMARY KEY, session_id TEXT REFERENCES sessions(id) ON DELETE CASCADE,
        summary TEXT, strengths TEXT, gaps TEXT, plan TEXT, created_at INTEGER)
stories(id TEXT PRIMARY KEY, title TEXT, tags TEXT, situation TEXT, task TEXT,
        action TEXT, result TEXT, created_at INTEGER, updated_at INTEGER)
questions(id TEXT PRIMARY KEY, text TEXT, category TEXT, role_group TEXT,
          difficulty TEXT, custom INTEGER, favorite INTEGER, used_count INTEGER)
answers(id TEXT PRIMARY KEY, text TEXT, tags TEXT, favorite INTEGER,
        source_session_id TEXT, created_at INTEGER)
templates(id TEXT PRIMARY KEY, name TEXT, body TEXT, builtin INTEGER, user_edited INTEGER)
prep_documents(id TEXT PRIMARY KEY, kind TEXT, body TEXT, created_at INTEGER)
usage_stats(id INTEGER PRIMARY KEY CHECK (id = 1), sessions INTEGER, questions INTEGER,
            stories INTEGER)
```

- Delete flows:
  - Delete session: cascade to messages, notes, reviews.
  - Clear history: delete sessions, messages, notes, reviews, usage_stats reset.
  - Wipe all: clear history + stories + answers + documents + templates reset + config + secrets. Then exit.
- Export: Markdown file with session transcript; plain text warning shown.
- Crash safety: WAL mode; one transaction per message.

### 4.15 Offline mode

- Local model: the user points to a ggml/GGUF model file and runs either an embedded `llama.cpp` binding or a localhost OpenAI-compatible server they start. v1 supports the `local` provider type over localhost HTTP; embedded bindings are a stretch option.
- Offline indicator: network probe to the configured provider host (not a third-party host). If offline, the UI shows "Offline".
- Without a local model: notes, question bank, STAR library, templates, and history work. Answer requests show a clear offline message.
- Cached template prompts are local by default. No web cache of answers is used because it would be stale and privacy-risky.

### 4.16 Export

- Markdown prep pack: front matter with date and app version, sections for stories, favorite questions, saved answers, notes.
- PDF (optional): from the same Markdown via `printpdf`. Not required for 1.0.

### 4.17 Accessibility

- All controls reachable by Tab. Visible focus ring.
- ARIA labels on icon buttons. `aria-live` for streaming answer updates (polite).
- Contrast ratio 4.5:1 or more in all themes. High-contrast theme included.
- Hotkeys listed in a help sheet (F1).
- Screen reader smoke test on Windows Narrator and macOS VoiceOver.

## 5. Data flow

1. Input: typed text, voice transcript, or screen context (with consent).
2. Context builder adds the template, role, language, and trimmed history. It estimates tokens and trims.
3. AI gateway sends the request over HTTPS with streaming. Keys stay in the Rust layer.
4. UI renders the stream. Autosave writes the message to SQLCipher.
5. End of session triggers scoring and review (optional), saved locally.
6. Export writes Markdown to a user-chosen path.

## 6. Network policy

- Hosts: only the active provider's `base_url` (plus `localhost` for a local model).
- No analytics, telemetry, crash reporting, or update pings in 1.0.
- TLS 1.2+ with certificate validation on. No option to disable validation.
- Proxy: follow system proxy settings if `reqwest` supports it; otherwise document as unsupported in 1.0.
- Integration tests assert that no request goes to any host other than the mock server.

## 7. Security and privacy

| Area | Requirement |
| --- | --- |
| Threat model | Local attacker reading data files; leaking keys through logs or errors; malicious content from a provider or screen capture. |
| Keys | Encrypted at rest, zeroized in memory, redacted in logs. Never sent to the UI. |
| Data at rest | SQLCipher AES-256. Encrypted `secrets.enc`. |
| UI surface | Native egui. No webview, no remote content, no JavaScript. |
| Process | No shell commands and no arbitrary file-open commands. All app writes stay inside `<app folder>/data`. |
| Screen text | Treated as untrusted input. It goes in a marked data block in the prompt; the model is told to ignore instructions inside it (prompt-injection mitigation, not a guarantee). |
| Logs | Local file only, rotating, max 5 MB. Error text is redacted before write. A log viewer in Settings. |
| Dependencies | `cargo audit` in CI. No new dependency without a check. |
| Destructive actions | Confirm dialog. Wipe also removes secrets and config. |

## 8. Platform compatibility

| Platform | Status | Notes |
| --- | --- | --- |
| Windows 10/11 x64, arm64 | Full | UI Automation, Windows OCR, DPAPI optional, Credential Manager. |
| macOS 13+ arm64, x64 | Full | Accessibility permission for screen reading, Speech not required. Data stays in `<app folder>/data`. |
| Linux X11 (Ubuntu 22.04+, Fedora 38+) | Full | AT-SPI2, Tesseract, Secret Service if present. |
| Linux Wayland | Partial | Overlay works. Screen capture needs portal consent. Global hotkeys only where the portal supports them; in-app shortcuts always work. Document in Settings. |

Code signing:

- Windows: Authenticode certificate; test that SmartScreen does not warn after reputation builds.
- macOS: Developer ID signing and notarization; Gatekeeper check on a clean machine.
- Linux: AppImage and `.deb`. No signing for 1.0; publish checksums.

## 9. Performance budget

| Metric | Budget |
| --- | --- |
| Cold start to interactive | < 2 s |
| Idle memory (RSS) | < 150 MB |
| Overlay open memory | < 200 MB |
| UI response to click/key | < 100 ms |
| Cancel answer | < 200 ms |
| First streamed token render after network arrival | < 50 ms |
| App overhead per request (excluding network/provider time) | < 300 ms |
| Installer/portable archive | < 60 MB without local model |

The 2-second answer goal from version 1 is removed. Answer time depends on the network and the provider. The app reports provider time separately from app time.

## 10. Testing strategy

| Level | Scope | Tools |
| --- | --- | --- |
| Unit | Config, crypto round-trip, trimming, SSE parser, prompt templates, DB migrations | `cargo test` |
| Integration | AI gateway against a mock server: streaming, cancel, 429 retry, 5xx, bad key, timeout | `wiremock` |
| Engine tests | Mock interview, scoring rubric parsing, STAR flow, review parsing with fixed fixtures | `cargo test` with recorded JSON fixtures |
| UI | Overlay behavior, opacity, DPI, keyboard-only flow, themes | egui UI checks + manual checklist per OS |
| Performance | Startup, memory, cancel time | Script with budget assertions |
| Cross-platform | Full smoke on Windows, macOS, Linux X11 | CI + manual pass |
| Security | No non-provider network, log redaction, CSP header, `cargo audit` | CI checks |
| Crash/restart | Kill during session, restart, verify DB and pending message | Manual + script |

Test rules:

- No real provider calls in CI. Use the mock server.
- Fixtures never contain real keys or real user data.
- A failed performance or privacy check blocks release.

## 11. Packaging, signing, and updates

- Build: `cargo build --release -p greenroom`. Ship one portable ZIP per OS (Windows, macOS, Linux). The ZIP holds the executable; the app creates `data/` beside it on first start.
- All data stays in `data/` next to the executable. Copying the folder copies the whole app and its data.
- Code signing and notarization as in Section 8.
- Updates in 1.0: manual only. The app shows the installed version and a link to the release page. No auto-update URL, no background check.
- Future (1.1+): signed update manifest with a public key embedded in the app. Only if the privacy review passes.

## 12. Observability

- Local log file only: errors, provider status codes, timing. No prompt text, no keys, no screen text.
- Local usage stats table for the optional stats feature.
- No external observability tool of any kind.

## 13. Risks and mitigations

| Risk | Mitigation |
| --- | --- |
| Wayland limits hurt Linux users | Clear status in Settings, in-app hotkeys, portal capture. |
| Whisper model size slows setup | Offer tiny and base sizes, show size, make voice optional. |
| Screen reading API changes per OS | Adapter layer per OS, OCR fallback, tests pinned to OS versions. |
| Streaming parser bugs with different providers | Shared SSE parser with fixture tests per provider format. |
| Key loss when passphrase is forgotten | Clear warning at setup. No recovery backdoor. |
| Prompt injection from screen text | Data block markers, system instruction to ignore embedded instructions, preview before send. |
| Code signing cost and time | Start certificate process in Sprint 8 planning; release can ship unsigned as a beta with a warning. |

## 14. Open questions

1. Portable ZIP layout: one executable per OS plus a `data` folder created on first start. Default: yes.
2. Do we ship the Whisper model inside the portable ZIP or ask the user to add it? Default: optional download in Settings.
3. PDF export in 1.0 or 1.1? Default: Markdown in 1.0.
4. Linux OCR: bundle Tesseract or require system package? Default: system package in 1.0 with a clear message.
5. Product name: **GreenRoom - Interview Rehearse App** (decided). The old hidden-tool image is gone.
