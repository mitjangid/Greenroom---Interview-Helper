# GreenRoom — Product Requirements Document (PRD)

- Version: 2.0
- Date: 2026-12-17
- Status: Draft for review
- Related: [TRD.md](TRD.md), [PLAN.md](PLAN.md)

## 1. Overview

GreenRoom is a lightweight, portable desktop app that helps people prepare for and do well in job interviews. It runs without installation. All data lives in a `data` folder inside the app folder. It gives the user:

- An AI coach for practice sessions (mock interviews, STAR stories, coding drills).
- Structured feedback after each practice session.
- A quiet, transparent notes panel for live calls.
- Local, private history that the user can delete at any time.

### Positioning

GreenRoom is for interview preparation and education only. It is an interview rehearsal and coaching tool. It does not hide from the operating system. It does not hide from the interviewer. It does not feed answers to a user during a real interview without the other side knowing.

Version 1 of this document asked for "invisible mode" (no taskbar entry, no Task Manager entry). Version 2 removes it. See [README.md](README.md) for the reasons.

## 2. Problem

- Job seekers get little real practice before interviews.
- Practice alone gives no feedback. They do not know if their answers are clear, complete, or too long.
- Coaching is expensive and not always available.
- Many people want to keep their resume, job search, and practice data private.
- Interview prep tools often need an account, a cloud service, or an install.

## 3. Target users

| User | Need |
| --- | --- |
| Job seeker preparing for a technical interview | Practice coding questions, explain an approach, get feedback. |
| Job seeker preparing for a behavioral interview | Build STAR stories, practice follow-up questions. |
| Career switcher | Turn past experience into clear answers. |
| Privacy-focused user | Keep all data local, with no account and no tracking. |
| User on a shared or restricted computer | Run from a folder or USB drive with no install. |

## 4. Goals and non-goals

### Goals

- G1: Help users prepare for interviews with focused practice.
- G2: Give clear, structured feedback after each session.
- G3: Keep user data private and local by default.
- G4: Run on Windows, macOS, and Linux from a folder with no install, with all data in the app folder.
- G5: Stay fast, light, and easy to use during a stressful moment.

### Non-goals (version 1.0)

- Not a tool to deceive an employer during a live interview.
- No hiding from the taskbar, Task Manager, or other OS tools.
- No analytics, telemetry, tracking, or crash reporting.
- No user account, no cloud sync, no subscription service.
- No plugin system in 1.0 (see Section 14).

## 5. Product principles

1. **Privacy by default.** No data leaves the machine except the prompts sent to the AI provider the user chose.
2. **Honest use.** The app is visible, and the user stays in control.
3. **Local first.** All history, config, and keys stay on the user's machine.
4. **Portable.** No install. Data lives in a folder the user controls.
5. **Accessible.** Full keyboard use, screen reader labels, readable text.
6. **Calm UI.** Low visual noise. Fast answers. Clear errors.

## 6. User stories

| ID | As a... | I want to... | So that... | Priority |
| --- | --- | --- | --- | --- |
| US-01 | job seeker | set up my own AI provider and key | I can use my account or a free tier | Must |
| US-02 | job seeker | practice a mock interview for my role | I get realistic questions and feedback | Must |
| US-03 | job seeker | build and save STAR stories from my experience | I can answer behavioral questions well | Must |
| US-04 | job seeker | paste a resume and job description | I get questions and talking points for that job | Should |
| US-05 | job seeker | practice coding questions with hints | I learn the approach, not just the answer | Should |
| US-06 | job seeker | get a review after a session | I know what to improve next | Should |
| US-07 | job seeker | see a short notes panel during a call | I can keep key points in view | Must |
| US-08 | job seeker | use keyboard shortcuts | I can work quickly | Must |
| US-09 | job seeker | speak my question | I can practice hands-free | Should |
| US-10 | job seeker | give screen context to the coach | answers fit the visible problem | Should |
| US-11 | job seeker | use the app without internet | I can practice offline | Should |
| US-12 | privacy-focused user | delete all my data | I control my information | Must |
| US-13 | user | export my prep material | I can review it in another tool | Should |
| US-14 | user | use the app with a screen reader | the app does not block me | Should |

