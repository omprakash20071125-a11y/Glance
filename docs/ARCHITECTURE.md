# Glance Architecture (As Built)

This document describes the **current implemented** Glance desktop app. It intentionally excludes planned-but-unimplemented features (for planned scope, see `Glance_documentation/`).

## 1. High-level structure

Glance is a Tauri 2 desktop app:

- **Frontend (React + TypeScript, `src/`)**: renders UI, collects user input, calls backend commands, and listens for backend events.
- **Backend (Rust, `src-tauri/src/`)**: owns window lifecycle hooks, global shortcut handling, capture/audio/transcription/Ollama workflows, local settings, and Whisper model management.
- **IPC boundary**: frontend uses `src/services/ipc.ts` (`invokeCommand`) which wraps Tauri `invoke()` and normalizes errors into `GlanceIpcError` (`{ code, message }`). Rust commands return `Result<T, AppError>`.

## 2. Windows and UI routing

Configured in `src-tauri/tauri.conf.json`:

- **`main`** window: normal app window (Welcome/Setup/Main experience).
- **`palette`** window: small frameless, transparent, always-on-top, skip-taskbar window; initially hidden.

Frontend routing (`src/main.tsx`):

- If current Tauri window label is `palette`, render `PaletteWindow`.
- Otherwise render `App` (`WelcomeScreen` -> `SetupScreen` -> `MainExperience`).

Runtime behavior (`src-tauri/src/lib.rs`):

- Registers global shortcut `CommandOrControl+Shift+S`.
- On startup, loads app settings; if welcome/setup are already completed, hides the main window.
- Installs event sinks for recording/transcription/Whisper model status.
- Spawns background Whisper model initialization.
- Intercepts `CloseRequested` for `main` and `palette`: prevents close and hides the window instead (background-resident behavior). Explicit quit is a separate command (`quit_application`).

## 3. IPC commands and events

### Commands (registered in `src-tauri/src/lib.rs`)

Grouped by responsibility:

- **Example/dev legacy:** `example_echo`.
- **Capture workflow:** `capture_monitor`, `recapture_monitor`, `get_capture_state`, `get_pending_capture`, `discard_pending_capture`, `cancel_capture`, `finalize_capture_full`.
- **Interaction/voice/AI:** `start_interaction`, `acknowledge_interaction_ready`, `cancel_interaction`, `get_interaction_state`, `stop_recording`, `get_recording_state`, `load_whisper_model`, `get_whisper_model_status`, `initialize_whisper_model`, `submit_interaction_question`, `get_ollama_status`.
- **Palette window:** `show_palette`, `hide_palette`, `toggle_palette`, `is_palette_open`, `resize_palette`.
- **Settings/lifecycle:** `get_app_settings`, `check_screen_access`, `check_microphone_access`, `acknowledge_welcome`, `complete_setup`, `quit_application`.

### Events (backend -> frontend)

Defined/emitted in `src-tauri/src/commands/interaction.rs` (and consumed by frontend components):

- `interaction_started`
- `interaction_screenshot_ready`
- `interaction_failed`
- `interaction_answer_delta` (streaming answer chunks)
- `recording_started` / `recording_stopped` / `recording_failed`
- `transcription_started` / `transcription_completed` / `transcription_failed`
- `whisper_model_status` / `whisper_model_download_progress`

Frontend typed payloads mirror these contracts in `src/types/ipc.ts`.

## 4. Interaction lifecycle and stale-operation protection

The global shortcut handler (`commands/interaction.rs::handle_shortcut_pressed`) inspects workflow state and chooses an action:

- Start interaction (and show/position palette) when idle/eligible.
- Hide palette if it is already visible in the shortcut-toggle path.
- Cancel pending interaction or stop active recording depending on state.

`InteractionWorkflowService` (`src-tauri/src/services/interaction_workflow_service.rs`) coordinates capture, recording, transcription, and submission. It uses the shared runtime state (`AppState`/`CaptureRuntimeState`) and operation IDs.

Stale-operation protections (observed in code/tests):

