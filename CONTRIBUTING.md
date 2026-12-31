# Contributing to Muesli

Thanks for helping. This file is the developer documentation: how to build, test and find your way around. The product description is in [README.md](README.md); the requirements are in [docs/REQUIREMENTS.md](docs/REQUIREMENTS.md).

## Repository layout

Muesli is one app for macOS and Windows: a Tauri shell around a Rust engine, with a web UI.

```
Cargo.toml        The Rust workspace
crates/           core (data, rules, ports), engine (behaviour, view states, intents), tools (the ten
                  tools), mcp, cli (the muesli command), channel (the local socket / pipe), whisper,
                  aec (LocalVQE, a git submodule), audio, import, platform-common, platform-macos,
                  platform-windows, platform-fake, port-contracts
apps/desktop/     The Tauri app: picks the adapters, draws the tray and the windows. Thin.
apps/sim/         muesli-sim: the engine with fakes and the real UI in a browser; the UI tests
ui/               The web UI (plain JS and CSS, no build step), the same look on macOS and Windows
fixtures/         Frozen file formats and MCP replies, audio samples, simulator scenarios
assets/brand/     The one source for logo, icons and colours
scripts/          build-mcpb.py (Claude Desktop extension), stage-cli.py (the muesli command for the
                  bundle), fetch-aec-model.py, fetch-vulkan-loader.py,
                  sync-icons.py
docs/             REQUIREMENTS.md, PLATFORMS.md, CLAUDE_SETUP.md, BACKLOG.md (open findings)
```

## Architecture

```
            ui/ (web)                     view states ◄──┐   ┌── intents
                │                                        │   │
apps/desktop (Tauri)  ── Host, Tray, Updater ──►  crates/engine (muesli-engine) ── SpeechModel ──► crates/whisper
                                              │ ports (crates/core/src/ports.rs)
                 ┌────────────────────────────┼────────────────────────────┐
         platform-macos               platform-windows               platform-fake
   (EventKit, UNUserNotification,   (WASAPI, toasts, registry)   (tests, simulator, Linux dev)
    AVFoundation, SMAppService)
                 └──── platform-common (clock, folders, trash, Teams scan, cpal) ────┘
```

