# Product Requirements Document — Glance

**Status:** Product baseline for implementation  
**Platforms:** macOS, Windows, Linux  
**Desktop stack:** Tauri 2, React, TypeScript, Rust  
**AI execution:** Local Ollama only

## 1. Product summary

Glance is a desktop visual assistant that lets a user ask questions about what is visible on their screen. The user captures a monitor, application window, or selected region, then asks a question by typing or recording speech. A locally running vision-language model accessed through Ollama interprets the image and conversation context and streams an answer into the Glance interface.

Glance is intended to be useful across general desktop activities: understanding code, terminal output, application interfaces, charts, tables, diagrams, documents, websites, settings, and other visible content. It is one general visual assistant, not a collection of separate persona-specific products.

## 2. Product goals

1. Make it fast to ask a question about visible screen content.
2. Keep AI processing on the user's machine.
3. Support follow-up questions while retaining relevant visual context.
4. Provide explicit, user-controlled voice input.
5. Keep session data temporary and explain its lifecycle clearly.
6. Work across macOS, Windows, and Linux, with platform limitations documented and tested.
7. Keep the interface clear, accessible, and responsive while responses stream.

## 3. Non-goals

The current product does not include:
- Cloud inference, paid APIs, API keys, usage credits, or hosted AI services.
- Ollama cloud models, even if they are reachable through the local Ollama API.
- Accounts, authentication, a cloud backend, synchronization, or a database.
- Permanent storage of conversations, screenshots, recordings, or extracted screenshot context.
- Always-listening audio, wake-word detection, or automatic submission of transcripts.
- Automatic installation or downloading of Ollama models or Whisper model files.
- User-facing generated notes from screenshots.
- PDF, CSV, or other export formats beyond Markdown conversation export.
- Automatic background screen monitoring.

## 4. Users and primary use case

The user is working in another desktop application and wants help understanding something visible. They open Glance, capture the relevant display/window/region, ask a question, and receive an answer. They may ask follow-up questions against the same screenshot, replace the screenshot, or end the session.

## 5. Core user journeys

### 5.1 First launch and local AI setup

1. Glance starts without requiring an account.
2. Glance checks whether the local Ollama service is reachable.
3. Glance discovers locally available models.
4. Glance identifies models suitable for image input and excludes/rejects cloud models.
5. If no suitable local vision model is installed, Glance explains what is missing and gives setup guidance.
6. Glance does not download models automatically.
7. The user selects an available local vision model.

The exact metadata or API mechanism for reliably identifying and rejecting every Ollama cloud model must be **verified during implementation**. Do not assume a model-name heuristic is sufficient without validation.

### 5.2 Monitor capture

1. The user chooses monitor capture.
2. Glance hides its own window before capture.
3. The capture backend captures the selected monitor.
4. Glance restores its window after capture, including when capture fails.
5. The screenshot is prepared and shown in the preview.
6. The screenshot is held in the active session's temporary memory.

### 5.3 Window capture

1. The user chooses a window.
2. Glance obtains the available window choices.
3. Glance hides its own window before capture.
4. The selected window is captured.
5. Glance restores its own window whether capture succeeds or fails.
6. The screenshot is prepared and previewed.

Window enumeration, focused-window identification, permissions, and platform-specific limitations must be verified against the chosen XCap version and target operating systems.

### 5.4 Region capture

1. The user starts region capture for a monitor.
2. Glance hides its own window and captures the **whole monitor**.
3. Glance restores its own window.
4. The captured monitor image is frozen and displayed in a region-selection overlay.
5. The user selects a rectangle on that frozen image.
6. Glance maps selection coordinates to source-image pixels and crops the image.
7. The cropped image becomes the active screenshot.

Region capture must not be implemented by asking XCap to capture a live region before the user has selected it. The required behavior is full-monitor capture first, selection on the frozen image second, crop third.

### 5.5 Ask a visual question

