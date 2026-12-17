# Sprint 1 — Foundation and Shell

- Length: 2 weeks
- Goal: The app builds and runs on Windows, macOS, and Linux. Settings save. The overlay shell works.
- Requirements: FR-05, FR-08; NFR-02, NFR-06, NFR-10 (CI part).

## Tasks

- [x] Create the Rust workspace: `core/` (library) and `app/` (eframe/egui desktop app, UI in Rust).
- [ ] Set up CI on GitHub Actions: build, `cargo test`, `cargo clippy`, `cargo fmt --check`, UI typecheck. Matrix: Windows, macOS, Ubuntu.
- [x] Make the app 100% portable: all data goes in `<app folder>/data` (config, logs, exports, database path). No OS app-data folder.
- [ ] Build the app shell pages: Home, Settings, placeholder pages for the other screens.
- [ ] Build the overlay window: frameless, transparent, opacity 20%–100%, always-on-top toggle, size and position saved per display.
- [ ] Build the Settings screen: theme (dark/light), font size, opacity, always-on-top, data folder path display.
- [ ] Add the config store (`config.json`) with schema version and validation.
- [ ] Add the local logger: rotating file, max 5 MB, redaction helper. No network.
- [ ] Add the mock AI server tool (dev-only) in `tools/mock-ai/`.
- [ ] Write the README for developers: how to run, test, and build.

## Deliverables

- Running app on 3 OS with a working overlay and Settings.
- Green CI on 3 OS.
- Mock AI server runs locally.

## Acceptance checklist

- [ ] Cold start under 2 s on the test laptop (first measurement recorded).
- [ ] Opacity changes from 20% to 100%. Text is readable at 20% (contrast check noted).
- [ ] Window size and position restore after restart on the same display.
- [ ] Settings apply without restart. Config file is valid JSON.
- [ ] App starts from a ZIP in any folder and writes data only into `data` beside the executable.
- [ ] No network call on start (checked with a proxy or firewall log).
- [ ] CI passes on Windows, macOS, Ubuntu.

## Demo script

1. Start the app from a portable folder.
2. Move and resize the overlay. Change opacity and theme.
3. Close and reopen. Show restored state.
4. Show the data folder contents and the CI run.

## Risks and notes

- Transparent windows need per-OS testing in eframe/egui.
- On Windows with the `x86_64-pc-windows-gnu` toolchain, run `scripts/setup-windows-gnu.sh` once. Then use `scripts/cargo.sh` to run cargo with the helper tools on PATH.
