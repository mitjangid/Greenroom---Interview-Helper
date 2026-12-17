# Sprint 6 — Voice Input and Screen Context

- Length: 2 weeks
- Goal: Users can speak a question and can add visible screen text as context, with explicit consent and privacy filters.
- Requirements: FR-20, FR-21; NFR-04, NFR-05.

## Tasks

- [ ] Voice capture with `cpal`: default input device, push-to-talk hotkey, clear active indicator.
- [ ] Local transcription with `whisper-rs`: user-provided model file, language choice, model path in Settings, size note.
- [ ] Editable transcript before send. Short or silent clip asks for a retry. Audio is dropped after transcription.
- [ ] Missing model error with the expected path and size.
- [ ] Screen reading adapters: Windows UI Automation, macOS Accessibility API, Linux X11 AT-SPI2.
- [ ] OCR fallback: Windows OCR, macOS Vision, Tesseract on Linux.
- [ ] Wayland: portal capture (PipeWire) with user consent. Settings note on limits.
- [ ] Safety filters: never capture own window. Skip password fields and secure windows. One-shot capture per request.
- [ ] Consent and preview dialog: show exact text to send, confirm before send.
- [ ] Prompt-injection guard: screen text in a marked data block with an instruction to ignore embedded commands.
- [ ] Context trim for screen text: default cap 2,000 tokens, changeable.
- [ ] Permission error messages for mic and screen capture.
- [ ] Tests: parser and filter unit tests, manual permission checklist per OS.

## Deliverables

- Voice question flow working offline with a local Whisper model.
- Screen context flow on Windows, macOS, and Linux X11, with Wayland portal capture where available.
- Privacy checklist passed.

## Acceptance checklist

- [ ] Push-to-talk starts and stops recording. Indicator shows during recording.
- [ ] Transcript appears in the edit box. User can edit before send.
- [ ] No audio file is written to disk (checked in the data folder).
- [ ] Screen capture needs consent. The preview matches the text sent.
- [ ] Own window and password fields are never included (manual tests on each OS).
- [ ] Wayland: capture works through the portal after consent, or shows a clear message if the desktop lacks it.
- [ ] Permission denied shows a clear message and how to fix it.
- [ ] No host other than the provider is contacted during voice or capture.

## Demo script

1. Install the Whisper tiny model. Use push-to-talk to ask a mock question. Edit the transcript and send.
2. Start a session with a document open in another window. Capture text, show the preview, confirm, and get an answer.
3. Show the filter test: the app's own window and a password field are excluded.

## Risks and notes

- OS permission prompts differ. Write a short per-OS setup note in the user guide.
- OCR quality varies. Mark OCR results in the preview as "from image text" so the user checks them.
- This sprint is heavy. If time runs out, screen reading may move to 1.1 and voice stays in 1.0. Record the cut in the plan.
