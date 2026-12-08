# 0020. Transcribing can be paused and resumed

- **Status:** Proposed
- **Date:** 2026-12-08

## Context
In a meeting, people sometimes say something they do not want transcribed: an aside, a private call, a break where the room talks about something else. Until now the only way to keep it out was Stop and Save, which ends the meeting and starts a second transcript when transcribing starts again. Muesli also never lets go of the microphone while transcribing, so the system's microphone indicator stays on through a break.

## Decision
While transcribing, a person can **pause** and **resume** (REQUIREMENTS U2a): from the menu (tray), the live reader in the main window, and the terminal (`muesli pause` / `muesli resume`, which need "Terminal control", like start and stop, ADR 0016). AI assistants cannot (ADR 0010 holds for MCP).

- Pause **releases** both the microphone and the system audio streams; resume opens them again. Nothing is heard while paused, and the operating system shows it. Screenshots are not taken while paused.
- The meeting goes on: it stays `recording` in its JSON, `state.json` says `paused`, and transcript times stay the meeting's clock (the segmenters skip ahead, the echo stage starts over), so text after a pause starts at the real time.
- Each pause is stored in the meeting (`pauses`: `start`, `end`, seconds from the start like a segment). The reader, the exported Markdown and `get_transcript` show it among the lines. This is a new optional field: old files read as having none, and a meeting without pauses is written as before.
- The improving pass (ADR 0019) is not paused: what was said before the pause is finished as usual.
- Ending the call while paused asks the usual end-of-call question. After 15 minutes paused, one notification reminds the person, with a Resume button. After an hour paused, Muesli stops and saves, and says so, as it does when the call ends unanswered: a forgotten pause must not leave a meeting open forever.

## Consequences
- The local channel gains the commands `pause` and `resume` and the events `paused` and `resumed` (protocol 1 stays: they are additions).
- `get_status`'s `appState` and `state.json` can say `paused`; `get_transcript` can show pause lines. The Claude plugin's skill and README (separate repository) should mention them.
- Reopening a device can fail (it was unplugged, a permission was withdrawn): the meeting stays paused and the error is shown, so the person can stop and save.

## Alternatives considered
- Keep the streams open and drop the audio while paused: simpler and quicker to resume, but the microphone indicator stays on and the person has to trust Muesli that nothing is heard.
- Pause only the microphone: the other side can say private things too.
- Leave a gap in the times (compress the pause away): the transcript would no longer line up with the calendar, screenshots or other notes.
- Let assistants pause: it is control of transcribing, which ADR 0010 keeps from them.

## Sources
`docs/REQUIREMENTS.md` (U2a, A2, T8, T11a, T14); ADR 0010, 0016, 0019.
