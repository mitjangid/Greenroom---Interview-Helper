# GreenRoom — Delivery Plan

- Version: 1.0
- Date: 2026-12-17
- Related: [PRD.md](PRD.md), [TRD.md](TRD.md), [sprints/](sprints/)

## 1. Plan summary

- Release target: version 1.0.
- Shape: 8 sprints of 2 weeks (16 weeks).
- Team assumption: 1 to 2 developers, with product review at each sprint end.
- Method: each sprint ends with a demo, a checklist pass, and a release-ready build.

## 2. Milestones

| Milestone | Sprints | Outcome |
| --- | --- | --- |
| M1 — Foundations | 1–2 | App shell runs on 3 OS. Settings save. Encrypted keys. Streaming answer from a real provider. |
| M2 — Core prep loop | 3–4 | Sessions, overlay, hotkeys, encrypted history. Mock interview with score. STAR story builder. |
| M3 — Coaching and input | 5–6 | Resume/JD input, coding coach, review, voice input, screen context with consent. |
| M4 — Release 1.0 | 7–8 | Offline mode, export, accessibility, themes, signing, performance checks, release. |

## 3. Sprint map

| Sprint | Goal | Main requirement IDs | File |
| --- | --- | --- | --- |
| 1 | Project foundation and overlay shell | FR-05, FR-08, NFR-02, NFR-06 | [sprint-01.md](sprints/sprint-01.md) |
| 2 | AI gateway, provider setup, key storage | FR-01, FR-02, FR-03, FR-07, FR-09 | [sprint-02.md](sprints/sprint-02.md) |
| 3 | Sessions, hotkeys, encrypted history | FR-04, FR-06, FR-18, FR-22 | [sprint-03.md](sprints/sprint-03.md) |
| 4 | Mock interviews, question bank, STAR stories | FR-10, FR-11, FR-12, FR-19 | [sprint-04.md](sprints/sprint-04.md) |
| 5 | Coaching: resume/JD, coding, review, library | FR-13, FR-14, FR-15, FR-16, FR-17 | [sprint-05.md](sprints/sprint-05.md) |
| 6 | Voice input and screen context | FR-20, FR-21 | [sprint-06.md](sprints/sprint-06.md) |
| 7 | Offline mode, export, accessibility, extras | FR-23, FR-24, FR-25, FR-26, FR-27, FR-28 | [sprint-07.md](sprints/sprint-07.md) |
| 8 | Hardening, signing, release 1.0 | All NFRs; FR audit | [sprint-08.md](sprints/sprint-08.md) |

## 4. Definition of Ready

A story or task can start when:

- The requirement ID exists in the PRD.
- Acceptance criteria are written and testable.
- Dependencies are known.
- The design choice is recorded in the TRD or the sprint file.

## 5. Definition of Done

A task is done when:

- Code is merged and builds on Windows, macOS, and Linux.
- Unit tests cover new logic. Integration tests cover gateway or engine changes.
- Acceptance criteria pass with evidence (test output, manual checklist, or demo recording).
- No new network host is added outside the provider policy.
- No secrets or prompt text in logs.
- Docs (PRD, TRD, sprint file) are updated if behavior changed.
- No open P1 or P2 bugs in the sprint scope.

## 6. Sprint ceremonies

- Planning (day 1): pick tasks, confirm the goal, estimate.
- Daily or alternate-day check: blockers only.
- Demo (last day): run the acceptance checklist on a clean machine or profile.
- Review and retro: update this plan, the risk register, and the backlog.

## 7. Change control

- Scope cuts go to the backlog. A **Should** item can slip to 1.1 without a plan change.
- A **Must** item cannot drop without a written PRD change and product sign-off.
- New features need a PRD line and an acceptance criterion before they enter a sprint.

## 8. Risk register

| ID | Risk | Likelihood | Impact | Mitigation | Owner |
| --- | --- | --- | --- | --- | --- |
| R-01 | Provider APIs differ in stream format | Medium | Medium | Adapter layer + fixtures per provider | Backend |
| R-02 | Screen reading breaks on OS updates | Medium | High | Adapter layer, OCR fallback, test on pinned OS versions | Backend |
| R-03 | Wayland support gaps | High | Medium | Portal capture, in-app hotkeys, clear UI notice | Backend |
| R-04 | Code signing takes long | Medium | Medium | Start early, beta without signing if needed | Release |
| R-05 | Voice model size confuses users | Medium | Low | Optional install, show size, clear error | Product |
| R-06 | Local model speed is poor on low-end PCs | Medium | Low | Mark as optional, set expectations, show speed note | Product |
| R-07 | App image problem (perception as a cheat tool) | Medium | High | Honest positioning, no hidden mode, clear terms | Product |
| R-08 | Encryption/key loss by forgotten passphrase | Medium | Medium | Warning at setup, export reminder | Product |
| R-09 | Scope too big for 16 weeks | Medium | Medium | Should items can slip to 1.1; Must list is fixed | PM |
| R-10 | Dependency vulnerability | Low | High | `cargo audit` in CI, pin versions | Backend |

## 9. Release criteria for 1.0

- All **Must** requirements pass their acceptance criteria.
- **Should** items that slipped are listed in the release notes as "coming in 1.1".
- Performance budgets in TRD Section 9 pass on the test laptop.
- Privacy test passes: no host other than the provider is contacted.
- Crash and restart test passes with no data loss.
- Signed builds on Windows and macOS. Checksums on Linux.
- Docs complete: user guide, privacy notice, terms, release notes.

## 10. Backlog (after 1.0)

| Item | Why later | Note |
| --- | --- | --- |
| Plugin system | Security surface needs a permission model | Design after 1.0 |
| Encrypted cloud sync | Needs a service and a privacy design | Optional, user-controlled |
| Signed automatic updates | Conflicts with portable first approach | 1.1 candidate |
| Mobile apps | Separate platforms | Not planned |
| Live call transcription | Legal and consent risk | Not planned |
| PDF export polish | Markdown covers 1.0 | 1.1 candidate |
| OS speech-to-text input | Local Whisper covers 1.0 | Evaluate from feedback |
