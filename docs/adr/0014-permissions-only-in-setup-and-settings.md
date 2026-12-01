# 0014. Nothing asks for a permission outside setup and Settings

- **Status:** Accepted
- **Date:** 2026-11-30 (Screen Recording, SC14); the rule for other permissions predates it

## Context
A system prompt at a surprising moment is unwelcome. ScreenCaptureKit makes macOS ask if a capture is attempted without permission.

## Decision
Permission prompts appear only from the setup screen and Settings ("Allow…" buttons). Muesli checks the Screen Recording permission before every capture (`CGPreflightScreenCaptureAccess`) and never captures without it. Transcribing is impossible while no model is ready.

## Consequences
- Screenshot actions show disabled with a reason while the permission is missing.
- Windows needs no screen permission (`Access::NotNeeded`).

## Alternatives considered
The sources record none.

## Sources
`AGENTS.md` (Rules); `docs/REQUIREMENTS.md` (A9a, SC14, SC15).
