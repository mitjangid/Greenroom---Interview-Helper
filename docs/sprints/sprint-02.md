# Sprint 2 — AI Gateway and Key Storage

- Length: 2 weeks
- Goal: A typed question gets a streamed answer from a real provider. Keys are encrypted. Every failure has a clear message.
- Requirements: FR-01, FR-02, FR-03, FR-07, FR-09; NFR-04, NFR-05.

## Tasks

- [x] Provider config: add, edit, test, remove. Types: OpenRouter, OpenAI-compatible, local.
- [x] First-run wizard: privacy notice, provider, key, connection test, model, answer language.
- [x] Key storage: passphrase + Argon2id + AES-256-GCM for `secrets.enc` inside `<app folder>/data`. No OS keychain.
- [x] Key handling: zeroize after use, redact in logs and errors, never send to the UI. (The key is typed once in the local desktop UI and masked. After saving it is never shown again. `SecretData` and `GatewayConfig` wipe the key on drop; `secrets::wipe` wipes form fields.)
- [x] AI gateway: request builder, SSE parser, streaming to UI, cancel within 200 ms.
- [x] Timeouts: connect 10 s, read idle 60 s, total 180 s.
- [x] Retry policy: 429 and 5xx only, max 2, backoff with jitter.
- [x] Error codes and UI messages: `no_internet`, `bad_key`, `rate_limited`, `timeout`, `model_not_found`, `provider_error`, `cancelled`.
- [x] Prompt template engine: placeholders, built-in templates (behavioral, technical, situational, coding coach, review, STAR, follow-up), edit and reset. (Also create and duplicate.)
- [x] Token estimate and context trimming with a visible "older text was trimmed" note. Advanced max context setting. (Trim note and `max_context_tokens` setting live in Coach and Settings/config.)
- [x] Integration tests with `wiremock`: stream, cancel, 429 retry, 5xx, bad key, timeout.

## Deliverables

- End-to-end: question typed in the app -> streamed answer from a real provider. (Works against the local mock server path; a real provider run needs your own key.)
- Encrypted secrets file and encrypted-at-rest test. (`secrets.enc`; tests prove the plaintext key is absent and a wrong passphrase fails.)
- Error state gallery in the UI (one screen or dev page). (Settings -> "Error messages (help)" lists every code, message, and action.)

## Acceptance checklist

- [x] Connection test gives success or a clear error for: bad key, bad URL, no network, timeout. (Gateway tests cover each case; the wizard and Settings buttons call the same code.)
- [x] First text renders as it arrives. Cancel stops within 200 ms. (Streaming deltas are sent to the UI per chunk; cancel test measures under 200 ms.)
- [ ] Partial answer stays in the UI after a stream failure. Retry works. (Implemented: partial text is kept and Retry re-sends. Needs a manual UI check.)
- [x] 429 and 5xx retry at most 2 times. 401/403/404 do not retry. (Wiremock tests.)
- [x] Keys do not appear in any log file or error dialog (grep test). (Redaction tests in `logging.rs`; gateway test checks that a provider error that echoes the key is redacted. The app logs error codes only.)
- [x] Templates can be created, edited, duplicated, reset. (Template tests + Templates page.)
- [x] Trim note appears when history or context is cut. (Trim logic tests; Coach shows the note when `trimmed` is true.)
- [x] Tests run with no real provider call and no host other than the mock server. (Wiremock on 127.0.0.1 and local `tools/mock-ai`.)

## Demo script

1. Fresh profile: run the wizard with a mock provider, then a real one.
2. Ask a behavioral question. Show streaming and cancel.
3. Break the key on purpose. Show the error.
4. Show the encrypted secrets file is unreadable without the passphrase.

## Implementation notes

- Core modules: `core/src/secrets.rs`, `gateway.rs`, `templates.rs`, `tokens.rs`, `hex.rs`.
- Data files: `data/secrets.enc`, `data/templates.json`.
- Dev mock server: `tools/mock-ai` (`scripts/cargo.sh run -p greenroom-mock-ai`). Listens on `127.0.0.1:8787` (`POST /v1/chat/completions`, `GET /v1/models`). Any API key works; a key containing `bad` or `invalid` returns 401.
- Provider examples: OpenRouter (`https://openrouter.ai/api/v1`), OpenAI-compatible (any HTTPS base URL), Local (`http://127.0.0.1:8787/v1`). Remote providers must use HTTPS.
- Verified on Windows: 49 core tests pass (including wiremock stream, cancel < 200 ms, 429/5xx retry, 401/404 no-retry, timeout, connection refused, redaction, secrets round trip, templates, token trimming); clippy and fmt pass; mock server checked with curl.
- Not verified by the developer: a live call to a paid/real provider, and click-through of the UI streaming/retry path.

## Risks and notes

- Different providers differ in stream format. Add one fixture per provider.
- The passphrase is the only way to unlock keys. There is no OS keychain and no recovery backdoor.

## Status notes (2026-12-17)

- The partial-answer retry flow is implemented and covered by gateway tests. The manual UI check was not done because the window rendered white in this remote session.
