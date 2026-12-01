# 0002. Ports and adapters: the core never calls the OS

- **Status:** Accepted
- **Date:** 2026-11-19

## Context
One codebase must run on macOS and Windows and be testable without either OS, a microphone or a screen.

## Decision
Every OS service is a trait (a port) in `crates/core/src/ports.rs`, bundled in `Platform`. Adapters: `platform-macos`, `platform-windows`, `platform-common` (shared portable crates) and `platform-fake` (every port, drivable). `Updater` is a port provided by the shell. `port-contracts` has one test suite per port, run against the fakes everywhere and against the native adapters on their own OS. A new OS call means a port method, a fake, a contract and both native adapters.

## Consequences
- The core and engine are tested against the fakes on Linux; the simulator runs the real engine with them.
- Adding an OS call costs five pieces of work.
- `platform-macos` and `platform-windows` compile to nothing on other OSes.

## Alternatives considered
The sources record no alternative; they give the reasoning only as "the core never calls the OS".

## Sources
`AGENTS.md` ("Ports and adapters", Rules); `CONTRIBUTING.md` ("Architecture"); `crates/core/src/ports.rs`.
