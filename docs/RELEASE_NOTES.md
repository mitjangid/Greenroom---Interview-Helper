# GreenRoom 1.0.0 — Release Notes

Release date: 2026-12-17

GreenRoom is a portable desktop app for interview practice. This release includes Sprints 1 to 8.

## Highlights

- **Coach**: streaming answers, prompt templates, context trimming, error messages with retry.
- **Mock interviews**: role, type, length (3/5/10), timer, follow-ups, score 1–5 with a reason, end report with strengths, gaps, and a 3-step plan.
- **Question bank**: 180+ seed questions with search, filters, favorites, used marks, and custom questions.
- **STAR stories**: stepwise builder, draft, tags, library, attach to a mock answer.
- **Prep**: resume and job description paste (50,000 character cap), tailored questions and talking points, exact-text preview.
- **Coding coach**: hint levels 1–4, code review with correctness, time and space complexity, edge cases, one improvement, "Draft" label.
- **Answer library**: save, tag, search, favorite, insert a snippet into the prompt.
- **Post-interview review**: summary, strengths, top 3 gaps, 3-step plan, linked to the session, "Practice this question".
- **Sessions and history**: encrypted SQLCipher database, autosave per message, pause/resume, delete, clear, wipe, Markdown export.
- **Notes panel**: timestamped notes, copy, offline, hotkey focus.
- **Global hotkeys**: show/hide, push to talk, end answer, open settings, conflict check, in-app fallback.
- **Voice input**: `cpal` capture, push-to-talk, editable transcript, short/silent clip retry, local speech feedback (pace, long pauses, filler words). Audio stays in memory.
- **Screen context**: Windows UI Automation capture, own-window filter, password field skip, consent and preview dialogs, prompt-injection guard, 2,000-token trim setting.
- **Offline mode**: network check of the configured provider host only, offline labels, clear offline message, Local provider over localhost, local model path in Settings.
- **Export prep pack**: one Markdown file with STAR stories, favorite questions, saved answers, and notes.
- **Themes and accessibility**: dark, light, high-contrast themes with 4.5:1 contrast, font size 12–24 px, visible focus ring, F1 help sheet, live region for streaming answers.
- **Languages**: answer language is separate from the UI language; RTL languages are detected and answers align right to left.
- **Local usage stats**: sessions, questions answered, stories saved; reset in data controls.
- **Portable packaging**: `scripts/package.sh` builds a ZIP for the current OS with standard forward-slash entries and SHA-256 checksums.

## UI refresh and fixes (2026-12-18)

- **New window**: GreenRoom now uses a real native window frame with a title bar, resize borders, and window buttons. The content area is opaque by default (window opacity is 100% by default; the 20–100% setting still works).
- **New layout**: a left sidebar groups pages into Practice, Prepare, and Library. Each page has a header, one clear primary action, and consistent cards and spacing. The window opens at 1160 × 760 and works down to 880 × 560 without overlap.
- **Retuned themes**: dark, light, and high-contrast palettes were rebuilt for a calmer, professional look and still meet 4.5:1 contrast.
- **Copy and paste fixed**: the window library was built without clipboard support, so Ctrl+V did nothing in text boxes. Clipboard, accessibility tree, and link features are now enabled. Ctrl+V paste was tested in the live release window.
- **Smaller fixes**: status, network, and recording indicators are compact chips in the page header; error messages use the danger color; the sidebar navigation scrolls on short windows.
- **Live check**: the release build was opened and checked on the desktop: setup, unlock, Home, Coach, Mock setup, STAR stories, Settings (dark and light themes), sidebar navigation, status chips, the Windows UI Automation tree, and Ctrl+V paste. Window screenshots confirmed the layout.
- **Build**: `target/release/greenroom.exe` (17.5 MB); the ZIP SHA-256 is in `dist/SHA256SUMS.txt`.

## More providers (2026-12-18)

