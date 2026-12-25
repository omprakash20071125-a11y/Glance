# Glance — Architecture and Product Decision Register

This document records accepted decisions and open questions. Update it when the product owner changes a decision.

## 1. Accepted decisions

| ID | Decision | Status |
|---|---|---|
| D-001 | Glance is a desktop visual assistant. | Accepted |
| D-002 | Desktop stack is Tauri 2, React, TypeScript, and Rust. | Accepted |
| D-003 | Target platforms are macOS, Windows, and Linux. | Accepted |
| D-004 | AI processing is fully local. | Accepted |
| D-005 | Vision inference uses Ollama through its local API. | Accepted |
| D-006 | No paid APIs, API tokens, hosted AI providers, or cloud fallback. | Accepted |
| D-007 | Ollama cloud models must be excluded and rejected, even when accessible through local Ollama API. | Accepted |
| D-008 | XCap is the screen-capture library, behind a capture abstraction. | Accepted |
| D-009 | Region capture is full-monitor capture first, selection on frozen image second, crop third. | Accepted |
| D-010 | Glance hides itself before monitor/window capture and restores afterward, including on failure. | Accepted |
| D-011 | Conversation and screenshot data are temporary session memory, not permanent storage. | Accepted |
| D-012 | On screenshot replacement, extract old visible content as Markdown before discarding old image. | Accepted |
| D-013 | Screenshot-derived Markdown is internal context only, not a user-facing notes feature. | Accepted |
| D-014 | Screenshot-derived Markdown is never written to disk, logged, or exported. | Accepted |
| D-015 | Replacement extraction is cancellable. | Accepted |
| D-016 | If replacement extraction fails, keep only a screenshot-changed marker. | Accepted |
| D-017 | Explicit screenshot clear/session clear/end discards extracted context and performs no extraction. | Accepted |
| D-018 | Add a command to clear only the screenshot. | Accepted |
| D-019 | Add a command to discard a recording. | Accepted |
| D-020 | Last 10 conversation turns is the starting model-context limit. | Accepted; tune after testing |
| D-021 | Model-bound image longest side is 2048 px initially. | Accepted; tune after testing |
| D-022 | Recording maximum is 60 seconds initially. | Accepted; tune after testing |
| D-023 | Extracted screenshot Markdown is capped at 2,000 characters per entry; latest 3 retained. | Accepted; tune after testing |
| D-024 | Ollama context window is explicitly set to 8192 tokens initially. | Accepted; tune after testing |
| D-025 | Generation cancellation is a Must requirement. | Accepted |
| D-026 | Voice is explicit user-triggered recording, not always-listening. | Accepted |
| D-027 | Transcript is editable and requires explicit submission. | Accepted |
| D-028 | No automatic Ollama or Whisper model downloads. | Accepted |
| D-029 | Current export scope is code-block copying and user-triggered active-conversation Markdown export only. | Accepted |
| D-030 | Roadmap order and nine milestone structure are fixed as listed in `ROADMAP.md`. | Accepted |

## 2. Open decisions

### O-001 — Whisper model source and distribution

**Status:** Open; must be resolved before M6.

Decide:
- Which Whisper model artifact/source is supported.
- Whether the artifact can legally be redistributed.
- Whether users obtain it manually or through a documented external installation workflow.
- Expected local file location and validation.
- Supported model variants and resource expectations.

Constraint: Glance must not automatically download the model. Do not assume a URL, license, redistribution right, or model file name before the decision is made.

### O-002 — Reliable Ollama cloud-model classification

**Status:** Open technical verification; must be resolved during M4.2.

Ollama cloud models may be accessible through a local Ollama API. Glance must reject them. Verify the authoritative metadata/behavior for the selected Ollama version. If classification is uncertain, fail closed. Do not assume a name-only heuristic is sufficient without evidence.

### O-003 — Ollama API request details

**Status:** Verify during M4/M5.

Verify:
- Local endpoint behavior.
- Vision request format.
- Streaming response format.
- Exact context-window parameter and semantics.
- Cancellation behavior.
- Model metadata fields for local/cloud and vision eligibility.

### O-004 — XCap platform behavior

**Status:** Verify during M2.

Verify monitor/window APIs, window enumeration limitations, capture permissions, Linux Wayland behavior, coordinate units, multi-monitor layouts, and image formats on the selected XCap version.

### O-005 — Tauri window hide/restore and IPC streaming APIs

**Status:** Verify during M1/M2/M5.

Use the exact Tauri 2 APIs for hiding/restoring the app window, command registration, events/channels, and cancellation communication. Ensure restoration on all capture outcomes.

### O-006 — CPAL/Whisper cancellation behavior

**Status:** Verify during M6.

Determine how recording stop/discard and transcription cancellation can be implemented with the selected APIs. At minimum, discard must release buffers and must not call transcription.

### O-007 — Session clear identity semantics

**Status:** Implementation detail to settle before M3.1.

Choose whether clearing a session resets the existing session identity or creates a new identity. Either approach must invalidate all operations and prevent stale results from being committed.

### O-008 — Linux support matrix

**Status:** Validate during M2 and M6.

Record tested distributions, desktop environments, X11/Wayland behavior, and limitations. Do not promise full parity for every Linux compositor without evidence.

## 3. Starting limits

These are initial product defaults, not immutable performance claims:

| Setting | Initial value |
|---|---:|
| Conversation context | Last 10 turns |
| Model-bound image | Longest side 2048 px |
| Recording | 60 seconds maximum |
| Extracted screenshot Markdown | 2,000 characters per entry |
| Retained screenshot-context entries | Latest 3 |
| Ollama context window | 8192 tokens |

Tune only after testing and update PRD, architecture, pipeline, testing, and this decision record together.

## 4. Change-control rule

A change to an accepted decision must:
1. Be explicitly approved by the product owner.
2. Update this register.
3. Update every affected requirement, architecture boundary, pipeline, file ownership, test, and roadmap item.
4. Identify migration or compatibility implications.
5. Avoid silently expanding product scope.
