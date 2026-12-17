# Sprint 1 — Foundation and Shell

- Length: 2 weeks
- Goal: The app builds and runs on Windows, macOS, and Linux. Settings save. The overlay shell works.
- Requirements: FR-05, FR-08; NFR-02, NFR-06, NFR-10 (CI part).

## Tasks

- [x] Create the Rust workspace: `core/` (library) and `app/` (eframe/egui desktop app, UI in Rust).
- [x] Set up CI on GitHub Actions: build, `cargo test`, `cargo clippy`, `cargo fmt --check`, UI typecheck. Matrix: Windows, macOS, Ubuntu.
- [x] Make the app 100% portable: all data goes in `<app folder>/data` (config, logs, exports, database path). No OS app-data folder.
- [x] Build the app shell pages: Home, Settings, placeholder pages for the other screens. (Home, Coach, Templates, Settings; later features are marked "Sprint N" on Home.)
- [x] Build the overlay window: frameless, transparent, opacity 20%–100%, always-on-top toggle, size and position saved per display. (One saved window rectangle is restored on the same display.)
- [x] Build the Settings screen: theme (dark/light), font size, opacity, always-on-top, data folder path display. (Also high-contrast theme.)
- [x] Add the config store (`config.json`) with schema version and validation.
- [x] Add the local logger: rotating file, max 5 MB, redaction helper. No network.
- [x] Add the mock AI server tool (dev-only) in `tools/mock-ai/`.
- [x] Write the README for developers: how to run, test, and build.

## Deliverables

- Running app on 3 OS with a working overlay and Settings. (Verified on Windows; macOS/Linux via CI when it runs.)
- Green CI on 3 OS. (Workflow is in `.github/workflows/ci.yml`; needs a run on GitHub.)
- Mock AI server runs locally. (`greenroom-mock-ai.exe`, tested with curl: SSE stream and 401 for a bad key.)

## Acceptance checklist

- [x] Cold start under 2 s on the test laptop (first measurement recorded). (Release build, Windows test laptop: 219 ms to first window on first run, 187 ms on the second run.)
- [ ] Opacity changes from 20% to 100%. Text is readable at 20% (contrast check noted).
- [x] Window size and position restore after restart on the same display. (Rect is saved in `config.json` on change and on close.)
- [x] Settings apply without restart. Config file is valid JSON. (Covered by config tests and live UI updates.)
- [x] App starts from a ZIP in any folder and writes data only into `data` beside the executable. (Launched from a temp folder; `data/logs/app.log` created there.)
- [x] No network call on start (checked with a proxy or firewall log). (By code inspection: the app makes no HTTP request until the user runs a connection test or asks a question.)
- [ ] CI passes on Windows, macOS, Ubuntu.

## Demo script

1. Start the app from a portable folder.
2. Move and resize the overlay. Change opacity and theme.
3. Close and reopen. Show restored state.
4. Show the data folder contents and the CI run.

## Status notes

- Local checks on Windows (GNU toolchain): `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check` and `cargo build --workspace` pass.
- Cold start (release build, Windows, fresh folder): 219 ms first run, 187 ms second run. Both under 2 s.
- Not yet measured: contrast at 20% opacity, first CI run on GitHub, macOS/Linux run.
- On Windows with the `x86_64-pc-windows-gnu` toolchain, run `scripts/setup-windows-gnu.sh` once. Then use `scripts/cargo.sh` to run cargo with the helper tools on PATH.

## Risks and notes

- Transparent windows need per-OS testing in eframe/egui.
- On Windows with the `x86_64-pc-windows-gnu` toolchain, run `scripts/setup-windows-gnu.sh` once. Then use `scripts/cargo.sh` to run cargo with the helper tools on PATH.

## Status notes (2026-12-17)

- The opacity contrast check and the CI run on Windows, macOS, and Ubuntu were not done in this session. The app window rendered white in the remote test session (a bare eframe example did the same), so the visual opacity check was not possible here.