## 7. User flows

### 7.1 First run

1. User opens the app. A short welcome screen shows the privacy notice.
2. User chooses a provider (OpenRouter, OpenAI-compatible, or custom endpoint).
3. User pastes an API key or sets a passphrase to protect keys. User tests the connection.
4. User chooses a model and an answer language.
5. User lands on Home: "Start mock interview", "Build a STAR story", "Open notes panel".

### 7.2 Mock interview

1. User picks role, interview type (technical, behavioral, situational), and length.
2. The coach asks one question at a time. A timer is optional.
3. User types or speaks an answer. The coach can ask follow-ups.
4. At the end, the app shows a score per answer, strengths, gaps, and a practice plan.
5. Session is saved to local history.

### 7.3 STAR story builder

1. User enters a topic or a question ("Tell me about a conflict").
2. The coach asks for Situation, Task, Action, Result.
3. The app drafts a short, clear story from the user's text.
4. User edits and saves the story with tags. Stories are reused in answers.

### 7.4 Live notes panel

1. User opens the transparent notes panel. It stays on top by default. User can toggle top-most.
2. User types or speaks a short prompt or note. An answer streams into the panel.
3. User can pause, hide, or move the panel by hotkey.
4. Sessions are saved to local history unless the user turns saving off.

### 7.5 Review

1. User opens a past session from History.
2. The app offers a review: summary, strengths, gaps, and a 3-item practice plan.
3. User can export the session as Markdown.

### 7.6 Delete data

1. User opens Settings > Data.
2. User can delete one session, clear all history, or wipe all app data (history, config, keys).
3. The app asks for confirmation. Wipe removes files and cannot be undone.

## 8. Functional requirements

Priority: **Must** = release 1.0. **Should** = release 1.0 if on schedule, else 1.1. **Could** = after 1.0.

### 8.1 Core

#### FR-01 Provider setup and config — Must

The user can add one or more AI providers: OpenRouter, OpenAI-compatible (custom base URL), and a local model endpoint.

Acceptance criteria:

- The user can add, edit, test, and remove a provider.
- A connection test shows success or a clear error (bad key, bad URL, network down, timeout).
- The active provider and model are shown in the UI at all times.
- Provider config is stored in `<app folder>/data` only.

#### FR-02 Streaming answers — Must

Answers show as they are generated, not only when complete.

Acceptance criteria:

- The first text appears as soon as the provider sends it.
- The user can cancel a running answer within 200 ms.
- A partial answer is kept in history if the stream fails.
- Timeouts, rate limits (429), and server errors (5xx) show a clear message and a Retry button.

#### FR-03 Prompt templates — Must

The user can pick and edit prompt templates for interview types and tasks.

Acceptance criteria:

- Built-in templates: behavioral, technical, situational, coding coach, review, STAR builder.
- The user can create, edit, duplicate, and reset a template.
- Templates are stored locally and can be exported/imported as text.

#### FR-04 Session lifecycle — Must

Every use of the coach is a session with start, pause, and end.

Acceptance criteria:

- A session records start time, end time, mode, and messages.
- Pause stops sending to the provider.
- End saves the session (unless saving is off) and returns to Home.
- Closing the app shows a prompt if a session is active.

#### FR-05 Transparent overlay — Must

The app window can be an overlay with adjustable opacity, size, and position.

Acceptance criteria:

- Opacity is adjustable from 20% to 100%.
- The window can be always-on-top on/off.
- Size and position are saved per display and restored on start.
- Text remains readable at the minimum opacity. A minimum contrast check applies.
- The overlay does not capture clicks outside its content area.

#### FR-06 Global hotkeys — Must

The user can control the app with global keyboard shortcuts.

Acceptance criteria:

