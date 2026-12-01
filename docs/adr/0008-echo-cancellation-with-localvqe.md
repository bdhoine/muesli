# 0008. Echo cancellation with LocalVQE, bundled and opened at run time

- **Status:** Accepted
- **Date:** 2026-11-20

## Context
Without headphones the microphone hears the call, so words arrive as both "Others" and "You". The spike compared AEC engines; `sonora` (pure Rust WebRTC AEC3) was recommended, with LocalVQE as the candidate if double talk mattered.

## Decision
The maintainer chose LocalVQE (best double talk for a transcriber), echo-only model `localvqe-v1.4-aec-200K` (2.9 MB), bundled with the app (`scripts/fetch-aec-model.py` at build time), never downloaded by it. It lives in `crates/aec` as a git submodule built with CMake as a shared library and opened at run time, never linked, because its ggml would clash with whisper.cpp's. Muesli estimates the echo delay itself. On any error or overload the raw microphone is used.

## Consequences
- Builds need CMake and the submodule; Linux builds without it.
- Two ggml copies in one process worked on a Mac (M1); Windows and Linux were not checked in the spike.

## Alternatives considered
`sonora`, `aec3`, `webrtc-audio-processing`, DTLN-aec, SpeexDSP (spike section 2): `sonora` needs no model and builds with plain cargo but cancels less in double talk.

## Sources
`docs/AUDIO-SPIKE.md` (section 2, "M2 decision", "M2 step 0"); `docs/REQUIREMENTS.md` (A10, A10a); `CONTRIBUTING.md`; `crates/aec/build.rs`.
