# 0004. On-device transcription with whisper.cpp

- **Status:** Accepted
- **Date:** 2026-12-01 (no earlier date in the sources; the history is one commit)

## Context
Goal G1 states that no cloud or API is involved in capture, detection or transcription. The sources give no further reason.

## Decision
Capture, detection and transcription run locally; Whisper runs through whisper.cpp (Large v3 Turbo, one fixed model, GPU where available). No cloud or API is involved (goal G1).

## Consequences
- A model must be downloaded first; transcribing is impossible while none is ready (ADR 0006).
- Speed depends on the machine; see ADR 0007 for how live text copes.

## Alternatives considered
Cloud transcription is excluded by G1; the sources give no other comparison.

## Measurements
Core ML encoder on an M1 (Large v3 Turbo q5_0, 3.5 min of synthetic speech; the `coreml` feature of `crates/whisper`, off by default). The encoder is `ggml-large-v3-turbo-encoder.mlmodelc` (Hugging Face `ggerganov/whisper.cpp`, 1.17 GB zip, 1.2 GB unpacked), loaded from next to the model. Per hour of speech, Metal (today) vs Core ML: live-sized 8 s blocks 37 vs 11 min (3.4 times); 30 s chunks 17 vs 6 min (2.8); end pass with beam search 20 vs 9 min (2.3). Model load 0.9 s vs 96 s the first time (Core ML compiles for the device), 0.6 s after. The text is the same (702 and 703 words). Metal was in use before; flash attention was off and is untried. Without the encoder file a Core ML build falls back to the normal encoder at the same speed, so the build can ship before anyone has the file. Shipping it takes a second optional 1.2 GB download (ADR 0006 names two today) and a first transcription that waits about a minute and a half. Not measured: energy use, an M2/M3/M4, whether the compile cache survives a Muesli update.

## Sources
`docs/REQUIREMENTS.md` (G1, A10); `AGENTS.md` (intro, Rules).
