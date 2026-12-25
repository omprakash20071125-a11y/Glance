# Glance — Planned Repository and File Responsibilities

This is the planned documentation-level source tree. It is a blueprint, not an instruction to create every file before its milestone. Add a file when its responsibility is introduced. Exact filenames can be adjusted if implementation reveals a better boundary, but ownership must remain consistent.

## 1. Repository tree

```text
Glance/
├── src/                              # React + TypeScript frontend
│   ├── app/
│   │   ├── router.tsx
│   │   └── providers.tsx
│   ├── components/
│   │   ├── layout/
│   │   │   ├── AppLayout.tsx
│   │   │   ├── Header.tsx
│   │   │   └── MainPanel.tsx
│   │   ├── capture/
│   │   │   ├── CaptureButton.tsx
│   │   │   ├── CaptureMenu.tsx
│   │   │   ├── MonitorSelector.tsx
│   │   │   ├── WindowSelector.tsx
│   │   │   ├── RegionSelector.tsx
│   │   │   └── ScreenshotPreview.tsx
│   │   ├── chat/
│   │   │   ├── ChatContainer.tsx
│   │   │   ├── MessageList.tsx
│   │   │   ├── MessageItem.tsx
│   │   │   ├── UserMessage.tsx
│   │   │   ├── AssistantMessage.tsx
│   │   │   ├── ChatInput.tsx
│   │   │   ├── StreamingIndicator.tsx
│   │   │   ├── CodeBlock.tsx
│   │   │   └── MarkdownRenderer.tsx
│   │   ├── voice/
│   │   │   ├── MicrophoneButton.tsx
│   │   │   ├── RecordingIndicator.tsx
│   │   │   ├── TranscriptEditor.tsx
│   │   │   └── AudioControls.tsx
│   │   ├── settings/
│   │   │   ├── SettingsPage.tsx
│   │   │   ├── ModelSettings.tsx
│   │   │   ├── AudioSettings.tsx
│   │   │   └── GeneralSettings.tsx
│   │   └── common/
│   │       ├── Button.tsx
│   │       ├── Modal.tsx
│   │       ├── Tooltip.tsx
│   │       ├── Loading.tsx
│   │       └── ErrorMessage.tsx
│   ├── hooks/
│   │   ├── useCapture.ts
│   │   ├── useConversation.ts
│   │   ├── useVoice.ts
│   │   └── useSession.ts
│   ├── services/
│   │   ├── capture.ts
│   │   ├── audio.ts
│   │   ├── conversation.ts
│   │   ├── session.ts
│   │   ├── settings.ts
│   │   └── export.ts
│   ├── stores/
│   │   ├── appStore.ts
│   │   ├── conversationStore.ts
│   │   ├── captureStore.ts
│   │   ├── voiceStore.ts
│   │   └── settingsStore.ts
│   ├── types/
│   │   ├── capture.ts
│   │   ├── conversation.ts
│   │   ├── audio.ts
│   │   ├── session.ts
│   │   └── settings.ts
│   ├── utils/
│   │   ├── markdown.ts
│   │   └── formatting.ts
│   ├── styles/
│   │   ├── globals.css
│   │   └── theme.css
│   ├── App.tsx
│   └── main.tsx
│
├── src-tauri/
│   ├── capabilities/
│   │   └── default.json
│   ├── src/
│   │   ├── commands/
│   │   │   ├── mod.rs
│   │   │   ├── capture.rs
│   │   │   ├── audio.rs
│   │   │   ├── conversation.rs
│   │   │   ├── session.rs
│   │   │   ├── ollama.rs
│   │   │   ├── settings.rs
│   │   │   └── export.rs
│   │   ├── services/
│   │   │   ├── mod.rs
│   │   │   ├── capture_service.rs
│   │   │   ├── image_service.rs
│   │   │   ├── audio_service.rs
│   │   │   ├── transcription_service.rs
│   │   │   ├── conversation_service.rs
│   │   │   ├── context_service.rs
│   │   │   ├── screenshot_memory_service.rs
│   │   │   ├── session_service.rs
│   │   │   ├── model_service.rs
│   │   │   ├── export_service.rs
│   │   │   └── cleanup_service.rs
│   │   ├── capture/
│   │   │   ├── mod.rs
│   │   │   ├── backend.rs
│   │   │   ├── xcap_backend.rs
│   │   │   ├── monitor.rs
│   │   │   ├── window.rs
│   │   │   ├── region.rs
│   │   │   └── models.rs
│   │   ├── audio/
│   │   │   ├── mod.rs
│   │   │   ├── microphone.rs
│   │   │   ├── recorder.rs
│   │   │   └── processor.rs
│   │   ├── providers/
│   │   │   ├── mod.rs
│   │   │   ├── ollama/
│   │   │   │   ├── mod.rs
│   │   │   │   ├── client.rs
│   │   │   │   ├── models.rs
│   │   │   │   ├── requests.rs
│   │   │   │   ├── streaming.rs
│   │   │   │   └── health.rs
│   │   │   └── whisper/
│   │   │       ├── mod.rs
│   │   │       └── transcriber.rs
│   │   ├── session/
│   │   │   ├── mod.rs
│   │   │   ├── manager.rs
│   │   │   ├── models.rs
│   │   │   └── conversation.rs
│   │   ├── state/
│   │   │   ├── mod.rs
│   │   │   └── app_state.rs
│   │   ├── config/
│   │   │   ├── mod.rs
│   │   │   └── settings.rs
│   │   ├── errors/
│   │   │   ├── mod.rs
│   │   │   └── app_error.rs
│   │   ├── utils/
│   │   │   ├── mod.rs
│   │   │   ├── image_utils.rs
│   │   │   └── audio_utils.rs
│   │   ├── main.rs
│   │   └── lib.rs
│   ├── tests/
│   ├── Cargo.toml
│   └── tauri.conf.json
│
├── public/
│   └── icons/
├── docs/
├── .github/
│   └── workflows/
│       ├── test.yml
│       └── build.yml
├── package.json
├── tsconfig.json
├── vite.config.ts
├── .gitignore
└── README.md
```

