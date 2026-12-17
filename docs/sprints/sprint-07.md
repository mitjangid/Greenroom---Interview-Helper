# Sprint 7 — Offline Mode, Export, Accessibility, Extras

- Length: 2 weeks
- Goal: The app works offline, exports prep material, meets accessibility targets, and adds themes, languages, speech feedback, and local stats.
- Requirements: FR-23, FR-24, FR-25, FR-26, FR-27, FR-28; NFR-08.

## Tasks

- [ ] Offline mode: `local` provider over localhost HTTP (or embedded llama.cpp if time allows). Model path in Settings.
- [ ] Network state check: probe the configured provider host only. "Offline — local model" or "Offline" indicator.
- [ ] Offline behavior: notes, question bank, STAR library, templates, and history work. Answer request shows a clear offline message when no local model is set.
- [ ] Export prep pack: Markdown with stories, favorite questions, saved answers, and notes. Optional PDF if time allows.
- [ ] Themes: dark, light, high-contrast. Font size 12–24 px. Overlay follows the theme.
- [ ] Accessibility pass: Tab order, visible focus, ARIA labels, `aria-live` for streaming, help sheet on F1. Narrator and VoiceOver smoke test.
- [ ] Answer language: separate from UI language. Prompt includes the chosen language. Basic RTL layout check.
- [ ] Speech feedback (Could): pace in words per minute, long pauses, filler-word count. Local only.
- [ ] Local usage stats (Could): sessions, questions answered, stories saved. Reset with data controls.
- [ ] Tests: offline flow, export snapshot test, contrast check.

## Deliverables

- Offline answer flow with a local model.
- Markdown prep pack export.
- Accessibility checklist passed.
- Theme and language settings.

## Acceptance checklist

- [ ] With a local model set and no internet, an answer works and shows the offline label.
- [ ] Without a local model and no internet, notes, bank, stories, and history work. Answer shows a clear message.
- [ ] Export file contains all four sections and opens in a text editor.
- [ ] Text contrast is 4.5:1 or more in all themes.
- [ ] The full mock flow works with keyboard only.
- [ ] A non-English answer language works end to end. An RTL layout check passes.
- [ ] Speech feedback numbers look sane on a 60-second test clip (if built).
- [ ] Usage stats reset with the data controls (if built).

## Demo script

1. Turn off the network. Ask a question with the local model. Show the offline label.
2. Export a prep pack and open it.
3. Use keyboard only to finish one mock question. Show the high-contrast theme at 20 px font.
4. Ask a question in a second language.

## Risks and notes

- Local model speed depends on the user's hardware. State that clearly in the UI.
- A full accessibility audit may need an outside tester. Plan a buffer in Sprint 8.
- Could items (FR-27, FR-28) can slip to 1.1 without risk.
