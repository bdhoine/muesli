# 0004. On-device transcription with whisper.cpp

- **Status:** Accepted
- **Date:** 2026-12-01 (no earlier date in the sources; the history is one commit)

## Context
Goal G1 states that no cloud or API is involved in capture, detection or transcription. The sources give no further reason.

## Decision
Capture, detection and transcription run locally; Whisper runs through whisper.cpp (Large v3 Turbo, one fixed model, GPU where available). No cloud or API is involved (goal G1).

## Consequences
- A model must be downloaded first; transcribing is impossible while none is ready (ADR 0006).
- Speed depends on the machine; see ADR 0007 for how live text copes.

## Alternatives considered
Cloud transcription is excluded by G1; the sources give no other comparison.

## Sources
`docs/REQUIREMENTS.md` (G1, A10); `AGENTS.md` (intro, Rules).