- Default shortcuts: show/hide panel, push-to-talk (if voice is on), end answer, open settings.
- The user can change each shortcut. A conflict or unsupported key shows a clear message.
- On Wayland, where global shortcuts are limited, in-app shortcuts work and the limit is stated in Settings.

#### FR-07 Error handling — Must

Every failure has a clear message and a next step.

Acceptance criteria:

- Covered cases: no internet, wrong key, rate limit, provider timeout, model not found, microphone permission denied, screen capture permission denied, disk full, encrypted file locked.
- Each error message is short, names the cause, and gives one action.

#### FR-08 Settings — Must

The user can change app behavior in one screen.

Acceptance criteria:

- Settings cover: provider, model, answer language, UI theme, font size, contrast, opacity, always-on-top, hotkeys, history auto-save, data deletion, language of the UI.
- Changes apply without restart unless stated.
- Settings are stored in `<app folder>/data/config.json`. The data folder is shown and is not changeable.
- All app files (config, logs, database, exports, notes) are inside `<app folder>/data`. Nothing is written to the OS app-data folder, the registry, or anywhere else.

#### FR-09 Context trimming — Must

The app controls how much text is sent to the provider.

Acceptance criteria:

- The app shows a token budget per request based on the chosen model.
- The app trims old history and screen text by rule, and shows a short note: "older text was trimmed".
- The user can set the max context size in Settings (advanced).

### 8.2 Preparation

#### FR-10 Mock interview mode — Must

The app runs a mock interview from start to finish.

Acceptance criteria:

- The user picks role, interview type, and number of questions (3, 5, or 10).
- The coach asks one question at a time and waits for the answer.
- Each answer gets a score from 1 to 5 and one short reason.
- The end screen shows total score, strengths, gaps, and a practice plan.
- The session is saved to History.

#### FR-11 Question bank — Must

The app has a built-in bank of practice questions.

Acceptance criteria:

- At least 150 seed questions across behavioral, technical, and situational types.
- Each question has type, role group, and difficulty.
- The user can search, filter, and favorite questions.
- The user can add a custom question and mark a question as used.

#### FR-12 STAR story builder — Must

The app helps the user write and save STAR stories.

Acceptance criteria:

- The builder asks for Situation, Task, Action, Result, one step at a time.
- The app saves the story with title, tags, and date.
- The user can edit, delete, search, and filter stories.
- A story can be attached to a practice answer as context.

#### FR-13 Resume and job description input — Should

The user can paste a resume and a job description.

Acceptance criteria:

- The app asks for questions and talking points from the pasted text.
- The pasted text is stored only in the local data folder, and the user can clear it.
- The app warns if the text is cut to fit the token budget.

#### FR-14 Answer library — Should

The app stores saved answers and snippets.

Acceptance criteria:

- Answers can be saved, tagged, searched, and marked as favorite.
- The user can insert a snippet into a live prompt.

#### FR-15 Coding coach mode — Should

The app helps the user work through a coding question.

Acceptance criteria:

- The user picks a hint level: 1 (question), 2 (approach), 3 (pseudocode), 4 (full example).
- By default, the coach gives the approach, complexity, and edge cases. It does not give a full solution.
- The user can paste code and get a review of correctness, complexity, and edge cases.
- The coach states the programming language chosen by the user.

#### FR-16 Follow-up practice — Should

After an answer, the coach asks follow-ups.

Acceptance criteria:

- At least one follow-up per answer in mock mode ("Why?", "Can you give an example?", "What would you do differently?").
- The user can turn follow-ups off.

#### FR-17 Post-interview review — Should

The app reviews a finished session.

Acceptance criteria:

- A review shows a short summary, strengths, top 3 gaps, and a 3-step practice plan.
- The user can start a new session from a weak question in the review.

#### FR-18 Note-taking mode — Must

The user can keep quick notes in the overlay during a call.

Acceptance criteria:

- Notes are plain text with timestamps and are saved per session.
- A hotkey focuses the note field.
- Notes work when the provider is offline.
- The user can copy a note to the clipboard with one action.

#### FR-19 Session timer and pause — Should

