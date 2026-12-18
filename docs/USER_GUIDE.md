# GreenRoom — User Guide

GreenRoom is a portable desktop app for interview practice. It helps you rehearse mock interviews, build STAR stories, practice coding questions, and keep notes in view. All data stays in the `data` folder beside the app.

## 1. Start the app

1. Put `greenroom.exe` (Windows) or `greenroom` (macOS/Linux) in any folder.
2. Run it. The app creates a `data` folder beside the executable.
3. On first start, pick a provider, enter your API key, and set a passphrase with at least 8 characters.
4. Click **Finish setup**.

The passphrase encrypts your API key and your local database. Keep it safe. GreenRoom cannot recover it.

### Providers

The Provider menu in setup and Settings has 33 presets. When you pick a preset, GreenRoom fills the base URL and a default model name. You can edit both fields.

- **Cloud**: OpenRouter, OpenAI, Anthropic (Claude), Google Gemini, xAI (Grok), DeepSeek, Groq, Mistral AI, Perplexity, Together AI, Fireworks AI, Cohere, Cerebras, SambaNova, NVIDIA NIM, GitHub Models, Moonshot AI (Kimi), Zhipu AI (GLM), Alibaba Qwen (DashScope), MiniMax, SiliconFlow, Hyperbolic, Nebius AI Studio, Novita AI, Chutes, Requesty, Azure OpenAI, and Custom (OpenAI-compatible).
- **Local**: Ollama, LM Studio, llama.cpp server, vLLM, and Local (localhost). Local presets do not need an API key and accept only `http://localhost` or `http://127.0.0.1`.
- **Azure OpenAI**: replace `YOUR-RESOURCE` and `YOUR-DEPLOYMENT` in the base URL with your Azure values. The model field is your deployment name.
- **Anthropic**: uses the native Messages API. Other cloud presets use the OpenAI-compatible chat completions API.
- Cloud presets must use HTTPS. You need your own account and API key for each provider.

## 2. Pages

The app uses a normal Windows title bar. A left sidebar groups the pages into Practice, Prepare, and Library. The current session state is shown at the bottom of the sidebar and in the page header.

| Page | What you can do |
| --- | --- |
| Home | See status, network state, local usage counts, and quick actions. |
| Coach | Ask an interview question. Get a streaming answer. Use voice input or screen text as context. |
| Mock | Start a mock interview: role, type, length (3/5/10), timer, follow-ups. Get a score and a report. |
| STAR | Build a story step by step: Situation, Task, Action, Result. Save it to your story library. |
| Questions | Search and filter 180+ questions. Mark favorites and used questions. Add your own. |
| Prep | Paste a resume and job description. Get tailored questions and talking points. |
| Coding | Pick a language and a hint level (1–4). Get a code review with correctness, complexity, and edge cases. |
| Answers | Save answers, add tags, search, mark favorites, and insert a snippet into your prompt. |
| History | Open, filter, export, or delete sessions. Get a post-interview review. |
| Notes | Write timestamped notes. Copy them. Works offline. |
| Templates | Edit the prompt templates. |
| Settings | Provider, appearance, voice and screen, shortcuts, data controls, and privacy notice. |

## 3. Keyboard and shortcuts

- **Tab / Shift+Tab**: move between controls.
- **Ctrl+V**: paste text or an API key into any text box. **Ctrl+C** / **Ctrl+X** also work.
- **Enter / Space**: activate the focused button.
- **Esc**: cancel the current answer (default shortcut).
- **F1**: open or close the help sheet.
- Global shortcuts (change them in Settings):
  - Show or hide the panel: `Ctrl+Shift+Space`
  - Push to talk: `Ctrl+Shift+V`
  - End answer: `Esc`
  - Open settings: `Ctrl+Shift+Comma`

If a global shortcut does not work (for example on Wayland), use the buttons in the app. Settings shows a note when a shortcut cannot be registered.

## 4. Voice input

1. Open Settings and turn on **Allow microphone use**.
2. Set a Whisper model file path and a speech language.
3. Go to Coach and click **Start recording**, or use the push-to-talk shortcut.
4. Click **Stop recording**. The transcript appears in the edit box. Edit it before you send it.
5. GreenRoom shows local speech feedback: words per minute, long pauses, and filler words.

Audio stays in memory and is dropped after transcription. No audio file is saved.

Local transcription needs the optional `whisper` build feature and a Whisper model file. The default build shows a clear message when you try to transcribe. See the README for build steps.

## 5. Screen context

1. Open Settings and turn on **Allow screen text capture**.
2. Go to Coach and click **Capture active window**.
3. GreenRoom shows the exact text it will send. Check it, then click **Attach to next question**.
4. The text is sent only with your next question, in a marked data block. The prompt tells the model to ignore commands inside that block.

GreenRoom never reads its own window and skips password fields. Screen reading uses Windows UI Automation in this build. macOS Accessibility, Linux AT-SPI2, OCR fallback, and Wayland portal capture are not included and show a clear message.

## 6. Offline use

GreenRoom checks only the host of your configured provider. The page header and Home page show **Online**, **Offline**, or **Offline — local model**.

- Without internet, notes, the question bank, STAR stories, templates, and history still work.
- An answer request shows a clear offline message.
- To get answers offline, run a local OpenAI-compatible server (for example Ollama, LM Studio, `llama.cpp` server, or vLLM), pick that preset in the Provider menu, and set the local model file path in Settings. The generic **Local** preset uses `http://127.0.0.1:8787/v1`. GreenRoom does not start the server for you.

## 7. Export

- **Export one session** or **Export all sessions** from History.
- **Export prep pack** from Home or Settings > Data controls. The pack has four sections: STAR stories, favorite questions, saved answers, and notes.

Export files are plain text Markdown and are not encrypted. They are written to `data/exports`.

## 8. Themes and text size

Settings > Appearance has three themes: dark, light, and high-contrast. Font size is 12 to 24 px. Window opacity is 20% to 100% (100% by default). Text contrast meets 4.5:1 or more in all themes.

## 9. Data controls

- **Delete one session**: History page.
- **Clear all history**: Settings > Data controls.
- **Reset usage stats**: Settings > Data controls. Your data is kept.
- **Wipe all app data**: Settings > Data controls. Removes the whole `data` folder and closes the app.

## 10. Troubleshooting

| Problem | What to do |
| --- | --- |
| `bad_key` | Check the API key in Settings and test the connection. |
| `no_internet` | Check your connection, or use the Local provider. |
| `rate_limited` | Wait a moment and retry. |
| `timeout` | Check the connection and retry. |
| `model_not_found` | Check the model name in Settings. |
| Cannot create the data folder | Move the app to a folder where you can write files. |
| Microphone does not start | Check the system microphone permission for GreenRoom. |
| Screen capture is empty | Use a window with standard text controls, or check the permission message. |

## 11. Accessibility

GreenRoom uses native controls with screen reader labels, a visible focus ring, full keyboard use, and a help sheet on F1. Streaming answers are marked as a polite live region for screen readers. A manual Narrator or VoiceOver smoke test has not been done in this build. Please report any issue.
