# Backlog: findings still open

What is left of the November 2026 code review (`docs/REVIEW-2026-11.md`, removed; it is in the git history). Every finding was checked against the code on 2026-12-02 (0.0.5); fixed ones are gone. Move an item to a GitHub issue when you start it, and delete it from here when it is fixed. Bigger decisions belong in an ADR (`docs/adr/`).

Nothing here was run on Windows; items marked (Windows) rest on code reading and the cpal source.

## 1. Transcription correctness

| # | Finding | Where |
| --- | --- | --- |
| A1 | (Windows) "Others" timestamps drift early: loopback sends nothing while nothing plays, and the segmenter counts samples received, not elapsed time. Pad "Others" against the mic's sample clock, as `EchoStage` does | `crates/engine/src/live.rs`, `crates/core/src/segmenter.rs` |
| A2 | Imports transcribe worse than live: fixed 30 s cuts, greedy decoding, no previous text. Send them through `Segmenter` and `final_pass::run` | `crates/import/src/lib.rs` |
| A3 | A short last sentence (under about 0.8 s of speech) is dropped at stop (`TAIL_SECONDS`, which includes padding) | `crates/core/src/segmenter.rs` |
| A4 | (Windows) Changing the default audio device ends the transcription (`StreamInvalidated`). Reopen on the new device inside `CpalStream`; let one failed stream leave the other running | `crates/platform-common/src/cpal_capture.rs` |
| A5 | One failed final-pass chunk throws away the whole pass; keep finished chunks | `crates/engine/src/final_pass.rs` |
| R1 | Post-Whisper filter: `no_speech_thold` is set, but nothing checks average log-probability, prompt echo, known phrases on short audio ("Thank you."), or repeated n-grams | `crates/core/src/chunker.rs`, `crates/whisper/src/transcriber.rs` |
| R2 | Echo cancellation can switch itself off on CPU-only PCs: its budget is wall clock while Whisper takes `min(cores, 8)` threads. Leave cores free, use thread CPU time, or need several over-budget windows in a row | `crates/core/src/aec.rs`, `transcriber.rs` |
| R3 | Channels are unbounded (the live reader warns past 60 s, the queue still grows) | `cpal_capture.rs`, `live.rs`, `engine.rs` |
| R4 | Echo alignment does not follow clock drift (`LEAD_MS`, `ESTIMATE_MARGIN`) | `crates/core/src/aec.rs` |
| R5 | Stream start skew: the mic starts before system audio; anchor both on the first callback's capture time (not found in code; check) | `engine.rs` |
| R6 | Downmix by averaging: a voice on one channel of a 4-channel interface arrives 12 dB down | `crates/audio/src/resample.rs` |
| R7 | The echo text filter re-runs over the whole transcript on every append: it can delete real speech (a reply quoting the other person), and it is O(n²) per block | `crates/core/src/store.rs`, `echo.rs` |
| R8 | The resampler is not flushed at stop (up to 1023 frames lost, its delay not compensated) | `resample.rs` |

## 2. Speed and footprint

| # | Finding | Where |
| --- | --- | --- |
| I1 | Language detection runs a full encoder pass on every block when more than one language is allowed (kept only for short blocks). A sticky language per speaker, re-detected every minute or when uncertain | `transcriber.rs` |
| I2 | Try `flash_attn` (untried, cheapest on Metal and Vulkan); measure before deciding on Core ML (C4) | `transcriber.rs` |
| I3 | Overlap of about 0.5 s at forced live cuts, duplicates removed by timestamp | `segmenter.rs` |
| I4 | Voice detection runs up to three times per block (segmenter Silero, the `speech()` pre-pass, whisper.cpp VAD); check whether the pre-pass can reuse the segmenter's speech map | `transcriber.rs` |
| I5 | Keep Silero's state between steps instead of a 1 s warm-up every 0.5 s (needs the real model to check equality; see ADR 0007) | `segmenter.rs` |
| C1 | Every `changed()` parses every meeting file (`MeetingStore::all()`, menu and each window). A summary index cached by mtime and size, a header type without the transcript | `crates/engine/src/engine.rs` |
| C2 | No `[profile.release]`: add `lto = "fat"`, `codegen-units = 1`, `strip = true`, keep `panic = "unwind"` (the 23 MB binary should drop to about 15 MB) | root `Cargo.toml` |
| C3 | Downloads are pinned and checksummed now, but cannot resume: a new `.part` per attempt, no HTTP `Range`, no body stall timeout, no free-space check (Core ML needs about 2.4 GB briefly) | `crates/whisper/src/download.rs` |
| C4 | The 1.17 GB Core ML encoder downloads for every Mac (`USES_COREML` is any macOS, not `aarch64`). Offer it when `Pacer` sees Whisper behind; add "remove Core ML encoder" | `crates/core/src/whisper_model.rs` |
| C5 | No `autoreleasepool` around the detector and notifier calls on the tick thread (EventKit every 5 s); check with `leaks`/`footprint` after idle hours | `platform-macos` |
| C6 | `state.json` is rewritten and fsynced every 10 s forever; write on change, refresh within the 30 s window | `engine.rs` |
| C7 | The whole meeting JSON is rewritten and fsynced on every live block; throttle to every 20-30 s plus stop | `store.rs` |
| C8 | Idle wake-ups: 1 s tick, 2 s menu-bar appearance poll, 5 s sysinfo scan for Teams; cache calendar events | `apps/desktop/src/lib.rs`, `teams.rs` |
| C9 | Downloads use `ureq` with only Mozilla roots: corporate TLS inspection and system proxies break them while the updater works. Use `platform-verifier` or the reqwest already linked | `crates/whisper/Cargo.toml` |
| C10 | `muesli-mcp` ships twice (external binary and inside `Muesli.mcpb`); build the `.mcpb` on demand | `tauri.release.conf.json` |
| C11 | (Windows) CPU-only PCs use the same large-v3-turbo model and will fall behind; choose a smaller default without a Vulkan device; measure and record the installer size | `whisper_model.rs` |

