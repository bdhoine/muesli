# 0010. Assistants cannot control transcribing or settings; deletion goes to the Trash

- **Status:** Accepted
- **Date:** 2026-12-01 (no earlier date in the sources)

## Context
Meeting content comes from people the user does not control (ADR 0012), and assistants are third-party software.

## Decision
No MCP tool can start or stop transcribing or change settings (non-goal, S3). Management tools (rename, attendees, speaker, delete) change only finished meetings (`update_vocabulary` changes only `vocabulary.json`); a meeting still recording cannot be changed. Delete moves files to the Trash (Recycle Bin on Windows) and nothing else; when that fails, nothing is deleted. Management calls are appended to `audit.log`. The server refuses calls unless access is switched on (off by default).

## Consequences
- Adding a tool that starts or stops transcribing, or edits settings, needs a superseding ADR.
- Tool changes also need the plugin's skill and README updated.

## Alternatives considered
The sources record none.

## Sources
`docs/REQUIREMENTS.md` (non-goals, M3, M8, S3); `AGENTS.md`.
