# Glance — Privacy and Security Requirements

## 1. Core privacy promise

Glance is fully local for AI processing. Vision inference runs through the user's local Ollama runtime. Speech transcription runs locally through the selected Whisper implementation. Glance does not use paid APIs, API tokens, cloud inference providers, or Ollama cloud models.

A local Ollama endpoint does not by itself prove that inference is local: Ollama cloud models may be reachable through the local API. Glance must explicitly exclude and reject those models.

## 2. Data classification and lifecycle

| Data | Use | Storage | Cleanup |
|---|---|---|---|
| Screenshot | Visual Q&A and replacement extraction | Temporary session memory | Replace, clear screenshot, clear/end session |
| Frozen monitor image for region selection | User selects crop | Temporary memory during capture flow | After crop/cancel |
| Cropped screenshot | Visual Q&A | Temporary session memory | Replace, clear screenshot, clear/end |
| Conversation messages | Current session context/UI | Temporary session memory | Clear/end session |
| Extracted screenshot Markdown | Internal context after screenshot replacement | Temporary session memory only | Clear screenshot, clear/end session, retention cap |
| Screenshot-changed marker | Signals failed/unsuccessful extraction after replacement | Temporary session memory only | Clear screenshot or session |
| Recording audio | Local transcription | Temporary audio buffer | Discard, transcription completion, session cleanup |
| Transcript | User edits and submits | UI/session memory | Clear/end session |
| Model files | Local inference | Managed outside Glance by user/Ollama/Whisper installation | User-managed |
| Preferences | App configuration | Local settings store | User settings action/uninstall policy |
| Markdown export | User-requested conversation copy | User-selected destination | User-managed |

## 3. Data that must never be persisted by Glance

Glance must not write these to application settings, database, files, logs, telemetry, or crash reports:
- Screenshots or cropped screenshots.
- Frozen monitor images after the region workflow ends.
- Audio recordings or raw audio buffers.
- Conversation history.
- Extracted screenshot Markdown context.
- Screenshot-changed markers.
- Prompts or model request payloads containing user content.
- Transcription content except as temporary session/UI state.

The user-selected Markdown export is the sole conversation-content file export and has the explicit exclusions listed below.

## 4. Screenshot replacement extraction privacy

When replacing a screenshot, Glance may ask the local vision model to extract visible content from the old screenshot as Markdown.

This content:
- Is created only to preserve context for later questions.
- Is not a user-facing notes feature.
- Exists only in active session memory.
- Is capped at 2,000 characters per entry.
- Is limited to the latest 3 entries.
- Is never written to disk.
- Is never logged or sent to telemetry/crash reporting.
- Is never included in Markdown export.
- Is discarded when screenshot/session is explicitly cleared or session ends.

If extraction fails or is cancelled while replacement proceeds, retain only a minimal screenshot-changed marker. Do not retain partial extracted text unless the operation has completed and passed validation.

Explicit screenshot clearing is not replacement: it must discard all screenshot-derived context and perform no extraction.

## 5. Local model enforcement

- Use a local Ollama endpoint.
- No cloud provider fallback.
- No paid APIs or API tokens.
- Exclude and reject Ollama cloud models.
- Validate selected model eligibility at selection and request time; do not trust stale frontend state.
- Verify the reliable cloud-model detection mechanism during implementation.
- If classification is uncertain, fail closed: do not send user content to that model.
- Do not automatically download models.
- Do not log complete model requests or image/audio payloads.

## 6. Capture safety

- Capture only after explicit user action.
- Hide Glance before monitor/window capture.
- Restore Glance after success or failure.
- Region selection operates on a frozen captured image.
- Validate crop bounds before cropping.
- Do not leave temporary full-monitor image buffers retained after the selection workflow is complete unless needed as the active screenshot.
- Respect operating-system capture permissions and explain permission failures.

## 7. Audio privacy

- No always-listening.
- Microphone capture begins only after explicit user action.
- Maximum recording duration is 60 seconds initially.
- Provide a discard operation that does not invoke transcription.
- Keep audio buffers temporary.
- Transcribe locally.
- Transcript requires user review/editing and explicit submission.
- No automatic Whisper model download.

## 8. Export boundary

Markdown export includes only active conversation messages. It excludes:
- Screenshots and image data.
- Raw audio and recordings.
- Extracted screenshot Markdown context.
- Screenshot-changed markers.
- System prompts and hidden instructions.
- Model request/response metadata not part of visible messages.
- Internal operation identifiers and diagnostics.

Code copying copies only the selected code block content.

## 9. Logging and diagnostics

Permitted logs should be operational and content-free, such as:
- Operation started/completed/cancelled.
- Error category.
- Duration and non-content status metadata.

Do not log:
- Screenshot bytes or image OCR/description.
- Audio samples or transcript.
- User message text.
- Extracted screenshot Markdown.
- Full prompts or Ollama request bodies.
- Local secrets or credentials.

Review dependency diagnostics and crash-report behavior to ensure they do not capture user content.

## 10. Cancellation and cleanup

- Generation cancellation must stop forwarding chunks and prevent late result commits.
- Screenshot extraction must be cancellable and stale-result protected.
- Discard recording must release the audio buffer and avoid transcription.
- Session clear/end invalidates in-flight operations and releases session-owned buffers.
- Avoid claims of guaranteed secure memory erasure unless the implementation can substantiate it. The requirement is to release Glance-owned references/buffers and avoid persistence/logging.

## 11. Security checklist

- [ ] No cloud inference code path or paid API configuration.
- [ ] Ollama cloud models excluded and rejected; uncertain classification fails closed.
- [ ] No automatic model downloads.
- [ ] User content absent from logs and diagnostics.
- [ ] Screenshot-derived context never reaches disk/export.
- [ ] Export includes only allowed messages.
- [ ] Capture permission failures are handled safely.
- [ ] Glance window is restored on capture failure.
- [ ] IPC input is validated.
- [ ] Crop coordinates and dimensions are validated.
- [ ] Markdown renderer does not execute arbitrary HTML.
- [ ] Cancellation prevents stale results.
- [ ] Session cleanup is tested.
- [ ] Third-party dependency licenses and model licenses are reviewed before distribution.
