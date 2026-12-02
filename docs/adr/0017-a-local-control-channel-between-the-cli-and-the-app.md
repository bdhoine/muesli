# 0017. A local control channel between the CLI and the app

- **Status:** Proposed
- **Date:** 2026-12-02

## Context
`muesli start`, `stop`, `import`, `screenshot`, `status` and `follow` have to reach the running app, which owns the audio, the model and the engine. [ADR 0006](0006-network-only-for-model-downloads-and-updates.md) says "The app opens no listening sockets" (G3: nothing is exposed to the network). `muesli-mcp` stays stdio and opens nothing (ADR 0009).

## Decision
The app listens on a local channel only, never on the network: a Unix domain socket `muesli.sock` in the support folder on macOS (file mode `0600`, created private, in a folder owned by the user), and a named pipe on Windows (`\\.\pipe\muesli-<user>`) that only the current user can open (a DACL granting access to the user's SID alone, `PIPE_REJECT_REMOTE_CLIENTS`). No TCP or UDP port is opened. The channel opens when the app starts and closes when it quits; a socket file left by a crash is replaced, one another running app answers on is not.

The protocol is newline-delimited JSON, versioned (`{"v":1,…}`): one request per connection, one reply, or a stream of events after `follow`. A program of another version is told to update. The engine decides what a request means (`Engine::serve_line`, the same intents and view state the windows use); the shell only carries bytes. The CLI never launches the app.

This supersedes the sentence "The app opens no listening sockets" of ADR 0006; its network rules (the only requests are the model downloads and the update check) are unchanged, and ADR 0009 is unchanged.

## Consequences
- ADR 0006 needs its Status set to "Superseded by 0017 (in part)" by a person when this is accepted.
- Anything running as the same user can talk to the channel; what it may do is gated by the two switches (ADR 0016).
- Another channel (a TCP port, a second protocol) needs another ADR.

## Alternatives considered
- Launching the app per command, or reading and writing files for control: no live stream, and the app owns the audio.
- A loopback TCP port: reachable by every user and every local web page.

## Sources
GitHub issue 17; `docs/REQUIREMENTS.md` (T18, G3, section 6); ADR 0006, 0009.
