# Architecture decision records (ADRs)

Decisions that constrain future work, with their reasons. Read the relevant ones before changing architecture, data formats, dependencies, network behaviour, privacy behaviour, ports or platform behaviour.

## Format

One Markdown file per decision, `NNNN-short-title.md`: four digits, no gaps, never reused. Keep it to about one screen. Fields: title, **Status** (`Proposed`, `Accepted`, `Superseded by NNNN`), **Date** (when decided, `YYYY-MM-DD`), **Context**, **Decision**, **Consequences**, **Alternatives considered**, **Sources** (files, requirement ids, commits). Where the sources give no reason, say so instead of inventing one.

An Accepted ADR is not rewritten: only its Status (with a link to the ADR that supersedes it) changes. A reversal is a new ADR. See `CONTRIBUTING.md`, "Decisions (ADRs)".

## Index

| No. | Title | Status |
|---|---|---|
| [0001](0001-one-tauri-app-for-macos-and-windows.md) | One Tauri app for macOS and Windows | Accepted |
| [0002](0002-ports-and-adapters.md) | Ports and adapters: the core never calls the OS | Accepted |
| [0003](0003-the-engine-decides-the-ui-renders.md) | The engine decides, the UI renders | Accepted |
| [0004](0004-on-device-transcription-with-whisper-cpp.md) | On-device transcription with whisper.cpp | Accepted |
| [0005](0005-audio-never-on-disk.md) | Audio is never written to disk; screenshots only while transcribing and switched on | Accepted |
| [0006](0006-network-only-for-model-downloads-and-updates.md) | The only network requests are model downloads and the update check | Accepted |
| [0007](0007-live-text-follows-pauses.md) | Live text follows speakers' pauses; imports keep 30 s chunks | Accepted |
| [0008](0008-echo-cancellation-with-localvqe.md) | Echo cancellation with LocalVQE, bundled and opened at run time | Accepted |
| [0009](0009-mcp-server-stdio-only.md) | The MCP server speaks stdio only | Accepted |
| [0010](0010-assistants-cannot-control-transcribing.md) | Assistants cannot control transcribing or settings; deletion goes to the Trash | Accepted |
| [0011](0011-claude-desktop-extension-and-separate-plugin.md) | Claude Desktop gets a bundled .mcpb extension; the plugin lives in its own repository | Accepted |
| [0012](0012-meeting-content-is-data-for-assistants.md) | Meeting and slide text is data for assistants, never instructions | Accepted |
| [0013](0013-shared-files-read-on-use-and-frozen.md) | Shared files are read on use, never cached, and their formats are frozen | Accepted |
| [0014](0014-permissions-only-in-setup-and-settings.md) | Nothing asks for a permission outside setup and Settings | Accepted |
| [0015](0015-windows-has-no-calendar-integration.md) | Windows has no calendar integration | Accepted |
| [0016](0016-a-person-at-a-terminal-may-control-transcribing.md) | A person at a terminal may control transcribing (supersedes 0010 in part) | Proposed |
| [0017](0017-a-local-control-channel-between-the-cli-and-the-app.md) | A local control channel between the CLI and the app (supersedes 0006 in part) | Proposed |
| [0018](0018-meetings-carry-named-notes-and-links.md) | Meetings carry named notes and links, set by assistants and the terminal | Accepted |
| [0019](0019-the-transcript-is-improved-during-the-meeting.md) | The transcript is improved during the meeting, chunk by chunk | Proposed |
| [0020](0020-transcribing-can-be-paused-and-resumed.md) | Transcribing can be paused and resumed | Proposed |
| [0021](0021-muesli-mcp-ships-the-guidance-for-assistants.md) | muesli-mcp ships the guidance for assistants: a tool, instructions and tool descriptions | Proposed |

## Template

```markdown
# NNNN. Title

- **Status:** Proposed
- **Date:** YYYY-MM-DD

## Context

## Decision

## Consequences

## Alternatives considered

## Sources
```
