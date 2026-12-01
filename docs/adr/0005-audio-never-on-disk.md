# 0005. Audio is never written to disk; screenshots only while transcribing and switched on

- **Status:** Accepted
- **Date:** 2026-12-01 (no earlier date in the sources; screenshots agreed 2026-11-30)

## Context
Meetings are private. The sources state the rule without a longer rationale.

## Decision
Audio is never written to disk (A8); even the end-of-meeting pass keeps its blocks in memory only (A10c). Screenshots are written only while transcribing, only when the setting is Manual or Automatic (default Off), and nothing is captured while it is Off (SC1, SC2).

## Consequences
- Audio files are transcribed from the user's file, which is never moved or deleted.
- Screenshots live in `meetings/<id>/screenshots/` and beside exported Markdown.

## Alternatives considered
The sources record none.

## Sources
`AGENTS.md` (Rules); `docs/REQUIREMENTS.md` (A8, A10c, SC1, SC2).
