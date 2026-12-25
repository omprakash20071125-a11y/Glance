# Glance — Pipeline Specifications

This document defines the end-to-end behavior and ownership of each major pipeline.

## 1. Screenshot capture pipeline

### 1.1 Monitor capture

```text
User chooses monitor
  -> React capture UI
  -> typed frontend capture service
  -> Tauri capture command
  -> CaptureService
  -> hide Glance window
  -> XCap captures selected monitor
  -> restore Glance window (success or failure)
  -> ImageService validates/prepares image
  -> SessionManager sets active screenshot
  -> frontend receives preview/result
```

Requirements:
- Glance hides its own window before capture.
- Glance restores its window after capture even if the capture operation fails.
- Restoration must be guaranteed by cleanup/RAII/finally-style logic appropriate to the actual APIs.
- Do not leave the application hidden if capture errors or panics are handled by the application.
- The screenshot remains temporary in session memory.
- Model-bound image is resized, preserving aspect ratio, so its longest side is at most 2048 px.

### 1.2 Window capture

```text
User selects window
  -> list windows
  -> user chooses target
  -> hide Glance
  -> XCap captures target
  -> restore Glance regardless of result
  -> validate/prepare screenshot
  -> update active screenshot
```

Verify window enumeration, active-window identification, capture permissions, and supported window types for each OS and XCap version.

### 1.3 Region capture

Region capture has a strict three-stage order:

```text
Capture whole monitor
  -> freeze captured image
  -> display frozen image in selection overlay
  -> user draws selection rectangle
  -> convert overlay coordinates to source-image pixels
  -> crop frozen image
  -> validate cropped image
  -> set active screenshot
```

Do not capture a live region directly from the monitor after the user draws a rectangle. The crop must come from the frozen full-monitor image captured first.

Coordinate mapping must account for:
- CSS/logical pixels versus physical pixels.
- Device scale factor.
- Monitor origin and multi-monitor arrangement.
- Image scaling inside the selection UI.
- Rotation/orientation where applicable.
- Bounds validation and zero-size selections.

Exact XCap and UI APIs must be verified during implementation.

## 2. Screenshot replacement and extracted context pipeline

### 2.1 Replacement flow

When an active screenshot is replaced by a new screenshot:

```text
New screenshot is ready to replace old screenshot
  -> create replacement operation ID
  -> retain old screenshot while extraction runs
  -> local vision model extracts visible content as Markdown
  -> check cancellation and session/operation identity
  -> cap extracted text at 2,000 characters
  -> append to session screenshot-context entries
  -> retain latest 3 entries only
  -> discard old image
  -> install new active screenshot
```

The extracted Markdown is internal model context only. It is not displayed as a notes artifact and has no separate user-facing notes workflow.

### 2.2 Failure and cancellation

- If extraction fails, retain only a marker meaning the screenshot changed. Do not fabricate a summary.
- If extraction is cancelled, stop the operation where supported and prevent late results from being committed. Treat the extraction as unsuccessful and retain only the screenshot-changed marker if replacement proceeds.
- If the user cancels the overall replacement before it commits, preserve the prior screenshot and do not attach stale extraction output to another screenshot.
- Use operation/session identity to prevent race conditions.

### 2.3 Explicit clear behavior

`clear_screenshot` is not screenshot replacement:
- Do not run extraction.
- Clear the active screenshot.
- Discard all screenshot-derived Markdown entries and screenshot-changed markers retained for that session.
- Keep the conversation/session itself active.
- A later question must not imply that the cleared screenshot is still available.

Clearing or ending a session also discards all screenshot-derived context without extraction.

### 2.4 Context entry limits

- Maximum 2,000 characters per extracted Markdown entry.
- Keep latest 3 entries.
- Drop oldest entries when a fourth entry is committed.
- A failure marker is not extracted content and must remain minimal.
- Never write entries to disk, logs, diagnostics, crash reports, or Markdown export.

## 3. Voice recording and transcription pipeline

```text
User explicitly starts recording
  -> frontend requests start_recording
  -> Rust audio command
  -> AudioService / CPAL
  -> bounded temporary audio buffer
  -> user stops or 60-second maximum reached
  -> stop_recording
  -> audio preparation/resampling
  -> local Whisper transcriber
  -> transcript returned to UI
  -> user edits transcript
  -> user explicitly submits
  -> normal conversation pipeline
```

