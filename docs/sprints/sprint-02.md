# Sprint 2 — AI Gateway and Key Storage

- Length: 2 weeks
- Goal: A typed question gets a streamed answer from a real provider. Keys are encrypted. Every failure has a clear message.
- Requirements: FR-01, FR-02, FR-03, FR-07, FR-09; NFR-04, NFR-05.

## Tasks

- [ ] Provider config: add, edit, test, remove. Types: OpenRouter, OpenAI-compatible, local.
- [ ] First-run wizard: privacy notice, provider, key, connection test, model, answer language.
- [ ] Key storage: passphrase + Argon2id + AES-256-GCM for `secrets.enc` inside `<app folder>/data`. No OS keychain.
- [ ] Key handling: zeroize after use, redact in logs and errors, never send to the UI.
- [ ] AI gateway: request builder, SSE parser, streaming to UI, cancel within 200 ms.
- [ ] Timeouts: connect 10 s, read idle 60 s, total 180 s.
- [ ] Retry policy: 429 and 5xx only, max 2, backoff with jitter.
- [ ] Error codes and UI messages: `no_internet`, `bad_key`, `rate_limited`, `timeout`, `model_not_found`, `provider_error`, `cancelled`.
- [ ] Prompt template engine: placeholders, built-in templates (behavioral, technical, situational, coding coach, review, STAR, follow-up), edit and reset.
- [ ] Token estimate and context trimming with a visible "older text was trimmed" note. Advanced max context setting.
- [ ] Integration tests with `wiremock`: stream, cancel, 429 retry, 5xx, bad key, timeout.

## Deliverables

- End-to-end: question typed in the app -> streamed answer from a real provider.
- Encrypted secrets file and encrypted-at-rest test.
- Error state gallery in the UI (one screen or dev page).

## Acceptance checklist

- [ ] Connection test gives success or a clear error for: bad key, bad URL, no network, timeout.
- [ ] First text renders as it arrives. Cancel stops within 200 ms.
- [ ] Partial answer stays in the UI after a stream failure. Retry works.
- [ ] 429 and 5xx retry at most 2 times. 401/403/404 do not retry.
- [ ] Keys do not appear in any log file or error dialog (grep test).
- [ ] Templates can be created, edited, duplicated, reset.
- [ ] Trim note appears when history or context is cut.
- [ ] Tests run with no real provider call and no host other than the mock server.

## Demo script

1. Fresh profile: run the wizard with a mock provider, then a real one.
2. Ask a behavioral question. Show streaming and cancel.
3. Break the key on purpose. Show the error.
4. Show the encrypted secrets file is unreadable without the passphrase.

## Risks and notes

- Different providers differ in stream format. Add one fixture per provider.
- The passphrase is the only way to unlock keys. There is no OS keychain and no recovery backdoor.
