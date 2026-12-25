# Glance — Testing Strategy

## 1. Testing principles

- Test each milestone as it is implemented.
- Test screen capture and audio on target platforms during M2 and M6, not only in the release milestone.
- Prefer deterministic unit tests and mocked provider responses.
- Keep real hardware/model tests in a separate integration/manual suite.
- Verify privacy behavior as executable tests where possible.
- Test cancellation, failure, and stale-result paths, not only happy paths.

## 2. Test layers

| Layer | Tooling | Scope |
|---|---|---|
| Frontend unit/component | Vitest, React Testing Library | Components, hooks, stores, rendering |
| Rust unit | `cargo test` | Services, context limits, crop validation, state transitions |
| Rust integration | `cargo test` integration tests | Service/provider boundaries and command-facing behavior |
| IPC contract | Frontend/Rust contract tests | DTO compatibility, command inputs/results, event payloads |
| Provider tests | Mock HTTP/local adapter | Ollama health, model filtering, stream parsing, errors |
| Platform tests | Manual + automated where feasible | XCap, CPAL, permissions, packaging |
| End-to-end | Desktop test harness/manual scripts | User journeys from capture through answer/export |

## 3. Milestone-specific test requirements

### M1 — Foundation
- App starts in development mode.
- TypeScript and Rust lint/test commands run in CI.
- IPC DTO serialization/deserialization tests.
- Error mapping tests.
- Verify a command can be called from the frontend and returns a typed result.

### M2 — Capture
Test on macOS, Windows, Linux X11, and representative Linux Wayland environments as available:
- Monitor enumeration and capture.
- Window enumeration and capture where supported.
- Glance hides before capture.
- Glance restores after successful capture.
- Glance restores after capture error.
- Region flow captures a full monitor, freezes it, selects, and crops from the frozen image.
- Coordinate mapping across scaling and multi-monitor layouts.
- Invalid/empty/out-of-bounds crop rejected.
- Screenshot preview and replacement.
- Permission denial and disappearing monitor/window behavior.
Record OS version, desktop environment, display scaling, and XCap version for manual test reports.

### M3 — Session
- Create, clear, clear screenshot, and end session.
- Clear screenshot does not end the conversation.
- Clear screenshot discards screenshot-derived entries and performs no extraction.
- Clear/end invalidates active operations.
- Conversation history limit includes at most 10 turns in model context.
- Cleanup releases session-owned references.
- Incomplete-turn behavior is deterministic.

### M4 — Ollama
- Local Ollama unavailable state.
- Model list parsing.
- Local text-only model excluded from vision picker.
- Eligible local vision model appears.
- Cloud model excluded and rejected at request time.
- Uncertain model classification fails closed.
- No code path automatically downloads/pulls models.
- Context window set explicitly to 8192.
- API incompatibility produces actionable error.

### M5 — Visual Q&A
- Request includes active screenshot and bounded conversation context.
- Longest image side does not exceed 2048 px.
- At most latest 3 screenshot-context entries are included; each at most 2,000 chars.
- Last 10 turns included according to defined turn semantics.
- Streaming chunks render in order.
- Markdown is rendered without arbitrary HTML execution.
- Cancel generation stops UI updates and prevents late commit.
- Stale operation/session chunks ignored.
- Follow-up uses current screenshot.
- Replacement extracts old screenshot before discarding it.
- Replacement extraction is cancellable.
- Extraction failure produces marker only.
- Explicit clear produces no extraction and discards extracted context.
- Screenshot-derived context never reaches disk, logs, or export.

### M6 — Voice
Before M6 starts, settle Whisper model source/distribution.
- Recording starts only after explicit user action.
- No audio captured before start.
- 60-second maximum enforced.
- Stop finalizes recording.
- Discard releases buffer and does not invoke transcription.
- Audio conversion produces expected Whisper input format.
- Transcription is local.
- Transcript is editable.
- Transcript is not submitted until explicit user action.
- Microphone permission denied/device unavailable cases.
- Test on target platforms while implementing, not only in M9.

### M7 — Experience
- Explanation styles change response instructions without changing core data flow.
- Settings persist only approved non-sensitive preferences.
- Setup guidance covers Ollama and Whisper prerequisites.
- Keyboard navigation and focus behavior.
- Accessible labels and recording/capture state announcements.
- Responsive layout and error/empty/loading states.

### M8 — Export and privacy
- Copy code block copies exact code content.
- Markdown export includes visible conversation messages.
- Export excludes screenshots, audio, extracted screenshot Markdown, markers, prompts, and internal metadata.
- Export occurs only after user action.
- Privacy/logging audit.
- Session cleanup tests.
- Local-only model enforcement re-tested.

### M9 — Release
- Full regression on supported target-platform configurations.
- Clean install and first-run setup.
- Package/install/uninstall smoke tests.
- Permission prompts and recovery.
- Release documentation and known limitations.
- No release-blocking Must requirement remains open.

## 4. Test data and mocks

Use synthetic screenshots that contain no personal data. Use mock Ollama responses for most automated tests. Use a local test model only for explicit integration checks. Use synthetic audio for deterministic transcription tests where supported.

Do not commit real screenshots, user recordings, transcripts, or private model prompts to the repository.

## 5. Platform test matrix

| Platform | Capture | Audio | Ollama | Packaging |
|---|---|---|---|---|
| macOS | M2 and regression | M6 and regression | M4/M5 | M9 |
| Windows | M2 and regression | M6 and regression | M4/M5 | M9 |
| Linux X11 | M2 and regression | M6 and regression | M4/M5 | M9 |
| Linux Wayland | M2 capability assessment and regression | M6 and regression | M4/M5 | M9 |

A platform/environment may be marked partially supported only with a documented limitation and an explicit product-owner decision. Do not imply full Linux Wayland parity without evidence.

## 6. Definition of test completion

A subpart is not done merely because it compiles. Its listed tests must pass, manual platform checks must be recorded where required, and the milestone exit checklist in `ROADMAP.md` must pass before the next milestone begins.
