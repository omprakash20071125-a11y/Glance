# Glance — System Architecture

## 1. Architectural goals

- Keep all AI inference local through Ollama.
- Keep frontend presentation separate from Rust application logic.
- Keep operating-system-specific behavior behind Rust adapters.
- Keep temporary user data in session memory, not a database.
- Make long-running work cancellable and protect against stale results.
- Make each module small enough for a coding agent to implement and test independently.

## 2. System context

```text
User
 |
 v
Glance desktop UI (React + TypeScript)
 |
 | Tauri IPC: commands, events, streaming channels
 v
Rust application layer
 |-- Commands: IPC entry points
 |-- Services: application workflows
 |-- Session manager: temporary state
 |-- Capture adapter: XCap
 |-- Audio adapter: CPAL / audio processing
 |-- Providers: local Ollama and local Whisper
 |
 +----> Operating system APIs via XCap / CPAL / Tauri
 |
 +----> Local Ollama API ----> local vision model
 |
 +----> Local Whisper runtime/model
```

React does not call Ollama directly. Rust owns the AI request lifecycle, session context, cancellation, and provider integration.

## 3. Layer responsibilities

### Frontend
Owns rendering, user interaction, UI state, accessibility, and typed wrappers around Tauri IPC. It does not own authoritative session data or call AI providers directly.

### Tauri commands
Expose narrow operations to the frontend. A command validates input, obtains application state, calls a service, and returns a result or starts a streaming operation. Commands must not become large business-logic modules.

### Services
Coordinate workflows such as capture, conversation, context construction, transcription, screenshot replacement, session cleanup, and export.

### Adapters and providers
Wrap libraries and runtime protocols:
- XCap for screen/window capture.
- CPAL for microphone input.
- Local Ollama HTTP API through Reqwest.
- Local Whisper implementation through whisper-rs, subject to the unresolved model-source decision.

### Session manager
Owns temporary session state: messages, active screenshot, screenshot-derived context entries, and session identity. No database is required for the current scope.

## 4. Rust module layout

The planned tree is in `FILE_STRUCTURE.md`. Key boundaries:

```text
commands -> services -> adapters/providers
                    -> session manager
```

- `commands/` is the only layer directly exposed to the frontend.
- `services/` owns orchestration and business rules.
- `capture/` owns XCap abstraction and capture-specific types.
- `audio/` owns microphone recording and audio preparation.
- `providers/` owns Ollama and Whisper integration details.
- `session/` owns in-memory session data structures and access.
- `state/` holds shared service handles.
- `config/` owns persisted non-sensitive user preferences.
- `errors/` defines errors that can be safely mapped to frontend responses.
- `utils/` contains small, stateless helpers only.

## 5. IPC command contract

The following are proposed logical command names and responsibilities, not a claim about exact Tauri macro/API syntax. Exact command registration and argument serialization must be **verified during implementation**.

| Command | Owner | Purpose |
|---|---|---|
| `list_monitors` | `commands/capture.rs` | Return monitor metadata for selection. |
| `list_windows` | `commands/capture.rs` | Return capturable windows where supported. |
| `capture_monitor` | `commands/capture.rs` | Hide Glance, capture full monitor, restore Glance, prepare screenshot. |
| `capture_window` | `commands/capture.rs` | Hide Glance, capture selected window, restore Glance, prepare screenshot. |
| `begin_region_capture` | `commands/capture.rs` | Capture full monitor and return frozen image for selection. |
| `crop_region` | `commands/capture.rs` | Crop selected rectangle from frozen source image. |
| `clear_screenshot` | `commands/session.rs` | Clear active screenshot and all retained screenshot-derived context without extraction. |
| `start_recording` | `commands/audio.rs` | Start explicit microphone recording. |
| `stop_recording` | `commands/audio.rs` | Stop and return prepared recording for transcription. |
| `discard_recording` | `commands/audio.rs` | Discard recording buffers without transcription/submission. |
| `transcribe_recording` | `commands/audio.rs` or transcription command module | Run local Whisper transcription. |
| `submit_question` | `commands/conversation.rs` | Start a text question and stream the answer. |
| `cancel_generation` | `commands/conversation.rs` | Cancel active generation or replacement extraction operation. |
| `create_session` | `commands/session.rs` | Create a new in-memory session. |
| `clear_session` | `commands/session.rs` | Clear current session data while retaining or recreating an empty session according to the chosen UX contract. |
| `end_session` | `commands/session.rs` | End session and release its temporary data. |
| `get_ollama_status` | `commands/ollama.rs` | Check local Ollama reachability. |
| `list_local_models` | `commands/ollama.rs` | Discover local models and filter out cloud models. |
| `select_model` | `commands/ollama.rs` | Select an eligible local vision model. |
| `get_settings` | `commands/settings.rs` | Read user preferences. |
| `update_settings` | `commands/settings.rs` | Update allowed preferences. |
| `export_markdown` | `commands/export.rs` | Export conversation messages through a user-selected save path. |

A separate `clear_screenshot` command is required; do not overload `end_session`. A separate `discard_recording` command is required; do not treat discard as transcription.

### Streaming and events

Use Tauri's supported event/channel mechanism for progressive model output and operation-state notifications. The exact transport API must be verified against the selected Tauri version.

Each long-running operation should carry an operation identifier and session identity. The frontend must ignore chunks/results that belong to an operation that is cancelled, superseded, or associated with an ended/cleared session.

## 6. Shared application state

`AppState` should contain shared handles to services and managers, not all application data or business logic.

