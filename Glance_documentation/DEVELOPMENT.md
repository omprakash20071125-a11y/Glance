# Glance — Development Guide

## 1. Scope

This guide describes the **current implemented repository** (Tauri 2 + React/TypeScript + Rust). For product-planning scope, see `Glance_documentation/PRD.md` and `Glance_documentation/ROADMAP.md`.

## 2. Prerequisites

Install toolchains required by Tauri 2 and your OS:

- Node.js and npm.
- Rust stable toolchain and Cargo (via rustup).
- Tauri 2 platform prerequisites: https://v2.tauri.app/start/prerequisites/
- macOS: Xcode Command Line Tools (`xcode-select --install`).
- Windows/Linux: follow official Tauri prerequisites for the selected OS (not fully verified in this repo audit).

For local Q&A testing:

- Install and run Ollama locally.
- Make a local vision model available (default: `llava:latest`).
- Glance does **not** install Ollama and does **not** pull/download Ollama models.

For speech transcription:

- No manual Whisper install is required.
- Glance manages the Whisper model automatically (download/validate/load when needed) and caches it locally.

## 3. Repository setup and commands

Run from repository root (`Glance/`):

```sh
npm install                 # install frontend dependencies
npm ci                      # install exact versions from package-lock.json
npm run dev                 # Vite frontend dev server (http://localhost:1420)
npm run tauri dev           # launch desktop app (beforeDevCommand runs npm run dev)
npm run lint                # ESLint
npm run lint:fix            # ESLint auto-fix
npm run typecheck           # TypeScript check (tsc --noEmit)
npm run test:run            # Vitest single run (jsdom)
npm run test                # Vitest watch mode
npm run build               # typecheck + Vite production build to dist/
```

Run from `src-tauri/`:

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo check
```

These commands are also reflected in GitHub Actions (`.github/workflows/test.yml`) for frontend checks and Rust checks on `ubuntu-latest`.

## 4. Current frontend/Rust workflow

- Frontend source: `src/` (React + TypeScript, Vite). Entry: `src/main.tsx` selects `PaletteWindow` for the `palette` Tauri window label, otherwise renders `App`.
- Rust/Tauri source: `src-tauri/src/` (`lib.rs` wires plugins, state, commands, global shortcut, close-to-hide behavior).
- IPC: frontend invokes commands through `src/services/ipc.ts` (`invokeCommand` + `GlanceIpcError` normalization). Rust commands return `Result<T, AppError>`.
- Events: backend emits Tauri events for interaction/recording/transcription/Whisper status; frontend listens with `@tauri-apps/api/event`.

Typical dev loop:

1. Start `npm run tauri dev`.
2. Complete Welcome/Setup if needed.
3. Trigger interaction with `CommandOrControl+Shift+S`.
4. Observe palette/main UI and terminal logs.
5. Run focused tests/lint/typecheck/cargo checks before finishing changes.

## 5. Actual Ollama configuration

Implementation: `src-tauri/src/services/ollama_client.rs`.

Defaults:

- Endpoint: `http://127.0.0.1:11434`
- Model: `llava:latest`
- Timeout: `120` seconds

Supported environment variables:

- `GLANCE_OLLAMA_ENDPOINT` (valid `http`/`https` URL)
- `GLANCE_OLLAMA_MODEL` (non-empty model name)
- `GLANCE_OLLAMA_TIMEOUT_SECS` (positive integer seconds; invalid values fall back to default)

Behavior notes:

- Glance checks connectivity/model availability via local Ollama API (`/api/tags`).
- Question submission uses local Ollama chat endpoint and streams response events.
- Glance does not pull/install Ollama models automatically.
- No `num_ctx` / 8192 context-window override is currently configured in the Ollama request payload (older planning docs mentioned 8192; that is not implemented).

## 6. Actual Whisper model management and initialization

Implementation: `src-tauri/src/services/whisper_model_manager.rs`, wired in `src-tauri/src/state/app_state.rs` and `src-tauri/src/lib.rs`.

Behavior:

- Whisper model artifact is fixed in code (`ggml-base.en.bin`, HuggingFace URL, expected size, expected SHA-256).
- On app startup, Glance spawns background initialization (`ensure_ready`).
- Setup can also initialize/check status.
- If a valid cached model exists in app data dir, it is reused.
- If missing/invalid, Glance downloads to a `.part` file, validates size/hash/magic, then atomically renames into place.
- After model availability is confirmed, Glance loads it via `whisper-rs`.
- Status/progress is emitted to frontend (`whisper_model_status`, `whisper_model_download_progress`).

This is automatic model management (including download when required). It is different from older planning text that said Whisper download/source was undecided.

## 7. Relevant project structure

```text
src/                      React frontend
  main.tsx                window-label routing (palette vs main app)
  App.tsx                 welcome/setup/main routing
  components/             Welcome/Setup/MainExperience/Palette/Whisper UI
  services/               Tauri IPC wrappers (invokeCommand-based)
  types/ipc.ts            shared frontend IPC/error types

src-tauri/src/            Rust backend
  lib.rs                  Tauri builder, plugins, shortcut, command registration, close-hide
  commands/               IPC command handlers (interaction/capture/palette/settings)
  services/               capture/audio/whisper/ollama/interaction workflows
  state/app_state.rs      shared runtime state/service wiring
  config/settings.rs      local settings persistence (settings.json)
  domain/                 shared DTO/domain types

src-tauri/tauri.conf.json Tauri windows/build/bundle config
docs/ARCHITECTURE.md      as-built architecture (current implementation)
Glance_documentation/     PRD/roadmap/planning docs (broader planned scope)
```

## 8. Development limitations / verification status

- macOS was the previously documented verified desktop development environment in this repo; Windows/Linux desktop runtime behavior is not fully verified by this audit.
- Ubuntu CI validates checks/tests but does not prove native macOS/Windows UX behavior.
- Screen capture and microphone behavior depend on OS permissions and platform support (XCap/cpal).
- The global shortcut is fixed in code (`CommandOrControl+Shift+S`).
- Only the implemented local capture/transcription/Ollama flow is supported; planned features in `Glance_documentation/` (export, OCR, persistent history, etc.) are not implemented.