## 2. Frontend files

### Entry and app setup

| File | Responsibility |
|---|---|
| `main.tsx` | Mounts the React application. |
| `App.tsx` | Root UI component. |
| `app/router.tsx` | Defines navigation if multiple screens/routes are used. |
| `app/providers.tsx` | Composes app-wide providers. |

### Components

| File/group | Responsibility |
|---|---|
| `layout/AppLayout.tsx` | Main application layout. |
| `layout/Header.tsx` | Top-level app controls and status. |
| `layout/MainPanel.tsx` | Main content region. |
| `capture/CaptureButton.tsx` | Starts capture flow. |
| `capture/CaptureMenu.tsx` | Presents monitor/window/region choices. |
| `capture/MonitorSelector.tsx` | Monitor selection UI. |
| `capture/WindowSelector.tsx` | Window selection UI. |
| `capture/RegionSelector.tsx` | Selection overlay on frozen monitor image. |
| `capture/ScreenshotPreview.tsx` | Displays current screenshot and replacement/clear controls. |
| `chat/ChatContainer.tsx` | Composes conversation UI. |
| `chat/MessageList.tsx` | Displays ordered messages. |
| `chat/MessageItem.tsx` | Shared message presentation. |
| `chat/UserMessage.tsx` | User message presentation. |
| `chat/AssistantMessage.tsx` | Assistant response presentation. |
| `chat/ChatInput.tsx` | Text question input and submit action. |
| `chat/StreamingIndicator.tsx` | Shows active generation state. |
| `chat/CodeBlock.tsx` | Renders highlighted code and copy action. |
| `chat/MarkdownRenderer.tsx` | Safely renders assistant Markdown. |
| `voice/MicrophoneButton.tsx` | Explicit recording start/stop control. |
| `voice/RecordingIndicator.tsx` | Shows recording state and elapsed/limit state. |
| `voice/TranscriptEditor.tsx` | Allows transcript correction and explicit submission. |
| `voice/AudioControls.tsx` | Stop/discard controls. |
| `settings/*` | Model setup, audio preferences, and general settings. |
| `common/*` | Reusable accessible UI primitives. |

### Hooks, services, stores, and types

| File | Responsibility |
|---|---|
| `hooks/useCapture.ts` | Coordinates capture UI behavior. |
| `hooks/useConversation.ts` | Coordinates question submission, streaming, and cancellation. |
| `hooks/useVoice.ts` | Coordinates recording, discard, transcription, and transcript editing. |
| `hooks/useSession.ts` | Coordinates create/clear/end session actions. |
| `services/capture.ts` | Typed Tauri IPC wrappers for capture commands. |
| `services/audio.ts` | Typed Tauri IPC wrappers for recording/transcription commands. |
| `services/conversation.ts` | Typed wrappers for submit/cancel and streaming subscriptions. |
| `services/session.ts` | Typed wrappers for session lifecycle commands. |
| `services/settings.ts` | Typed settings IPC wrappers. |
| `services/export.ts` | Typed Markdown export wrapper. |
| `stores/appStore.ts` | Global app status and selected view. |
| `stores/conversationStore.ts` | Frontend display state for messages and generation. |
| `stores/captureStore.ts` | Capture selection and preview UI state. |
| `stores/voiceStore.ts` | Recording/transcript UI state. |
| `stores/settingsStore.ts` | Loaded preferences and settings UI state. |
| `types/*` | Frontend IPC/domain type declarations. |
| `utils/markdown.ts` | Markdown-related presentation helpers. |
| `utils/formatting.ts` | Formatting helpers. |