Requirements:
- No always-listening or background recording.
- Enforce 60 seconds maximum initially.
- Provide `discard_recording`.
- Discard releases the recording buffer and does not invoke transcription.
- Stop and discard are distinct operations.
- Transcription is local.
- The transcript is editable.
- Transcription never automatically submits a question.
- No automatic Whisper model download.

Whisper model source/distribution is an open decision and must be resolved before M6. Do not assume a model URL, license, redistribution right, or automatic download behavior.

## 4. Visual Q&A pipeline

```text
User enters text or confirms edited transcript
  -> submit_question
  -> validate active session and eligible local model
  -> ContextService loads active screenshot and relevant messages
  -> include last 10 conversation turns (initial limit)
  -> include up to latest 3 screenshot-context entries
  -> prepare image (longest side <= 2048 px)
  -> send request through local Ollama API
  -> explicitly set context window to 8192 tokens
  -> stream response chunks through Rust/Tauri
  -> frontend renders safe Markdown progressively
  -> final response committed to session if operation is still current
```

The exact Ollama request fields and streaming response format must be verified against the selected Ollama version.

### Context rules

- Include at most the last 10 conversation turns initially.
- A turn is one user message and its corresponding assistant response. Test incomplete turns.
- Include the active screenshot for visual questions and relevant follow-ups.
- Include retained screenshot-derived entries when relevant.
- Do not include cleared screenshots or cleared screenshot-derived entries.
- Apply a total context/token budget; do not assume that the turn limit alone guarantees the request fits.
- Set Ollama context window explicitly to 8192 tokens initially.
- Do not send images larger than 2048 px on their longest side.

### Streaming and safe rendering

- Stream response chunks progressively.
- Render Markdown safely; do not enable arbitrary raw HTML rendering.
- Code blocks must support copy.
- Keep the displayed response associated with its operation ID.
- Ignore late chunks/results after cancellation, replacement, session clear/end, or a newer request.
- Define behavior for a second question while a generation is active; do not silently mix outputs.

## 5. Model setup and selection pipeline

```text
App starts
  -> check local Ollama reachability
  -> discover locally available models
  -> classify local vs cloud
  -> reject cloud models
  -> inspect image-input capability
  -> present eligible local vision models
  -> user selects a model
```

- No remote inference provider.
- No API tokens or paid API setup.
- Do not pull models automatically.
- If no suitable local model exists, show instructions for installing one through the user's own Ollama workflow.
- Exact reliable cloud-model identification and vision-capability metadata must be verified during implementation.
- Never allow a cloud model merely because it is exposed through a local Ollama endpoint.

## 6. Session lifecycle pipeline

### Create
Create an in-memory session with a unique identity, empty messages, no screenshot, no screenshot-context entries, and no active operation.

### Clear session
Clear messages, screenshot, screenshot-derived context, and temporary operation state. The UX contract must define whether the same session identity is reset or a fresh identity is created; whichever is chosen, stale operations must be invalidated.

### Clear screenshot
Clear only the active screenshot and screenshot-derived context. Preserve conversation messages and active session.

### End session
Invalidate operations, release screenshot/audio/context/message buffers, and remove the active session.

Cleanup should be best-effort but deterministic. Do not claim secure memory zeroization unless the implementation can actually guarantee it.

## 7. Export pipeline

```text
User chooses Export Markdown
  -> frontend invokes export command
  -> Rust reads permitted conversation messages
  -> ExportService formats Markdown
  -> save dialog obtains destination
  -> write user-selected .md file
```

Include:
- User and assistant conversation messages.
- Code blocks as message content.

Exclude:
- Screenshots or image bytes.
- Audio buffers or recordings.
- Screenshot-derived Markdown context.
- Screenshot-changed markers.
- System prompts, hidden context, model payloads, diagnostics, and internal metadata.

Export is explicit and only for the active conversation. Copy-code is a separate UI action for a specific assistant code block.

## 8. Cancellation and stale-result pipeline

Every cancellable operation has an operation identity and cancellation mechanism:
- Model response generation.
- Screenshot replacement extraction.
- Transcription when supported by the selected runtime.

On cancellation:
1. Mark operation cancelled.
2. Signal the underlying task/provider where supported.
3. Stop forwarding further chunks.
4. Prevent late results from being committed.
5. Release operation-owned temporary resources.
6. Update UI state accurately.

A cancelled operation must not overwrite a newer screenshot, message, or session.
