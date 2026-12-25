# Glance — Development Guide

## 1. Development philosophy

Build Glance one independently verifiable subpart at a time, following `ROADMAP.md`. Do not scaffold the entire planned tree with empty files. Create modules when their milestone begins and keep each module responsible for one clear concern.

## 2. Prerequisites

Install the toolchains required by Tauri 2 and the current target OS:
- Node.js and the package manager selected for the repository.
- Rust stable toolchain and Cargo.
- Tauri platform prerequisites for macOS, Windows, or Linux.
- Xcode command-line tools on macOS where required.
- Visual Studio C++ build tools on Windows where required.
- Required system development libraries on Linux.

Exact prerequisites vary by Tauri version and OS. Follow the official Tauri documentation for the chosen version and record verified commands in this file during M1.

For AI integration testing:
- Install Ollama separately.
- Install a suitable local vision model manually.
- Do not rely on Glance downloading a model.
- Whisper setup is pending the model-source decision and must be documented before M6.

## 3. Repository setup

The exact commands depend on the package manager and scaffold selected in M1. The repository README must contain the verified commands for:
- Installing frontend dependencies.
- Running the desktop app in development.
- Running frontend lint/type checks/tests.
- Running Rust formatting/lint/tests.
- Building the desktop application.

Do not publish placeholder commands as if they were tested.

## 4. Implementation workflow

For every roadmap subpart:

1. Read the relevant PRD requirements and architecture boundaries.
2. Inspect existing code before editing.
3. Confirm the exact APIs for selected dependency versions.
4. Implement only the current subpart.
5. Add tests for success, failure, boundary, and cancellation cases where relevant.
6. Run focused tests.
7. Run the full relevant test suite.
8. Test on target OS configurations when the subpart touches native capture/audio behavior.
9. Update affected documentation and decision records.
10. Report changed files, tests run, platform coverage, and known limitations.

## 5. Branch and review guidance

Use small branches or pull requests aligned with roadmap subparts. A review should be able to answer:
- Which requirement does this change satisfy?
- Which files own the behavior?
- What tests prove it?
- Does it preserve local-only AI?
- Does it preserve ephemeral-data rules?
- Does it introduce any unapproved feature or dependency?

## 6. Local runtime setup

### Ollama
- Glance expects a local Ollama runtime.
- The user installs Ollama and models through their own chosen workflow.
- Glance checks reachability and discovers installed models.
- Only local eligible vision models are selectable.
- Cloud models are rejected.
- Glance never automatically downloads/pulls a model.
- The initial context window is explicitly set to 8192 tokens.

### Whisper
The model source/distribution is not yet decided. Before M6, decide:
- Where the model comes from.
- License and redistribution terms.
- Whether the user obtains it manually or through a documented external installation step.
- Where the local file is expected.
- How Glance validates availability.
No automatic downloads.

## 7. Platform testing during development

Do not defer all platform testing to M9.

- M2: test capture on macOS, Windows, Linux X11, and available Wayland environments while implementing monitor/window/region capture.
- M6: test microphone capture and audio processing on target platforms while implementing voice.
- Later milestones: rerun relevant platform smoke tests after changes to native integration.

Record:
- OS version.
- Desktop environment/compositor for Linux.
- X11 or Wayland.
- Display scaling and monitor arrangement.
- Audio input device and sample rate where relevant.
- Dependency versions.
- Steps and result.
- Known limitation or workaround.

## 8. Privacy during development

Use synthetic screenshots and audio in tests. Do not commit real user screenshots, transcripts, recordings, or prompts. Do not add debug logging of content. Inspect temporary-file behavior and crash diagnostics.

## 9. Definition of done

A task is complete only when:
- Its roadmap subpart's done-when criteria pass.
- Tests are added and passing.
- Relevant platform checks are recorded.
- No unapproved stack or feature change is introduced.
- Documentation is updated.
- Known limitations are stated honestly.