Suggested conceptual contents:
- `SessionManager`
- `CaptureService`
- `AudioService`
- `ConversationService`
- `ModelService`
- `SettingsService`

Thread-safety and locking strategy must be designed around actual async operations. Do not hold a global mutex while waiting for Ollama, Whisper, screen capture, or user interaction.

## 7. Session data model

Conceptual in-memory session:

```text
Session
  id
  created_at
  messages[]
  active_screenshot?
  screenshot_context_entries[]
  active_operation_ids
```

A message has a role, content, and minimal ordering metadata. An active screenshot has image data and dimensions. A screenshot-context entry contains Markdown text or a `screenshot_changed` marker and metadata needed for ordering. It is not a user-facing note.

Limits:
- Model context includes at most the last 10 conversation turns initially.
- Retain at most 3 screenshot-context entries.
- Each extracted Markdown entry is at most 2,000 characters.
- Model-bound images have longest side at most 2048 pixels.
- Ollama context window is explicitly set to 8192 tokens initially.

The definition of a turn is one user message and its corresponding assistant response. Handle incomplete turns deliberately and test them.

## 8. Local Ollama boundary

Rust uses Reqwest to communicate with the local Ollama API. The endpoint default and API payloads must be verified against the installed Ollama version during implementation.

Requirements:
- Use a loopback/local endpoint by default.
- Do not provide cloud API credentials or remote provider configuration.
- Discover models available locally.
- Check image-input capability.
- Exclude and reject Ollama cloud models even if the local Ollama API can route requests to them.
- Set the context window explicitly to 8192 tokens initially.
- Never automatically pull/download a model.
- Treat model names and metadata as untrusted input; use a validated model identifier from discovery.
- Provide health and actionable setup errors.

The exact reliable cloud-model classification mechanism is an implementation verification item. Do not rely only on a guessed naming convention.

## 9. Capture boundary

`CaptureService` uses a `CaptureBackend` abstraction implemented by `XCapBackend`.

The backend provides monitor/window discovery and capture operations. Region capture is deliberately a higher-level workflow: capture full monitor, freeze the returned image, let the user select on it, then crop the frozen image.

Glance must hide itself before the actual monitor/window capture and restore itself after both success and failure. Implement restoration using a guaranteed cleanup pattern appropriate to the chosen Tauri/window API; exact API must be verified during implementation.

Coordinate conversion must account for device scale factor, monitor origin, orientation, and multi-monitor layouts. Do not assume CSS pixels equal physical pixels.

## 10. Screenshot replacement context

Introduce a dedicated service, planned as `screenshot_memory_service.rs`, to own the replacement-extraction lifecycle:
- Detect replacement versus explicit clear/end.
- Ask the local vision model to extract visible content from the old screenshot as Markdown.
- Apply cancellation and operation identity checks.
- Truncate to 2,000 characters.
- Retain latest 3 entries.
- If extraction fails, store only a marker that the screenshot changed.
- Never log, persist, or export extracted text.
- Explicit clear/end discards all screenshot-derived entries without extraction.

The replacement must be transactional enough to avoid losing the old screenshot before extraction has either succeeded, failed, or been cancelled. Exact user-visible loading/replace interaction should be specified in the UI implementation task; do not invent an unapproved workflow.

## 11. Audio boundary

CPAL captures audio only after explicit user action. Recording is limited to 60 seconds initially. Audio buffers are temporary. The audio service can stop or discard recording. Discard must release buffers and must not invoke Whisper.

Audio format conversion requirements and Rubato/CPAL API details must be verified against selected crate versions. Whisper model source and distribution remain open and must be settled before M6. No automatic model downloads.

## 12. Cancellation model

Cancellation is a Must requirement for:
- AI answer generation.
- Screenshot-replacement extraction.
- Any long-running transcription operation where practical and supported by the chosen runtime.

Each operation needs an identity and cancellation signal. Cancellation must stop further work where supported, prevent late chunks/results from updating the UI/session, and release temporary resources. Do not report cancellation as success if the underlying operation continues silently.

## 13. Error model

Define a typed internal error model with categories such as:
- Capture unavailable/permission denied.
- Window or monitor no longer available.
- Invalid crop coordinates.
- Ollama unavailable.
- No eligible local vision model.
- Cloud model rejected.
- Model request failed.
- Operation cancelled.
- Audio device unavailable/permission denied.
- Recording limit reached.
- Whisper model unavailable.
- Transcription failed.
- Session missing/ended.
- Export cancelled/failed.

Only safe, user-actionable messages cross IPC. Avoid exposing secrets, local filesystem details not needed by the user, or raw request payloads.

## 14. Cross-platform constraints

XCap is the selected capture library, but platform behavior must be validated separately:
- macOS capture permissions and window behavior.
- Windows capture permissions and display scaling.
- Linux X11 behavior.
- Linux Wayland portals, compositor behavior, and window enumeration limitations.

Do not claim identical feature behavior across every Linux desktop. Record tested desktop environments and limitations. CPAL, Tauri plugins, global shortcuts (if any are later approved), packaging, and permissions also need platform testing.

## 15. Persistence boundary

Allowed persistent data:
- Application binaries and installed local AI model files managed outside Glance.
- Non-sensitive user preferences necessary for app operation.
- User-selected Markdown export file.

Not persisted by Glance:
- Screenshots.
- Audio recordings.
- Conversation history.
- Extracted screenshot Markdown context.
- Internal screenshot-changed markers.
- Model prompts or inference payloads containing user content.

See `PRIVACY_SECURITY.md` for the full data lifecycle.
