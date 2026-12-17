# GreenRoom — Documentation

GreenRoom is a portable desktop app that helps people prepare for job interviews. It gives the user an AI coach for practice sessions and a quiet notes panel for live calls.

## Documents

| File | What it covers |
| --- | --- |
| [PRD.md](PRD.md) | Product requirements: users, goals, flows, features, acceptance criteria, non-functional requirements. |
| [TRD.md](TRD.md) | Technical requirements: stack, architecture, modules, data, security, platforms, testing, release. |
| [PLAN.md](PLAN.md) | Delivery plan: milestones, 8 sprints, definition of done, risks, backlog. |
| [sprints/](sprints/) | One file per sprint with tasks, deliverables, and exit criteria. |
| [USER_GUIDE.md](USER_GUIDE.md) | How to use the app. |
| [PRIVACY.md](PRIVACY.md) | Privacy notice. |
| [TERMS.md](TERMS.md) | Terms of use. |
| [RELEASE_NOTES.md](RELEASE_NOTES.md) | Release 1.0 notes, known issues, and 1.1 items. |
| [REQUIREMENTS_AUDIT.md](REQUIREMENTS_AUDIT.md) | FR and NFR audit table with evidence. |

## Sprint files

1. [Sprint 1 — Foundation and shell](sprints/sprint-01.md)
2. [Sprint 2 — AI gateway and key storage](sprints/sprint-02.md)
3. [Sprint 3 — Sessions, hotkeys, and history](sprints/sprint-03.md)
4. [Sprint 4 — Mock interviews and STAR stories](sprints/sprint-04.md)
5. [Sprint 5 — Coaching features](sprints/sprint-05.md)
6. [Sprint 6 — Voice input and screen context](sprints/sprint-06.md)
7. [Sprint 7 — Offline mode, export, accessibility](sprints/sprint-07.md)
8. [Sprint 8 — Hardening and release 1.0](sprints/sprint-08.md)

## Status

- Version: 2.0
- Date: 2026-12-17
- Status: Release 1.0.0 (Sprints 1 to 8 complete; see RELEASE_NOTES.md for cuts and known issues).
- Code: `app/` (desktop UI), `core/` (library), `tools/mock-ai/` (dev mock server).

## Portability rule

The app is 100% portable. All data (config, logs, database, exports, notes, keys) lives in `<app folder>/data`. There is no OS app-data folder, no registry use, and no marker file. This rule is implemented in `core/src/paths.rs`.

## Stack

Rust with `eframe`/`egui` 0.38. The UI is in Rust. No webview, no Node.js. This replaces the Tauri 2 choice in version 1 of the TRD because the build machine has no C compiler or MSVC build tools.

## Key change from version 1

Version 1 asked for "invisible mode" that hides the app from the taskbar and Task Manager. Version 2 removes it.

Reasons:

- Supported OS APIs can remove the taskbar button. They cannot hide the app from Task Manager.
- Tricks that hide from Task Manager look like malware to antivirus tools.
- Hiding the app breaks screen readers and accessibility tools.
- The app is a preparation and coaching tool. It does not help deceive an employer.

Live mode is a transparent notes panel. The user can show it, hide it, or share it. It is not hidden from the system.

## Conventions

- Requirement IDs: `FR-xx` (functional), `NFR-xx` (non-functional), `US-xx` (user story).
- Priority: **Must** = in release 1.0. **Should** = in release 1.0 if the schedule holds, else 1.1. **Could** = after 1.0.
- The plan is 8 sprints of 2 weeks (16 weeks).
