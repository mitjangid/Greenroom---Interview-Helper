# Sprint 4 — Mock Interviews and STAR Stories

- Length: 2 weeks
- Goal: A user can finish a full mock interview and get a score. A user can build and save STAR stories.
- Requirements: FR-10, FR-11, FR-12, FR-19; US-02, US-03.

## Tasks

- [x] Question bank: seed 150+ questions with type, role group, and difficulty. Search, filter, favorite, mark as used. Add a custom question.
- [x] Mock interview engine: pick role, type, length (3/5/10), timer on/off, follow-ups on/off.
- [x] Question flow: one question at a time, wait for the answer, send the next only after the user acts.
- [x] Scoring: one model call per answer with a fixed rubric. Score 1–5 and a short reason. Store the score with the message.
- [x] End report: total score, strengths, top 3 gaps, 3-step practice plan. Save with the session.
- [x] STAR story builder: stepwise S, T, A, R prompts. Final draft of 120–200 words in the chosen language. Edit before save.
- [x] Story library: list, search, filter by tag, edit, delete. Attach a story as context to a mock answer.
- [x] Session timer and pause: optional timer per question (30 s–5 min) with a soft alert.
- [x] Engine tests with fixed fixtures: scoring parse, report parse, STAR flow.

## Deliverables

- End-to-end mock interview with a saved report.
- Working STAR story builder and library.
- Seeded question bank.

## Acceptance checklist

- [ ] User can finish a 3-question mock interview and see the report.
- [x] Each answer has a score and a reason. A failed score call does not lose the answer.
- [x] Question bank has 150+ questions. Search and filter return correct results.
- [x] STAR story saves with title, tags, and date. Search finds it by tag.
- [ ] A story can be attached to a mock answer and appears in the sent context.
- [x] Timer alert fires at the limit and at pause the timer stops.
- [ ] Session and report appear in History.

## Demo script

1. Start a 3-question behavioral mock for a software role.
2. Answer with one follow-up on. Show the timer.
3. Show the report and the saved session.
4. Build a STAR story from a past project, save it, attach it to a new answer.

## Risks and notes

- Scoring output is model text. Parse defensively and show the raw text if parsing fails.
- Question bank quality matters. Write the seeds in-house; do not generate them only with a model without review.

## Status notes (2026-12-17)

- Core modules are implemented and unit tested: `question_seeds.rs` (185 seed questions), `question_bank.rs` (role groups, filters), `mock_interview.rs` (selection, scoring prompt/parser, follow-ups, report prompt/parser, timer), `star.rs` (stepwise flow, draft prompt, fallback, tags), `db.rs` (questions, stories, reviews).
- App pages are implemented: Mock, STAR, Questions, and the review section in History.
- Not verified in this session: end-to-end mock run in the UI (the window rendered white in this remote session, same as a bare eframe example).
