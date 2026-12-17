<div align="center">

# 🎬 GreenRoom

### Interview Rehearse App

**Walk into the room ready.** GreenRoom is a private, portable desktop coach for job interviews. Rehearse mock interviews, build STAR stories, sharpen coding answers, and keep calm notes in view — all on your own machine.

[![Status](https://img.shields.io/badge/status-Sprint%201%20complete-22c55e?style=for-the-badge)](#status)
[![Version](https://img.shields.io/badge/version-0.1.0-4f8cff?style=for-the-badge)](#status)
[![Rust](https://img.shields.io/badge/Rust-1.100+-dea584?style=for-the-badge&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![UI](https://img.shields.io/badge/UI-eframe%20%2F%20egui-8b5cf6?style=for-the-badge)](#tech-stack)
[![Privacy](https://img.shields.io/badge/telemetry-zero-0ea5e9?style=for-the-badge)](#privacy-first)
[![Portable](https://img.shields.io/badge/portable-100%25-f59e0b?style=for-the-badge)](#100-portable)

<a href="docs/PRD.md">📄 PRD</a> ·
<a href="docs/TRD.md">🛠️ TRD</a> ·
<a href="docs/PLAN.md">🗺️ Plan</a> ·
<a href="docs/sprints/">🏃 Sprints</a> ·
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

### Windows + GNU toolchain note

The `x86_64-pc-windows-gnu` toolchain needs real MinGW `dlltool.exe` and `as.exe`. Put them and their DLLs in `tools/bin/` (see `scripts/setup-windows-gnu.sh` for the file list and MSYS2 packages). `scripts/cargo.sh` adds that folder to `PATH`. The `msvc` toolchain works without them.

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
    ├── secrets.enc      # encrypted API keys (Sprint 2)
    └── greenroom.db     # encrypted history database (Sprint 3)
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
| Local data | History, stories, notes, and keys stay encrypted in `data/`. |
| Consent | The app asks before microphone or screen capture (Sprint 6). |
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
| AI providers, streaming answers, key storage, prompt templates | 🔜 Next | 2 |
| Sessions, hotkeys, encrypted history, notes panel | 📋 Planned | 3 |
| Mock interviews, question bank, STAR stories | 📋 Planned | 4 |
| Resume/JD input, coding coach, review, answer library | 📋 Planned | 5 |
| Voice input, screen context with OCR and consent | 📋 Planned | 6 |
| Offline mode, export, accessibility, themes, languages | 📋 Planned | 7 |
| Hardening, packaging, release 1.0 | 📋 Planned | 8 |

Full plan: **[docs/PLAN.md](docs/PLAN.md)** · Sprint details: **[docs/sprints/](docs/sprints/)**

---

## 🛠 Tech stack

| Layer | Choice |
| --- | --- |
| Language | Rust |
| Desktop UI | `eframe` / `egui` 0.38 — native, single process, no webview |
| Storage (planned) | SQLCipher (encrypted SQLite) via `rusqlite` |
| Crypto (planned) | Argon2id + AES-256-GCM |
| Voice (planned) | Local Whisper via `whisper-rs` |
| Offline (planned) | Local model via llama.cpp / localhost endpoint |
| Tests | `cargo test`, `wiremock` |
| CI | GitHub Actions on Windows, macOS, Linux |

---

## 🗂 Project layout

```text
greenroom/
├── app/                  # desktop app: window, UI, settings, shell
├── core/                 # core library: config, paths, logging, redaction
│   └── src/
├── docs/                 # PRD, TRD, plan, sprint files
├── scripts/              # cargo wrapper and Windows GNU tool setup
├── tools/bin/            # MinGW dlltool + as for the GNU toolchain (local)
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