## 3. Data safety and behaviour

| # | Finding | Where |
| --- | --- | --- |
| B2 | Dismissing the Stop notification differs per platform (Windows: "No", the 5-minute auto-stop never fires; macOS: keeps waiting). Give the port an explicit `Dismissed` answer with a contract | `ports.rs`, `platform-*/notifier.rs` |
| B3 | After a capture error the tray offers a Start that does nothing (`start_transcribing` needs `Idle`); detection prompts stay suppressed until dismissed | `engine.rs` |
| B4 | Quitting while a transcription is starting leaves the meeting in `recording` (`shutdown` only stops on `Transcribing`) | `engine.rs` |
| B5 | Shared files: updates can be lost (load, modify, save without a lock, between app and mcp and between intent threads); the `.md` uses plain `fs::write`; store errors are ignored (`let _`), so a failed save mid-meeting is invisible. A locked `json::update`, `write_atomic` for `.md`, errors shown | `crates/core/src/store.rs`, `engine.rs`, `mcp/src/tools.rs` |
| M1 | mcp finds the transcripts folder from `state.json`, the app from `config.json`; use `Preferences::load` in both | `crates/core/src/paths.rs` |
| S8 | (low, recorded 2026-12-01) The bundled LocalVQE libraries are signed with the app's identity (`scripts/sign-mac.sh`); still test whether macOS then refuses an ad-hoc copy. If not, another program running as the user could replace `liblocalvqe.dylib` in `/Applications/Muesli.app` | `tauri.conf.json`, `release.yml` |

## 4. Architecture (decisions that live outside the core, against AGENTS.md)

- `ui/app.js` picks `requestPermission` vs `openPermissionSettings` (`p.access === "notAsked"`), compares display strings (`m.text === "Ready"`), and computes Today/Yesterday and durations with the browser clock. The engine should send the intent, a tone flag and the dates.
- `apps/desktop/src/speech.rs` holds the warm-up state machine and acceleration text, untested; move to the engine.
- `apps/desktop/src/host.rs` uses `cfg!` and `dirs`, bypassing `PlatformPaths`; `core` branches on `cfg!` (`lib.rs`, `assistants.rs`, `whisper_model.rs`). The Trash has three name sources (`trash_name()`, `Trash::name`, `PlatformWords.trash`): keep `PlatformWords`. `PlatformWords.skin` is a compared string: make it an enum.
- The launch-at-login reason bypasses the ports (`lib.rs` calls `platform_macos::launch`; Windows now has `launched_at_login`): add `LoginItem::launched_at_login()` with a contract.
- `engine.rs` is 2215 lines: split like `engine/updates.rs` (`prompts`, `session`, `imports`, `library`, `assistants`, `present/*`); fold state into the variants (`Transcribing(Session)`, `Error(String)`); replace the two 50 ms polling loops with a `Condvar`; one poison-tolerant lock helper (meeting locks still `unwrap()`).
- One ordered intent queue instead of a thread per intent (the simulator runs them synchronously and hides ordering races).
- `SpeechToText` lives in `muesli-import`, which inverts the dependency; the desktop app depends on it only for the `whisper` feature. Move the trait to `core`, implement it in `muesli-whisper`, fold `muesli-import` into the engine.
- The engine ships its fakes in release builds (`pub mod fake`): put them behind a `fake` feature.
- `tone: "ok" | "warn"` strings in views: an enum.

## 5. Windows parity (to add to `docs/PLATFORMS.md` as "not done yet")