- Events and command results carry `operationId`; frontend ignores events that do not match the active operation.
- Backend submission/transcription paths guard against cancelled/replaced operations and map cancellation to `operation_cancelled`.
- Frontend tracks mounted/active operation refs and in-flight submission state to avoid stale UI updates.

Palette UI state is presentation-oriented (`listening`, `processing`, `review`, `answering`, `answered`, error states) while backend emits workflow-specific events.

## 5. Screenshot capture and in-memory image preparation

Capture services:

- `CaptureService` / `XCapBackend` (`capture_service.rs`) enumerate monitors via XCap and capture a monitor image.
- `select_monitor_for_cursor` chooses the monitor containing the cursor; falls back to primary/first monitor.
- `CaptureWorkflowService` (`capture_workflow_service.rs`) manages capture state and window hide/restore around capture.

Window handling (`window_service.rs`): main/palette windows are hidden before capture and restored afterward (guarded/best-effort restore paths).

Image preparation (`image_service.rs`):

- Validates RGBA dimensions/buffer size.
- Computes scaled dimensions with max longest side `2048` (no upscale).
- Resizes with `Triangle` filter when needed.
- Encodes PNG in memory (`PreparedImage` bytes + metadata).
- Returns prepared image metadata/bytes for model submission.

No screenshot file persistence path is implemented in the capture/image services.

## 6. Audio capture and Whisper transcription

Audio/transcription services:

- `AudioService` + `CpalCaptureBackend` (`audio_service.rs`) handle microphone capture start/stop and max-duration policy.
- `AudioProcessingService` (`audio_processing_service.rs`) prepares audio for transcription.
- `TranscriptionService` (`transcription_service.rs`) uses `whisper-rs` with an explicitly loaded model context (no model loaded until initialization/load succeeds).

Whisper model management (`whisper_model_manager.rs`):

- Fixed artifact metadata: `ggml-base.en.bin` (URL, expected size, expected SHA-256).
- Model stored under app data directory; invalid cache is rejected and re-downloaded.
- Download uses a `.part` temp file, progress reporting, validation, then rename.
- Startup initialization is triggered from `lib.rs`; Setup/commands can also initialize/check status.
- Emits status/progress events for UI.

## 7. Local Ollama request and streaming response

`OllamaClient` (`ollama_client.rs`):

- Default config: endpoint `http://127.0.0.1:11434`, model `llava:latest`, timeout `120s`.
- Env overrides: `GLANCE_OLLAMA_ENDPOINT`, `GLANCE_OLLAMA_MODEL`, `GLANCE_OLLAMA_TIMEOUT_SECS` (validated with fallbacks).
- Health/model checks via local Ollama `/api/tags`.
- Chat submission builds a local `/api/chat` request containing the question and base64-encoded PNG image.

Streaming path:

- `submit_interaction_question` command (`commands/interaction.rs`) calls the workflow/client streaming submission.
- For each streamed delta, backend emits `interaction_answer_delta` with `operationId` + `delta`.
- Frontend (`PaletteWindow`) appends deltas for the active operation only; final answer is also returned in the submit response.

## 8. Error handling and cancellation (high level)

- Rust errors are normalized as `AppError`/`AppErrorCode` and serialized to frontend-safe `{code,message}` payloads.
- Frontend converts invoke failures to `GlanceIpcError`.
- Common categories include permission/capture/audio/Whisper/Ollama/invalid-input/operation-cancelled/internal errors.
- Cancellation/replacement is treated as a normal control path (`operation_cancelled`) when an operation is no longer active.
- UI surfaces actionable messages (e.g., Ollama unavailable/model missing, permission missing, retry paths) without exposing raw internal details.

## 9. Persistence boundaries

Stored locally (by design/implementation):

- **Settings:** `settings.json` in app config dir (`welcome_acknowledged`, `setup_completed`).
- **Whisper model cache:** downloaded/validated model file in app data directory.

Not persisted as app history:

- Captured screenshots (prepared in memory for submission).
- Recorded audio buffers.
- Transcripts/questions/answers as conversation history.

Temporary implementation detail:

- Whisper download may use a temporary `.part` file during download/validation before atomic rename.

The backend communicates with local Ollama at the configured endpoint for model checks and question submission; Glance does not include cloud AI provider integration.