Frontend stores are UI state, not the authoritative backend session store. Do not persist conversation or screenshot content in browser storage.

## 3. Rust files

### Entry and command layer

| File | Responsibility |
|---|---|
| `main.rs` | Desktop process entry point. |
| `lib.rs` | Configures Tauri, plugins, shared state, and command registration. |
| `commands/mod.rs` | Organizes command modules. |
| `commands/capture.rs` | Monitor/window listing and capture, region capture initiation/cropping. |
| `commands/audio.rs` | Start, stop, discard, and transcribe recording. |
| `commands/conversation.rs` | Submit questions and cancel generation/extraction operations. |
| `commands/session.rs` | Create, clear, end session, and clear screenshot. |
| `commands/ollama.rs` | Ollama health, local model discovery, selection. |
| `commands/settings.rs` | Read/update preferences. |
| `commands/export.rs` | Explicit Markdown export. |

### Services

| File | Responsibility |
|---|---|
| `capture_service.rs` | Coordinates capture and guarantees Glance window restoration. |
| `image_service.rs` | Validates, resizes, and prepares screenshots. |
| `audio_service.rs` | Coordinates recording, stopping, and discard. |
| `transcription_service.rs` | Coordinates local Whisper transcription. |
| `conversation_service.rs` | Orchestrates question answering and response lifecycle. |
| `context_service.rs` | Builds bounded model context from messages, active screenshot, and eligible screenshot-context entries. |
| `screenshot_memory_service.rs` | Extracts and manages temporary Markdown context on screenshot replacement. |
| `session_service.rs` | Session creation, clear, end, and screenshot clearing. |
| `model_service.rs` | Checks Ollama and filters local vision models. |
| `export_service.rs` | Creates permitted Markdown conversation export. |
| `cleanup_service.rs` | Releases session and operation-owned temporary resources. |

### Capture

| File | Responsibility |
|---|---|
| `capture/backend.rs` | Common capture backend contract. |
| `capture/xcap_backend.rs` | XCap adapter implementation. |
| `capture/monitor.rs` | Monitor discovery and full-monitor capture. |
| `capture/window.rs` | Window discovery and capture. |
| `capture/region.rs` | Frozen-image crop workflow and coordinate conversion. |
| `capture/models.rs` | Shared capture request/result types. |

### Audio

| File | Responsibility |
|---|---|
| `audio/microphone.rs` | Microphone device interaction via CPAL. |
| `audio/recorder.rs` | Recording lifecycle and bounded temporary buffers. |
| `audio/processor.rs` | Audio normalization/resampling/preparation. |

### Providers

| File | Responsibility |
|---|---|
| `providers/ollama/client.rs` | Local Ollama HTTP client. |
| `providers/ollama/models.rs` | Model metadata and eligibility representation. |
| `providers/ollama/requests.rs` | Request construction and context-window configuration. |
| `providers/ollama/streaming.rs` | Stream parsing and chunk forwarding. |
| `providers/ollama/health.rs` | Local Ollama health check. |
| `providers/whisper/transcriber.rs` | Local Whisper adapter. |

### Session and shared infrastructure

| File | Responsibility |
|---|---|
| `session/manager.rs` | Owns active in-memory session(s). |
| `session/models.rs` | Session, message, screenshot, and screenshot-context data types. |
| `session/conversation.rs` | Message ordering and conversation operations. |
| `state/app_state.rs` | Shared service handles for Tauri commands. |
| `config/settings.rs` | Persistent non-sensitive preferences and defaults. |
| `errors/app_error.rs` | Typed internal errors and safe frontend mapping. |
| `utils/image_utils.rs` | Stateless image helpers. |
| `utils/audio_utils.rs` | Stateless audio helpers. |

## 4. Ownership rules

- UI components do not call Rust directly; use frontend service wrappers.
- Frontend services do not call Ollama or Whisper.
- Tauri commands do not contain workflow/business logic.
- Services do not render UI.
- Providers do not own session lifecycle.
- Session manager does not perform network calls or model inference.
- Screenshot-derived context is owned by the session and manipulated through `screenshot_memory_service.rs`.
- Export service receives only the permitted conversation content; it must not serialize the entire session object.
- Settings persistence must never be used for conversation, screenshot, audio, or extracted screenshot context.