- Call detection only checks the default console capture device (`detector.rs`); a Teams headset that is not the default is missed. macOS checks every device.
- Settings shows no acceleration line (Vulkan or CPU).
- The prompt window sits top-right on Windows; toasts appear bottom-right.
- `request(Notifications)` does nothing on Windows (acceptable, undocumented).
- Notification dismissal differs (B2).

## 6. Tests

1. Transcription quality is never regression-tested: real-model tests are bare `#[ignore]`, `fixtures/audio` holds only tones. Add 3-5 short public-domain speech clips with reference text and a WER threshold test through the real `Transcriber` and final pass, on a schedule and release tags.
2. `crates/engine/src/live.rs` has no direct test: interleaved You/Others, `Finish` flushing every stream, timestamps across a system-audio gap (A1), the short tail (A3).
3. Check whether the real-LocalVQE tests in `crates/aec/tests/localvqe.rs` measure echo loss; add an echo-loss check on a mixed clip if not.
4. No read-modify-write or cross-process test for shared files (B5); `core/tests/store.rs:227` only checks the file parses.
5. A vacuous assertion: `assert!(!answer(true) || h.idle())` (`engine/tests/transcribing.rs:242`); no test for the exact timeout boundary or a re-ask after "keep transcribing".
6. `Pacer`: two tests (growth, shrink); add its bound and backlog-based recovery.
7. Timing-based tests to wait on a state instead: `whisper/tests/download.rs:170-187`, `transcribing.rs:289`, `apps/sim/tests` (`waitForTimeout`).
8. Rename `replies_match_the_swift_server` (`crates/mcp/tests/contract.rs:55`) to a frozen-snapshot name.
9. CI runs only on push and pull request: add a nightly schedule, and a check that the `--ignored` native contracts ran before a release.

## 7. Documentation

- `docs/PLATFORMS.md` section 3: "7 tools" and "33 recorded requests" (now 10 tools, 44 requests); "not compiled" and "Swift app as evidence" rows.
- `docs/REQUIREMENTS.md`: still macOS-only wording (title, intro, G2, Non-goals, section 2, M1/M8: "Muesli.app", `~/Library/...`, "the Mac"); section 10 status is outdated; "recording" in prose (A6, intro).
- `AGENTS.md` "Rules" and `CONTRIBUTING.md` "Minimal network" leave the Core ML encoder download out of the list of network requests. Check the crate table (Core ML, `unpack.rs`, Vulkan for `crates/whisper`).
- `README.md`: "Everything stays on your Mac", "your Mac restarts", "deleted files go to the Trash": also say Windows and the Recycle Bin.
- "Transcribe, never record" in text: the extension manifest (`assistants.rs`: "recording status", "start or stop a recording"), the cpal error "to record the other side from" (`cpal_capture.rs:103`). The Markdown line "Partial: recording was interrupted" is a frozen format: leave it.
- Stale comments: "Rust port of the Swift `MuesliCore`" (`crates/core/src/lib.rs`, about 14 Swift mentions), "UI tests (`ui/tests`)" (`apps/sim/src/main.rs:8`), the `coreml` feature comment "Off: only measured so far" (`crates/whisper/Cargo.toml`; the app enables it).

## 8. Dead code and simplifications

- No references at all: `ModelManager::current_url` and `check_connection` (then `Reach`/`check_reachable` and the test-only `download_progress`, about 40 lines), `LATEST_JSON` (`core/update.rs`), `MODEL_SHA256` (`aec/lib.rs`), `Server::tools_mut`, `set_teams_running` and `is_running` (`platform-fake`), `recording_host` (`engine/fake.rs`), `Preferences::model_path`, `assistants::unregister`, `Chunker::with_options`, `models::new_id`.
- Used only by tests (make `#[cfg(test)]` or remove): `Preferences::vad_model_path`, `MeetingStore::recent_transcripts`, `EchoStage::with_clock` and `delay_seconds`, `aec::load_from`. Many tuning constants in `segmenter.rs` and `aec.rs` are `pub` but used in their own file only.
- Two or three mm:ss formatters (`engine.rs` `clock_text`, `store.rs` `elapsed`, one for screenshots): one core helper.
- `assistants::is_older` is a hand-rolled version comparison: use `semver` (already a dependency) after checking manifest versions are valid.
- `.dot.green` (`ui/style.css`) is never emitted; `fixtures/scenarios/model-downloading.json` is unreferenced (check the simulator's menu); the desktop app's dependency on `muesli-import` needs a comment or the `SpeechToText` move.

## Suggested order

1. Correctness: A1, A3, A2, R1, B2.
2. Data safety: B5, B4, B3.
3. Speed: C2, I1, I2 then C4, C1, C3, C5.
4. Quality net: WER fixtures, `Live` tests, nightly CI.
5. Architecture, then dead code and docs.
6. Windows on hardware: A4, A1 timing, detection on every device, a smaller model without a GPU, installer size.
