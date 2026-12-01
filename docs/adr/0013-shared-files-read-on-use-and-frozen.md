# 0013. Shared files are read on use, never cached, and their formats are frozen

- **Status:** Accepted
- **Date:** 2026-12-01 (no earlier date in the sources)

## Context
`config.json`, `state.json`, `meetings/*.json` and `vocabulary.json` are written by the app and by `muesli-mcp`, so either may change them while the other runs. `vocabulary.json` is separate from `config.json` because the app does not reread the latter and both write the vocabulary. The formats were first written by the retired Swift app and are read by other programs.

## Decision
These files are read on every use, never cached. Their formats and the MCP replies are frozen by golden fixtures in `fixtures/core` and `fixtures/mcp`, checked by `crates/core/tests/golden.rs` and `crates/mcp/tests/contract.rs`; fixtures are edited by hand, on purpose, when a format or reply changes. Writes are atomic. JSON and MCP values keep their names even where the UI says "transcribing".

## Consequences
- A format change means editing a fixture deliberately and keeping old files readable (migration).

## Alternatives considered
The sources record none.

## Sources
`AGENTS.md`; `CONTRIBUTING.md` ("Files on disk"); `docs/REQUIREMENTS.md` (A2, A10d); `docs/PLATFORMS.md` (section 3).
