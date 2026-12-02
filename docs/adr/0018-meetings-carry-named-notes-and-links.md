# 0018. Meetings carry named notes and links, set by assistants and the terminal

- **Status:** Proposed
- **Date:** 2026-12-02

## Context
People want to tie a meeting to things outside it: the ticket it was about, the document it reviewed, the room it was held in. An assistant that has read the transcript often knows these, and the `muesli` command should be able to do whatever the MCP tools do (REQUIREMENTS T7). The meeting file's format is frozen and shared ([ADR 0013](0013-shared-files-read-on-use-and-frozen.md)), management tools only change finished meetings ([ADR 0010](0010-assistants-cannot-control-transcribing.md)), what an assistant writes is meeting content, not instructions ([ADR 0012](0012-meeting-content-is-data-for-assistants.md)), and the app makes no network requests beyond models and updates ([ADR 0006](0006-network-only-for-model-downloads-and-updates.md)).

## Decision
A meeting has an optional list of **metadata**: named items (`key`, `value`), in the order first set, at most 50, names up to 60 characters and unique with case ignored, values one line up to 2000 characters. In `meetings/*.json` it is the key `metadata`, an array of `{"key", "value"}`; it is left out when empty, so other meetings are written exactly as before, and a file with bad items loads with them dropped. The exported Markdown lists them under `- Metadata:`.

Two management tools set and remove items: `set_metadata {id, key, value}` (a known name gets the new value and keeps its place) and `remove_metadata {id, key}`. They follow ADR 0010: finished meetings only, audited in `audit.log`, refused while access is off. The `muesli` command offers the same as `muesli meta set|remove`; `list_transcripts` and `get_transcript` include the list when there is one.

Whether a value is a link is decided by the engine, never stored: only a whole `http` or `https` address with a host is a link. The main window shows the items under the title, links as links; a click sends `openLink {id, key}`, and the engine opens the address in the browser only when that meeting's item is such a link. Muesli itself never fetches a link (no previews), so ADR 0006 is unchanged. Nothing in the main window edits metadata (REQUIREMENTS U4).

The value parser is the `url` crate (already in the dependency tree through Tauri), added to `muesli-core`.

## Consequences
- The Claude plugin's skill and README (bdhoine/muesli-claude-plugin) need the two tools.
- A link can be any http(s) address an assistant was given, including one a meeting participant said aloud; it is opened only by a click of the user.
- Editing metadata in the main window, other value kinds (dates, people) or link previews need another decision.

## Alternatives considered
- Two fixed fields (notes and a list of links): simpler, but the user asked for named items.
- Storing a `kind` per item: duplicates what the value already says and lets a file claim a `javascript:` value is a link.
- `<a href>` in the UI: the window would navigate on its own; the engine deciding keeps the rule in one tested place (ADR 0003).

## Sources
The user's request (2026-12-02); `docs/REQUIREMENTS.md` (M3, T7, U4); ADR 0003, 0006, 0010, 0012, 0013.
