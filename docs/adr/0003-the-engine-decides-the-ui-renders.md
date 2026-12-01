# 0003. The engine decides, the UI renders

- **Status:** Accepted
- **Date:** 2026-11-19

## Context
Behaviour had to be identical on both platforms and checkable by tests, not buried in windows or scripts.

## Decision
`crates/engine` holds the behaviour: detection prompts, transcribing, the end-of-call question and its 5-minute timeout, imports, the main window, Settings and setup. Each window asks for its view state (`Engine::view`) and sends `Intent`s; the tray menu is `Engine::menu`. The UI decides nothing a test should check, and platform words come from the view. `apps/desktop` stays thin (adapters and wiring). `Host` is what the shell does for the engine.

## Consequences
- Behaviour changes go in `crates/core` or `crates/engine` with tests against the fakes.
- The simulator (`apps/sim`) can run the real engine and real pages in a browser.

## Alternatives considered
The sources record none.

## Sources
`AGENTS.md` (Rules; "The engine decides"); `docs/REQUIREMENTS.md` (U6); `CONTRIBUTING.md` ("Architecture").
