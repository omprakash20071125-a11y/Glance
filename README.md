# Glance

Glance is a local-first desktop assistant built with Tauri 2, React, TypeScript, and Rust. It captures your active screen, listens for a spoken question, transcribes it locally with Whisper, and asks a local Ollama vision model for an answer.

The current repository contains a working desktop prototype (not the full planned product described in `Glance_documentation/`).

## What Glance does (implemented)

- Shows a first-launch Welcome screen and a Setup screen for local checks.
- Runs as a Tauri desktop app with a main window and a small floating palette window.
- Registers a global shortcut: `CommandOrControl+Shift+S` (`Cmd+Shift+S` on macOS, `Ctrl+Shift+S` on Windows/Linux).
- Captures the current monitor (cursor/primary-monitor selection logic) and prepares a screenshot in memory for the model.
- Records microphone audio for an interaction, then transcribes speech locally with Whisper (`whisper-rs`).
- Lets you review/edit the transcript before sending.
- Submits the question + prepared screenshot to a local Ollama vision model and streams the answer back into the palette.
- Supports Copy Answer and Ask Again.
- Stays resident when windows are closed (close hides main/palette windows); quitting is explicit.

## Privacy and local data handling

- **Local-first AI:** transcription runs locally; model inference is sent to the configured local Ollama endpoint (default `http://127.0.0.1:11434`).
- **No cloud AI services** are configured by Glance.
- **No permanent screenshot/audio/transcript/answer history** is stored by the app. Interaction screenshot/audio/question/answer data is handled in memory for the active workflow.
- **Stored locally:** app settings (`welcomeAcknowledged`, `setupCompleted`) in the app config directory, and the Whisper model cache in the app data directory when downloaded/initialized.
- **Not implemented / not claimed:** OCR, cloud inference, export, screenshot history, accounts, or automatic Ollama model downloads.

## Requirements

### Development/runtime prerequisites

- **Node.js + npm** (repository includes `package-lock.json`).
- **Rust stable toolchain + Cargo** (for the Tauri backend).
- **Tauri 2 prerequisites** for your OS: https://v2.tauri.app/start/prerequisites/
- **macOS:** Xcode Command Line Tools (verified environment used CLT; see `Glance_documentation/DEVELOPMENT.md`).

### Local AI prerequisites

- **Ollama** installed and running locally.
- A local vision model available in Ollama. Default expected model: `llava:latest`.

Glance does **not** install Ollama and does **not** pull/download Ollama models automatically.

### Permissions

Glance setup checks:
- **Screen capture / screen recording access** (needed to capture the screen).
- **Microphone access** (needed to record your question).

Grant permissions in your OS settings if checks fail.

## Ollama setup (required for answers)

1. Install Ollama: https://ollama.com
2. Start the Ollama server.
3. Pull the default model:

```sh
ollama pull llava:latest
```

4. Confirm Ollama is reachable at `http://127.0.0.1:11434`.

### Default Ollama configuration

- Endpoint: `http://127.0.0.1:11434`
- Model: `llava:latest`
- Timeout: `120` seconds

### Supported environment overrides

Set these before launching Glance (same process environment):

- `GLANCE_OLLAMA_ENDPOINT` (must be a valid `http`/`https` URL)
- `GLANCE_OLLAMA_MODEL` (non-empty model name)
- `GLANCE_OLLAMA_TIMEOUT_SECS` (positive integer seconds)

Invalid values fall back to defaults.

## Whisper setup (automatic)

Glance manages its Whisper speech model automatically. On startup (and from Setup), Glance checks/initializes the local Whisper model and will download it when required, then validates and loads it locally.

- No manual Whisper install or model path configuration is required in the UI.
- The first initialization may require network access to download the model.
- The model is cached locally in the app data directory.

## Launch (development)

From the repository root:

```sh
npm install
npm run tauri dev
```

This starts the Vite dev server (`http://localhost:1420`) and launches the Tauri desktop app.

## First launch and Setup

1. **Welcome**: review the local-first intro. Use **Set Up Glance** to continue, or **Stop Glance** to quit.
2. **Setup**: Glance checks Screen Capture, Microphone, Whisper, and Ollama (`llava:latest`).
3. Fix any missing permission/model/server issue, then retry the relevant check.
4. **Finish & Open Desktop Palette** becomes available when required checks are ready.

## Using Glance

1. Press **`Cmd/Ctrl + Shift + S`**.
2. Glance opens the palette and starts an interaction (captures the active screen context and begins listening).
3. Speak your question. Press **Esc** while listening to stop recording (or use the stop control).
4. Review/edit the transcript.
5. Press **Enter** or click **Ask Glance** to submit.
6. Watch the answer stream in. Use **Copy Answer** or **Ask Again**.
7. Press **Esc** (when not listening) to hide the palette.

### Background/quit behavior

- Closing the main/palette window hides it; Glance remains resident.
- **Stop Glance** (Welcome screen) quits the app explicitly.
- The global shortcut is `CommandOrControl+Shift+S` (configured in the Tauri backend).

## Development commands

Run from repository root:

```sh
npm install                 # install frontend dependencies
npm ci                      # install exact versions from package-lock.json
npm run dev                 # Vite frontend dev server (http://localhost:1420)
npm run tauri dev           # launch desktop app (Vite + Tauri)
npm run lint                # ESLint
npm run lint:fix            # ESLint auto-fix
npm run typecheck           # TypeScript check (tsc --noEmit)
npm run test:run            # Vitest run once (jsdom)
npm run test                # Vitest watch mode
npm run build               # typecheck + Vite production build (dist/)
```

Run from `src-tauri/`:

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo check
```

## Troubleshooting

- **Ollama unavailable / cannot connect:** start Ollama and make sure it is listening on `http://127.0.0.1:11434` (or your `GLANCE_OLLAMA_ENDPOINT`).
- **Model missing:** run `ollama pull llava:latest` (or pull the model set in `GLANCE_OLLAMA_MODEL`).
- **Whisper not ready / download error:** check network access for first-time model download, then retry initialization from Setup.
- **Screen capture not ready:** grant screen recording permission to the app/terminal runtime used during development, then recheck.
- **Microphone not ready:** grant microphone permission and ensure an input device is available.
- **Global shortcut doesn’t appear to work:** ensure the app is running; if the palette is visible, the shortcut toggles/hides it. Check OS shortcut conflicts.
- **Port 1420 in use:** stop the conflicting process or change the dev port consistently (Vite/Tauri config) before running.
- **Linux/Windows behavior differences:** platform-specific capture/audio/window behavior may differ; see limitations below.

## Platform support and limitations

- **Verified in-repo development environment (documented):** macOS (README previously recorded macOS 26.5.2, Apple CLT, Node v24.14.0, npm 11.9.0, Rust/Cargo 1.100.1). 
- **CI:** GitHub Actions runs frontend/Rust checks on `ubuntu-latest` (compile/test checks; not full native desktop UX verification).
- **Windows/Linux desktop UX:** not verified in this audit. Tauri prerequisites differ by OS.
- **Wayland/X11/macOS/Windows capture behavior:** implementation uses XCap/cpal and OS permissions, but cross-platform runtime behavior should be validated per platform.
- The global shortcut is fixed to `CommandOrControl+Shift+S`.
- The app is background-resident when windows are closed; use explicit quit.

## Project docs

- Developer guide: [`Glance_documentation/DEVELOPMENT.md`](Glance_documentation/DEVELOPMENT.md)
- As-built architecture: [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md)
- Product/planning docs (broader planned scope): [`Glance_documentation/`](Glance_documentation/README.md)
