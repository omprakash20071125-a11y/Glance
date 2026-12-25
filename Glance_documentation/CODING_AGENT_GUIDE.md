# Glance — Coding Agent Implementation Guide

## 1. Mission

Implement Glance according to the approved product requirements, architecture, pipelines, and roadmap. Coding agents are implementation assistants; they must preserve the product owner's decisions and must not silently redesign scope.

## 2. Source-of-truth documents

Read these before making changes:
1. `PRD.md`
2. `ROADMAP.md`
3. `ARCHITECTURE.md`
4. `PIPELINES.md`
5. `FILE_STRUCTURE.md`
6. `TECH_STACK.md`
7. `PRIVACY_SECURITY.md`
8. `TESTING.md`
9. `DECISIONS.md`

If documents conflict, follow the latest explicit product-owner decision and report the inconsistency. Update all affected documents only when asked or when the task includes documentation updates.

## 3. Hard constraints

- Keep the stack: Tauri 2, React, TypeScript, Rust.
- All AI runs locally.
- Use Ollama locally for vision inference.
- No paid APIs, API tokens, remote inference, or cloud fallback.
- Exclude and reject Ollama cloud models, even if exposed by local Ollama API.
- No automatic Ollama or Whisper model downloads.
- Use XCap behind a capture abstraction.
- Region capture is full monitor capture → frozen image selection → crop.
- Hide Glance before monitor/window capture and restore after success or failure.
- Keep conversation, screenshots, recordings, and extracted screenshot context temporary.
- Replacement extraction is internal context, not a user-facing notes feature.
- Extracted screenshot context is never written to disk, logged, or exported.
- Explicit screenshot clear/session clear/end discards extracted context without extraction.
- Provide `clear_screenshot` and `discard_recording` operations.
- Initial limits: last 10 conversation turns, image longest side 2048 px, recording 60 seconds, extracted Markdown 2,000 chars each/latest 3, Ollama context window 8192 tokens.
- Generation cancellation is Must.
- Voice transcription requires editable transcript and explicit submission.
- Export scope is only code copying and active-conversation Markdown export.

## 4. Do not

- Do not add login, accounts, cloud backend, database, analytics, telemetry containing user content, or synchronization.
- Do not add PDF/CSV/notes exports.
- Do not add always-listening or auto-submit voice.
- Do not automatically download models.
- Do not add provider abstractions for unapproved cloud services.
- Do not place business logic in Tauri command handlers.
- Do not let React call Ollama directly.
- Do not store screenshots/messages/audio/extracted text in localStorage, IndexedDB, settings, logs, or files.
- Do not serialize the whole session for export.
- Do not invent library APIs or claim platform support without tests.

## 5. Required implementation style

- Inspect the current repository before editing.
- Work only on the requested roadmap subpart.
- Reuse existing types and boundaries.
- Keep command handlers thin.
- Put workflow orchestration in services.
- Keep platform/library code in adapters.
- Keep provider protocol details inside provider modules.
- Use explicit DTOs across IPC.
- Validate all IPC input and crop coordinates.
- Make long-running operations cancellable and stale-result safe.
- Avoid holding global locks across network, capture, transcription, or user interaction awaits.
- Keep logs content-free.
- Add tests for success, errors, boundaries, cancellation, and cleanup.

## 6. API verification rule

Before using a third-party API:
1. Confirm the exact dependency version in the project.
2. Read the matching official documentation/source.
3. Verify method names, types, async behavior, cancellation, and platform support.
4. Add a small isolated test or proof of concept where the API is uncertain.
5. Mark unresolved details as **verify during implementation**.

Do not invent XCap, Tauri, Ollama, CPAL, Rubato, or whisper-rs API signatures.

## 7. Model safety

Model discovery and request-time validation must both reject cloud models. If the implementation cannot confidently classify a model as local, fail closed and do not send user content. A local HTTP endpoint does not guarantee a local model.

Do not implement a model pull/download call. Setup UI should explain that the user must install a model independently.

## 8. Screenshot replacement rules

- Preserve old image until extraction completes/fails/cancels and replacement can be committed.
- Use the local vision model.
- Store only session-memory Markdown, max 2,000 characters per entry.
- Retain latest 3 entries.
- On failure/cancellation where replacement proceeds, store only a screenshot-changed marker.
- Prevent stale extraction results from entering a newer session/replacement.
- Explicit clear is not replacement: discard context and do not extract.
- Never log, persist, display as notes, or export extracted content.

## 9. Required response for implementation tasks

At the end of a coding task, report:
- Summary of behavior implemented.
- Files created/modified.
- Tests added and commands run.
- Platform(s) actually tested.
- API details verified.
- Remaining uncertainties or limitations.
- Confirmation that no unapproved scope/stack changes were made.

Do not claim a test or platform check passed unless it was actually run.
