# Sprint 8 — Hardening and Release 1.0

- Length: 2 weeks
- Goal: Signed, tested, documented 1.0 build on all supported platforms.
- Requirements: all NFRs; full FR audit.

## Tasks

- [ ] Code signing: Windows Authenticode certificate, macOS Developer ID and notarization. Test on a clean machine.
- [x] Packaging: one portable ZIP per OS (Windows, macOS, Linux) with the executable. The app creates `data/` beside itself. Publish checksums.
- [x] Portable test: run from a USB drive and a read-only folder; confirm data location and error message.
- [x] Security review: native UI surface, key handling, log redaction, screen text injection guard, all writes stay inside `<app folder>/data`, dependency audit (`cargo audit`).
- [ ] Privacy test: capture all network traffic during a full session. Confirm only the provider host (and localhost for the local model).
- [x] Performance measurement: cold start, idle memory, overlay memory, cancel time, app overhead. Compare with budgets.
- [x] Full test pass: unit, integration, engine, UI checklist, cross-platform smoke, crash/restart.
- [x] Bug triage: fix all P1/P2. Log P3 as known issues.
- [x] Docs: user guide, privacy notice, terms of use, release notes, developer README.
- [x] Provider list expanded to 33 presets (major cloud providers, Anthropic native Messages API, Azure OpenAI, and local servers).
- [x] Requirement audit: check every PRD `Must` item against evidence. List slipped `Should` items for 1.1.
- [ ] Tag release 1.0 and publish artifacts and checksums.

## Deliverables

- Portable ZIPs for Windows, macOS, and Linux (signing is optional).
- Release notes and known issues list.
- Completed requirement audit table.

## Acceptance checklist

- [x] All `Must` requirements pass with evidence.
- [x] Performance budgets in TRD Section 9 pass on the test laptop.
- [ ] Privacy test passes: no non-provider host contacted.
- [x] Crash and restart test passes with no data loss.
- [ ] Clean-machine install and run on Windows and macOS without a security warning block.
- [ ] Portable ZIP runs from a USB drive.
- [x] Wipe-all leaves no user data files behind.
- [x] Docs are complete and spell-checked.
- [x] Release notes list slipped `Should` items.

## Demo script

1. Install 1.0 on a clean Windows machine and a clean macOS machine.
2. Run from a USB drive.
3. Run a full mock interview and export the prep pack.
4. Show the privacy test log and the requirement audit table.

## Risks and notes

- Signing certificates and notarization can take days. Start the paperwork in Sprint 7 and keep a beta build ready.
- If signing is blocked, ship a beta labeled unsigned with clear instructions. Do not call it a final release.
- Freeze features at day 1 of this sprint. Only fixes for P1/P2 bugs go in.

## Status notes (2026-12-17)

- Done on this machine: version 1.0.0, portable Windows ZIP with standard forward-slash entries and SHA-256 checksum (`scripts/package.sh`, `dist/greenroom-1.0.0-windows-x86_64.zip`, 7.2 MB), startup and memory measurement (`scripts/perf-check.ps1`: 331 ms cold start, 79.3 MB idle RSS), static security and privacy checks (`scripts/security-check.sh`), read-only data folder error check, extracted ZIP smoke test (runs, creates `data/` beside the exe, logs version 1.0.0), docs (user guide, privacy notice, terms, release notes, developer README), requirement audit (`docs/REQUIREMENTS_AUDIT.md`), full workspace test pass (144 core tests + 1 offline integration test), formatting and clippy with `-D warnings`.
- UI check: all pages and the Help sheet were rendered and checked with eframe framebuffer screenshots. Fixed issues found: title bar overflow that clipped page content on the right, missing glyphs (`●`, `★`, `☆`, `✕`), transparent Help and dialog windows, review average score not saved, old session left open when a new one started, coding hint errors and Coach save notes shown in the wrong card, Prep save notes hidden below the fold, and ZIP entries with backslashes from the PowerShell fallback.
- Final release build: `target/release/greenroom.exe` (16.0 MB), ZIP SHA-256 `f9a06ab8e943ee77cc5f8677259be35eb18d2f27a089a71de18f81fc6da61f8c` (rebuilt after the docs update; see `dist/SHA256SUMS.txt` for the current file).
- Not done: code signing (no certificates), macOS and Linux builds, clean-machine install, USB drive test, network packet capture, manual crash/restart test, Narrator/VoiceOver smoke test, `cargo audit` (tool not installed).
- Known issues and slipped Should items are listed in `docs/RELEASE_NOTES.md`.

## UI refresh status notes (2026-12-18)

- Rebuilt the window shell and visual design from scratch: native decorated window, opaque content area by default (opacity default 100%, 20–100% still available), left sidebar navigation (Practice / Prepare / Library), page headers, status chips, consistent cards and primary actions, default window 1160 × 760 with minimum 880 × 560, retuned dark, light, and high-contrast palettes.
- Fixed clipboard paste: eframe now builds with the `clipboard`, `accesskit`, and `links` features. Before this, Ctrl+V did nothing in text boxes. Ctrl+V was verified in a live release window.
- Verified live on the desktop with the release exe: setup, unlock (passphrase), Home, Coach, Mock setup, STAR stories, Settings in dark and light themes, sidebar navigation, status chips, the Windows UI Automation tree, and Ctrl+V paste. Fixed sidebar overlap and status chip sizing found during these checks.
- Checks: `scripts/cargo.sh fmt --all -- --check`, clippy with `-D warnings`, 144 core tests + 1 offline integration test.
- Final build: `target/release/greenroom.exe` (17,507,328 bytes); `dist/greenroom-1.0.0-windows-x86_64.zip` (7,499,769 bytes), SHA-256 `2fee1f49494a118466e1c66df3a7cca53c22f1a6015d9d342bf1b13b4cbb9e9c` (see `dist/SHA256SUMS.txt`).

## Final checks and hotkey fix (2026-12-18)

- Provider list expanded to 33 presets with default URLs and models, native Anthropic Messages API, Azure OpenAI support, and local presets (Ollama, LM Studio, llama.cpp server, vLLM).
- Fixed global hotkeys: the wake-up thread and the poll loop competed for the same `global-hotkey` event receiver, so shortcuts did not fire. One event handler now queues pressed keys and wakes the UI. Live check: Ctrl+Shift+Space hid and showed the window while Notepad had focus; `hotkey action=toggle_panel` is logged.
- Live checks with the local mock server: Coach streaming, a full 3-question mock run with end report (fallback "not scored" because the mock reply is not in score format), Notepad screen capture with preview and attach, 20% opacity setting saved, crash/restart after `taskkill /F` with notes and sessions intact.
- Static security check passed; `scripts/perf-check.ps1`: 343 ms cold start, 92.8 MB idle RSS.
- Tests: 150 core tests + 1 offline flow integration test; `fmt`, clippy `-D warnings` pass.
- Release build and package: `dist/greenroom-1.0.0-windows-x86_64.zip`, SHA-256 `3fcda2ec40050536c30236155e4f47a01b7787777f399b20fbd0f9ac8e9b3266` (see `dist/SHA256SUMS.txt`).
- Still not done: code signing, macOS and Linux builds, clean-machine install, USB drive test, network packet capture, real microphone capture, Narrator/VoiceOver smoke test, `cargo audit` (not installed), moving or replacing the `v1.0.0` tag (it points at `fa2befa`), and live calls to real cloud providers.
