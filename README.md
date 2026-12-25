# Glance

Glance is a planned cross-platform desktop visual assistant built with Tauri 2, React, TypeScript, and Rust. All AI inference is intended to run locally through Ollama.

This repository currently contains the **M1 foundation** (runnable Tauri 2 + React + TypeScript + Vite + Rust shell with lint, test, CI and typed IPC error handling) and the project documentation in `Glance_documentation/`. No Glance features are implemented yet.

## Documentation

Product requirements, architecture, pipelines, file ownership, privacy requirements, testing strategy, decision register, and roadmap live in [`Glance_documentation/`](Glance_documentation/README.md).

## Prerequisites

Verified on macOS (macOS 26.5.2, Apple Command Line Tools `/Library/Developer/CommandLineTools`, Node v24.14.0, npm 11.9.0, Rust/Cargo 1.100.1).

- **macOS (desktop only):** Xcode Command Line Tools (`xcode-select --install`).
- **Node.js** LTS and **npm**.
- **Rust** stable toolchain via [rustup](https://www.rust-lang.org/tools/install).
- **Windows and Linux:** official Tauri 2 prerequisites are listed in `Glance_documentation/DEVELOPMENT.md` and at https://v2.tauri.app/start/prerequisites/ (not verified in this environment).

## Verified commands

Run from the repository root (`Glance/`):

```sh
npm install                 # install frontend dependencies and generate package-lock.json
npm ci                      # install exact versions from package-lock.json
npm run dev                 # start the Vite frontend dev server on http://localhost:1420
npm run lint                # ESLint check (eslint .)
npm run lint:fix            # ESLint auto-fix
npm run typecheck           # TypeScript check (tsc --noEmit)
npm run test:run            # Vitest + React Testing Library single run (jsdom)
npm run test                # Vitest watch mode
npm run build               # TypeScript check + Vite production build to dist/
npm run tauri dev           # launch the desktop app (runs Vite, then cargo run)
```

Run from `src-tauri/` for Rust checks:

```sh
cargo fmt --check                        # check Rust formatting
cargo clippy --all-targets -- -D warnings # run Clippy with warnings denied
cargo test                               # run Rust tests (foundation error/DTO/validation tests and harness smoke test)
cargo check                              # compile-check the Rust backend
```

The same commands run in GitHub Actions (`.github/workflows/test.yml`) on `ubuntu-latest` for push and pull requests. The Rust CI job installs the official Tauri Linux system dependencies before compiling; CI passing on Ubuntu does not establish native macOS or Windows compatibility.

## Application structure

- `src/` — React + TypeScript frontend (`main.tsx`, `App.tsx`, `types/ipc.ts`, `services/ipc.ts`, `services/example.ts`), built with Vite into `dist/`.
- `src-tauri/` — Rust/Tauri 2 backend (`Cargo.toml`, `tauri.conf.json`, `src/main.rs`, `src/lib.rs`, `src/commands/`, `src/errors/`, `src/state/`, `capabilities/default.json`, `build.rs`, `icons/`).
- `package-lock.json` and `src-tauri/Cargo.lock` pin resolved dependencies.

`tauri.conf.json` points `build.devUrl` at `http://localhost:1420` and `build.frontendDist` at `../dist`, with `beforeDevCommand: "npm run dev"` and `beforeBuildCommand: "npm run build"`. Tauri loads the Vite-served frontend during development and the built `dist/` assets in production builds.

## IPC conventions

- Rust commands live in `src-tauri/src/commands/`, return `Result<T, AppError>`, and are registered in `tauri::generate_handler![...]` in `src-tauri/src/lib.rs`.
- Request/response DTOs use `#[serde(rename_all = "camelCase")]`; JS command names match the Rust function names (e.g. `example_echo`).
- Structured errors are `{ "code": "<snake_case_code>", "message": "<safe message>" }`; the canonical code set is `AppErrorCode` in `src-tauri/src/errors/app_error.rs` and `IpcErrorCode` in `src/types/ipc.ts`.
- Frontend code must call commands through `invokeCommand<T>` in `src/services/ipc.ts`, never `invoke()` directly. `parseIpcError` normalizes structured rejections to `GlanceIpcError` and maps string/unknown rejections to `internal` with a generic safe message.
- The current `example_echo` command is an IPC demonstration only, with a minimal UI in `src/App.tsx`; it validates non-empty messages up to 200 characters and returns `{ message, appName }`.
- Forward-looking error categories in `AppErrorCode` are declared for upcoming milestones and are not yet emitted by any command.

## Status

M1.1 — App scaffold, M1.2 — Lint, tests and CI, and M1.3 — IPC types and error handling: complete. Subsequent roadmap subparts (capture, session, Ollama, visual Q&A, voice, experience, export/privacy, release) are not implemented yet.