Acceptance criteria:

- Optional timer per question (30 s to 5 min) with a soft alert.
- Pause stops the timer and provider calls. Resume continues.

### 8.3 Input and context

#### FR-20 Voice input — Should

The user can speak a question or an answer.

Acceptance criteria:

- Push-to-talk hotkey starts and stops recording.
- Recording shows a clear active indicator.
- Audio is transcribed by a local model (Whisper via whisper-rs). Audio is not sent to the cloud.
- The user picks the speech language. Clear error if the model file is missing.
- The transcript can be edited before it is sent.

#### FR-21 Screen reading with OCR fallback — Should

The user can send visible screen text as context.

Acceptance criteria:

- The user picks a window or a screen area, and gives consent for that capture.
- The app reads text through OS accessibility APIs. It uses OCR when text is not exposed (canvas, images).
- The app never reads its own window, password fields, or windows marked secure.
- The text is trimmed per FR-09. A preview shows what will be sent before sending.
- On Wayland, capture uses the system portal with user consent. Limits are stated in Settings.

### 8.4 Data

#### FR-22 Encrypted local history — Must

Acceptance criteria:

- Sessions, messages, notes, stories, and questions are stored in a local encrypted database (SQLCipher, AES-256).
- Auto-save can be turned off per app.
- The user can delete one session, clear all history, or wipe all app data.
- Export to Markdown of one session or all sessions into `<app folder>/data/exports` (plain text file; user is warned it is not encrypted).
- The encryption key is protected by the user's passphrase (Argon2id). Everything stays in `<app folder>/data`.

#### FR-23 Export prep pack — Should

Acceptance criteria:

- Exports stories, favorite questions, saved answers, and notes as one Markdown file.
- PDF export is optional. Markdown is the required format in 1.0.

### 8.5 Platform and extras

#### FR-24 Offline mode — Should

Acceptance criteria:

- With a local model configured (user-provided model file via llama.cpp), answers work without internet.
- The UI shows "Offline — local model" when offline.
- With no local model, notes, question bank, STAR stories, and history still work offline. An answer request shows a clear offline message.
- Cached template prompts are available offline.

#### FR-25 Themes, text size, contrast — Should

Acceptance criteria:

- Dark, light, and high-contrast themes.
- Font size from 12 to 24 px.
- The overlay follows the chosen theme.

#### FR-26 More interview languages — Should

Acceptance criteria:

- The user can pick the answer language apart from the UI language.
- Prompts include the chosen language. Tests cover a non-English language.
- RTL text does not break the layout (basic check).

#### FR-27 Speech feedback — Could

Acceptance criteria:

- In practice sessions, the app reports pace (words per minute), long pauses, and filler-word count.
- The feature is local-only. No scores are sent anywhere.

#### FR-28 Local usage stats — Could

Acceptance criteria:

- The app shows local counts: sessions, questions answered, stories saved.
- Stats are local only. They can be reset with the data options.

## 9. Non-functional requirements

| ID | Requirement | Target |
| --- | --- | --- |
| NFR-01 | App overhead | UI actions respond in under 100 ms. Answer latency from the network is shown separately, not counted as app time. |
| NFR-02 | Startup | Cold start under 2 s on a standard laptop. |
| NFR-03 | Memory | Idle under 150 MB. Overlay open under 200 MB. |
| NFR-04 | Privacy | Zero analytics or telemetry. No account. No background network calls except the chosen provider and the local update check (off by default). |
| NFR-05 | Security | AES-256 for local data. API keys encrypted and never written to logs. TLS 1.2+ for all provider calls. |
| NFR-06 | Portability | 100% portable. Runs from a folder or USB drive. No install, no registry writes, no OS app-data folder. All files stay in `<app folder>/data`. |
| NFR-07 | Compatibility | Windows 10/11 (x64, arm64), macOS 13+ (arm64, x64), Linux: Ubuntu 22.04+ and Fedora 38+ on X11. Wayland: see TRD Section 8. |
| NFR-08 | Accessibility | Full keyboard use, screen reader labels, visible focus, contrast ratio of 4.5:1 or more. |
| NFR-09 | Reliability | No data loss on crash: session autosave every message. Encrypted DB passed through a restart test. |
| NFR-10 | Maintainability | Unit tests on core logic, integration tests on the AI gateway, CI on all three OS. |
| NFR-11 | Usability | A new user can set up a provider and finish a mock interview in under 10 minutes without docs. |