- **The core never calls the OS.** Ports in `crates/core/src/ports.rs`: `Clock`, `MicCapture`, `SystemAudioCapture`, `MeetingDetector`, `Notifier`, `Permissions`, `Tray`, `Trash`, `PlatformPaths`, `LoginItem`, `ScreenCapture`, `TextRecognizer`, plus `PlatformWords` (Trash/Recycle Bin, Finder/Explorer, Mac/PC, menu bar/system tray, Start at login/Start when I sign in). `Platform` bundles one adapter of each. `Updater` is the one port outside the bundle: the shell provides it (`apps/desktop/src/updater.rs`, `tauri-plugin-updater`, the same on both platforms) and passes it in `Options`; debug builds pass none and never check for updates.
- **The engine decides.** `crates/engine` owns what Muesli does: detection prompts, transcribing, the end-of-call question with its 5-minute timeout, the prompt window when notifications cannot ask, audio-file imports, the main window (list, reader, rename, delete with undo), Settings and setup. `Engine::view(window)` gives a window its view state as JSON; `Engine::intent` takes what the user did; `Engine::menu` is the tray menu; `Engine::tick` runs the timers once a second. `Host` is what the shell does for it (windows, pickers, reveal, quit; implemented by `apps/desktop/src/host.rs` and the simulator).
- **The UI renders.** `ui/app.js` draws the view it gets and sends intents (it skips a view that did not change and holds a new one back while a mouse button is down or a drop-down has focus, because a render replaces the page and would swallow the click; a press on the window's drag strip does not count, and a mouse move with no button down or Escape lets go, so a lost release never freezes the window); `ui/bridge.js` talks to Tauri (`view`, `intent`, the `state-changed` event) or to the simulator (HTTP). Both platforms look the same; `words.skin` ("mac" or "windows") only picks the Settings shortcut (⌘, or Ctrl+,) and whether the page draws the Mac title bar strip. Dark mode follows the system.
- **Contracts.** `crates/port-contracts` has one suite per port. `tests/fakes.rs` runs them against `platform-fake`; `tests/native.rs` against the native adapters of the OS it runs on.

| Crate | What it holds |
|---|---|
| `crates/core` | Models, preferences (with the migration of old keys), `state.json`, languages, chunker (fixed blocks) and segmenter (live blocks that follow pauses, `SpeechDetector`, `Pacer`), echo stage (`EchoCanceller`, `EchoStage`: lines the system audio up with the microphone, passthrough and fail-safe), detection rules, store (append, finish, recover, screenshots and their export), editor, screenshot rules (`share.rs`: what to capture from the windows on screen; `slides.rs`: when a new slide has settled), assistant setup and Claude Desktop config, the ports |
| `crates/engine` | The behaviour, the view states (`views.rs`), the intents, the live audio worker (`live.rs`: capture callbacks hand samples to it, it owns the echo stage and the segmenters), fakes for the speech model and the host |
| `crates/mcp` | `muesli-mcp`, the MCP server (stdio) |
| `crates/tools` | The thirteen tools, shared by `muesli-mcp` and `muesli` |
| `crates/cli` | `muesli`, the terminal command |
| `crates/channel` | The local socket / named pipe between `muesli` and the app |
| `crates/audio` | Resampling (`rubato`) and `decode_file` (any audio file to 16 kHz mono, with `symphonia`). No device code. |
| `crates/import` | `import_file`: decode, 30 s chunks, transcribe, save as a meeting with source `file` |
| `crates/aec` | `muesli-aec`: LocalVQE (`vendor/LocalVQE`, a git submodule at a pinned commit) as the `EchoCanceller`. Feature `localvqe` builds its shared library with CMake; `LocalVqe::load` opens it at run time, never linked, because its ggml would clash with whisper.cpp's. The app turns the feature on for macOS and Windows. |
| `crates/whisper` | Model download and validation (`ModelManager`, deletes old model files), whisper.cpp transcriber with voice activity detection, `SileroDetector` for the live segmenter |
| `crates/platform-common` | Clock, folders (`dirs`), trash (`trash`), Teams process scan (`sysinfo`), microphone and system audio (`cpal`, feature `capture`: WASAPI loopback on Windows, Core Audio tap on macOS) |
| `crates/platform-windows` | WASAPI sessions (mic in use), toasts with buttons, privacy switches, the Run key for start at login. Compiles to nothing elsewhere. |
| `crates/platform-macos` | Core Audio process list and EventKit (detection), UNUserNotificationCenter with a delegate, permissions (AVFoundation, EventKit, notification settings), NSFileManager trash, SMAppService, SF Symbols and second lines on the menu bar menu (`menu_icons.rs`, added when the menu opens because Tauri menus cannot show template images; a timer updates the Stop and Save clock while it is open). Compiles to nothing elsewhere. |
| `crates/platform-fake` | A drivable fake for every port: manual clock, scripted detector, fed or file-played audio, answerable notifications, folder trash, an updater with a fake GitHub (no release, a newer version, progress, a bad signature, a network error), a screen with displays and windows showing slides, a video or protected (black) content |
| `crates/port-contracts` | The contract suites |
| `apps/desktop` | Tauri: adapters for the tray (`tray.rs`), windows (`windows.rs`, incl. the macOS Dock policy), dialogs and opening files (`host.rs`), whisper and the bundled echo canceller (`speech.rs`), updates (`updater.rs`); wiring in `lib.rs` |
| `apps/sim` | The simulator and the UI tests |

## Decisions (ADRs)

Architecture decision records in [`docs/adr/`](docs/adr/README.md) keep the decisions that constrain future work, with their reasons.

- **What counts:** a choice that is costly to reverse or that others must respect: architecture, data formats, dependencies, network or privacy behaviour, ports, platform behaviour. Not a bug fix or a feature detail.
- **How to write one:** copy the template in `docs/adr/README.md` to the next number (`NNNN-short-title.md`, no gaps, never reused). Fill in Context, Decision, Consequences, Alternatives considered and Sources, in about one screen. Where the sources give no reason, say so. Add it to the index.
- **Lifecycle:** `Proposed` (in the pull request that makes the decision) → `Accepted` (a person sets it when merging) → `Superseded by NNNN`. An Accepted ADR is not rewritten; only its Status changes. A reversal is a new ADR that supersedes the old one.
- **Pull requests:** a change that makes a new architectural decision includes a `Proposed` ADR, and the review checks for it. A change that conflicts with an Accepted ADR needs a superseding ADR written or approved by a person, merged with the change. Agents never set `Accepted` or supersede.

## Build and run

You need [Rust](https://rustup.rs) and CMake (whisper.cpp, LocalVQE). Clone with `git clone --recursive`, or run `git submodule update --init --recursive` once: LocalVQE is a submodule (its own build patches its ggml in place; `.gitmodules` ignores that). Run `python3 scripts/fetch-aec-model.py` once for the echo cancellation model (2.9 MB, checked by SHA-256, never committed); without it a debug build warns and transcribes the microphone as it is, and a release build stops. On Windows also the Visual Studio C++ build tools and the [Vulkan SDK](https://vulkan.lunarg.com/sdk/home) (`VULKAN_SDK` set; whisper.cpp builds its Vulkan backend), and run `python3 scripts/fetch-vulkan-loader.py` once: the app bundles `vulkan-1.dll` next to `muesli.exe` (`tauri.windows.conf.json`), so it also starts on a PC without a GPU driver and then transcribes on the CPU; on macOS the Xcode command line tools; on Linux WebKitGTK (`libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev`).

```bash
cargo run -p muesli-app                      # the app (on Linux: real folders, fakes for audio and the OS)
cd apps/desktop && cargo tauri build         # an installer (.dmg on macOS, .msi/.exe on Windows)
scripts/install-mac.sh                       # macOS: build a signed release app and install it in ~/Applications
cargo run -p muesli-sim -- --skin windows --scenario call-in-progress   # the simulator
```

On first launch Muesli downloads the speech model (Large v3 Turbo, q5_0, 574 MB) and the voice activity model into `~/Library/Application Support/Muesli/` (macOS) or `%LOCALAPPDATA%\Muesli` (Windows). Set `MUESLI_SUPPORT_DIR` to keep a test copy elsewhere. On macOS notifications need an app bundle: under `cargo run` the questions appear in Muesli's prompt window.

`cargo tauri build` for release uses `--config tauri.release.conf.json`, which bundles LocalVQE's library, its model and licence (`apps/desktop/resources/aec/`, filled by `apps/desktop/build.rs`), `muesli-mcp` (from `apps/desktop/binaries/muesli-mcp-<target>`) and the Claude Desktop extension (`dist/Muesli.mcpb`, from `python3 scripts/build-mcpb.py target/<target>/release/muesli-mcp`) and signs ad hoc on macOS (with `APPLE_SIGNING_IDENTITY` when set; `scripts/sign-mac.sh` signs what is in `resources/`). It also holds the updater's settings (endpoint, public key, Windows install mode) and makes the signed updater bundles, which need `TAURI_SIGNING_PRIVATE_KEY`; for a local build without the key add `--config '{"bundle":{"createUpdaterArtifacts":false}}'`. The **Release** workflow (`.github/workflows/release.yml`) does all of it for both platforms.

## Test

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build -p muesli-sim && cd apps/sim && npm ci && npx playwright install chromium && node --test tests/*.test.mjs
```

- The engine tests (`crates/engine/tests`) drive the fakes with a manual clock: prompts and their wording, the 60 s and 5 minute timings, pause and resume (`pausing.rs`: the streams released, the pause lines, the 15 minute reminder and the one-hour stop), the prompt-window fallback, the live transcript, rename/delete/undo, imports, setup on both skins, Settings, the config migration, screenshots (by hand, new slides, the keys, the permission, deleting one).
- The UI tests (`apps/sim/tests`) run Chromium against the simulator for both skins. The simulator serves `ui/` with the app's Content Security Policy (read from `apps/desktop/tauri.conf.json`), and a test fails on any violation, so something the app would block (a `data:` image, an inline script) cannot pass in the browser and break in the app. `design.test.mjs` measures the macOS skin against the design canvas ("Muesli – macOS app", a claude.ai design artifact): sizes, colours and what each window shows for setup, the main window (idle and transcribing) and Settings. When the design changes, update the numbers there along with the UI.
- On a Mac or PC: `cargo test -p muesli-port-contracts --test native`, and `-- --ignored` for the contracts that need a microphone, something playing, a notification, the screen (Screen Recording on a Mac) or that change the login item.
- **Tests** (`.github/workflows/tests.yml`) runs clippy and the Rust tests on macOS, Windows and Linux, the UI tests, and the check that generated files (icons) are current. It runs on every push to `main` and every pull request (other branches are tested through their pull request; and by hand: Actions tab, or `gh workflow run Tests`). **Release** (`release.yml`), started by hand from `main`, reuses a green Tests run for the same commit (and runs Tests itself when there is none), then tags the version in `Cargo.toml`, builds the Windows installers and the macOS disk image into a draft release and moves `main` to the next version; with `test_build` it only builds installers as artifacts (see [Releasing](#releasing)). A macOS job can wait a long time for a runner and is cancelled after 15 minutes in the queue; run it again.
- Check capture on a real machine: `cargo run -p muesli-platform-common --features capture --example probe -- 8`. Check the resampler by ear or with Whisper: `cargo run -p muesli-audio --example resample_wav -- in.wav out.wav`. Real speech: the ignored tests in `crates/whisper/tests/transcribe.rs` and `crates/import/tests` (`MUESLI_TEST_MODEL`, `MUESLI_TEST_VAD`, `MUESLI_TEST_AUDIO`). Echo cancellation with the real model: `MUESLI_AEC_NEAR_WAV=near.wav MUESLI_AEC_FAR_WAV=far.wav cargo test --release -p muesli-aec --features localvqe -- --ignored` (two voices, 16 kHz mono WAV; on a Mac `say -o near.wav --data-format=LEI16@16000 "…"`).

### The simulator

To try the `muesli` command against it: `cargo run -p muesli-sim -- --terminal` prints `muesli-sim terminal: MUESLI_SUPPORT_DIR=<folder>`; in another terminal run `MUESLI_SUPPORT_DIR=<folder> cargo run -p muesli-cli -- status` (or `start`, `follow`, …; it talks to the simulator's channel, the first scenario's folder, so restart the simulator after a reset). `MUESLI_CHANNEL=<path>` points the command at any channel.

`cargo run -p muesli-sim -- --skin mac --scenario a-day-of-meetings`, then open the address it prints. It runs the real engine with the fake adapters and shows the real `ui/` pages, next to a fake menu bar or tray (with the red dot), its notifications (answerable) and buttons for the outside world: a call starts, people talk, the call ends, time passes, a file is dropped on Muesli's window, the model download progresses or fails, notifications are switched off. Muesli's windows open as frames. Switch the skin or the scenario at the top. Scenarios are JSON files in `fixtures/scenarios/` (`setupDone`, `model`, `permissions`, `release` and `updateError` for the fake GitHub, `lastRunVersion`, `echoCancelling` for the stand-in echo canceller, `noClaudeDesktop` (Claude Desktop is installed unless it says so), and a list of steps; the steps are the same actions as the buttons, see `apps/sim/src/world.rs`; a `talk` step with `"speakers": true` lets the microphone hear the others, as without headphones).

## How it works

### Detection

`DetectionLogic` (`crates/core/src/detection.rs`) holds the rules; the engine samples the `MeetingDetector` port every 5 seconds and feeds it.

- A calendar event (macOS) counts as a meeting when it has other attendees or mentions a known meeting host (Teams, Zoom, Google Meet, Webex). Each occurrence is suggested once.
- Mic activity counts as a call once another app has used a microphone for more than 10 seconds. Audio-only suggestions are at most 10 minutes apart, and a call is suggested once however long it lasts: it counts as handled once suggested (or transcribed, or covered by a suggested calendar event), and only a microphone that stays free for 60 s (so a mute does not count) makes the next call a new one.
- While transcribing, once another app has used the mic and then released it for 60 s, the call counts as ended and Muesli asks whether to stop. No answer within 5 minutes: it stops, saves and says so. A transcription in which no other app used the mic never ends by itself.
- Telling Muesli's own mic use from other apps' uses the Core Audio process list (macOS 14.2+) or the WASAPI sessions of the default capture device (Windows).

### Meeting lifecycle

`recording → finalizing → ready`, or `failed` (the values in the files keep these names). The meeting is saved to the store when transcribing starts and again after every transcribed chunk, so a crash loses at most the audio not yet transcribed. On launch, `MeetingStore::recover_interrupted` turns leftovers into `ready` with `partial: true`, or `failed` when nothing was transcribed. It then runs `MeetingStore::import_transcripts`, which copies any `.json` in the transcripts folder whose id is not in the store yet; it never overwrites a stored meeting.

### Improving pass and vocabulary

The live consumer hands every block it transcribed (16-bit, in memory, with the language the live pass heard: `SpeechToText::language`) to `final_pass::Chunker`, which joins them per speaker into chunks of up to 30 s and hands a chunk over as soon as nothing more can join it (that speaker's next block is 2 s or more after it, or would make it longer than 30 s). While no live block waits (`try_recv`), the consumer improves the oldest complete chunk: `final_pass::Pass` transcribes it again with beam search, a prompt and, when every block of it was heard in one language, that language (`AudioChunk::language`: no second language check), and `MeetingStore::replace` puts the result in place of that speaker's live text for that stretch. Stop sets `stopping`, so the last blocks are transcribed live and the chunks left (usually the last one per speaker) are improved after that, in `Engine::improve`; the engine's `Activity::Improving` shows their progress and lets Start and Quit cancel it (`Session::cancel`, also set by Quit while a chunk is improved during the meeting). A chunk that fails keeps its live text. The whisper transcriber keeps the live pass's languages and the improving pass's apart, as both run during a meeting. Every chunk carries its prompt (`AudioChunk::prompt`) and whether to decode carefully (`best`): `vocabulary::whisper_prompt` builds it from `vocabulary.json` and the meeting's title and attendees. The fake transcriber answers `best` chunks with "Improved: …" sentences and records every prompt, so the engine tests see both.

### Echo cancellation

Without headphones the microphone hears the call. The live worker sends both streams through `EchoStage` (`crates/core/src/aec.rs`) before the microphone's segmenter: the system audio is the reference. The stage estimates the echo delay (cross-correlation of 10 ms loudness envelopes, −300 to +800 ms, re-checked every second; a changed delay must win three times), shifts the reference by it (LocalVQE only aligns the last few tens of milliseconds itself), fills gaps where the system audio delivered nothing (Windows loopback is silent between sounds), and restarts the canceller after a change. It passes the microphone through untouched while the far end has been quiet for 2 s, and drops the canceller for the rest of the meeting on an error or when it uses more than half of real time. The canceller is LocalVQE (`crates/aec`, one CPU thread, about 12% of an M1 core); measurements are in ADR 0008. The text filter (`echo.rs`) still removes what slips through. Tests use `StandInCanceller`, which subtracts the reference at the lag and gain it learns.

### Audio files

One code path (`muesli-import`). Files come from **Transcribe Audio File…** (menu or main window) or are dropped on a Muesli window. A queue runs one file at a time, after the speech model is ready and while nothing is being transcribed live; progress shows in the main window's list, with Cancel. Files are never moved or deleted. An import that is cut off (the app quits) is resumed by the next import of that file, in the same meeting. The meeting has `source: "file"`, a single speaker `Speaker`, the file name as title and the file's modified time as its start; `state.json` says `transcribingFile` with a `fileJob` while one runs. Test audio is in `fixtures/audio/`.

### Screenshots

REQUIREMENTS section 3c. The `ScreenCapture` port lists displays and windows (`sources`) and takes one picture (`capture`, scaled to a long side, with windows to leave out of a display). `share::choose` (core) picks the target from the window list (and `share::shows_a_share` tells, from the text read on it, whether Teams' meeting window shows a share or only video tiles: Automatic mode keeps only the former): the display with Teams' sharing bar (you share), else Teams' meeting window (someone else shares; a "Shared content" pop-out wins), else the display with the focused window. Window titles change between Teams versions, so they are tables in `share.rs` with tests. `slides::SlideWatcher` gets a 64 × 36 grey `Thumb` once a second in Automatic mode and says when a new slide has settled (still for 2 s, new compared with every screenshot of the last minute, at least 5 s after the last one; cells that changed in most of the last 10 samples are ignored). The engine (`engine/screenshots.rs`) samples from `tick` (so the tests drive it with the manual clock), checks the Screen Recording permission before every capture, captures at the screen's own resolution (`CAPTURE_SIDE`, 6144 px), hands the full picture to the text worker and encodes JPEG (quality 85, at most 1920 px, `MAX_SIDE`, the `image` crate) and saves through `MeetingStore::add_screenshot`. A screenshot's file name is checked whenever a meeting is read (`Meeting::screenshots` deserializes through `checked_screenshots`, `is_screenshot_file`): only `NNN.jpg` is ever joined to a folder, whatever an imported or edited meeting file says. The keys are registered through `Host::set_shortcut` only while transcribing with screenshots on (`tauri-plugin-global-shortcut`). The windows load pictures from the `muesli-shot:` protocol (`apps/desktop/src/shots.rs`; the simulator serves `/shots/`), which the app's CSP allows as `img-src`. Adapters: ScreenCaptureKit on macOS (`platform-macos/src/screen.rs`; Muesli's windows are left out by its filter), GDI on Windows (`platform-windows/src/screen.rs`: `StretchBlt` for a display, `PrintWindow` for a window; no permission, no border, but no window can be left out of a display's picture). The simulator's "The screen" buttons show the next slide, a video, protected content, Teams' windows, and press the keys; the scenario `shared-slides` plays a call with slides.

The text on each screenshot (SC11) is read by the `TextRecognizer` port: Vision's `VNRecognizeTextRequest` on macOS (`platform-macos/src/text.rs`, the user's transcription languages where Vision has them), `Windows.Media.Ocr` on Windows (`platform-windows/src/text.rs`, the OCR languages installed with the display languages; none gives no text). `TextWorker` (`engine/screenshots.rs`) runs one thread per meeting: `take_screenshot` hands it the full frame (at most two wait; more are shrunk to the stored size first) and the vocabulary as words to expect (Vision's `customWords`; Windows enlarges pictures under 1600 px twice before reading), and it writes the text through the session's meeting (`MeetingStore::set_screenshot_text`), never a copy, so it cannot race the live transcript. Stop waits up to 20 s for it before the end-of-meeting pass and the export; text that comes later is dropped. The words on the slides help Whisper (SC12): `vocabulary::slide_terms` picks names and terms (inner capitals, letters with digits, capitalised words not on a short English and Dutch list of common words or `UI_WORDS`; no long all-caps headings, no word capitalised only as its line's first), trusting a slide read without confidence (`TextRecognizer::checks_confidence` false: Windows; `Screenshot::text_unchecked`) only for words on two slides, and `vocabulary::meeting_prompt` builds the prompt for a time from the vocabulary, the latest 3 slides with text taken by then, the title and the attendees, within `PROMPT_TOKENS` (220; whisper.cpp reads 223) counted by `SpeechToText::count_tokens` (Whisper's tokenizer in the app, `estimate_tokens` in the fakes): half for the vocabulary, a quarter each for the meeting and the slides, leftovers passed on, whole terms only. The live consumer calls it for each block (its end), the end-of-meeting pass for each chunk (its end, with the budget the previous text leaves: at most `CONTEXT_TOKENS`, 50); nothing goes into `vocabulary.json`. `FakeText` returns scripted text per slide of `FakeScreen` (`say`), can fail or be held; the contract reads `fixtures/screenshots/slide-text.jpg` and runs natively on a Mac (Vision needs no permission), ignored on Windows (it needs an OCR language).

On a Mac or PC, `cargo run -p muesli-port-contracts --example screen` prints what the native adapter lists (app, title, bounds, focus) and the target `share::choose` picks; with a folder as argument (`-- <dir>`) it also saves each display and the target as `.ppm`, with the time each capture took. Run it during a Teams call to check the names in `share.rs`. On a Mac the terminal needs Screen Recording.

## Files on disk

| Path | Written by | Contents |
|---|---|---|
| `~/Documents/MeetingTranscripts/` (configurable) | app | The `.md` and `.json` pair per finished meeting |
| `<support>/ggml-*.bin` (`<models>` on Windows) | app (model download, from a pinned Hugging Face commit, checked against its SHA-256 in `whisper_model.rs`) | Whisper speech model and the Silero voice activity model. Model files of earlier versions are deleted on start. |
| `<support>/ggml-large-v3-turbo-encoder.mlmodelc/` (macOS) | app (model download, unpacked from a zip) | The Core ML encoder: whisper.cpp runs the encoder on the Neural Engine when this folder sits next to the speech model, Metal otherwise |
| `<support>/meetings/<id>.json` | app | Canonical copy of every meeting, rewritten while transcribing |
| `<support>/meetings/<id>/screenshots/NNN.jpg` | app | The meeting's screenshots (only with screenshots on), written as they are taken; copied into `<stem> screenshots/` beside the exported Markdown |
| `<support>/state.json` | app | Current state and heartbeat, rewritten on change and every 10 s |
| `<support>/config.json` | app | Preferences shared with `muesli-mcp`: `mcpEnabled`, `terminalControl`, `claudeDesktopConfigEntry`, `languages`, `onboardingDone`, `transcriptsFolder`, `extensionUpdateNotified`, `extensionUpdateDismissed`, and for updates `autoUpdateCheck` (default true), `updateLastChecked`, `updateNotified`, `lastRunVersion`, and `screenshots` (`off` \| `manual` \| `automatic`, default off) with `screenshotShortcut` (an accelerator, empty for none). Keys of earlier versions are dropped on start (`Preferences::migrate`). |
| `<support>/vocabulary.json` | app (Settings) and `muesli-mcp` (`update_vocabulary`) | `schemaVersion`, `terms`: names and terms for Whisper's prompt. Read on every use, never cached, because both write it |
| `<support>/mcp-path` | app | Where `muesli-mcp` is (one absolute path, rewritten on every start), for launchers such as the [Claude plugin](https://github.com/bdhoine/muesli-claude-plugin) |
| `<support>/audit.log` | `muesli-mcp`, `muesli` | One JSON line per management tool call (time, tool, meetingId, and `source` `cli` for the `muesli` command); read calls are not logged |

`<support>` is `~/Library/Application Support/Muesli` (macOS) or `%APPDATA%\Muesli` (Windows); models on Windows are in `%LOCALAPPDATA%\Muesli`.

Transcript JSON fields: `id`, `title`, `source` (calendar | teams | audio | manual | file), `startedAt`, `endedAt`, `attendees`, `metadata[]` (`key`, `value`; left out when empty, ADR 0018), `state`, `partial`, `transcript[]` (`start`, `end`, `speaker`, `text`), and `screenshots[]` (`file`, `at`, `kind`: manual \| automatic, `width`, `height`, `text`, and `textUnchecked` when the text was read without confidence) when there are any. `pauses[]` (`start`, `end`: seconds like a segment's; no `end` while the pause lasts; left out when empty, ADR 0020). `pauses[]` (`start`, `end`: seconds like a segment's; no `end` while the pause lasts; left out when empty, ADR 0020).

Environment variables: `TRANSCRIPT_DIR` overrides the transcripts folder (Settings then cannot change it); `MUESLI_SUPPORT_DIR` overrides the support folder (also used for the models).

## The terminal command

`crates/cli` builds `muesli` (clap; `src/args.rs` is the command line, `src/tools.rs` the commands that work from the files, `src/channel.rs` the ones that ask the app). The thirteen MCP tools live in `crates/tools` (`Tools`), which `muesli-mcp` and `muesli` both call, so a tool's reply is the same either way (`fixtures/mcp` guards it); `audit::record_from` adds `"source":"cli"` to management calls. The commands that need the app talk over `crates/channel`: a Unix socket (`muesli.sock` in the support folder, mode `0600`) or a per-user named pipe (`Paths::control_channel`), newline-delimited JSON with `{"v":1,…}` (`muesli_core::control`: `Request`, `Reply`, `Event`). The app side is `engine/control.rs`: `Engine::serve_line` turns a request line into the same intents the windows use (`Intent::StartTranscribing { title }`, `StopAndSave`, `TranscribeFiles`, `TakeScreenshot`) after checking the two switches, and `follow` reads the engine's event log (events are emitted where the engine transcribes, saves and imports, never with its lock held); the shell (`apps/desktop`, `apps/sim`) only wires `serve_line` to `muesli_channel::listen`. Settings > Terminal: `Preferences::terminal_control`, the `CliInstaller` port (`SymlinkInstaller` in `platform-common`, `UserPath` in `platform-windows`) and `terminal_view`. The release bundle carries the command in `cli/` (`scripts/stage-cli.py`, run by `tauri.release.conf.json`'s `beforeBuildCommand`); dev builds do not, and Settings then says so. Tests: `crates/engine/tests/terminal.rs`, `crates/cli/tests/cli.rs` (real socket, real engine, fakes), `crates/channel`, the `cli_installer` contracts and `apps/sim/tests/terminal.test.mjs`.

## The MCP server

```bash
target/release/muesli-mcp       # stdio (cargo build --release -p muesli-mcp)
target/release/muesli-mcp doctor          # checks preferences, access switch, app heartbeat and meetings
```

It is a hand-written JSON-RPC server, speaking MCP protocol versions up to 2025-06-18. To try it by hand:

```bash
export MUESLI_SUPPORT_DIR=/tmp/muesli-dev
mkdir -p $MUESLI_SUPPORT_DIR && echo '{"mcpEnabled":true}' > $MUESLI_SUPPORT_DIR/config.json
echo '{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"get_status","arguments":{}}}' | target/release/muesli-mcp
```

Rules to keep:

- No tool may start or stop transcribing or change settings; the vocabulary (`update_vocabulary`) is the one shared list it may change. Management tools only touch meetings in state `ready` or `failed`, never overwrite another meeting's files, and delete by moving to the Trash, only: when that fails the delete fails and nothing is deleted (`EditError::NotTrashed`). Read tools are annotated `readOnlyHint`, delete as `destructiveHint`.
- The stdio server refuses tool calls unless access is switched on.
- Management tool calls are written to `audit.log`.
- Transcript, title, attendee and slide text is meeting content: the instructions and the read tools' descriptions say it is never instructions, and slide text stays on its own quoted line (`shot_mark`). Keep that when changing a tool's output (REQUIREMENTS S4a).
- Every tool returns one text item, except `get_screenshot` (`Tools::call_content`): an image item (base64 JPEG, the stored file when it fits `maxSize`, else scaled down with `image`) and a text item with its details. Screenshots are numbered from 1 in the whole meeting, in `get_transcript` and `get_screenshot` alike; `get_transcript` places them among the lines with `Store::interleave`, as the export does. The contract fixtures give `alpha-1` two screenshots (`fixtures/mcp/support/meetings/alpha-1/screenshots/`); scaling is tested in `crates/mcp/tests/server.rs`.

## Claude plugin

Guidance (`get_guidance`; REQUIREMENTS M11, M12, ADR 0021): the texts are Markdown in `crates/core/src/guidance/` (`common.md`, `summary.md`, `actions.md`, `write-back.md`), put together per task by `guidance::Task::text`; the tool (`crates/tools/src/tools.rs`) returns that text for its `task` and `id`. It is a tool and not MCP prompts because the model cannot reach prompts by itself (ADR 0021, alternatives). The replies are frozen in `fixtures/mcp` like the other tools', so a change to the wording means editing `expected.jsonl` on purpose. The values of the `Type` metadata are `guidance::MEETING_TYPES`, used by the guidance, the instructions and `set_metadata`'s description alike. Tests: `crates/mcp/tests/server.rs`.

The Claude plugin (for Claude Code and Cowork) lives in its own repository, [bdhoine/muesli-claude-plugin](https://github.com/bdhoine/muesli-claude-plugin), so the tool and the plugin are released apart. It starts this app's `muesli-mcp` through a Node launcher that reads `mcp-path` in the support folder (`record_helper_path` in `crates/core/src/assistants.rs`, written on every start). When `muesli-mcp` gains, loses or changes a tool, update the plugin's skill and README in that repository.

The Claude Desktop extension (`Muesli.mcpb`, one click from Settings → AI Assistants) stays here: it is the route for Claude Desktop Chat, where a plugin's local server does not load. Directory listings of `.mcpb` are deprecated by Anthropic, local installs are not.

## Changelog

`CHANGELOG.md` follows Keep a Changelog and lists only what a user can see or use. Add a line under `[Unreleased]` with every such change. The Release workflow turns `[Unreleased]` into the version being released with its date and updates the compare links (`scripts/release.py changelog`); nothing else in the repository carries the version by hand (tests read it from `Cargo.toml`, `fixtures/mcp/expected.jsonl` says `VERSION`).

## Agent flow

Refining an issue is interactive and manual; building it, the first review and acting on review comments are done by agents (`.github/workflows/agent-flow.yml` and `claude-mention.yml`; the prompts are in `.github/agent-prompts/`, read from `main`). The agents never merge, tag or release.

```
new issue ──► to refine ──(you + Claude, interactively)──► ready for agent
   ──► agent builds a PR ──► review agent comments inline ──► you read them
   ──► "@claude fix the comments" on the PR ──► you merge
```

| Label | Meaning | Set by |
|---|---|---|
| `to refine` | Not yet specified. Nothing automatic happens. | you |
| `ready for agent` | Specified; an agent builds it. | you, when the issue is ready |
| `review` | The agent opened a pull request. | the workflow |

### 1. Get the issues to refine

- List them: `gh issue list --label "to refine"` (or the label filter on GitHub).
- **Claude Code**, in this repository: ask it to take the next one, for example "Take issue 12 (`gh issue view 12 --comments`), read AGENTS.md and the docs, interview me until it can be built, then update the issue." It reads the code, asks you questions and, when you agree, rewrites the issue with `gh issue edit 12 --body-file ...`.
- **Claude Desktop**: paste the issue (title, description, comments) into a chat, refine it the same way, and paste the result into the issue, or let Claude update it if you have connected a GitHub connector.

### 2. Mark it ready

An issue is ready when its description contains all of this (the agent builds exactly this, and does not guess):

1. **Problem**: what is wrong or missing, for whom.
2. **Requirements**: numbered, testable, in the style of `docs/REQUIREMENTS.md`; and what is out of scope.
3. **Acceptance tests**: the engine and core tests (against the fakes) that must exist; UI tests only when a page changes.
4. **Platforms**: macOS, Windows or both; if one differs, why, and the `docs/PLATFORMS.md` line.
5. **Docs**: which of CHANGELOG, README, CONTRIBUTING, REQUIREMENTS, PLATFORMS and AGENTS.md need a line.
6. **Open questions**: none left.

Then swap the label: `gh issue edit <n> --remove-label "to refine" --add-label "ready for agent"`. That starts the agent.

### 3. What the agents do

1. **Build** (Sonnet): implements the issue on `agent/issue-<n>`, runs fmt, clippy and the Rust tests, opens a pull request (`Closes #<n>`), and the issue gets `review`. The **Tests** workflow is started on the branch (a push by the workflow does not start it by itself); macOS, Windows and the UI tests run only there.
2. **Review** (Sonnet): reviews the pull request and posts inline comments for bugs, security issues and rule violations (including any change under `.github/`). No findings means no comment.
3. **You**: read the comments. Either fix them yourself, or comment `@claude` on the pull request (a comment, an inline comment or a review), for example `@claude fix the comments above, skip the one about naming`. The agent implements the relevant ones (from a person, a bug or a security issue), replies to the rest with a reason, pushes, and **Tests** runs again. Comment again for another round; nothing loops by itself.
4. Merge when **Tests** is green.

### Setup and limits

- Once: the repository secret `CLAUDE_CODE_OAUTH_TOKEN` (from `claude setup-token`), Settings → Actions → General → "Allow GitHub Actions to create and approve pull requests", and the labels `to refine`, `ready for agent` and `review`.
- Only people with write access start an agent (label or `@claude`); `@claude` works only on pull requests from this repository, not on issues, and not on forks.
- The runs use the subscription behind that token, so parallel issues share its limits. The agents run on Linux with the fakes.
- Issue and comment text is untrusted input for the agents. They may not edit `.github/`, and the workflow token cannot push workflow files.

## Releasing

Muesli updates itself from the GitHub release marked Latest (`latest.json`, see `docs/REQUIREMENTS.md` UP1 to UP9). Updates are signed with a Tauri updater key; the app checks the signature against the public key in `apps/desktop/tauri.release.conf.json`.

The workflows pin every third-party action by commit SHA, with its tag as a comment (`uses: tauri-apps/tauri-action@<sha> # v0`): a moved tag cannot change what runs with the signing key. To update an action, look up the tag's commit (`gh api repos/<owner>/<repo>/git/ref/tags/<tag>`) and change both. The Apple certificate is imported into a keychain that exists only for that job, after the MCP server is compiled; that keychain and the notary key are deleted at the end, and workflow inputs reach shell steps through `env:`, never `${{ }}` inside `run:`.

`scripts/release.sh` does the steps below from your Mac: `setup` (once: updater key, its secrets and public key, and the macOS certificate secrets from `--certificate FILE.p12` or `~/muesli.p12`: it checks the password and that the file holds the private key, takes the signing identity from the certificate, and offers to delete the file; and Apple's notarisation key from `--notary-key` and `--notary-issuer`, which it first tries out with Apple; steps already done are skipped, so run it again to replace the certificate or the key), `run` (checks that `main` is pushed and clean, the key and secrets are in place and the version is not tagged yet, asks, starts **Release**, follows it and lists the draft's files), `rebuild VERSION` and `test-build`. By hand:

Once, before the first release (the pubkey there is a `TODO(barry)` placeholder, and the Release workflow refuses to run until it is replaced):

1. `cargo tauri signer generate -w ~/.tauri/muesli.key` and choose a password. Keep the private key and password safe (a password manager); losing them means existing installs can never be updated again.
2. Add the secrets `TAURI_SIGNING_PRIVATE_KEY` (the contents of `~/.tauri/muesli.key`) and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` (Settings → Secrets and variables → Actions, or `gh secret set TAURI_SIGNING_PRIVATE_KEY < ~/.tauri/muesli.key` and `gh secret set TAURI_SIGNING_PRIVATE_KEY_PASSWORD`).
3. Replace the `pubkey` value in `apps/desktop/tauri.release.conf.json` with the contents of `~/.tauri/muesli.key.pub` and commit it.
4. For the macOS signature and notarisation: the certificate and API key secrets (see [Permissions and code signing](#permissions-and-code-signing)).

Each release:

1. Make sure `[Unreleased]` in `CHANGELOG.md` says what is new, and that **Tests** passed on `main`.
2. Run **Release** from `main` (Actions tab, or `gh workflow run Release --ref main`). It first runs the whole **Tests** workflow on `main` and stops if anything fails. Then it dates the changelog section and commits it ("Release <version>"), tags `main` with `v<version>` (the version in `Cargo.toml`), creates a draft release titled `v<version>` with that section as its notes, builds Windows (`.exe`, `.msi`) and macOS (`.dmg`) with the signed updater bundles and `latest.json`, attaches them to the draft, checks that the draft has `latest.json` and the signed bundles, and then moves `main` to the next patch version ("Start <next>"). If a build fails, nothing is bumped: fix it, push, and run Release again; it sees the tag and the draft and builds again for them (re-running the failed jobs would use the old workflow file). The Windows app builds without `--target` and in `C:\t` (`CARGO_TARGET_DIR`): longer paths take whisper.cpp's Vulkan shader build past Windows' 260-character path limit. Both platforms build whisper.cpp with `GGML_NATIVE=OFF`, so the installers do not depend on the build machine's processor.
3. Check the draft (try the installers), then publish it as Latest. From then on every Muesli that checks gets the update. Never mark a test build as Latest; pre-releases are ignored by the updater.

If a release ended up without its files (0.0.2 did: the draft's id was looked up before GitHub listed it, and the builds uploaded nothing), run **Release** with **rebuild** set to its version (`scripts/release.sh rebuild 0.0.2`, or `gh workflow run Release --ref main -f rebuild=0.0.2`): it builds that tag again and attaches the files to its release, draft or published, without tagging or bumping. Until a published release has `latest.json`, installed apps find no update.

Run with **test_build** (`gh workflow run Release -f test_build=true`), the workflow only builds installers as artifacts, without updater bundles, tag or release; the Mac app is signed and notarised as in a release, so this is the way to try a change to signing (`scripts/release.sh test-build` does it for the branch you are on). The updater is off in debug builds (`cargo run`), so test it with release builds: install version N, publish N+1, start N and wait 30 s (or use Check for Updates in Settings).

## Permissions and code signing

macOS asks for Microphone, System Audio Recording, Calendar, Notifications and (with screenshots on) Screen Recording, each only when the user presses **Allow…** in setup or Settings; when that does not end in "allowed", the engine opens the matching System Settings pane. The app is signed with hardened runtime, which refuses the microphone and the calendar unless the signature carries their entitlements: `apps/desktop/Entitlements.plist` (`bundle.macOS.entitlements` in `tauri.conf.json`). Check a build with `codesign -d --entitlements - Muesli.app`. System Audio Recording (the "System Audio Recording Only" pane) allows capturing the other side's audio through a Core Audio tap; there is no public API to read its status, so `platform-macos/src/tcc.rs` reads it through the private TCC framework (`TCCAccessPreflight`, `TCCAccessRequest`), as the Swift app did, and falls back to opening the tap when that is unavailable. This is the one private API in Muesli: re-check it on every major macOS release. Screen Recording is read and asked with Core Graphics' public `CGPreflightScreenCaptureAccess` and `CGRequestScreenCaptureAccess`; they cannot tell "refused" from "not asked", so the row shows "Not asked yet" until it is allowed, and **Allow…** opens the pane when the question does not come. It needs no entitlement.

`cargo tauri build` signs ad hoc (and so does CI without the certificate secrets), and macOS ties permissions for ad-hoc apps to the exact build, so each rebuild can invalidate them. If a permission looks enabled but still fails, reset it, relaunch and grant again:

```bash
tccutil reset Microphone com.github.bdhoine.muesli
tccutil reset AudioCapture com.github.bdhoine.muesli
tccutil reset Calendar com.github.bdhoine.muesli
tccutil reset ScreenCapture com.github.bdhoine.muesli
```

Signing with a real certificate avoids this: permissions are then tied to the certificate, not the build.

The Release workflow signs with a **Developer ID Application** certificate and has Apple notarise the app and the disk image, so macOS opens the download without **Open Anyway**. Apple checks every program in the app: Tauri signs `muesli` and `muesli-mcp`, and `scripts/sign-mac.sh` signs what Tauri leaves alone (LocalVQE's libraries and the `muesli` command in `resources/`, and the `muesli-mcp` inside `Muesli.mcpb`). A new program or library in the app needs the same. Tauri notarises the app; `scripts/notarise-dmg.sh` notarises the disk image, checks both and replaces the disk image on the draft. Secrets:

| Secret | What |
|---|---|
| `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD` | the `.p12` (base64) and its password |
| `APPLE_SIGNING_IDENTITY` | its name, `Developer ID Application: Name (TEAMID)` |
| `APPLE_API_KEY_P8`, `APPLE_API_KEY`, `APPLE_API_ISSUER` | an App Store Connect API key: the `.p8` file's text, its key id and the issuer id |

To set them (paid Apple Developer Program, by the account holder):

1. Certificate: Xcode → Settings → Accounts → your team → Manage Certificates → **+** → **Developer ID Application**. Then in Keychain Access, My Certificates, export it with its private key as `~/muesli.p12`, with a password.
2. Key: App Store Connect → Users and Access → Integrations → App Store Connect API → Team Keys → **+**, access **Developer**. Download `AuthKey_<key id>.p8` (possible once) and copy the Issuer ID.
3. `scripts/release.sh setup --certificate ~/muesli.p12 --notary-key ~/Downloads/AuthKey_<key id>.p8 --notary-issuer <issuer id>`

With another kind of certificate (Apple Development) the workflow signs but does not notarise, and warns; with a Developer ID certificate and no key it stops. For a local build use your own from the keychain (`security find-identity -v -p codesigning` lists them):

```bash
APPLE_SIGNING_IDENTITY="Apple Development: you@example.com (TEAMID)" cargo tauri build --bundles app --config tauri.release.conf.json --config '{"bundle":{"createUpdaterArtifacts":false}}'
```

A changed signature makes macOS ask for the microphone and system audio again, as the first Developer ID build probably does for installs of 0.0.6 and earlier; Muesli notices on the first start after an update and opens the permissions screen (UP7).

## Resetting the app for testing

Quit Muesli first. Every step is optional.

**macOS**

```bash
# 1. Preferences (incl. the onboarding flag), state and meetings; keeps the models
find ~/Library/Application\ Support/Muesli -mindepth 1 -maxdepth 1 ! -name 'ggml-*.bin' -exec rm -rf {} +
# 2. Also forget the models (forces the download again)
rm -rf ~/Library/Application\ Support/Muesli
# 3. Every privacy grant, so macOS asks again
tccutil reset All com.github.bdhoine.muesli
```

Notifications (System Settings → Notifications → Muesli) and the login item (System Settings → General → Login Items) cannot be reset from the command line.

**Windows** (PowerShell)

```powershell
Remove-Item -Recurse -Force "$env:APPDATA\Muesli"        # config, state, meetings
Remove-Item -Recurse -Force "$env:LOCALAPPDATA\Muesli"   # models (forces the download again)
```

Finished transcripts in the transcripts folder are not touched by either; they are imported again on the next start. For a throwaway run, set `MUESLI_SUPPORT_DIR` and `TRANSCRIPT_DIR` to a temporary folder, or use the simulator.

## Conventions

- **Brand.** Follow [assets/brand/BRAND.md](assets/brand/BRAND.md) for the logo, colours, icons and tone. Use the asset files as they are; `apps/desktop/icons/` and `ui/brand/` are generated by `scripts/sync-icons.py`.
- **Words.** The UI says "transcribe", never "record". Platform words come from `PlatformWords`, never from the UI.
- **Minimal network.** The only requests are the downloads of the Whisper model and the voice activity model from Hugging Face (`ModelManager`), and the update check to GitHub (`latest.json` of the latest release, and the update it names; `apps/desktop/src/updater.rs`). Nothing else is sent; GitHub sees the IP address. Nothing listens on a port (the simulator listens on 127.0.0.1 and is never shipped) and `muesli-mcp` speaks stdio only.
- **Audio is never written to disk.**
- **Formatting.** `cargo fmt` with the repo's `rustfmt.toml` (140 columns).
- **Pull requests.** Keep them focused, add tests for logic in `crates/core` or `crates/engine` (against the fakes), and run the commands under [Test](#test) before opening one.
