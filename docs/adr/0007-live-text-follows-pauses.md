# 0007. Live text follows speakers' pauses; imports keep 30 s chunks

- **Status:** Accepted
- **Date:** 2026-11-20 (audio spike)

## Context
Fixed 30 s chunks delay live text and cut words. The spike found Silero gives a speech probability per 32 ms frame cheaply (about 5 ms per 0.5 s step), but whisper.cpp pads every block to 30 s of mel, so the encoder costs the same for any block length (about 23 s on the spike's CPU-only machine).

## Decision
Each speaker's stream has a Silero voice activity detector (a loudness detector stands in if it cannot load). A block goes to Whisper after a 1 s pause following speech, or at the latest after 10 s, cut at the quietest moment. When transcribing falls behind, blocks grow towards 30 s (`Pacer`) and shrink again. Audio without speech never reaches Whisper. File imports keep fixed 30 s chunks.

## Consequences
- Pause logic lives in `crates/core/src/segmenter.rs` and is testable with a stand-in detector.
- On slow machines, live text may sit at long blocks and the reader says when it runs behind.
- The spike ran on Linux without a real model; Metal and Windows speed were not measured.

## Alternatives considered
Whisper.cpp's own VAD segmenting (`segments_from_samples`): suits a whole buffer, not a rolling window (spike section 1).

## Sources
`docs/AUDIO-SPIKE.md` (sections 1, 3); `docs/REQUIREMENTS.md` (A10b); `crates/core/src/segmenter.rs`.
