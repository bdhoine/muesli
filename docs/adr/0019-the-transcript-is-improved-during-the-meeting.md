# 0019. The transcript is improved during the meeting, chunk by chunk

- **Status:** Proposed
- **Date:** 2026-12-08

## Context
The end-of-meeting pass (REQUIREMENTS A10c) transcribed the whole meeting again after Stop: about 20 min per hour of speech on an M1 with Metal and about 9 min with the Core ML encoder (ADR 0004, 0007). The user waits for the saved transcript all that time. A chunk of the pass depends only on speech that is already there (one speaker's blocks up to 30 s, the slides shown by its end, the same speaker's previous text), so it can be transcribed as soon as no more speech can join it. Every chunk also ran Whisper's encoder twice when more than one language was allowed: once to judge the language, once to decode, while the live pass had already judged each block's language. whisper.cpp turns flash attention on by default, but whisper-rs turns it off, and Muesli never turned it back on (ADR 0004: "untried").

## Decision
- A chunk is complete when that speaker's next block cannot join it (2 s or more after it, or past 30 s), or at Stop. The live consumer improves complete chunks, oldest first, whenever no live block waits. Live text always goes first, and the same thread does both, so one model is never used from two threads.
- An improved chunk replaces that speaker's live text for that stretch at once, in the window and in the saved meeting (the person chose to see lines change over seeing them all change at Stop). `muesli follow` keeps showing the live text only.
- After Stop, the remaining chunks are improved with the progress shown, as before. Start or Quit stops that; what is not improved keeps its live text. A chunk that fails keeps its live text; the other chunks are still improved.
- A chunk whose blocks the live pass heard in one language is decoded in that language without a second language check. The live and improving passes keep their per-speaker language memories apart.
- Flash attention is on (whisper.cpp's default).

## Consequences
- After Stop, usually only the last chunk of each speaker is left. A computer that cannot keep up leaves more, and is no slower than before.
- The GPU or Neural Engine works about twice as hard during a call, also on battery (the person chose "always").
- Speech is kept in memory only until its chunk is improved, not for the whole meeting.
- A language the live pass got wrong for every block of a chunk is no longer corrected by the pass.
- Not measured on a Mac or a PC: neither the time saved nor flash attention's effect. The tests run on the fakes.

## Alternatives considered
- Keep the pass after Stop and only speed it up (fewer beams, flash attention): it still waits minutes per hour of speech.
- Hide improved text until Stop and swap it all in then: Stop is nearly as quick; the person preferred seeing the improved text early.
- Improve only when on mains power: it needs a new power port on both platforms; the person chose to always improve.
- Skip live transcription of blocks still waiting at Stop: little gain once the backlog is small, and `muesli follow` would miss those lines.

## Sources
`crates/engine/src/final_pass.rs`, `crates/engine/src/engine.rs` (`run_start`, `stop`, `improve`), `crates/whisper/src/transcriber.rs`, `crates/core/src/store.rs` (`MeetingStore::replace`), REQUIREMENTS A10c, ADR 0004, ADR 0007.
