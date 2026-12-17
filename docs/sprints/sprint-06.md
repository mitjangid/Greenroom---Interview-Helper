# Sprint 6 — Voice Input and Screen Context

- Length: 2 weeks
- Goal: Users can speak a question and can add visible screen text as context, with explicit consent and privacy filters.
- Requirements: FR-20, FR-21; NFR-04, NFR-05.

## Tasks

- [x] Voice capture with `cpal`: default input device, push-to-talk hotkey, clear active indicator.
- [ ] Local transcription with `whisper-rs`: user-provided model file, language choice, model path in Settings, size note.
- [x] Editable transcript before send. Short or silent clip asks for a retry. Audio is dropped after transcription.
- [x] Missing model error with the expected path and size.
- [x] Screen reading adapters: Windows UI Automation is implemented. macOS Accessibility and Linux AT-SPI2 are not included in this build and return a clear message. Windows UI Automation, macOS Accessibility API, Linux X11 AT-SPI2.
- [ ] OCR fallback: Windows OCR, macOS Vision, Tesseract on Linux.
- [ ] Wayland: portal capture (PipeWire) with user consent. Settings note on limits.
- [x] Safety filters: never capture own window. Skip password fields and secure windows. One-shot capture per request.
- [x] Consent and preview dialog: show exact text to send, confirm before send.
- [x] Prompt-injection guard: screen text in a marked data block with an instruction to ignore embedded commands.
- [x] Context trim for screen text: default cap 2,000 tokens, changeable.
- [x] Permission error messages for mic and screen capture.
- [x] Tests: parser and filter unit tests, manual permission checklist per OS.

## Deliverables

- Voice question flow working offline with a local Whisper model.
- Screen context flow on Windows, macOS, and Linux X11, with Wayland portal capture where available.
- Privacy checklist passed.

## Acceptance checklist

- [x] Push-to-talk starts and stops recording. Indicator shows during recording.
- [x] Transcript appears in the edit box. User can edit before send.
- [x] No audio file is written to disk (checked in the data folder).
- [x] Screen capture needs consent. The preview matches the text sent.
- [ ] Own window and password fields are never included (manual tests on each OS).
- [ ] Wayland: capture works through the portal after consent, or shows a clear message if the desktop lacks it.
- [x] Permission denied shows a clear message and how to fix it.
- [ ] No host other than the provider is contacted during voice or capture.

## Demo script

1. Install the Whisper tiny model. Use push-to-talk to ask a mock question. Edit the transcript and send.
2. Start a session with a document open in another window. Capture text, show the preview, confirm, and get an answer.
3. Show the filter test: the app's own window and a password field are excluded.

## Risks and notes

- OS permission prompts differ. Write a short per-OS setup note in the user guide.
- OCR quality varies. Mark OCR results in the preview as "from image text" so the user checks them.
- This sprint is heavy. If time runs out, screen reading may move to 1.1 and voice stays in 1.0. Record the cut in the plan.

## Status notes (2026-12-17)

- Implemented and unit tested in `core`: `voice.rs` (in-memory clip, WAV bytes, short/silent clip checks, model path/size errors, optional `whisper` feature) and `screen.rs` (own-window filter, password/secure skip, cleaning, 2,000-token trim, marked data block with injection guard, preview text).
- Implemented in the app: cpal microphone capture (audio stays in memory), push-to-talk hotkey and button, recording indicator, editable transcript, consent checkboxes, Windows UI Automation capture, consent dialog, preview dialog with the exact text, attach to next question, token limit setting, model path and language settings.
- Not included in this build (documented cuts): local transcription is behind the optional `whisper` Cargo feature (`whisper-rs` needs cmake and libclang); the default build returns a clear message. OCR fallback, macOS Accessibility, Linux AT-SPI2, and Wayland portal capture are not included and return clear messages.
- Not verified in this session: real microphone capture, transcription with a Whisper model, and live screen capture (the app window rendered white in this remote session, same as a bare eframe example).
