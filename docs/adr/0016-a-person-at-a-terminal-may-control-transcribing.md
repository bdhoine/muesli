# 0016. A person at a terminal may control transcribing

- **Status:** Proposed
- **Date:** 2026-12-02

## Context
People who live in a terminal, and scripts, cannot start, stop, follow or read Muesli without its windows or an AI assistant. [ADR 0010](0010-assistants-cannot-control-transcribing.md) says nothing that can be reached from outside the app's windows may start or stop transcribing or change settings: it was written for assistants, whose input includes what people in a meeting said (ADR 0012). A command a person types is a different caller, but any program on the computer that can run it is too, so it needs its own switch.

## Decision
A `muesli` command-line program (`crates/cli`) may start and stop transcribing, import audio files and take screenshots, but only while the Settings switch "Terminal control" (`terminalControl` in `config.json`) is on. It is off by default, and its sub-line says it lets any program on this computer that can run `muesli` start and stop transcribing. The command goes through the same intents and checks as the windows: it never prompts for a permission (ADR 0014), refuses when no model is ready, and never changes a setting, including the switches. Answering the detection and end-of-call questions is not possible from a terminal.

This supersedes ADR 0010 in part, and only for the CLI. The MCP tools still cannot start or stop transcribing or change settings (S3 is unchanged for MCP); the management rules of 0010 (finished meetings only, delete goes to the Trash, `audit.log`, off unless "Let AI assistants use Muesli" is on) hold for the CLI too, and its management calls are logged with source `cli`.

## Consequences
- ADR 0010 needs its Status set to "Superseded by 0016 (in part)" by a person when this is accepted.
- Reading and managing from the CLI follows the assistants switch (`mcp_enabled`); starting, stopping, importing and screenshots follow Terminal control.
- A change that lets the CLI edit settings, or adds an MCP tool that starts or stops transcribing, needs another ADR.

## Alternatives considered
- No switch, CLI always allowed: any program on the computer could start transcribing silently.
- Reusing the assistants switch for control: it would let an assistant's switch grant a different power.

## Sources
GitHub issue 17; `docs/REQUIREMENTS.md` (section 3d, T7 to T13, S3); ADR 0010, 0012, 0014.