## 10. Privacy notice and consent

- A short privacy notice shows on first run and is always in Settings > About.
- The notice names the provider, what is sent (prompt text, context, and settings needed for the answer), and what stays local (history, keys, stories, notes).
- The app asks for consent before the first screen capture and the first microphone use. Consent can be revoked in Settings.
- The app does not record calls or audio. Audio is transcribed locally and then discarded.
- Destructive actions (delete all, wipe all) need explicit confirmation.

## 11. Config schema (summary)

Full schema is in the TRD. Summary of user-visible fields:

| Field | Example | Notes |
| --- | --- | --- |
| `provider` | `openrouter` | `openrouter`, `openai-compatible`, `local` |
| `base_url` | `https://openrouter.ai/api/v1` | Must be HTTPS for remote providers |
| `model` | `openai/gpt-4o-mini` | User choice |
| `answer_language` | `en` | Separate from UI language |
| `ui_language` | `en` | |
| `theme` | `dark` | `dark`, `light`, `high-contrast` |
| `font_size_px` | `15` | 12 to 24 |
| `overlay_opacity` | `0.85` | 0.20 to 1.00 |
| `always_on_top` | `true` | |
| `hotkeys` | object | show/hide, push-to-talk, end answer, settings |
| `auto_save_history` | `true` | |
| `max_context_tokens` | `4000` | Advanced |
| `local_model_path` | path | Offline mode |
| `data_dir` | path | Fixed: `<app folder>/data` |

## 12. Success metrics

- A new user finishes setup and one mock interview in under 10 minutes.
- At least 80% of test users finish a mock interview without help.
- Answer review is marked "useful" or better by 4 of 5 test users.
- App overhead stays within NFR-01 to NFR-03 on the test laptop.
- Zero network requests to any host other than the chosen provider (checked by test).
- Zero data loss in the crash and restart test.

## 13. Risks and legal

| Risk | Impact | Response |
| --- | --- | --- |
| App used to cheat in live interviews | Trust and legal risk | Honest positioning. No hidden mode. Notes panel is visible and user-controlled. Terms state allowed use. |
| Users expect live "answer feeding" | Low trust, bad reviews | Clear product statement: preparation and coaching. |
| Provider terms allow or forbid certain uses | Account risk | User brings their own provider and key. Terms link is shown at setup. |
| AI answers can be wrong | Bad advice | Review prompts ask for reasoning. The UI marks AI output as draft. |
| Screen capture reads private data | Privacy harm | Consent per capture, preview, own-window and password-field exclusion. |
| Local model file is large | Setup friction | Mark as optional. Show size before download link. |

## 14. Out of scope for 1.0 (future backlog)

- Plugin system. Deferred: adds a security surface. Needs a permission model first.
- Encrypted cloud sync of history. Needs a server or a third-party service and a clear privacy design.
- Automatic updates with a remote URL. Portable mode stays manual in 1.0. Signed updates can come in 1.1.
- Mobile apps.
- Live transcription of a call. Out of scope and a legal risk. Recording other people needs consent.

## 15. Glossary

- **Provider:** the company or local server that runs the AI model.
- **Streaming:** text appears while the answer is still being written.
- **Token:** a piece of text the model counts. It sets the context limit.
- **STAR:** Situation, Task, Action, Result. A format for behavioral answers.
- **Overlay:** a window that sits on top of other windows.
- **OCR:** optical character recognition. It turns images of text into text.
- **Wayland / X11:** two display systems on Linux.
- **SQLCipher:** an encrypted version of SQLite.
