# Sprint 8 — Hardening and Release 1.0

- Length: 2 weeks
- Goal: Signed, tested, documented 1.0 build on all supported platforms.
- Requirements: all NFRs; full FR audit.

## Tasks

- [ ] Code signing: Windows Authenticode certificate, macOS Developer ID and notarization. Test on a clean machine.
- [ ] Packaging: one portable ZIP per OS (Windows, macOS, Linux) with the executable. The app creates `data/` beside itself. Publish checksums.
- [ ] Portable test: run from a USB drive and a read-only folder; confirm data location and error message.
- [ ] Security review: native UI surface, key handling, log redaction, screen text injection guard, all writes stay inside `<app folder>/data`, dependency audit (`cargo audit`).
- [ ] Privacy test: capture all network traffic during a full session. Confirm only the provider host (and localhost for the local model).
- [ ] Performance measurement: cold start, idle memory, overlay memory, cancel time, app overhead. Compare with budgets.
- [ ] Full test pass: unit, integration, engine, UI checklist, cross-platform smoke, crash/restart.
- [ ] Bug triage: fix all P1/P2. Log P3 as known issues.
- [ ] Docs: user guide, privacy notice, terms of use, release notes, developer README.
- [ ] Requirement audit: check every PRD `Must` item against evidence. List slipped `Should` items for 1.1.
- [ ] Tag release 1.0 and publish artifacts and checksums.

## Deliverables

- Portable ZIPs for Windows, macOS, and Linux (signing is optional).
- Release notes and known issues list.
- Completed requirement audit table.

## Acceptance checklist

- [ ] All `Must` requirements pass with evidence.
- [ ] Performance budgets in TRD Section 9 pass on the test laptop.
- [ ] Privacy test passes: no non-provider host contacted.
- [ ] Crash and restart test passes with no data loss.
- [ ] Clean-machine install and run on Windows and macOS without a security warning block.
- [ ] Portable ZIP runs from a USB drive.
- [ ] Wipe-all leaves no user data files behind.
- [ ] Docs are complete and spell-checked.
- [ ] Release notes list slipped `Should` items.

## Demo script

1. Install 1.0 on a clean Windows machine and a clean macOS machine.
2. Run from a USB drive.
3. Run a full mock interview and export the prep pack.
4. Show the privacy test log and the requirement audit table.

## Risks and notes

- Signing certificates and notarization can take days. Start the paperwork in Sprint 7 and keep a beta build ready.
- If signing is blocked, ship a beta labeled unsigned with clear instructions. Do not call it a final release.
- Freeze features at day 1 of this sprint. Only fixes for P1/P2 bugs go in.
