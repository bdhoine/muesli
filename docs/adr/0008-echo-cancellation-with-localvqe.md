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
Criteria: licence fit for an MIT app, real time under about 10% of a core, model under about 20 MB, callable from Rust, builds in CI on macOS, Windows and Linux.

| Engine | Licence | Model | Build | Finding |
| --- | --- | --- | --- | --- |
| `sonora` 0.3 (WebRTC AEC3, pure Rust) | BSD-3-Clause | none | plain cargo | Recommended by the spike, meets every criterion checked. Not chosen: cancels less in double talk |
| `aec3` 0.4 | MIT or BSD-3-Clause | none | plain cargo | Built, not benchmarked; README calls the API work in progress |
| `webrtc-audio-processing` 2.1 (C++) | BSD-3-Clause | none | needs meson, ninja, C++ on every CI OS | Build failed in the container without meson; not pursued |
| LocalVQE v1.4-AEC | Apache-2.0 code and weights | about 3 MB | CMake 3.20, C++17, own patched ggml | **Chosen** |
| DTLN-aec | MIT code, weights' terms not stated | 1.8 to 10.4 M parameters | needs TF-Lite or ONNX Runtime | Heavy runtime; not built |
| SpeexDSP MDF | BSD-style | none | C, FFI | Older, weaker canceller; not tested |

`sonora` on synthetic speech (16 kHz, 10 ms frames, echo path with delay and four reflections): single-talk echo reduction 30 to 35 dB, delay found within 4 ms (40, 150, 280 ms); double talk keeps the near talker within 1 dB but removes only 4 to 5 dB of the echo; 5 to 7 ms of CPU per second of audio (0.6% of a Xeon core); headphones changed the level by -0.4 dB (its high-pass filter, not suppression).

## Measurements
**LocalVQE facts** (source at commit `7f61cd05095d42e56a135b303f5bb4d761da22b9`, 19 Oct 2026):
- Code Apache-2.0; weights trained on the DNS Challenge (CC BY 4.0) and fine-tuned on the ICASSP 2022/2023 AEC Challenge data, whose terms its README does not give. Check those terms before shipping, and ship its LICENSE with the app.
- C API: `localvqe_new(path)`, `localvqe_options_set_threads`, `localvqe_process_frame_f32(ctx, mic, ref, 256, out)` per 256-sample hop (16 ms at 16 kHz), `localvqe_reset`, `localvqe_last_error`, `localvqe_free`.
- Model `localvqe-v1.4-aec-200K-f32.gguf` (echo only, 2.9 MB, 203 K parameters), SHA-256 `b6e43138588a83bfe903ab5e143b4020b91c1e1629f5a575ac5855ff0003c731`; LocalVQE refuses files not on its allowlist. Echo-only keeps voice, noise and room unchanged, which suits Whisper (noise suppression often hurts recognition). The joint v1.3 (19 MB) also suppresses noise and reverb: compare only if v1.4-AEC leaves too much.
- Build: patched ggml (submodule plus `ggml-gru.patch`). Shared library: `LOCALVQE_BUILD_SHARED=ON`; on x86 force `GGML_BACKEND_DL=OFF`, `GGML_STATIC=ON`, `GGML_NATIVE=OFF`.

**Measured on an Apple M1** (Whisper Large v3 Turbo q5_0 with Metal in the same process; two `say` voices through a synthetic echo path):
- **Two ggml copies in one process work**: whisper-rs's (static, Metal) and LocalVQE's (inside its dylib, loaded with `libloading`). The dylib still exports 870 ggml symbols; `RTLD_LOCAL` and macOS's two-level namespace keep them apart. Not checked on Windows or Linux.
- Speed: 1.89 ms p50, 2.1 ms p99 per 16 ms hop on one thread, 12% of an M1 core (its README: 8% on a Ryzen 9 7900).
- **Delay is the catch**: its own alignment covers only a short lag (`dmax=16`). Echo reduction (single talk) with the reference as captured, then shifted by (delay minus 20 ms): 40 ms 48.3 / 62.5 dB; 150 ms 11.1 / 60.3 dB; 280 ms 8.2 / 55.3 dB; 500 ms 0 / 62.4 dB. Real delays (output buffers, Bluetooth) often exceed 100 ms, so Muesli estimates the delay (cross-correlation of 10 ms energy envelopes found 280 ms exactly), shifts the reference, and re-estimates during the meeting (drift, a changed output device): `EchoStage`.
- Near end kept: microphone alone (silent far end, or headphones) comes out at 0.0 dB.
- Output comes one hop late (256 samples, 16 ms): the stage drops that much at the start and flushes it at the end so timestamps and the passthrough switch stay aligned.
- Double talk (150 ms echo, reference not shifted): near-to-echo 12.0 dB in, 17.1 dB out. Whisper on echo alone: raw gives the whole far-end sentence as "You", cleaned leaves a residue ("4. The budget for the second pool."); on double talk raw and cleaned both give the near sentence exactly, and the cleaned one has no far-end words.

Not verified: real speech and rooms, clock drift over a long meeting between two devices, Windows and Linux.

## Sources
`docs/REQUIREMENTS.md` (A10, A10a); `CONTRIBUTING.md`; `crates/aec/build.rs`; the audio spike (20 Nov 2026), whose findings are above; its code is in the git history (`scripts/audio-spike/`, removed).
