# Sprint 5 — Coaching Features

- Length: 2 weeks
- Goal: The coach becomes personal: tailored questions from a resume and job description, a coding coach with hints, follow-ups, review, and a saved answer library.
- Requirements: FR-13, FR-14, FR-15, FR-16, FR-17.

## Tasks

- [ ] Resume and job description input: paste text, size cap, cut warning, local storage as `prep_documents`, clear action.
- [ ] Tailored prep: generate questions and talking points from the pasted text. Show what part of the text is sent.
- [ ] Coding coach mode: language field, hint levels 1–4, default output = approach + complexity + edge cases.
- [ ] Code review: paste code, get correctness issues, time and space complexity, edge cases, one improvement. "Draft" label in UI.
- [ ] Follow-up practice: at least one follow-up per answer in mock mode. Can be turned off.
- [ ] Post-interview review: summary, strengths, top 3 gaps, 3-step plan. Linked to the session. Start a new session from a weak question.
- [ ] Answer library: save, tag, search, favorite. Insert a snippet into the prompt box.
- [ ] Engine tests with fixtures for tailed prep, coding hints, and review parsing.

## Deliverables

- Resume/JD-based mock start.
- Coding coach with hint levels.
- Review screen with practice plan.
- Answer library.

## Acceptance checklist

- [ ] Pasted text is stored locally and can be cleared separately.
- [ ] A resume-based session uses the resume text only when the user starts that request.
- [ ] Hint level 1 does not give the approach. Level 2 gives the approach, not code. Level 4 gives a full example.
- [ ] Code review reports complexity and at least one edge case for a test snippet.
- [ ] Follow-ups appear after answers and stop when turned off.
- [ ] Review screen shows all four sections. "Practice this question" opens a new session with that question.
- [ ] Snippet insert fills the prompt box without sending.

## Demo script

1. Paste a resume and a job description. Generate 3 tailored questions.
2. Run a coding question at hint level 2, then paste a small solution for review.
3. Finish the session, open the review, start a new session from a weak question.
4. Save an answer to the library and insert it into a prompt.

## Risks and notes

- Resume text is sensitive. The preview before send is required, not optional.
- Token budget: a long resume plus JD may exceed the context. Trim with a clear note.
