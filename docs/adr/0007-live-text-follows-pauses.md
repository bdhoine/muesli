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
Whisper.cpp's own VAD segmenting (`segments_from_samples`): it is `detect_speech` plus whisper.cpp's segment logic (min speech, min silence, padding), which suits a whole buffer, not a rolling window.

## Measurements
Spike of 20 Nov 2026 on a Linux container (4 vCPU Xeon 2.1 GHz, no GPU), whisper.cpp 1.8.3 via whisper-rs-sys 0.15. Huggingface was unreachable, so models were files of the same shape with random or zero weights: the numbers are speed, never quality. The benchmark code is in the git history (`scripts/audio-spike/`, removed).

**Silero on a rolling window.**
- `WhisperVadContext::detect_speech(samples)` runs Silero in 512-sample frames (32 ms) and leaves one probability per frame in `probabilities()`.
- State does not carry between calls: each call clears the LSTM state (`ggml_backend_buffer_clear`). So each step runs over a short window ending with the new audio (about 1 s already seen to warm up, plus 0.5 s new) and uses only the new frames. Whether 1 s of warm-up equals an unbroken run needs the real model; not checked.
- Cost, one thread: 0.512 s window 1.5 ms; 2.048 s 6.1 ms; 4.096 s 12.6 ms; 30 s 93 ms (about 0.1 ms per frame, linear). Four threads (the default) are three times slower (4.5, 18, 44, 284 ms): use `set_n_threads(1)`.
- That is about 5 ms per 0.5 s step per speaker, under 1% of a core for both. No energy-gate fallback is needed for cost; the loudness detector stays as the test stand-in.

**The encoder costs the same for any block length.** whisper.cpp pads every block to 30 s of mel. Large v3 Turbo q5_0 shapes, `pcm_to_mel` + `encode`, 4 threads, CPU only: 2 s block 23.0 s, 5 s 22.2 s, 10 s 22.3 s, 30 s 23.6 s. Short blocks multiply encoder work by up to 10 for continuous speech, hence `Pacer` growing blocks towards 30 s when behind. `audio_ctx` (shrinks the encoder to the block) would cut the fixed cost but is known to cost accuracy and was not measured. Not measured: decoder cost per token, Metal, a Windows laptop CPU.

**End-of-meeting pass on an M1** (Metal, Large v3 Turbo q5_0, Silero on, English and Dutch, 3.5 min of continuous synthetic speech): per hour of speech, live-sized 8 s blocks greedy 37 min; 30 s chunks greedy 17 min; 30 s chunks with beam search (the end pass) 20 min. So about 20 min after a one-hour call; it is cancellable and keeps the live text. Beam search adds about 15%. Synthetic speech is too clean to show a quality difference. Not measured: a Windows laptop (expect several times slower), the cost of per-chunk language detection.

## Sources
`docs/REQUIREMENTS.md` (A10b); `crates/core/src/segmenter.rs`; the audio spike (20 Nov 2026), whose findings are above.
