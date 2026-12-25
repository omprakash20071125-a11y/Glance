# Glance — Implementation Roadmap

The roadmap has nine milestones in the approved order. **Every milestone has exactly three subparts.** Each subpart is intended to be small enough to implement and verify independently.

A milestone must end with a working application state. Do not begin the next milestone until its exit checklist passes.

## Global implementation rules

- Keep all AI local through Ollama; reject cloud models.
- Do not automatically download models.
- Use the approved stack in `TECH_STACK.md`.
- Keep IPC commands thin; put workflow logic in services.
- Build and test on target platforms as each native capability is introduced.
- Exact third-party APIs must be verified against selected versions; do not invent signatures.
- Starting limits: 10 conversation turns, image longest side 2048 px, recording 60 seconds, extracted text 2,000 characters each/latest 3, Ollama context window 8192 tokens.
- Generation cancellation is Must.
- Resolve Whisper model source/distribution before M6.

---

## M1 — Foundation

### M1.1 App scaffold

- **Goal:** Create a runnable Tauri 2 desktop shell with the approved React, TypeScript, Vite, and Rust stack.
- **Tasks:** Initialize the project; configure frontend/backend development commands; create the minimal application window; add root frontend and Rust entry points; confirm macOS, Windows, and Linux build targets are understood.
- **Files touched:** `package.json`, lockfile, `vite.config.ts`, `tsconfig.json`, `src/main.tsx`, `src/App.tsx`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`, `src-tauri/src/main.rs`, `src-tauri/src/lib.rs`.
- **Dependencies:** Approved stack; Rust toolchain; Node package manager; Tauri prerequisites for the development OS.
- **Tests:** Frontend build; TypeScript check; Rust compile; launch desktop app on the development OS.
- **Done when:** A minimal Glance window launches locally and frontend/backend build commands are repeatable.

### M1.2 Lint, tests and CI

- **Goal:** Establish automated quality checks before feature work.
- **Tasks:** Add formatting/lint scripts; configure Vitest and React Testing Library; add a basic frontend test; add Rust test baseline; create GitHub Actions checks for frontend and Rust.
- **Files touched:** `package.json`, lint/test configuration, `src-tauri/Cargo.toml`, `.github/workflows/test.yml`, minimal frontend/Rust test files.
- **Dependencies:** M1.1.
- **Tests:** Run all checks locally; verify CI on a pull request.
- **Done when:** A clean checkout can run documented lint, type-check, frontend tests, and Rust tests; CI runs the same checks.

### M1.3 IPC types and error handling

- **Goal:** Establish a safe, typed frontend-to-Rust communication pattern.
- **Tasks:** Define shared command DTO conventions; add one harmless example command; add typed frontend wrapper; define Rust application error categories and safe frontend mapping; document command registration conventions.
- **Files touched:** `src/services/` initial IPC wrapper, `src/types/`, `src-tauri/src/commands/mod.rs`, example command module, `src-tauri/src/errors/`, `src-tauri/src/state/`, `src-tauri/src/lib.rs`.
- **Dependencies:** M1.1 and M1.2.
- **Tests:** IPC serialization/deserialization; successful command call; error mapping; unknown/invalid input behavior.
- **Done when:** Frontend can call a Rust command through one typed wrapper and receive a typed success or safe error.

**M1 exit checklist — working foundation**
- [ ] Desktop app launches.
- [ ] Frontend and Rust builds pass.
- [ ] Lint/type checks/tests pass locally and in CI.
- [ ] One typed IPC round trip works.
- [ ] Error mapping is consistent.
- [ ] No feature-specific business logic has been placed in the command bootstrap.

---

## M2 — Capture

### M2.1 Monitor capture with preview and window hiding

- **Goal:** Capture a full monitor and preview it while reliably hiding/restoring Glance.
- **Tasks:** Add the capture backend abstraction; implement XCap adapter for monitor listing/capture; hide Glance before capture; restore it after success and failure; prepare the image; show screenshot preview; enforce the 2048-pixel longest-side limit for model-bound images.
- **Files touched:** `src-tauri/src/capture/`, `src-tauri/src/services/capture_service.rs`, `src-tauri/src/services/image_service.rs`, `src-tauri/src/commands/capture.rs`, `src/components/capture/`, `src/services/capture.ts`, `src/stores/captureStore.ts`, `src/types/capture.ts`.
- **Dependencies:** M1; XCap and Tauri window APIs verified for the current target OS.
- **Tests:** Monitor listing/capture; image dimensions; hide/restore on success; hide/restore on capture error; permission failure; preview. Test on macOS, Windows, Linux X11 and available Wayland target environments during this subpart.
- **Done when:** User can select a monitor, capture it, and see a preview; Glance always restores after the capture attempt on tested configurations.

### M2.2 Window capture

- **Goal:** Capture a selected application window.
- **Tasks:** Implement window listing and selection; capture the chosen window; handle stale/disappearing windows; hide and restore Glance around capture; document unsupported window cases.
- **Files touched:** `src-tauri/src/capture/window.rs`, `src-tauri/src/capture/xcap_backend.rs`, `src-tauri/src/services/capture_service.rs`, `src-tauri/src/commands/capture.rs`, `src/components/capture/WindowSelector.tsx`, `src/services/capture.ts`, capture types/tests.
- **Dependencies:** M2.1.
- **Tests:** Window enumeration; selected-window capture; window disappears before capture; permission/platform limitations; Glance restoration on success/failure. Test on target platforms now.
- **Done when:** User can select and capture a supported window, with failures reported clearly and Glance restored.

### M2.3 Region capture

- **Goal:** Let the user select a region on a frozen full-monitor image and crop it.
- **Tasks:** Capture the whole monitor first; display that frozen image in a selection overlay; map UI coordinates to source pixels; crop the frozen image; validate bounds; preview the crop.
- **Files touched:** `src-tauri/src/capture/region.rs`, `src-tauri/src/capture/models.rs`, `src-tauri/src/services/image_service.rs`, `src-tauri/src/commands/capture.rs`, `src/components/capture/RegionSelector.tsx`, `src/components/capture/ScreenshotPreview.tsx`, capture types/tests.
- **Dependencies:** M2.1; M2.2 only if shared selection UI is reused.
- **Tests:** Crop from frozen image; scale-factor mapping; multi-monitor coordinate cases; invalid/empty/out-of-bounds rectangle; cancel selection; source image remains unchanged. Test on target platforms now.
- **Done when:** Region selection always crops the original frozen full-monitor image, not a new live capture.

**M2 exit checklist — working capture app**
- [ ] Monitor capture and preview work.
- [ ] Window capture works on documented supported configurations.
- [ ] Region capture follows full-monitor → frozen selection → crop order.
- [ ] Glance restores after capture success and failure.
- [ ] Image preparation enforces the starting 2048-pixel longest-side limit for model input.
- [ ] macOS, Windows, Linux X11, and available Wayland test results/limitations are recorded.
- [ ] Capture permission and failure states are understandable.

---

## M3 — Session

### M3.1 Session model and create/clear/end

- **Goal:** Introduce the in-memory session lifecycle.
- **Tasks:** Define session/message models; implement manager; add create, clear, and end operations; define session identity invalidation; connect basic frontend session state.
- **Files touched:** `src-tauri/src/session/`, `src-tauri/src/services/session_service.rs`, `src-tauri/src/commands/session.rs`, `src-tauri/src/state/app_state.rs`, `src/services/session.ts`, `src/hooks/useSession.ts`, `src/stores/conversationStore.ts`, session types/tests.
- **Dependencies:** M1; M2 capture result type may be referenced but screenshot ownership is completed in M3.2.
- **Tests:** Create; clear; end; unknown session; stale operation invalidation; session identity behavior.
- **Done when:** A working app can create, clear, and end an in-memory session without persistent conversation storage.

### M3.2 Screenshot storage and clearing

- **Goal:** Store the active screenshot in session memory and allow clearing only the screenshot.
- **Tasks:** Attach captured screenshot to active session; add `clear_screenshot`; ensure it clears screenshot-derived context slots without running extraction; preserve conversation messages; release preview state.
- **Files touched:** `src-tauri/src/session/models.rs`, `src-tauri/src/session/manager.rs`, `src-tauri/src/services/session_service.rs`, `src-tauri/src/commands/session.rs`, `src/services/session.ts`, `src/hooks/useSession.ts`, `src/stores/captureStore.ts`, screenshot/session tests.
- **Dependencies:** M2; M3.1.
- **Tests:** Screenshot stored in session; clear screenshot preserves messages/session; clear screenshot discards screenshot-context entries; clear screenshot invokes no extraction; end session clears screenshot.
- **Done when:** User can clear only the screenshot while keeping the conversation session active.

### M3.3 History limits and cleanup

- **Goal:** Enforce bounded session context and deterministic cleanup.
- **Tasks:** Implement last-10-turn selection; define incomplete-turn behavior; add cleanup service; invalidate in-flight operation IDs on clear/end; release screenshot/message/context/audio references owned by Glance.
- **Files touched:** `src-tauri/src/session/`, `src-tauri/src/services/context_service.rs`, `src-tauri/src/services/cleanup_service.rs`, `src-tauri/src/services/session_service.rs`, session/context tests.
- **Dependencies:** M3.1 and M3.2.
- **Tests:** 10-turn boundary; 11th-turn trimming; incomplete turn; clear/end cleanup; stale operation ignored; no persistence.
- **Done when:** Session context selection is bounded to the last 10 turns and clear/end invalidates and releases session-owned temporary data.

**M3 exit checklist — working session app**
- [ ] Create, clear, and end session work.
- [ ] Clear screenshot works independently of session lifecycle.
- [ ] Clearing screenshot does not run extraction.
- [ ] Last-10-turn context selection is tested.
- [ ] Session clear/end invalidates stale work and releases temporary references.
- [ ] No conversation/screenshot database or persistence has been introduced.

---

## M4 — Ollama

### M4.1 Health check

- **Goal:** Detect whether the local Ollama service is available.
- **Tasks:** Add Reqwest client boundary; implement local health check; define timeout/error states; expose status to setup UI.
- **Files touched:** `src-tauri/src/providers/ollama/`, `src-tauri/src/services/model_service.rs`, `src-tauri/src/commands/ollama.rs`, `src-tauri/src/errors/`, frontend model/setup components and service wrapper.
- **Dependencies:** M1; local Ollama installation for integration tests.
- **Tests:** Service available; unavailable; timeout; malformed response; non-loopback configuration rejected unless explicitly approved by a future decision.
- **Done when:** Glance clearly reports local Ollama availability without sending user content.

### M4.2 Local model discovery and vision check

- **Goal:** Discover installed local models and safely reject cloud or non-vision models.
- **Tasks:** Parse local model inventory; determine vision capability; determine local-vs-cloud eligibility; fail closed when classification is uncertain; validate eligibility again at request time; ensure no pull/download code exists.
- **Files touched:** `src-tauri/src/providers/ollama/models.rs`, `src-tauri/src/providers/ollama/client.rs`, `src-tauri/src/services/model_service.rs`, `src-tauri/src/commands/ollama.rs`, model DTOs and tests.
- **Dependencies:** M4.1.
- **Tests:** Local vision model accepted; local text-only model excluded; cloud model rejected; uncertain classification rejected; stale selection revalidated; no automatic download.
- **Done when:** Only verified local vision models are eligible. The exact cloud-classification mechanism is documented and tested against the chosen Ollama version.

### M4.3 Model picker

- **Goal:** Let the user choose among eligible local vision models.
- **Tasks:** Add model picker UI; show unavailable/setup state; persist selected model identifier as a preference; handle removed model; revalidate on use.
- **Files touched:** `src/components/settings/ModelSettings.tsx`, settings UI, `src/services/settings.ts`, `src/stores/settingsStore.ts`, `src-tauri/src/config/settings.rs`, `src-tauri/src/commands/settings.rs`, Ollama command/service files.
- **Dependencies:** M4.1 and M4.2.
- **Tests:** Model selection; removed model; cloud model cannot be selected; no eligible model; settings reload; no auto-download.
- **Done when:** User can select an eligible local vision model and Glance gives clear setup guidance when none is available.

**M4 exit checklist — working local model setup**
- [ ] Local Ollama health check works.
- [ ] Local model discovery works.
- [ ] Vision capability is checked.
- [ ] Cloud models are excluded and rejected; uncertain classification fails closed.
- [ ] Model picker only shows eligible local models.
- [ ] No paid API, API token, cloud fallback, or automatic model download exists.
- [ ] Initial Ollama context window setting is documented for M5.

---

## M5 — Visual Q&A

### M5.1 Context building, streaming and safe Markdown display

- **Goal:** Send bounded visual context to the local model and display streamed answers safely.
- **Tasks:** Build context from active screenshot, last 10 turns, and eligible screenshot-context entries; resize model-bound image to longest side <=2048 px; explicitly set Ollama context window to 8192; implement request/stream adapter; render safe Markdown and code blocks.
- **Files touched:** `src-tauri/src/services/context_service.rs`, `src-tauri/src/services/conversation_service.rs`, `src-tauri/src/providers/ollama/requests.rs`, `client.rs`, `streaming.rs`, `src-tauri/src/commands/conversation.rs`, frontend conversation service/store/components.
- **Dependencies:** M3 and M4.
- **Tests:** Context boundaries; image dimensions; context parameter; streaming order; provider error; safe Markdown; no raw HTML execution.
- **Done when:** A text question with a screenshot produces a streamed answer from the selected local vision model.

### M5.2 Cancel and stale-response protection

- **Goal:** Make generation cancellation reliable and prevent stale output from changing current UI/session state.
- **Tasks:** Assign operation IDs; implement cancellation signal; expose `cancel_generation`; stop forwarding chunks; invalidate on new request/session clear/end; ensure late provider results are ignored.
- **Files touched:** `src-tauri/src/services/conversation_service.rs`, `src-tauri/src/providers/ollama/streaming.rs`, `src-tauri/src/commands/conversation.rs`, `src-tauri/src/state/`, frontend `useConversation.ts`, conversation service/store, cancellation tests.
- **Dependencies:** M5.1.
- **Tests:** Cancel during stream; cancel before first chunk; late chunk after cancel; session ends during generation; new request supersedes old; provider cancellation limitations.
- **Done when:** User can cancel generation and no stale response can be committed or displayed as the current answer.

### M5.3 Follow-ups and replaced-screenshot memory

- **Goal:** Support follow-ups and preserve temporary visual context when replacing screenshots.
- **Tasks:** Reuse active screenshot for follow-ups; implement screenshot replacement extraction through local vision model; store extracted Markdown in session memory; cap each at 2,000 chars and retain latest 3; use marker only on extraction failure/cancellation; make extraction cancellable; ensure explicit clear/session clear/end discards context without extraction.
- **Files touched:** `src-tauri/src/services/screenshot_memory_service.rs`, `context_service.rs`, `conversation_service.rs`, `session/models.rs`, `session/manager.rs`, `commands/conversation.rs`, `commands/session.rs`, capture/session frontend UI/services/stores.
- **Dependencies:** M5.1 and M5.2; M3 screenshot clearing semantics.
- **Tests:** Follow-up with same screenshot; replacement extracts old screenshot before discard; 2,000-character cap; latest-three retention; failure marker only; cancellation; stale replacement result; explicit clear performs no extraction; extracted text absent from disk/log/export.
- **Done when:** Follow-ups use the active screenshot, replacement preserves only bounded temporary context, and all cancellation/clear/failure semantics pass.

**M5 exit checklist — working visual assistant**
- [ ] Local visual Q&A works with a selected local vision model.
- [ ] Context uses last 10 turns and bounded screenshot context.
- [ ] Model-bound image longest side is <=2048 px.
- [ ] Ollama context window is explicitly 8192 initially.
- [ ] Streaming and safe Markdown rendering work.
- [ ] Generation cancellation is reliable.
- [ ] Stale responses cannot overwrite current state.
- [ ] Follow-ups work.
- [ ] Screenshot replacement extraction, limits, cancellation, failure marker, and clear semantics work.
- [ ] Extracted screenshot text never reaches disk, logs, or export.

---

## M6 — Voice

### M6.1 Recording and discard

- **Goal:** Capture microphone audio only after explicit user action and support discard.
- **Tasks:** Resolve and record the Whisper model source decision before beginning this milestone; implement CPAL capture; enforce 60-second maximum; stop recording; implement `discard_recording`; release temporary buffers.
- **Files touched:** `src-tauri/src/audio/`, `src-tauri/src/services/audio_service.rs`, `src-tauri/src/commands/audio.rs`, frontend voice components/hooks/services/stores, audio settings.
- **Dependencies:** M1; Whisper source decision resolved before M6; platform microphone permission setup.
- **Tests:** Explicit start; no background capture; stop; 60-second limit; discard releases buffer and does not transcribe; permission/device failure. Test macOS, Windows, Linux X11/Wayland as available during this subpart.
- **Done when:** User can record, stop, and discard a recording up to 60 seconds on documented supported target configurations.

### M6.2 Whisper transcription

- **Goal:** Transcribe the stopped recording locally.
- **Tasks:** Integrate selected whisper-rs/whisper.cpp implementation; load a user-provided/installed model according to the resolved source decision; prepare audio format; transcribe locally; report missing model without downloading it.
- **Files touched:** `src-tauri/src/providers/whisper/`, `src-tauri/src/services/transcription_service.rs`, `src-tauri/src/audio/processor.rs`, `src-tauri/src/commands/audio.rs`, setup guidance and tests.
- **Dependencies:** M6.1; approved Whisper model source, license, and installation approach.
- **Tests:** Valid audio; silence; unsupported format; missing model; transcription error; local-only behavior; cancellation where supported.
- **Done when:** A recording is transcribed locally using the approved model source, with no automatic download.

### M6.3 Editable transcript and explicit submit

- **Goal:** Let users review and edit transcription before it becomes a question.
- **Tasks:** Return transcript to UI; implement editor; provide explicit submit and discard; route submitted text through the existing conversation pipeline; prevent automatic submission.
- **Files touched:** `src/components/voice/TranscriptEditor.tsx`, voice controls, `src/hooks/useVoice.ts`, `src/services/audio.ts`, `src/services/conversation.ts`, voice/conversation stores and tests.
- **Dependencies:** M6.1 and M6.2; M5 conversation submission.
- **Tests:** Transcript editable; no auto-submit; explicit submit sends edited text; discard prevents submission; session clear removes transcript.
- **Done when:** Voice input follows record → stop → transcribe → edit → explicit submit.

**M6 exit checklist — working voice input**
- [ ] Whisper source/license/distribution decision is recorded.
- [ ] Recording is explicit and capped at 60 seconds.
- [ ] Stop and discard are distinct.
- [ ] Discard does not transcribe or submit.
- [ ] Transcription runs locally with no automatic download.
- [ ] Transcript is editable.
- [ ] Submission requires explicit user action.
- [ ] Audio behavior is tested on target platforms and limitations recorded.

---

## M7 — Experience

### M7.1 Explanation styles

- **Goal:** Let the user choose how an answer is explained.
- **Tasks:** Define supported explanation styles; expose selector; map selection to controlled prompt instructions; preserve the same local-only pipeline and safety boundaries.
- **Files touched:** conversation settings/types, `context_service.rs` or prompt-construction module, settings UI/store, tests.
- **Dependencies:** M5.
- **Tests:** Each style changes instruction configuration; style persists as an allowed preference; no change to provider/locality behavior.
- **Done when:** User can select the supported explanation style and observe the corresponding answer format.

### M7.2 Settings and setup guidance

- **Goal:** Make local prerequisites and user preferences understandable.
- **Tasks:** Add Ollama status/model setup guidance; add Whisper setup guidance based on the approved source; expose approved audio/general preferences; explain missing permissions/models; never auto-download.
- **Files touched:** settings components, settings store/types/services, Rust settings/model services, setup copy and tests.
- **Dependencies:** M4 and M6.
- **Tests:** Missing Ollama; no local vision model; missing Whisper model; settings persistence; no hidden download behavior.
- **Done when:** Users can understand and resolve supported setup problems without cloud services or automatic downloads.

### M7.3 Accessibility and UI polish

- **Goal:** Make core workflows coherent, accessible, and polished.
- **Tasks:** Keyboard navigation; focus management; accessible labels/live status; capture/recording/generation states; empty/loading/error states; responsive layout and restrained transitions.
- **Files touched:** affected `src/components/`, `src/styles/`, common UI components, accessibility tests.
- **Dependencies:** M2, M5, M6, M7.1, M7.2.
- **Tests:** Keyboard-only flows; accessible names; focus after dialogs; status announcements; contrast and layout checks.
- **Done when:** Main capture, ask, voice, cancel, clear, and export flows are usable with keyboard and assistive technology checks.

**M7 exit checklist — working polished experience**
- [ ] Explanation styles work.
- [ ] Setup guidance covers local Ollama and approved Whisper setup.
- [ ] No automatic model download has been added.
- [ ] Settings persist only allowed preferences.
- [ ] Core flows have accessible labels, focus, keyboard support, and clear state.
- [ ] Loading, error, empty, and cancellation states are understandable.

---

## M8 — Export and privacy

### M8.1 Code copy

- **Goal:** Copy code from an assistant response code block.
- **Tasks:** Add copy action to code block; use approved clipboard integration; provide success/failure feedback.
- **Files touched:** `src/components/chat/CodeBlock.tsx`, clipboard integration/configuration, frontend tests.
- **Dependencies:** M5 safe Markdown/code-block rendering.
- **Tests:** Exact code copied; multiline and empty code; clipboard failure; no surrounding prose copied.
- **Done when:** User can copy a selected assistant code block without copying unrelated message content.

### M8.2 Markdown export

- **Goal:** Export the active conversation as a user-selected `.md` file.
- **Tasks:** Define export DTO containing only visible conversation messages; generate Markdown; open save dialog; write chosen file; exclude screenshots, audio, extracted context, markers, prompts, and internal metadata.
- **Files touched:** `src-tauri/src/services/export_service.rs`, `src-tauri/src/commands/export.rs`, `src/services/export.ts`, export UI/action, tests.
- **Dependencies:** M3 session model; M5 message rendering.
- **Tests:** Content correctness; code blocks; empty conversation; save cancellation; excluded fields; no automatic export.
- **Done when:** Explicit export creates a Markdown file containing only allowed conversation messages.

### M8.3 Privacy and security checks

- **Goal:** Verify the local-only and ephemeral-data promises across the app.
- **Tasks:** Audit network destinations; inspect logging; test no persistence of screenshots/audio/messages/extracted text; audit model cloud rejection; audit cancellation and cleanup; review dependency/model licenses.
- **Files touched:** privacy/security docs, logging/error code, provider/model validation, cleanup/export tests, CI checks where practical.
- **Dependencies:** M4–M8.2.
- **Tests:** Privacy test suite; network/provider review; disk/log/export inspection; cloud-model rejection regression.
- **Done when:** No known path violates the documented local-only, no-cloud-model, no-content-logging, or ephemeral-data requirements.

**M8 exit checklist — working export/privacy app**
- [ ] Code copy works.
- [ ] Markdown export works only on user action.
- [ ] Export excludes screenshots, audio, extracted screenshot context, markers, prompts, and internal metadata.
- [ ] Privacy and security checks pass.
- [ ] No cloud inference or content logging path exists.
- [ ] Session cleanup and cancellation regression tests pass.

---

## M9 — Release

### M9.1 Cross-platform testing

- **Goal:** Run a release-candidate regression on all supported target configurations.
- **Tasks:** Test complete journeys; verify capture/audio permissions; verify X11/Wayland limitations; test local Ollama and Whisper setup; record OS versions and known limitations.
- **Files touched:** test suites, platform test matrix, `TESTING.md`, known-limitations documentation.
- **Dependencies:** M2–M8.
- **Tests:** Full regression and documented manual test matrix.
- **Done when:** Every target platform has a recorded pass/limitation status and no unexplained release-blocking failure.

### M9.2 Packaging

- **Goal:** Produce installable desktop builds for supported platforms.
- **Tasks:** Configure Tauri bundles; icons and metadata; platform signing/notarization where required; clean install/uninstall smoke tests; verify app permissions and local runtime prerequisites.
- **Files touched:** `tauri.conf.json`, capabilities, icons, `.github/workflows/build.yml`, release configuration/docs.
- **Dependencies:** M9.1; platform signing credentials and build environments as applicable.
- **Tests:** Build artifacts; install/launch/uninstall; permissions; upgrade smoke test if supported.
- **Done when:** Reproducible release artifacts are produced for the supported target platforms and installation instructions are verified.

### M9.3 Release documentation

- **Goal:** Publish accurate user/developer documentation for the release.
- **Tasks:** Finalize README; installation and local model setup instructions; platform limitations; privacy explanation; troubleshooting; release notes; verify that no automatic download or cloud inference is implied.
- **Files touched:** `README.md`, `docs/`, `PRD.md`, `TECH_STACK.md`, `PRIVACY_SECURITY.md`, release notes.
- **Dependencies:** M9.1 and M9.2.
- **Tests:** Follow setup instructions on clean environments; check links and commands; review feature claims against tested behavior.
- **Done when:** A new user can install Glance, configure local models manually, understand privacy behavior, and use the documented workflows.

**M9 exit checklist — release-ready app**
- [ ] Cross-platform regression is complete and results are recorded.
- [ ] Capture and audio support/limitations are accurately documented.
- [ ] Installers/build artifacts are verified.
- [ ] Local Ollama/Whisper setup is documented.
- [ ] Privacy and no-cloud-model claims match implementation.
- [ ] Release notes and troubleshooting are complete.
- [ ] No Must requirement remains unresolved.
