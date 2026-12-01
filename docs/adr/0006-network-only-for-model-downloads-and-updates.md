# 0006. The only network requests are model downloads and the update check

- **Status:** Accepted
- **Date:** 2026-11-20 (update check, UP1 to UP9); the model downloads predate it

## Context
G3: nothing is exposed to the network. Updates were added on 2026-11-20 as the one further request.

## Decision
The app opens no listening sockets. Its only requests are the Whisper and voice activity model downloads (fixed Hugging Face commits, each checked against a known SHA-256; a different file is refused) and the update check to GitHub with the download it finds (signature-checked against the key built into the app). The echo cancellation model is bundled, never downloaded. The update check sends nothing about the user (S6).

## Consequences
- Transcribing is disabled until both models are ready.
- A new network request needs a new ADR.

## Alternatives considered
The sources record none; they state pinning and checksums as the means.

## Sources
`docs/REQUIREMENTS.md` (G3, A10, UP1 to UP3, S6); `AGENTS.md` (Rules).
