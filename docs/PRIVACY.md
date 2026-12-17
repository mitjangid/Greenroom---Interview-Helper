# GreenRoom — Privacy Notice

GreenRoom is a portable interview practice app. It has no account, no analytics, and no telemetry.

## What stays on your machine

All of these files are in the `data` folder beside the app:

- `config.json`: settings (provider, model, theme, font size, shortcuts, consent choices).
- `secrets.enc`: your API key and database key, encrypted with your passphrase (Argon2id + AES-256-GCM).
- `greenroom.db`: sessions, messages, notes, reviews, STAR stories, saved answers, resume and job description text, question bank state, and local usage counts. The database is encrypted with SQLCipher (AES-256).
- `templates.json`: prompt templates.
- `logs/app.log`: local log, rotates at 5 MB. Secrets are redacted.
- `exports/`: Markdown files you export. These are plain text and are not encrypted.

GreenRoom does not write to the Windows registry, the macOS keychain, or any OS app-data folder. It does not create marker files.

## What is sent, and to whom

When you ask for an answer, GreenRoom sends these items only to the AI provider you configured (or to your local server):

- Your question or prompt text.
- The context you attach: selected template text, resume and job description (only if you turn on the include option), STAR story or saved answer snippet, session notes, and screen text (only after you preview and attach it).
- The answer language and other settings needed to make the answer.

GreenRoom does not send your history, API key file, logs, or usage counts to any other host.

The network check opens a TCP connection only to the host of your configured provider. No other host is contacted.

## Microphone and screen capture

- Microphone use needs your consent. You can turn it off in Settings. Audio stays in memory and is dropped after transcription. No audio file is saved.
- Screen text capture needs your consent. It is one capture per request. GreenRoom never reads its own window and skips password fields. You see the exact text before it is sent.
- Speech feedback (pace, pauses, filler words) runs on this machine only.

## Your controls

- Delete one session in History.
- Clear all history in Settings.
- Reset local usage stats in Settings (your data is kept).
- Wipe all app data in Settings. This removes the whole `data` folder and closes the app.
- Export files are plain text. Keep them in a safe place.

## Third-party provider

Your AI provider handles the prompt text under its own privacy policy and terms. GreenRoom cannot control what the provider does with the text you send.

## Contact

This is an open-source project. Report privacy issues through the project issue tracker.
