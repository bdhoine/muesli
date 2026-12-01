# 0009. The MCP server speaks stdio only

- **Status:** Accepted
- **Date:** 2026-11-13

## Context
Until 2026-11-13 Muesli could be reached over the internet (`muesli-mcp --http` behind a Cloudflare Tunnel and Cloudflare Access) for claude.ai in the browser and on mobile. The sources do not give the reason for removing it beyond the goal of local-only.

## Decision
Remote access was removed in favour of local-only. `muesli-mcp` speaks MCP over stdio, is started by the assistant on the same computer and never opens a socket. Access from another device is a non-goal.

## Consequences
- claude.ai in the browser and mobile cannot reach Muesli directly (Claude conversations sync across Claude apps).
- Requirements for the remote mode were deleted, not rewritten.

## Alternatives considered
The removed tunnel mode (see Context).

## Sources
`docs/REQUIREMENTS.md` (G3, non-goals, M2, section 5); `docs/CLAUDE_SETUP.md`.
