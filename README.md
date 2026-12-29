<div align="center">

<img src="app-icon.svg" width="128" alt="Glance logo">

# Glance

**Your screen. Your voice. Your AI.**

A local-first desktop assistant that answers spoken questions about what is on your screen.

![Tauri 2](https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=white)
![React](https://img.shields.io/badge/React-TypeScript-3178C6?logo=react&logoColor=white)
![Rust](https://img.shields.io/badge/Rust-stable-000000?logo=rust)
![Ollama](https://img.shields.io/badge/Ollama-llava-555555)
![Status](https://img.shields.io/badge/status-prototype-orange)

[Download for macOS](https://github.com/omprakash20071125-a11y/Glance/releases/download/v0.1.0/Glance_0.1.0_aarch64.dmg) · [Quick start](#quick-start) · [Architecture](docs/ARCHITECTURE.md) · [Developer guide](Glance_documentation/DEVELOPMENT.md)

</div>

> [!NOTE]
> This repository contains a working desktop prototype, not the full product planned in `Glance_documentation/`.

## Contents

[Features](#features) · [How it works](#how-it-works) · [Privacy](#privacy) · [Quick start](#quick-start) · [Usage](#usage) · [Configuration](#configuration) · [Development](#development) · [Troubleshooting](#troubleshooting) · [Platform support](#platform-support)

## Features

| Feature | What you get |
| --- | --- |
| Global shortcut | `Cmd+Shift+S` (macOS) or `Ctrl+Shift+S` (Windows/Linux) |
| Screen context | Captures the current monitor and prepares the screenshot in memory |
| Voice input | Records your question and transcribes it locally with Whisper (`whisper-rs`) |
| Editable transcript | Review and fix your question before sending it |
| Local answers | A local Ollama vision model streams the answer into the palette |
| Quick actions | Copy Answer and Ask Again |
| Guided setup | Welcome screen plus checks for screen, microphone, Whisper and Ollama |
| Stays resident | Closing a window hides it; quitting is explicit |

## How it works

```mermaid
flowchart LR
    A([Shortcut]) --> B[Capture screen]
    A --> C[Record microphone]
    C --> D[Whisper transcription]
    D --> E[Review and edit]
    B --> F[Ollama vision model]
    E --> F
    F --> G([Streamed answer])
```

## Privacy

- Transcription runs on your machine. Inference goes to your configured Ollama endpoint, `http://127.0.0.1:11434` by default. If you point it at a remote server, your screenshot and question are sent there.
- No cloud AI services are configured.
- Screenshots, audio, transcripts and answers are handled in memory, with no permanent history.
- Only app settings (`welcomeAcknowledged`, `setupCompleted`) and the Whisper model cache are stored.
- Not implemented: OCR, cloud inference, export, screenshot history, accounts, automatic Ollama model downloads.

## Quick start

### Prerequisites

- Node.js and npm
- Rust stable toolchain and Cargo
- [Tauri 2 prerequisites](https://v2.tauri.app/start/prerequisites/) for your OS (on macOS, Xcode Command Line Tools)
- [Ollama](https://ollama.com), installed and running
- Screen recording and microphone permissions

### Run from source

```sh
ollama pull llava:latest
npm install
npm run tauri dev
```

The Vite dev server starts at `http://localhost:1420` and the desktop app launches.

### Download

A [v0.1.0 build for Apple Silicon](https://github.com/omprakash20071125-a11y/Glance/releases/download/v0.1.0/Glance_0.1.0_aarch64.dmg) is available. It is unsigned, so macOS may warn on first launch. It still needs Ollama with `llava:latest`.

### First launch

1. On **Welcome**, choose **Set Up Glance** (or **Stop Glance** to quit).
2. On **Setup**, fix any failed check and retry it.
3. Choose **Finish & Open Desktop Palette**.

Whisper is downloaded, validated and loaded automatically. The first download needs network access.

## Usage

1. Press **`Cmd/Ctrl + Shift + S`**. Glance captures the screen and starts listening.
2. Speak your question, then press **Esc** or the stop control.
3. Edit the transcript if needed.
4. Press **Enter** or click **Ask Glance**.
5. Read the streamed answer, then **Copy Answer** or **Ask Again**.
6. Press **Esc** to hide the palette.

## Configuration

Set these environment variables before launching. Invalid values fall back to the defaults.

| Variable | Default | Accepts |
| --- | --- | --- |
| `GLANCE_OLLAMA_ENDPOINT` | `http://127.0.0.1:11434` | Valid `http`/`https` URL |
| `GLANCE_OLLAMA_MODEL` | `llava:latest` | Non-empty model name |
| `GLANCE_OLLAMA_TIMEOUT_SECS` | `120` | Positive integer |

The global shortcut is fixed and cannot be configured.

## Development

<details>
<summary><b>Frontend commands</b> (repository root)</summary>

```sh
npm ci              # exact versions from package-lock.json
npm run dev         # Vite dev server
npm run tauri dev   # desktop app
npm run lint        # ESLint
npm run lint:fix    # ESLint auto-fix
npm run typecheck   # tsc --noEmit
npm run test:run    # Vitest, once
npm run test        # Vitest, watch
npm run build       # typecheck and production build
```

</details>

<details>
<summary><b>Rust commands</b> (<code>src-tauri/</code>)</summary>

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo check
```

</details>

GitHub Actions runs frontend and Rust checks on `ubuntu-latest`. These do not verify the native desktop experience.

## Troubleshooting

| Problem | Fix |
| --- | --- |
| Cannot connect to Ollama | Start Ollama and check the endpoint |
| Model missing | `ollama pull llava:latest`, or pull your `GLANCE_OLLAMA_MODEL` |
| Whisper not ready | Check your network, then retry from Setup |
| Screen capture not ready | Grant screen recording permission to the app or terminal, then recheck |
| Microphone not ready | Grant permission and check that an input device is connected |
| Shortcut does nothing | Check the app is running and look for shortcut conflicts. It hides a visible palette |
| Port 1420 in use | Stop the other process, or change the port in both Vite and Tauri config |

## Platform support

| Platform | Status |
| --- | --- |
| macOS | Verified development environment (macOS 26.5.2, Node 24.14.0, npm 11.9.0, Rust 1.100.1) |
| Windows | Desktop experience not verified |
| Linux | Desktop experience not verified; CI compile and test checks only |

Capture and audio use XCap and cpal. Behavior on Wayland, X11, macOS and Windows should be validated on each platform.

## Documentation

- [Developer guide](Glance_documentation/DEVELOPMENT.md)
- [As-built architecture](docs/ARCHITECTURE.md)
- [Product and planning docs](Glance_documentation/README.md)