- **Provider list**: the Provider menu in setup and Settings now has 33 presets. Each preset fills the base URL and a default model name. You can still edit both fields.
- **Cloud providers**: OpenRouter, OpenAI, Anthropic (Claude), Google Gemini, xAI (Grok), DeepSeek, Groq, Mistral AI, Perplexity, Together AI, Fireworks AI, Cohere, Cerebras, SambaNova, NVIDIA NIM, GitHub Models, Moonshot AI (Kimi), Zhipu AI (GLM), Alibaba Qwen (DashScope), MiniMax, SiliconFlow, Hyperbolic, Nebius AI Studio, Novita AI, Chutes, Requesty, Azure OpenAI, and a custom OpenAI-compatible endpoint.
- **Local servers**: Ollama, LM Studio, llama.cpp server, vLLM, and the generic Local preset. Local presets do not need an API key and accept only `http://localhost` or `http://127.0.0.1`.
- **Anthropic and Azure OpenAI**: Anthropic uses the native Messages API (`x-api-key` and `anthropic-version` headers, system prompt in the `system` field). Azure OpenAI uses the `api-key` header and adds `api-version=2024-10-21` when the URL has no version. All other cloud presets use the OpenAI-compatible chat completions API with Bearer auth.
- **Session history**: the session record now stores the exact provider id (for example `groq`), not a generic type.
- **Tests**: new unit tests cover the provider table (unique ids, HTTPS for cloud, localhost for local), Anthropic SSE parsing and request format, Azure URL and auth, and config sanitizing for every preset. `scripts/cargo.sh test --workspace` passes (150 core tests and 1 integration test).
- **Not verified**: live calls to the new providers were not made (no keys on the build machine). The Anthropic and Azure request paths were checked against local mock servers only.

## Final checks and hotkey fix (2026-12-18)

- **Global hotkey fix**: the hotkey wake-up thread and the poll loop shared one event receiver, so global shortcuts (show/hide, push-to-talk, open settings, end answer) did not fire. The app now installs one event handler that wakes the UI and queues the pressed key. Live check: Ctrl+Shift+Space hid and showed the window while Notepad had focus. The app log records `hotkey action=<name>`.
- **Live checks with the local mock server**: Coach streamed a full answer through the real HTTP path; a 3-question mock interview ran to the end report; the mock reply is not in score format, so answers showed the fallback "not scored" note. Screen context captured Notepad text, showed the preview with token count and injection guard, and attached it to the next question. Window opacity was set to 20% and saved; the UI stayed responsive. Notes and sessions survived a forced kill (`taskkill /F`), relaunch, and unlock.
- **Static check**: `scripts/security-check.sh` passed (no OS app-data APIs, no telemetry hosts, no hidden-window calls). Startup was 343 ms and idle memory 92.8 MB.
- **Not done**: live calls to real cloud providers (no keys on this machine), real microphone capture, Narrator/VoiceOver smoke test, clean-machine install, USB drive test, network packet capture, `cargo audit` (tool not installed), code signing, macOS and Linux builds. The `v1.0.0` tag still points at the earlier release commit (`fa2befa`).
- **Build**: `target/release/greenroom.exe`; the ZIP SHA-256 is in `dist/SHA256SUMS.txt`.

## Known issues and cuts

- **Local transcription** is behind the optional `whisper` Cargo feature. It needs `cmake` and `libclang`. It was not built or tested for this release. The default build shows a clear message.
- **Screen reading** is included for Windows only. macOS Accessibility, Linux AT-SPI2, OCR fallback, and Wayland portal capture are not included and show clear messages.
- **Code signing** (Windows Authenticode, macOS Developer ID and notarization) is not done. The Windows build is unsigned.
- **macOS and Linux builds** were not built or tested on this machine. Only the Windows GNU build was verified.
- **Earlier UI check (2026-12-17)**: framebuffer screenshots of all pages found and fixed a clipped layout, missing glyphs, transparent dialog windows, the missing review average score, an old session left open on a new session, and misplaced notes. The current window and layout are described in "UI refresh and fixes" above.
- **Manual checks not done**: real microphone capture, Narrator/VoiceOver smoke test, clean-machine install, USB drive test, network packet capture, live calls to real cloud providers.
- **Dependency audit**: `cargo-audit` is not installed on the build machine, so the audit was not run.
- **RTL text shaping**: egui does not shape bidirectional text. RTL answers align right to left, but mixed-direction text may not render in perfect visual order.

## Coming in 1.1 (slipped Should items)

- macOS Accessibility and Linux AT-SPI2 screen adapters, OCR fallback, and Wayland portal capture.
- Signed and notarized builds for Windows and macOS.
- Verified local transcription build with a bundled setup guide.
- PDF export option.