1. The user types a question or submits an edited voice transcript.
2. Glance obtains the active screenshot and relevant session context.
3. The context builder applies the configured starting limits:
   - Last 10 conversation turns in model context.
   - Images sent to the model have a longest side of no more than 2048 pixels.
   - Up to the last 3 screenshot-derived Markdown context entries are retained, each capped at 2,000 characters.
   - Ollama context window is explicitly set to 8192 tokens initially.
4. Glance sends the request to the selected local vision model through the local Ollama API.
5. Glance streams the answer into the UI.
6. The user may ask a follow-up using the same screenshot.
7. The user can cancel active generation. Cancellation is a **Must** requirement.

These are initial tuning limits and may be adjusted after measurement and testing. Any adjustment must be reflected in the documentation and decision record.

### 5.6 Replace a screenshot and preserve temporary visual context

When the user replaces the current screenshot with a new screenshot:

1. Before the old screenshot is discarded, Glance asks the local vision model to extract a concise description of the old screenshot's visible content as Markdown.
2. The extraction is internal context, not a user-facing notes feature.
3. The extracted Markdown is stored only in active session memory.
4. Each extracted entry is limited to 2,000 characters.
5. Glance retains at most the latest 3 extracted entries; older entries are discarded.
6. The new screenshot becomes the active screenshot.
7. Later questions may use the retained extracted text as context, subject to the overall context budget.
8. The extracted text is never written to disk, logged, or included in Markdown export.
9. The extraction operation must be cancellable.
10. If extraction fails, Glance retains only a marker indicating that the screenshot changed; it must not invent a description.
11. If the user explicitly clears the screenshot or clears/ends the session, Glance discards screenshot-derived context and does not run extraction.

The replacement flow must avoid a race in which an old extraction result is attached to a newer screenshot or session. Use request/session identity or an equivalent stale-result guard.

### 5.7 Voice input

1. The user explicitly starts recording.
2. Glance captures microphone input locally.
3. Recording stops when the user stops it or the 60-second maximum is reached.
4. The user can discard the recording without transcribing or submitting it.
5. The audio is prepared for the selected local Whisper implementation.
6. Whisper transcribes locally.
7. Glance displays an editable transcript.
8. The user explicitly submits the transcript to the conversation.
9. Glance never automatically submits a transcript.

The source, distribution method, and exact model file for Whisper remain an open decision. Resolve this before M6. Glance must not automatically download Whisper model files.

### 5.8 Clear and end session

The user can:
- Clear only the current screenshot.
- Clear the current session.
- End the current session.
- Discard an active or completed recording before transcription/submission.

Clearing the screenshot also discards screenshot-derived context retained from previous screenshot replacements in that active session. Clearing or ending the session releases all session messages, screenshots, screenshot-derived context, and relevant temporary buffers.

### 5.9 Export and copy

- The user can copy a code snippet from an assistant response's code block.
- The user can explicitly export the active conversation as a Markdown (`.md`) file using a save dialog.
- Export includes conversation messages only.
- Export excludes screenshots, raw audio, screenshot-derived Markdown context, internal markers, prompts, and private implementation metadata.
- No export happens automatically.

## 6. Functional requirements

Priority definitions:
- **Must:** required for the product to meet its agreed baseline.
- **Should:** expected unless a documented implementation constraint is approved.
- **Could:** optional and not required for the initial baseline.

