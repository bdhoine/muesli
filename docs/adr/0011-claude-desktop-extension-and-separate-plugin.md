# 0011. Claude Desktop gets a bundled .mcpb extension; the plugin lives in its own repository

- **Status:** Accepted
- **Date:** 2026-11-30 (plugin moved); the extension decision was checked 2026-11-17

## Context
The `.mcpb` is the only install that gives Claude Desktop Chat the tools (a plugin's local server does not load in Chat). Anthropic deprecated `.mcpb` only for directory listings, not for installing a local file (checked 2026-11-17; no sunset date).

## Decision
Muesli bundles `Muesli.mcpb` as the one-click route on both platforms. For organisations that block extensions, a switch adds a `Muesli` entry to `claude_desktop_config.json` instead. The Claude plugin lives in `bdhoine/muesli-claude-plugin`, released apart; its launcher finds `muesli-mcp` through `mcp-path`, which the app writes on every start (one absolute path, format kept).

## Consequences
- Re-check the MCPB guide from time to time.
- A change to a tool of `muesli-mcp` needs the same change in the plugin repository.
- Muesli never replaces Claude's extension files itself.

## Alternatives considered
The config-file route alone (kept only as the fallback); a plugin alone (does not give Chat the tools).

## Sources
`docs/REQUIREMENTS.md` (M9, A9e, A9f); `AGENTS.md` (Rules).
