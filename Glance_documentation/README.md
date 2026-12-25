# Glance

Glance is a cross-platform desktop visual assistant. A user captures a monitor, application window, or region, asks a question using text or an explicitly recorded voice message, and receives an answer from a vision-language model running locally through Ollama.

Glance is built with **Tauri 2, React, TypeScript, and Rust**. It targets macOS, Windows, and Linux.

## Product principles

- **Fully local AI:** all AI inference runs on the user's machine. Glance does not use paid APIs, API tokens, or hosted AI providers.
- **Local Ollama only:** Glance communicates with the local Ollama API and must exclude and reject Ollama cloud models.
- **User control:** capture and recording are explicit actions. There is no always-listening microphone.
- **Ephemeral session data:** screenshots, audio buffers, messages, and screenshot-derived context are held temporarily in memory. Glance does not create a permanent conversation or screenshot history.
- **No automatic model downloads:** Glance does not automatically download Ollama models or Whisper model files.
- **Cross-platform by design:** native behavior is behind Rust abstractions; capture uses XCap.

## Documentation map

| Document | Purpose |
|---|---|
| [PRD](PRD.md) | Product scope, requirements, user flows, and acceptance criteria |
| [Roadmap](ROADMAP.md) | Nine implementation milestones, each with three independently verifiable subparts |
| [Architecture](ARCHITECTURE.md) | System boundaries, components, commands, state, and data flow |
| [Pipelines](PIPELINES.md) | Detailed screenshot, voice, Q&A, replacement-memory, session, and export flows |
| [File structure](FILE_STRUCTURE.md) | Planned repository tree and responsibility of every planned file |
| [Technology stack](TECH_STACK.md) | Approved technologies, roles, constraints, and items to verify |
| [Privacy and security](PRIVACY_SECURITY.md) | Local-only requirements, data lifecycle, threat boundaries, and privacy tests |
| [Testing](TESTING.md) | Unit, integration, platform, and end-to-end verification |
| [Development](DEVELOPMENT.md) | Local setup, implementation workflow, and platform validation |
| [Coding-agent guide](CODING_AGENT_GUIDE.md) | Rules for agents implementing Glance |
| [Decision record](DECISIONS.md) | Accepted decisions, constraints, and open questions |

## Source of truth

When documents conflict, use this precedence:

1. The latest explicitly approved product-owner decision.
2. `PRD.md` for product behavior and requirements.
3. `DECISIONS.md` for the rationale and status of decisions.
4. `ARCHITECTURE.md`, `PIPELINES.md`, and `FILE_STRUCTURE.md` for technical ownership and flow.
5. `ROADMAP.md` for implementation order.

Update all affected documents when an approved decision changes. Do not silently reinterpret a requirement.

## Current implementation status

These documents define the planned product and architecture. They do not claim that the application has already been implemented or that any particular library API has been validated. API details and platform behavior marked **verify during implementation** must be checked against the exact dependency versions selected for the project.

## Scope boundaries

The current scope includes:
- Monitor, window, and region screenshot capture.
- Screenshot preview and replacement.
- Visual question answering and follow-up questions.
- Explicit push-to-talk-style recording, local transcription, editable transcript, and explicit submission.
- Explanation styles.
- Temporary session management.
- Copying code snippets from assistant code blocks.
- User-triggered export of the active conversation as Markdown.

The current scope does not include:
- Cloud AI providers, paid inference APIs, API-token configuration, or Ollama cloud models.
- User accounts, a remote backend, a database, or permanent conversation/screenshot storage.
- Always-on listening or automatic voice submission.
- Automatic downloads of AI models.
- PDF, CSV, generated notes, summaries-as-files, or other export formats.
- A user-facing screenshot-to-notes feature. Screenshot-derived Markdown is internal, temporary context only.