| ID | Priority | Requirement |
|---|---|---|
| FR-001 | Must | Run AI inference locally through Ollama; do not use paid APIs or API tokens. |
| FR-002 | Must | Reject and exclude Ollama cloud models. |
| FR-003 | Must | Discover locally available Ollama models and check vision suitability. |
| FR-004 | Must | Never automatically download Ollama or Whisper models. |
| FR-005 | Must | Capture a full monitor through XCap. |
| FR-006 | Must | Hide Glance before capture and restore it after success or failure. |
| FR-007 | Must | Capture an application window where supported by the platform/backend. |
| FR-008 | Must | Implement region capture as full-monitor capture, frozen-image selection, then crop. |
| FR-009 | Must | Preview the active screenshot and allow replacement. |
| FR-010 | Must | Keep screenshots in temporary session memory only. |
| FR-011 | Must | Support text questions and follow-up questions. |
| FR-012 | Must | Include the active screenshot in relevant visual question requests. |
| FR-013 | Must | Stream model responses to the frontend. |
| FR-014 | Must | Allow cancellation of generation and screenshot-replacement extraction. |
| FR-015 | Must | Prevent stale responses from updating a newer request/session. |
| FR-016 | Must | Use the last 10 conversation turns as the initial model-context limit. |
| FR-017 | Must | Limit model-bound image longest side to 2048 pixels initially. |
| FR-018 | Must | Set Ollama context window explicitly to 8192 tokens initially. |
| FR-019 | Must | On screenshot replacement, extract old visible content as temporary Markdown context before discarding the old image. |
| FR-020 | Must | Limit each extracted entry to 2,000 characters and retain at most the latest 3. |
| FR-021 | Must | If extraction fails, retain only a screenshot-changed marker. |
| FR-022 | Must | Never persist, log, or export screenshot-derived Markdown context. |
| FR-023 | Must | Explicit screenshot clearing or session clearing/ending discards extracted context without extraction. |
| FR-024 | Must | Capture audio only after explicit user action; no always-listening. |
| FR-025 | Must | Enforce a 60-second maximum recording duration initially. |
| FR-026 | Must | Provide a discard-recording operation. |
| FR-027 | Must | Transcribe locally with Whisper once its source/model decision is resolved. |
| FR-028 | Must | Let the user edit the transcript and explicitly submit it. |
| FR-029 | Must | Clear only the screenshot without ending the session. |
| FR-030 | Must | Clear and end sessions and release temporary data. |
| FR-031 | Must | Copy code snippets from assistant code blocks. |
| FR-032 | Must | Export the active conversation as Markdown only on explicit user action. |
| FR-033 | Must | Exclude screenshot-derived context and images/audio from export. |
| FR-034 | Must | Provide consistent error handling and useful setup guidance. |
| FR-035 | Must | Test capture and audio on target platforms as those capabilities are built. |

## 7. Non-functional requirements

- **Locality:** AI inference and transcription remain local.
- **Privacy:** no screenshots, recordings, extracted screenshot text, or conversation content are sent to a remote AI service.
- **Reliability:** Glance's window is restored even if capture fails.
- **Responsiveness:** AI output streams progressively; long operations expose a cancellable state.
- **Resource bounds:** apply the stated image, recording, context, and extracted-text limits.
- **Cross-platform:** test macOS, Windows, and Linux behavior during the relevant milestone, not only before release.
- **Accessibility:** keyboard operation, accessible names, focus behavior, readable contrast, and clear recording/capture states.
- **Maintainability:** UI, IPC commands, application services, platform adapters, and AI providers have separate responsibilities.

## 8. Initial limits

| Limit | Starting value | Notes |
|---|---:|---|
| Conversation history | Last 10 turns | Define turn consistently as a user message plus its assistant response; verify edge cases in tests. |
| Model-bound image | Longest side 2048 px | Preserve aspect ratio. |
| Recording duration | 60 seconds | Stop automatically at limit. |
| Extracted screenshot text | 2,000 characters per entry | Markdown character count after extraction. |
| Retained extracted entries | Latest 3 | Drop oldest beyond the limit. |
| Ollama context window | 8192 tokens | Set explicitly in the request/configuration; exact API field behavior must be verified. |

All limits are starting values and may be tuned after profiling. Do not silently remove them.

## 9. Acceptance criteria

The product baseline is accepted when:
- All Must requirements have automated or documented platform-specific verification.
- Local model discovery excludes/rejects cloud models.
- Monitor, window, and region capture work on supported target-platform configurations.
- Glance restores its window after capture success and failure.
- Replacement extraction, cancellation, failure marker, and clearing semantics are tested.
- Voice recording, discard, transcription, editing, and explicit submission work after the Whisper source decision is resolved.
- Generation cancellation and stale-response protection work.
- Export contains only allowed conversation content.
- Privacy checks show no prohibited disk writes or logs.
