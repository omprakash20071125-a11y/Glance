# Glance — Technology Stack and Integration Boundaries

## 1. Approved stack

Do not replace or expand the stack without an approved decision.

| Area | Technology | Responsibility |
|---|---|---|
| Desktop shell | Tauri 2 | Native desktop application and IPC |
| Frontend | React + TypeScript + Vite | UI and interaction |
| Styling | Tailwind CSS 4 | Styling system |
| UI primitives | Radix UI | Accessible primitives |
| Animation | Motion | UI transitions |
| Frontend state | Zustand | UI state |
| Markdown | React Markdown | Assistant response rendering |
| Code highlighting | Shiki | Code-block highlighting |
| Backend | Rust | Core application logic |
| Async runtime | Tokio | Asynchronous Rust operations |
| IPC | Tauri commands/events/channels | Frontend/backend communication |
| Capture | XCap | Cross-platform monitor/window capture |
| HTTP | Reqwest | Local Ollama API communication |
| AI runtime | Ollama | Local vision-language inference |
| Speech recognition | whisper.cpp through whisper-rs | Local speech-to-text |
| Audio input | CPAL | Microphone capture |
| Audio resampling | Rubato | Sample-rate conversion where required |
| Image processing | `image` crate | Image resize/crop/encoding support |
| Clipboard | Tauri clipboard plugin | Copy code snippets |
| Save dialog | Tauri dialog plugin | User-selected Markdown export path |
| Settings | Tauri plugin-store or equivalent approved local settings mechanism | Non-sensitive preferences |
| Frontend tests | Vitest + React Testing Library | UI and state tests |
| Backend tests | Cargo test | Rust unit/integration tests |
| CI | GitHub Actions | Checks and builds |

Exact crate/package versions and plugin APIs are implementation-time choices. Verify current documentation and platform support before selecting versions.

## 2. Local AI rules

### Ollama
- Glance uses the local Ollama API.
- No paid APIs, remote inference vendors, API tokens, or cloud-provider fallback.
- Ollama cloud models must be excluded and rejected, even if a local Ollama API can route requests to them.
- Only locally available eligible vision models may appear in the model picker.
- No automatic `pull` or download operation.
- Set the Ollama context window explicitly to 8192 tokens initially.
- Verify exact request fields, model metadata, image-input capability, cloud-model classification, and streaming behavior against the selected Ollama version.

### Whisper
- Transcription runs locally.
- The Whisper model source and distribution are undecided.
- Do not automatically download a Whisper model.
- Resolve the source, license, redistribution, user installation/setup, and file-location approach before M6.
- Exact whisper-rs APIs and model-loading behavior must be verified during implementation.

## 3. Capture and audio rules

### XCap
Use XCap behind `CaptureBackend`. Do not couple business logic directly to XCap types. Verify:
- Monitor and window enumeration APIs.
- Capture APIs and image representation.
- Region workflow support for the chosen approach (the product workflow itself is full-monitor capture, frozen selection, crop).
- Window hiding/restoration integration with Tauri.
- macOS, Windows, Linux X11, and Linux Wayland behavior.
- Coordinate units and display scaling.

### CPAL and Rubato
CPAL owns microphone device capture. Rubato is used if the captured sample format/rate must be converted for the Whisper implementation. Verify supported devices, permissions, callback constraints, and sample-format behavior per target platform.

## 4. Communication boundaries

```text
React component
  -> frontend typed service wrapper
  -> Tauri command
  -> Rust service
  -> adapter/provider
  -> operating system or local runtime
```

- React must not call Ollama HTTP endpoints.
- Rust services must not depend on React types.
- Provider-specific request/response types should remain inside provider modules or be mapped into application-level types.
- IPC payloads should use stable, explicit serializable DTOs.
- Do not expose raw provider internals to the frontend.

## 5. No additional infrastructure

The current product does not need:
- FastAPI or another application server.
- A cloud backend.
- Supabase, Firebase, or user authentication.
- A database or Redis.
- RabbitMQ or background cloud workers.
- LangChain/LangGraph.
- Cloud object storage.
- Analytics that transmit user content.

## 6. Verify during implementation

Mark these as verification tasks rather than inventing API details:
- Exact Tauri v2 command, channel, event, window hide/show, and plugin APIs.
- XCap monitor/window APIs and platform caveats.
- Coordinate conversion and multi-monitor behavior.
- Ollama request schema, streaming, context-window parameter, image input, and cloud-model identification.
- whisper-rs model-loading and cancellation support.
- CPAL callback and device behavior.
- Rubato resampling configuration.
- Plugin permissions and capability configuration.
- React Markdown configuration that prevents unsafe raw HTML.
