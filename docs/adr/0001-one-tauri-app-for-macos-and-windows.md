# 0001. One Tauri app for macOS and Windows

- **Status:** Accepted
- **Date:** 2026-11-19 (the refinement; the repository history is one commit, 2026-12-01)

## Context
macOS shipped a separate SwiftUI app (`macos/`). Windows was to be supported too. The sources record the outcome, not a comparison of options.

## Decision
One Tauri app (`apps/desktop`) with one web UI (`ui/`) and the same Rust crates in one Cargo workspace serve both platforms. The SwiftUI app is retired: `macos/` stays, unbuilt and untouched, until the maintainer has verified the Tauri app on a real Mac, then it is deleted. A feature is done when it works on both, or when `docs/PLATFORMS.md` records why one differs.

## Consequences
- No per-platform stylesheets; only the title bar, the Settings shortcut and platform words differ.
- Nothing is added to `macos/`.
- Platform differences must be documented in `docs/PLATFORMS.md`.

## Alternatives considered
Keeping the SwiftUI app next to a separate Windows app: the sources do not state why it was rejected beyond "one app".

## Sources
`AGENTS.md` ("One app, two platforms"); `docs/REQUIREMENTS.md` (change of 2026-11-19, A9b); `docs/PLATFORMS.md` (intro).
