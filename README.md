<div align="center">

# 🎬 GreenRoom

### Interview Rehearse App

**Walk into the room ready.** GreenRoom is a private, portable desktop coach for job interviews. Rehearse mock interviews, build STAR stories, sharpen coding answers, and keep calm notes in view — all on your own machine.

[![Status](https://img.shields.io/badge/status-Release%201.0-22c55e?style=for-the-badge)](#status)
[![Version](https://img.shields.io/badge/version-1.0.0-4f8cff?style=for-the-badge)](#status)
[![Rust](https://img.shields.io/badge/Rust-1.100+-dea584?style=for-the-badge&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![UI](https://img.shields.io/badge/UI-eframe%20%2F%20egui-8b5cf6?style=for-the-badge)](#tech-stack)
[![Privacy](https://img.shields.io/badge/telemetry-zero-0ea5e9?style=for-the-badge)](#privacy-first)
[![Portable](https://img.shields.io/badge/portable-100%25-f59e0b?style=for-the-badge)](#100-portable)

<a href="docs/USER_GUIDE.md">📘 User Guide</a> ·
<a href="docs/PRD.md">📄 PRD</a> ·
<a href="docs/TRD.md">🛠️ TRD</a> ·
<a href="docs/PLAN.md">🗺️ Plan</a> ·
<a href="docs/sprints/">🏃 Sprints</a> ·
<a href="docs/RELEASE_NOTES.md">📦 Release Notes</a> ·
<a href="docs/README.md">📚 All docs</a>

</div>

---

## ✨ Why GreenRoom?

Interviews are stressful. Most people get little real practice, little honest feedback, and no quiet moment to collect their thoughts. GreenRoom is the green room before the stage: a calm place to rehearse, review, and get better.

| | |
| --- | --- |
| 🎤 **Mock interviews** | Role-based, timed practice with scores, strengths, gaps, and a practice plan. |
| ⭐ **STAR story builder** | Turn real experience into clear Situation, Task, Action, Result stories. Save and reuse them. |
| 💻 **Coding coach** | Step-by-step hints, complexity, and edge cases — learn the approach, not just the answer. |
| 🧠 **Follow-up drills** | The coach asks “Why?” and “Can you give an example?” so you are ready for them. |
| 📝 **Quiet notes panel** | A transparent panel that stays in view during a call. You control it. |
| 🔐 **Private by design** | No account, no analytics, no cloud. All data stays in the app folder. |
| 📦 **100% portable** | Copy the folder, run from a USB drive. No install. No registry. |
| 🌍 **Your language** | Pick the answer language apart from the UI language. |
| 📴 **Offline mode** | Plug in a local model and rehearse without internet. |
| ♿ **Accessible** | Keyboard-first use, readable text, themes, and high contrast. |

> **Honest by design.** GreenRoom is for interview preparation and education only. It is a normal visible window. It does not hide from the system or feed answers to an employer without their knowledge.

---

## 🚀 Quick start

### Requirements

- **Rust** stable (tested with `1.100.1`)
- **Windows 10/11**, **macOS 13+**, or **Linux X11** with OpenGL
- No Node.js. No installers. No extra runtimes.

### Run

```sh
git clone <your-repo-url> greenroom
cd greenroom

scripts/cargo.sh run -p greenroom
```

### Test & build

```sh
scripts/cargo.sh test --workspace
scripts/cargo.sh build --release -p greenroom
```

The release binary is `target/release/greenroom.exe` (or `greenroom` on macOS/Linux). Copy it to any folder. The app creates `data/` beside it.

### Package and checks

```sh
scripts/package.sh                 # portable ZIP for this OS + SHA-256 checksum in dist/
scripts/security-check.sh          # static privacy and security checks
powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts/perf-check.ps1   # startup and memory budgets
```

### Local mock AI (dev only)

You can try the app without a real provider:

```sh
scripts/cargo.sh run -p greenroom-mock-ai
```

In the app, pick provider **Local (localhost)** with base URL `http://127.0.0.1:8787/v1`, model `mock-coach`, and any API key. Use a key that contains `bad` or `invalid` to test the `bad_key` error. The mock server is a development tool and is not part of the app binary.

### Windows + GNU toolchain note

The `x86_64-pc-windows-gnu` toolchain needs real MinGW `dlltool.exe` and `as.exe`. Put them and their DLLs in `tools/bin/` (see `scripts/setup-windows-gnu.sh` for the file list and MSYS2 packages). `scripts/cargo.sh` adds that folder to `PATH`. The `msvc` toolchain works without them.

SQLCipher uses vendored OpenSSL, so the build also needs a C compiler and Perl. On this machine `scripts/cargo.sh` uses the portable MinGW-w64 GCC in `tools/gcc/` and the Perl modules in `tools/perl5/` when they exist (both folders are gitignored). Without them, install a C compiler and Perl, or use the `msvc` toolchain with a C compiler.

### Optional local speech-to-text

Local transcription uses `whisper-rs` behind the optional `whisper` Cargo feature. It needs `cmake` and `libclang`. The default build does not include it and shows a clear message when you try to transcribe. To include it:

```sh
scripts/cargo.sh build -p greenroom --features greenroom/whisper
```

Then set a Whisper model file path in Settings. The model file is not included; use a `ggml` Whisper model (about 75 MB for `tiny.en`, about 142 MB for `base.en`).

---

## 📦 100% portable

Everything GreenRoom needs lives beside the executable:

```text
greenroom/
├── greenroom.exe        # the app
└── data/                # created on first start
    ├── config.json      # settings
    ├── logs/app.log     # local log, rotates at 5 MB, secrets redacted
    ├── exports/         # exported prep packs and sessions
    ├── secrets.enc      # encrypted API keys (Argon2id + AES-256-GCM)
    ├── templates.json   # prompt templates (built-in and custom)
    └── greenroom.db     # encrypted history database (SQLCipher)
```

- No OS app-data folder.
- No registry writes.
- No marker files.
- Move or copy the folder — the app and its data move together.

---

## 🔒 Privacy first

| Promise | How |
| --- | --- |
| No tracking | Zero analytics, zero telemetry, zero crash reporting. |
| Your key, your provider | Prompts go only to the AI provider you configure. |
| Local data | History, stories, notes, and keys stay in `data/`. The API key file `secrets.enc` is encrypted with your passphrase. |
| Consent | The app asks before microphone or screen capture. Audio is kept in memory and is never written to disk. |
| Honest use | Visible window, clear terms, no hidden behavior. |

---

## 🧭 Product map

```text
┌──────────────┐   ┌──────────────┐   ┌──────────────┐   ┌──────────────┐
│  Prepare     │ → │  Rehearse    │ → │  Review      │ → │  Improve     │
│  resume + JD │   │  mock, STAR, │   │  scores,     │   │  practice    │
│  question    │   │  coding,     │   │  gaps, and   │   │  plan, retry │
│  bank        │   │  follow-ups  │   │  strengths   │   │  weak spots  │
└──────────────┘   └──────────────┘   └──────────────┘   └──────────────┘
```

### Feature status

| Feature | Status | Sprint |
| --- | --- | --- |
| App shell, themes, opacity, always-on-top, saved window position | ✅ Done | 1 |
| Settings, config, portable data folder, local logger | ✅ Done | 1 |
| AI providers, streaming answers, key storage, prompt templates | ✅ Done | 2 |
| Sessions, hotkeys, encrypted history, notes panel | ✅ Done | 3 |
| Mock interviews, question bank, STAR stories | ✅ Done | 4 |
| Resume/JD input, coding coach, review, answer library | ✅ Done | 5 |
| Voice input, screen context with consent | ✅ Done (see cuts) | 6 |
| Offline mode, prep pack export, accessibility, themes, languages, speech feedback, usage stats | ✅ Done | 7 |
| Hardening, packaging, docs, requirement audit, release 1.0 | ✅ Done (see release notes) | 8 |

Full plan: **[docs/PLAN.md](docs/PLAN.md)** · Sprint details: **[docs/sprints/](docs/sprints/)**

**Known issues and cuts (honest status):** local transcription is behind the optional `whisper` feature and was not built or tested here. Screen reading is included for Windows (UI Automation). macOS Accessibility, Linux AT-SPI2, the OCR fallback, and the Wayland portal are not included in this build and return clear messages. Code signing and macOS/Linux builds were not done here. See [docs/RELEASE_NOTES.md](docs/RELEASE_NOTES.md), [docs/sprints/sprint-06.md](docs/sprints/sprint-06.md), and [docs/REQUIREMENTS_AUDIT.md](docs/REQUIREMENTS_AUDIT.md).

---

## 🛠 Tech stack

| Layer | Choice |
| --- | --- |
| Language | Rust |
| Desktop UI | `eframe` / `egui` 0.38 — native, single process, no webview |
| Storage | SQLCipher (encrypted SQLite) via `rusqlite` + `rusqlite_migration`, WAL mode |
| Crypto | Argon2id + AES-256-GCM for `secrets.enc` |
| HTTP client | `reqwest` (native-tls), `tokio`, SSE streaming |
| Voice | `cpal` microphone capture; local Whisper via `whisper-rs` (optional `whisper` feature) |
| Screen context | Windows UI Automation (`windows` crate) |
| Global hotkeys | `global-hotkey` |
| Offline (planned) | Local model via llama.cpp / localhost endpoint |
| Tests | `cargo test`, `wiremock` |
| CI | GitHub Actions on Windows, macOS, Linux |

---

## 🗂 Project layout

```text
greenroom/
├── app/                  # desktop app: window, wizard, Coach, Mock, STAR, Prep, Coding, Answers, History, Notes, Settings
├── core/                 # core library: config, paths, logging, secrets, gateway, templates, tokens, db, session, hotkeys, export, question bank, mock, star, prep, coding, review, voice, screen, theme, net, speech, language
│   └── src/
├── docs/                 # PRD, TRD, plan, sprint files
├── scripts/              # cargo wrapper and Windows GNU tool setup
├── tools/mock-ai/        # dev-only local mock AI server (SSE)
├── tools/bin/            # MinGW dlltool + as for the GNU toolchain (local)
├── tools/gcc/            # portable MinGW-w64 GCC for SQLCipher/OpenSSL (local, gitignored)
├── tools/perl5/          # Perl modules for OpenSSL build (local, gitignored)
├── .github/workflows/    # CI
├── Cargo.toml            # workspace
└── README.md
```

---

## 📚 Documentation

| Document | What it answers |
| --- | --- |
| [docs/PRD.md](docs/PRD.md) | What we build and why: users, flows, features, acceptance criteria. |
| [docs/TRD.md](docs/TRD.md) | How we build it: stack, modules, data, security, platforms. |
| [docs/PLAN.md](docs/PLAN.md) | When we build it: milestones, 8 sprints, risks, release criteria. |
| [docs/sprints/](docs/sprints/) | Sprint-by-sprint tasks, deliverables, and demo scripts. |
| [docs/USER_GUIDE.md](docs/USER_GUIDE.md) | How to use the app: pages, shortcuts, voice, screen, offline, export, troubleshooting. |
| [docs/PRIVACY.md](docs/PRIVACY.md) | What stays local, what is sent, consent, and data controls. |
| [docs/TERMS.md](docs/TERMS.md) | Terms of use and honest-use rules. |
| [docs/RELEASE_NOTES.md](docs/RELEASE_NOTES.md) | Release 1.0 highlights, known issues, and items for 1.1. |
| [docs/REQUIREMENTS_AUDIT.md](docs/REQUIREMENTS_AUDIT.md) | FR and NFR audit table with evidence. |
| [docs/README.md](docs/README.md) | Doc index and conventions. |

---

## 🤝 Contributing

1. Read [docs/PLAN.md](docs/PLAN.md) and the current sprint file.
2. Create a branch for your task.
3. Keep the rules: no telemetry, all data in `<app folder>/data`, no hidden window behavior.
4. Run `scripts/cargo.sh test --workspace` before you open a pull request.
5. Update the docs when behavior changes.

---

<div align="center">

**GreenRoom — Interview Rehearse App**

*Rehearse well. Walk in ready.* 🎬

</div>
