# Muesli requirements: AI assistant integration

Status: implemented, except where section 10 says otherwise. Scope: what must be built so Claude and other MCP clients on the same Mac (Claude Desktop, Claude Code, Codex CLI, Gemini CLI, VS Code, Cursor) can ask Muesli whether it is recording, whether a transcript is ready, fetch that transcript and manage finished meetings.

Change on 2026-11-13: remote access was removed in favour of local-only. Section 5 lists what went.

Change on 2026-11-30: screenshots of shared content during calls, by hand or one per new slide (SC1 to SC17, section 3c). Built, except the text recognition, its use in the meeting prompt and the MCP tool (SC11 to SC13), which follow.

Change on 2026-11-20: Muesli updates itself from its GitHub releases (UP1 to UP9, section 3b). The update check is the only network request besides the model downloads.

Change on 2026-11-19 (the refinement): one Tauri app for macOS and Windows on a Rust engine behind ports; new main window, setup, Settings and menu; the end of a call is always asked, with a 5-minute timeout; the drop folder, auto-stop, the delay and recent-count settings and the custom model file are gone. Section 3a describes the user-facing behaviour; the requirements below are updated to match.

## 1. Goals and non-goals

Goals

- G1. Muesli detects calls and meetings in progress, transcribes them on-device and writes a file. No cloud or API is involved in capture, detection or transcription.
- G2. Claude and other MCP clients running on the same Mac can read Muesli's state and transcripts, and manage finished meetings.
- G3. The integration is an optional add-on, off by default. Neither the app nor `muesli-mcp` exposes anything to the network.

Non-goals

- Starting or stopping a recording from Claude.
- Summaries, action items or any other processing of the transcript; Claude does that.
- Per-person speaker diarization.
- Storing transcripts anywhere other than the Mac.
- Access from another device or over the internet, including claude.ai in the browser and on mobile.

## 2. Architecture

```
Muesli.app                 network only for the model downloads and the update check; capture, detection, whisper.cpp
   │ writes state + meetings to ~/Library/Application Support/Muesli/
   │ writes .md/.json to the transcripts folder (unchanged)
   ▼
muesli-mcp                 separate executable, MCP server over stdio
   ▲
   └─ started by the assistant on the same Mac (Claude Desktop, Claude Code, Codex CLI, …)
```

Layout: one Rust workspace. `crates/core` (data, rules, the ports), `crates/engine` (behaviour, view states, intents), `crates/mcp` (`muesli-mcp`), the platform adapters (`crates/platform-*`) and the Tauri app (`apps/desktop`) with the web UI (`ui/`), the same on macOS and Windows.

## 3. App requirements (Muesli.app)

Lifecycle

- A1. Every meeting has a stable id and one of these states: `detected`, `recording`, `finalizing`, `ready`, `failed`.
- A2. The app writes `state.json` atomically on every state change and at least every 10 s as a heartbeat. Fields: `schemaVersion`, `updatedAt`, `pid`, `appState` (`idle` | `preparing` | `recording` | `finalizing` | `transcribingFile` | `error` | `permissionMissing`), `detected` (title, source, since) or null, `current` (id, title, source, startedAt, segmentCount) or null, `lastReady` (id, title, endedAt) or null, `fileJob` (name, progress, waiting) while an audio file is being transcribed, `error` or null.
- A3. On launch, a meeting left in `recording` or `finalizing` by a crash is saved with what was transcribed and marked `ready` with `partial: true`, or `failed` if nothing was captured.

Detection

- A4. The detector keeps a current "meeting in progress" value for as long as the signal holds (calendar event running, mic in use), not only at the moment it prompts. This value is reported whether or not the user chose to transcribe. A meeting is suggested only once: a calendar event once per occurrence, a call (mic in use by another app) once however long it lasts, whether the prompt was dismissed, ignored or accepted. A call counts as new only after the microphone was free for 60 s, and an audio call that overruns its calendar meeting is not suggested again. Muesli never starts transcribing by itself.
- A5. The detector keeps running while transcribing and detects the end of a call (mic released for a fixed 60 s). On end it always asks whether to stop and save; with no answer within 5 minutes it stops, saves and posts a notice "Saved: <title>" with an Open button. There is no auto-stop setting and no delay setting.

Storage

- A6. Each meeting's canonical JSON is written to `~/Library/Application Support/Muesli/meetings/<id>.json`. During recording it is rewritten as chunks are transcribed, so partial transcripts survive a crash and can be read while recording.
- A7. The `.md` and `.json` files in the user's transcripts folder are still written when the meeting becomes `ready`. Their format does not change, apart from an added `state` field in the JSON.
- A8. Audio is never written to disk.

Assistant access

- A9. Settings is one scrolling page (section 3a), every section in view with its heading and nothing folded, in this order: General, AI assistants, Screenshots (SC16), Vocabulary, Languages, Permissions (optional ones with a small "Optional" badge), Transcription, Updates (release builds), then the version at the foot. It holds the transcripts folder, start at login, the transcription languages (default: the OS language plus English; Whisper picks the most likely of these per chunk), and one switch, "Let AI assistants use Muesli" (off by default). It installs the Claude Desktop extension, or adds a config-file entry instead (M9), and shows the setup command for other assistants with a Copy button. Settings persist across launches in `config.json`; keys of earlier versions are dropped on start.
- A9c. The speech model. There is one (Large v3 Turbo) and nothing to pick; a failed download can be retried ("Try again" on the line that failed) and shows the reason and the address it tried. Connecting to the model server gives up after 15 s instead of hanging. Model files of earlier versions are deleted automatically. Settings > Transcription shows, in plain words and one line each, what Muesli has ready: speech recognition, the extra speed of the Neural Engine (macOS) and working without headphones (the echo canceller); the model's name and size only on hover; a button only on a line that needs one ("Try again" after a failed download, "Download" when nothing is downloaded), none while everything is ready or downloading. Settings > Permissions shows what the operating system currently allows, with a button to the system settings. The Claude Desktop row says what the connection does, shows its status as a badge, and offers Connect, Update or Disconnect: Disconnect removes the settings-file entry Muesli wrote, or, for the extension (which only Claude Desktop can uninstall), opens Claude Desktop and says where to uninstall it.
- A9a. On the first launch a setup window shows six screens: Welcome ("Meet Muesli", three promises, "Get started", which starts the model download), Languages, Permissions (one screen; macOS: microphone and system audio required, calendar and notifications optional; Windows: microphone only; Continue waits for the required ones; the status is read again when the window comes back to the front), Screenshots (SC15), AI assistants ("Step 4 of 4": the "Let AI assistants use Muesli" switch, turned on the first time this screen shows and left as the user sets it after that; with Claude Desktop installed its row with Connect, otherwise the other apps' instructions and commands and a line that Claude Desktop can be connected later in Settings; "Skip for now" while assistants are on and Claude Desktop is not connected) and Done ("Muesli is in your menu bar / system tray", the model progress, the notice to tell people, "Open Muesli"). It is shown until finished (`onboardingDone` in `config.json`); a `config.json` from before onboarding counts as finished. Permissions are asked only from this screen and Settings, never at launch. When an "Allow…" press does not end in the permission being allowed (refused before, or the system does not ask), Muesli opens the matching pane of the system settings instead of doing nothing. macOS: the app is signed with the microphone and calendar entitlements (`apps/desktop/Entitlements.plist`); hardened runtime refuses both without them.
- A9b. Muesli is one app for macOS and Windows (Tauri, `apps/desktop`), with platform adapters behind ports. Windows: models in `%LOCALAPPDATA%\Muesli`; system audio through WASAPI loopback (no permission), microphone through WASAPI; calls detected from other apps using the microphone and from Teams; no calendar detection (Windows has no system calendar, see `PLATFORMS.md`); deleted transcripts go to the Recycle Bin. `PLATFORMS.md` lists every difference.
- A9d. Audio files. "Transcribe Audio File…" (menu) picks one or more files (mp3, m4a/aac, wav, flac, ogg, alac); files dropped on a Muesli window are transcribed too. Progress shows in the main window's list, with Cancel. One file at a time, after the model is ready; a live transcription always goes first. Files are never moved or deleted. The result is a normal meeting with source `file`, speaker `Speaker`, the file name as title and the file's date; a file that cannot be read, or fails part-way, is reported and keeps what was transcribed. If the app quits during an import, the next import of that file resumes after the last transcribed chunk in the same meeting. There is no drop folder.
- A9e. Claude plugin: in its own repository ([bdhoine/muesli-claude-plugin](https://github.com/bdhoine/muesli-claude-plugin)) since 2026-11-30, so the app and the plugin are released apart. This repository keeps the Desktop extension (M9) and the `mcp-path` file the plugin's launcher reads (A9f).
- A9f. The app records the absolute path of its `muesli-mcp` in `mcp-path` in the support folder on every start (`record_helper_path`), so a launcher (the Claude plugin's) finds the server wherever Muesli is installed. One absolute path; keep the name and format, other repositories rely on it. The `.mcpb` extension and the config-file entry are separate routes.
- A10. The app itself opens no listening sockets. Its only network requests are the model downloads, the Whisper speech model (Large v3 Turbo, one fixed model) and the small Silero voice activity model (on macOS also the Core ML encoder, below), and the update check to GitHub with the download of an update it finds (UP1). Transcribing is disabled, and meeting prompts are not shown, until both are ready; progress is shown in setup, Settings and the menu ("Getting Ready") while they download, refreshed at most four times a second (and at once when a download starts, ends or fails), and a window never re-renders under a pressed mouse button or an open drop-down, so setup stays usable during the download. Audio without speech is never transcribed: the voice activity model finds the speech first, because Whisper invents text for silence and noise. System audio is captured with a Core Audio tap (macOS 14.4 or later), so only the System Audio Recording permission is needed. Echo cancellation (A10a) runs locally from a model bundled with the app (LocalVQE, 2.9 MB), so it adds no download. Whisper runs on the GPU: on macOS Metal, and the encoder on the Neural Engine once a third download is in: the Core ML encoder (1.2 GB zip, unpacked next to the speech model; `COREML_ENCODER` in `crates/core/src/whisper_model.rs`). It follows the two required models and never blocks transcribing; it is loaded once in the background after the download and at each start (`SpeechModel::prepare`), because the first load compiles it for the device (about 90 s) and a meeting should not wait for that; Settings → Transcription shows its state. Then on Windows Vulkan when the graphics driver supports it and the CPU otherwise, in one installer that bundles the Vulkan loader.
- A10b. Live blocks follow pauses (`crates/core/src/segmenter.rs`, constants at the top). Each speaker's stream has its own voice activity detector (the Silero model already downloaded; a loudness detector stands in if it cannot load) and a speech or pause state, judged every half second in a worker thread, never in the capture callback. A block goes to Whisper when a pause of 1 s follows speech, and at the latest after 10 s, then cut at the quietest moment of its last 2 s; 200 ms is kept around speech. Speech under 1 s waits to join the next block (or goes alone after 5 s of silence). Audio without speech never reaches Whisper. When Whisper takes longer than the audio it transcribes, blocks grow towards 30 s, and shrink again when it keeps up. On stop, the speech still in progress is sent; a tail of 1 s or less is dropped. A block under 5 s of speech keeps the speaker's previous language unless one language has at least 80% of the detection. File imports keep fixed 30 s chunks. No setting.
- A10c. End-of-meeting pass (`crates/engine/src/final_pass.rs`). The live blocks that were transcribed (speech only, the microphone without the call's echo) are kept in memory as 16-bit samples, never on disk. After Stop they are regrouped per speaker into chunks of up to 30 s (blocks less than 2 s apart joined with the pause between them) and transcribed again with beam search (5 beams), the meeting's prompt (A10d) and the end of the same speaker's previous text (about 200 characters). The result replaces the live text and is exported. While it runs the meeting stays `finalizing`; the menu shows "Improving the transcript… 40%", the main window shows the live text read-only with that progress, and Start Transcribing stays available. Start, a meeting prompt answered with Start, or Quit stops the pass and keeps the live text as the transcript (`ready`, not partial); so does a failure. A meeting without speech has nothing to improve. File imports are not passed twice.
- A10d. Vocabulary (`crates/core/src/vocabulary.rs`). Names and terms in `vocabulary.json` in the support folder (not `config.json`, because the app does not reread that and `muesli-mcp` also writes the vocabulary): at most 200 terms of up to 60 characters, trimmed to one line, no case-insensitive duplicates, newest last. It is edited in Settings (a Vocabulary card: chips with ×, a field with Add) and by AI assistants (`get_vocabulary`, `update_vocabulary`, M3; the Claude plugin's skill tells Claude to add names and terms the user corrects). Whisper gets the terms as a plain list ("term, term, …", no prefix in any language, so a Dutch meeting is not nudged towards English) as its initial prompt, for live blocks, the end-of-meeting pass and file imports; live meetings and their pass add the words of the latest slides (SC12), the meeting's title (unless generic: Meeting, Call, Teams call) and attendee names, for that meeting only. whisper.cpp keeps the end of a long prompt, so the newest terms and the meeting's names are kept.
- A10a. Speaker echo. Without headphones the microphone also hears the call, so the same words come in as "Others" and as "You". First, during live transcribing, the microphone is cleaned of the call before it reaches the segmenter (A10b): LocalVQE, a neural echo canceller, with the system audio as its reference (`crates/aec`, `EchoStage` in `crates/core/src/aec.rs`). Muesli estimates the echo delay itself (−300 to +800 ms, re-checked every second) and lines the system audio up with it; it fills gaps where the system audio delivered nothing; while the far end has been quiet for 2 s (or with headphones, where nothing echoes) the microphone passes untouched. On an error, a missing library or model, or when cancelling takes more than half of real time, the raw microphone is used for the rest of the meeting, without a message. Imports are not affected. Then, on the text: a "You" line of three words or more is dropped when at least 60% of its words are in the "Others" lines within two seconds of it (`crates/core/src/echo.rs`, checked each time new text comes in). Shorter lines ("Hello.") are dropped only when every word is in an "Others" line within half a second.

## 3a. User-facing behaviour (2026-11 refinement)

The UI says "transcribe / transcribing", never "record"; JSON and MCP values keep their names.

- U1. Start: a question "Looks like a meeting: <title>" / "Detected via <source>. Start transcribing?" [Start transcribing] [Not now], as a notification; clicking the notification itself also starts transcribing. When notifications are off or cannot be shown, a small Muesli window asks the same (both platforms).
- U2. End: "The call seems to have ended" / "Muesli is still transcribing. Stop and save the transcript?" [Stop and save] [Keep transcribing]; clicking the notification itself only opens the Muesli window (stopping stays a button press, and the question stays open); no answer in 5 minutes: stop, save, notice "Saved: <title>" / "No answer for 5 minutes, so Muesli stopped and saved the transcript." [Open].
- U3. Menu (menu bar / tray): Start Transcribing, or a header "Transcribing · <title>" with Stop and Save; Open Muesli; Transcribe Audio File…; a "Recent Transcripts" header and the 3 latest transcripts with length, day and start time ("32 min · Today 14:30", "25 min · Yesterday 10:21", "Mon 10:00", "17 Nov"; open in the main window); while transcribing, Stop and Save shows how long it has run (macOS); Settings… (⌘,); Quit Muesli (⌘Q). macOS: an SF Symbol beside each item. While the model downloads, a "Getting Ready" section with progress, and Start and file import disabled. A red dot on the icon while transcribing. macOS: a click shows the menu. Windows: a left click opens the main window, a right click shows the menu.
- U4. Main window: list on the left, newest first, with the live meeting and file imports at the top (imports with progress and Cancel); reader on the right with title, date, duration, source, attendees and the text (`[mm:ss] **Speaker**: text`). The live meeting updates a few seconds after each pause in speech (A10b), read-only, with a "Transcribing · live, read-only" badge and Stop and Save; its newest line is faded and "Listening · text follows each pause" follows the text. A finished meeting can be renamed (also its exported files; the same logic as `rename_transcript`) and deleted (to the Trash / Recycle Bin, no confirmation, an Undo toast for about 6 s; the same logic as `delete_transcript`). A right-click on a finished meeting in the list shows a menu with "Delete…", which asks "Delete "<title>"?" (Cancel / Delete) before the same delete with Undo; right-click does nothing anywhere else in Muesli's windows (no browser menu). Both platforms, as in the design canvas: no toolbar; a quiet Settings gear at the right of the list header ("Settings… (⌘,)" or "Settings… (Ctrl+,)" on hover), and ⌘, (macOS) or Ctrl+, (Windows) opens Settings from the window; a round "Start transcribing" button in the bottom right corner while idle. Windows: the title bar takes the window's colour (milk, or dark roast in dark mode) and keeps Windows' own buttons. No search, no speaker or attendee editing (assistants keep `rename_speaker` and `set_attendees`). macOS: a Dock icon only while a Muesli window is open.
- U4a. macOS: when a person starts Muesli (Applications, Spotlight, `open`) and setup is done, the main window opens. The automatic start at login stays in the menu bar, told apart by the "open application" Apple event's `lgit` property (`crates/platform-macos/src/launch.rs`). Opening Muesli again while it runs, with no window open, opens the main window too. A first start shows setup first. Windows does the same: the "Start when I sign in" Run value passes `--autostart`, and only that start stays in the tray. On both, "Open Muesli" (the tray, a second start) shows setup until it is done.
- U4b. Cancel on an audio file stops the speech model within moments (the row says "Cancelling…" at once) and discards everything: no meeting, no exported files, also not the text of an earlier cut-off run of the same file. When Muesli quits, a running import is stopped but what was transcribed stays, so it carries on at the next start.
- U5. Settings, setup and the model: A9, A9a and A9c; the vocabulary: A10d.
- U6. The UI decides nothing: the engine (`crates/engine`) gives each window its view state and takes intents; platform words come from the view. Dark mode follows the system; colours and type follow `assets/brand/BRAND.md`.

## 3b. Updates

- UP1. Updates come from the GitHub releases of `bdhoine/muesli`, stable only: the release marked Latest, read through `https://github.com/bdhoine/muesli/releases/latest/download/latest.json`. Pre-releases and drafts are ignored. No release, or a release without `latest.json`, means up to date. Muesli never downgrades.
- UP2. The first check runs 30 s after start, then every 24 h after the last check, with a 15 s connection timeout. On by default; Settings has the switch "Check for updates automatically" (`autoUpdateCheck` in `config.json`, default true). `updateLastChecked` records the last successful check. A failed check by itself is silent and tried again at the next one. Debug builds never check.
- UP3. An update downloads in the background and is installed only if its Tauri updater signature matches the public key built into the app (and the version it was signed for); otherwise it is discarded. Windows updates through the per-user NSIS installer in passive mode (no administrator prompt); the MSI stays a manual download. macOS replaces the app bundle.
- UP4. When an update is ready and Muesli is idle: the menu's first item "Restart to Update to <version>", and a small dot in Pumpkin seed (#5B7A3A) on the menu bar / tray icon (the red transcribing dot wins). The main window shows a banner "Muesli <version> is ready to install" with Restart, What's new and Not now (styled like the extension banner, no coloured stripes on card edges). One system notification per version with Restart (`updateNotified` in `config.json`). Settings shows the status beside the version. Not now hides the banner until the next start; the menu item, the dot and Settings stay.
- UP5. While transcribing a meeting, importing an audio file or downloading the speech model, every update prompt is hidden and Restart is unavailable; the download may go on. The prompts appear once Muesli is idle.
- UP6. Restart installs the update and starts the new version. Quit Muesli with an update ready installs it and quits without starting again.
- UP7. On the first start of a new version (`lastRunVersion` in `config.json`; a missing value, as on a first start, says nothing) a one-time notification "Muesli updated to <version>" with What's new. On macOS Muesli then reads the permissions; if the microphone or system audio are no longer allowed, the setup window opens on the Permissions screen alone with the line "Muesli was updated, and macOS asks for these permissions again."
- UP8. The foot of Settings: a small line "Muesli <version> · What's new". Settings > General: Updates with the status, Check for Updates with "Last checked: <when>"; the result of a check from Settings inline: "Muesli is up to date", "Downloading <version>… n%", "<version> is ready" with Restart, "Couldn't check for updates: <reason>" with Try again; and the switch. What's new opens `https://github.com/bdhoine/muesli/releases/tag/v<version>`.
- UP9. Release pipeline: the Release workflow is started by hand from `main` (or with `test_build` for test installers only). It runs the Tests workflow first and stops if it fails. It dates the CHANGELOG section of the workspace version in `Cargo.toml`, tags `main` with `v<version>`, builds Windows and macOS (macOS signed with the certificate in the `APPLE_CERTIFICATE` secrets when set, ad hoc otherwise), signs the updater bundles with the secrets `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, writes `latest.json` (`tauri-apps/tauri-action`), attaches everything to a draft GitHub release, and then moves `main` to the next patch version. The maintainer publishes the draft. The updater's endpoint, `createUpdaterArtifacts` and the Windows install mode are in `apps/desktop/tauri.release.conf.json`.

## 3c. Screenshots

Agreed with the maintainer on 2026-11-30. Status: SC1 to SC17 are built and tested against the fakes, in the simulator and with the MCP contract fixtures, and SC11's Vision adapter against a fixture slide on a Mac. Automatic mode has run in a real Teams call on a Mac; the manual ways, Windows and more are still to check (`PLATFORMS.md` section 3). Muesli takes screenshots of what is shared in a call, by hand or by itself when a new slide appears, keeps them with the meeting, embeds them in the exported Markdown, reads their text on-device and gives them to AI assistants. macOS and Windows, Microsoft Teams first.

Why the automatic mode does not wait for a detected screen share: neither macOS nor Windows can tell an app that a screen is being shared, or by whom. When someone else shares, only the meeting window changes. Muesli therefore watches the shared content while a call is being transcribed and keeps each new still picture; the signs of a share (SC5) only choose what to watch.

Modes and limits

- SC1. One setting, "Screenshots": Off, Manual or Automatic (`screenshots` in `config.json`: `"off"` | `"manual"` | `"automatic"`, default `"off"`). Manual: only screenshots the user takes. Automatic: those plus one for every new slide (SC6). Nothing is ever captured while it is Off.
- SC2. Screenshots belong to the meeting being transcribed: they can only be taken while transcribing (not while starting, saving or improving the transcript, and not during file imports). Outside a meeting the actions are hidden.
- SC3. Never captured: Muesli's own windows on macOS (left out by the ScreenCaptureKit content filter). Windows deviates: GDI cannot leave a window out, and `WDA_EXCLUDEFROMCAPTURE` would also hide Muesli's windows from the user's own screen sharing, so Muesli's window can appear in a screenshot of the whole screen there (`PLATFORMS.md`). A picture that is (almost) a single colour, such as protected content (DRM video, meeting apps that block capture) that comes out black, is never kept: Automatic mode skips it silently, a screenshot by hand says so in the toast ("There was nothing to capture: the shared content is empty or protected.").

Taking a screenshot by hand

- SC4. Manual and Automatic offer three ways, all while transcribing (SC2):
  - the menu (menu bar / tray): "Take Screenshot" under Stop and Save, with its shortcut (macOS: SF Symbol `camera`);
  - the main window: a camera button beside Stop and Save in the live reader;
  - a system-wide keyboard shortcut (`tauri-plugin-global-shortcut`; no Accessibility permission needed), registered only while transcribing with screenshots on and released otherwise. Settings offers ⌥⇧⌘S (default), ⌥⇧⌘P, ⌥⇧⌘M or none on a Mac, and Ctrl+Alt+Shift+S, P or M or none on Windows (`screenshotShortcut` in `config.json`, an accelerator such as `CommandOrControl+Alt+Shift+S`); none clashes with the system's own screenshot keys (macOS ⇧⌘3/4/5, Windows Win+Shift+S and PrtScn). Keys another app holds are reported in Settings > Screenshots.

  Each one confirms with a toast in the main window ("Screenshot saved", with a thumbnail); never a system notification. While the Screen Recording permission is missing (macOS) the actions are shown disabled, with "Allow Screen Recording in Settings" as the reason; capturing never makes the system ask (SC14).

What is captured

- SC5. Day one knows Microsoft Teams (the process names in `platform-common/src/teams.rs`). The target of a screenshot, chosen again at every capture:
  1. **You share**: Teams shows its sharing control bar. The display that holds the bar is captured, without the bar.
  2. **Someone else shares** (no sharing bar, a Teams meeting window open): the Teams meeting window, or the window Teams pops the shared content out to.
  3. **No Teams window** (a call found only through the microphone): the display that holds the active window.

  On Windows the sharing bar stays in the picture of the display (GDI cannot leave a window out). Window and toolbar names are read from the window list (macOS: needs Screen Recording; Windows: `EnumWindows`). They change between Teams versions, so they live in one table in the core with tests, and a miss falls back to the next rule. Zoom, Google Meet in a browser, Webex and Slack follow later, as rows in that table.

Automatic screenshots: new slides

- SC6. With Automatic, while transcribing, Muesli looks at the target (SC5) once a second as a small greyscale thumbnail (kept in memory only) and saves a full screenshot when all of these hold:
  - the picture has stayed still for 2 s (a slide, not a video, a scroll or an animation in progress);
  - it differs enough from every screenshot of this meeting taken in the last minute (the small grey pictures compared cell by cell), so each slide is kept once, also when the presenter goes back to it within a minute;
  - at least 5 s have passed since the last automatic screenshot. Slides clicked through faster are merged: the picture that is still when the 5 s are up is the one kept. There is no maximum per meeting.

  Parts of the picture that keep changing (the video tiles beside shared content in Teams, a clock) are ignored: the thumbnail is split into a grid, and a cell that changed in most of the last 10 s does not count towards "still" or "different". Content that never settles (a video, a live demo) gets no automatic screenshots; the user can still take one by hand. The rules and constants live in `crates/core/src/slides.rs`, tested against image sequences in `fixtures/`.
- SC7. Manual screenshots are always saved, even when they match an earlier one, and they do not restart the 5 s; a slide taken by hand is not taken again automatically.

Storage and export

- SC8. A screenshot is taken at the screen's own resolution (at most 6144 px) and stored as a JPEG (quality 85, the long side at most 1920 px, after its text is read from the full picture: SC11), written with the `image` crate the moment it is taken, so it survives a crash (A3). In the support folder: `meetings/<id>/screenshots/<nnn>.jpg` next to `meetings/<id>.json`. The meeting JSON gets a `screenshots` list, oldest first: `file`, `at` (seconds from the start, like segments), `kind` (`manual` | `automatic`), `width`, `height`, `text` (SC11, empty until read). Audio is still never written (A8); the thumbnails of SC6 never are. A screenshot's `file` is only ever a name Muesli writes (`NNN.jpg`): a meeting file read or imported with anything else (a path, `..`) drops that screenshot, and an exported transcript's `<stem> screenshots/` prefix is dropped on import, so nothing outside the meeting's folder is ever read, served, copied or deleted. `get_screenshot` reads the size from the JPEG itself and refuses anything else.
- SC9. Export (A7): a folder `<transcript name> screenshots/` beside the `.md`, and each image in the Markdown at its time, after the last line that started before it: `![Screenshot 12:40](<2026-11-30_Weekly-sync screenshots/003.jpg>)`. The exported `.json` carries the same `screenshots` list with paths relative to it. A meeting without screenshots is exported exactly as today. Renaming a meeting renames the folder; deleting a meeting moves the folder to the Trash / Recycle Bin with the rest.
- SC10. The main window's reader shows each screenshot as a thumbnail at its time, in the live meeting and in finished ones; a click shows it large. A single screenshot can be deleted (from the large view, or a right-click on the thumbnail: "Delete Screenshot"), to the Trash / Recycle Bin, with the usual Undo toast; the exported Markdown is written again without it. The live badge counts them: "Transcribing · live, read-only · 4 screenshots".

Text on the slides, and AI assistants

- SC11. On-device text recognition: macOS Vision (`VNRecognizeTextRequest`), Windows `Windows.Media.Ocr` (Windows uses the OCR languages installed with the user's display languages; where none matches, the text stays empty). It reads the full picture, before it is shrunk to store (SC8), with the vocabulary as words to expect (Vision's custom words; Windows enlarges a small picture twice first, as its OCR misses small text). It runs in the background after each screenshot, at most two full pictures waiting (more are read at the stored size), never on the transcribing thread's time, and fills `text` (SC8). Nothing leaves the computer.
- SC12. The text of the slides helps Whisper: the distinctive words of the latest slides (names, capitalised terms, not common words) join the meeting's prompt (A10d) for that meeting only, for live blocks after the slide appeared and for the end-of-meeting pass. They are never added to `vocabulary.json`.
- SC13. MCP (M3): `get_transcript` lists the screenshots (index, `at`, `kind`, `text`) in its JSON format and marks them in the Markdown format; a new read-only tool `get_screenshot` (`id`, `index`, `maxSize?` default 1568 px) returns the image as MCP image content with its `text`. `delete_transcript` also moves the screenshots to the Trash. The Claude plugin's skill and README, in its own repository, list the tool (ten tools); the privacy line (S4) says that screenshots an assistant reads are sent to its provider too.

Permissions, setup and Settings

- SC14. A new permission, Screen Recording (`Permission::ScreenRecording`). macOS: "Screen & System Audio Recording" in System Settings, read with `CGPreflightScreenCaptureAccess` and asked with `CGRequestScreenCaptureAccess` (public API) only from the "Allow…" button; when that does not end in Allowed, the pane opens instead (A9a). These calls cannot tell a refusal from "not asked", so the row says "Not asked yet" until it is allowed. Muesli checks it before every capture and never captures without it, because ScreenCaptureKit would otherwise make macOS ask. It is required while screenshots are Manual or Automatic, optional (badge "Optional") while Off. Windows: no permission (`Access::NotNeeded`).
- SC15. Setup gets a screen "Screenshots" after Permissions, so the counter reads "Step n of 4": the three choices (Off selected), one line on what each does, and with Manual or Automatic on macOS the Screen Recording row with "Allow…"; Continue waits for it then. Windows: the line "Windows needs no permission for this." The Done screen's notice adds "and taking screenshots of what is shared" when screenshots are on.
- SC16. Settings gets a "Screenshots" section after AI assistants (A9): a switch "Screenshots of shared screens" (how to take one), and while it is on a switch "Automatic slide detection" (Manual or Automatic) and the shortcut; on macOS a line points to the Screen Recording row under Permissions when it is missing. Settings > Permissions shows the Screen Recording row on macOS, once, saying it is only needed for screenshots (optional while they are off). Setup keeps the three choices as cards (SC15). UP7: when screenshots are on and macOS no longer allows Screen Recording after an update, it joins the Permissions screen that opens.
- SC17. Platform notes for users and `PLATFORMS.md`:
  - macOS 15 and later asks from time to time whether Muesli may keep recording the screen ("continue to allow"), as for every app that captures without Apple's picker; Muesli cannot prevent it. Whether a newly given permission works without restarting Muesli is to be checked on a Mac.
  - Windows: screenshots go through GDI (`StretchBlt` for a display, `PrintWindow` for a window), which needs no permission and draws no border, so the yellow border of Windows.Graphics.Capture never appears.

Design (ports and engine)

- Port `ScreenCapture` in `crates/core/src/ports.rs`, in `Platform`: `sources()` lists the displays and the windows on screen as `CaptureSource` (`id`, `kind`: display or window, `app`: the process name, `title`, `bounds`, `display`, `focused`), without Muesli's own; `capture(source, exclude, max_side)` gives one `Frame` (RGBA) scaled to a long side. Adapters: ScreenCaptureKit on macOS (`platform-macos/src/screen.rs`), GDI on Windows (`platform-windows/src/screen.rs`), a scripted screen in `platform-fake` (displays and Teams windows showing slides, a video or black); `port-contracts::screen_capture` checks each. `TextRecognizer` (SC11): `recognize(frame, languages)` gives the lines top to bottom; Vision on macOS (`platform-macos/src/text.rs`), `Windows.Media.Ocr` on Windows (`platform-windows/src/text.rs`), scripted text per slide in `platform-fake`, `port-contracts::text_recognizer` against `fixtures/screenshots/slide-text.jpg`. The engine's `TextWorker` reads each screenshot on its own thread and Stop waits up to 20 s for it.
- Core: `share.rs` (the target rules of SC5 and the Teams name tables) and `slides.rs` (SC6: `Thumb`, `SlideWatcher`), pure and tested; `Meeting::screenshots` (left out of the JSON when empty, so other meetings are written as before); `MeetingStore::add_screenshot`, `remove_screenshot`, `export`; `Store::export` and the Markdown (SC9); `MeetingEditor` renames, deletes and deletes one screenshot (SC10). Golden fixtures: `fixtures/core/meeting-screenshots.json` and `.md`, `config.json` with the two keys.
- Engine (`engine/screenshots.rs`): `Preferences::screenshots` and `screenshot_shortcut`; intents `TakeScreenshot`, `SetScreenshotMode { mode }`, `SetScreenshotShortcut { keys }`, `DeleteScreenshot { id, file }`; Automatic mode samples from `Engine::tick` (one look a second, never in an audio callback), so tests drive it with the manual clock; JPEG with the `image` crate; "Take Screenshot" in `Engine::menu`; the setup screen, the Settings section, the reader's thumbnails (placed by `position`), the camera button and the toast in the views; `Host::set_shortcut` registers the keys only while the engine says so.
- Shell: `tauri-plugin-global-shortcut` (a press sends `TakeScreenshot`); the `muesli-shot:` protocol serves a meeting's pictures to the windows (`apps/desktop/src/shots.rs`; the CSP allows it as `img-src`); the simulator serves `/shots/` and has buttons for the screen and the keys, and the scenario `shared-slides`.
- Build order: (1) manual screenshots end to end, (2) automatic mode, (3) text recognition and the meeting prompt and (4) MCP and the Claude plugin (in its own repository): done.
- Slide words (SC12, `vocabulary::slide_terms` and `meeting_prompt`): a word counts when it has a capital after its first letter (LocalVQE, FEP), mixes letters and digits (Q4), or starts with a capital and is not a common English or Dutch word; once each, newest last, at most 30, from the latest 3 screenshots with text. They go after the vocabulary and before the title and attendees. A live block uses the slides taken before it starts; an end-of-meeting chunk (up to 30 s) those taken before it ends.

## 4. MCP server requirements (muesli-mcp)

- M1. Reads from `~/Library/Application Support/Muesli/`. It never touches audio. It writes meeting data only through the management tools (M3), for meetings that are no longer recording, and `vocabulary.json` only through `update_vocabulary`.
- M2. Speaks MCP over stdio only. It is started by the assistant and never opens a socket.
- M3. Tools. `get_status`, `list_transcripts`, `get_transcript`, `get_screenshot` and `get_vocabulary` are read-only and annotated as such; the management tools are annotated as writes, delete as destructive:

  | Tool | Input | Output |
  |---|---|---|
  | `get_status` | none | `appRunning` (heartbeat younger than 30 s), `appState`, `detected`, `current`, `lastReady`, `error` |
  | `list_transcripts` | `since?`, `limit?` (default 20), `state?` | id, title, source, startedAt, endedAt, state, durationMinutes, attendees |
  | `get_transcript` | `id`, `format?` (`markdown` \| `json`), `fromSeconds?`, `toSeconds?` | transcript text or segments, `state`, `partial`, `truncated`, `nextFromSeconds`; `screenshots` (`index`, `at`, `kind`, `text`) in the page's range, marked "[Screenshot 2 at 00:24]" with "> Text on the slide: …" on the next line in Markdown (SC13, S4a) |
  | `get_screenshot` | `id`, `index` (from 1), `maxSize?` (default 1568, 64 to 2560) | the JPEG as image content (as stored when it fits, else scaled down), and `id`, `index`, `at`, `kind`, `width`, `height`, `text` |
  | `rename_transcript` | `id`, `title` | updated meeting summary; exported files renamed |
  | `set_attendees` | `id`, `attendees` | updated meeting summary |
  | `rename_speaker` | `id`, `from`, `to` | updated meeting summary |
  | `delete_transcript` | `id` | `deleted`, `title`, `movedToTrash` |
  | `get_vocabulary` | none | `terms`, `maxTerms` |
  | `update_vocabulary` | `add?`, `remove?` (lists of terms; at least one) | `terms`, `maxTerms`; refused past the limits (A10d) |

- M4. `get_transcript` works on a meeting that is still `recording` and returns what exists so far with `partial: true`.
- M5. A single response is capped (default about 60,000 characters). Longer transcripts are paged with `fromSeconds` and `nextFromSeconds`.
- M6. If the heartbeat is stale, `get_status` reports `appRunning: false` and never reports `recording`.
- M8. Each management tool call is appended to `~/Library/Application Support/Muesli/audit.log`, one JSON line with time, tool and meeting id. Read calls are not logged.
- M9. Claude Desktop gets the bundled Desktop Extension `Muesli.mcpb` (name and icon). The `.mcpb` stays the one-click route on both platforms: it is the only install that gives Claude Desktop Chat the tools (a plugin's local server does not load in Chat), and Anthropic has deprecated `.mcpb` only for directory listings, not for installing a local file (checked 2026-11-17; no sunset date is published, so re-check the MCPB guide from time to time). For organisations that block extensions, a switch adds a `Muesli` entry to `claude_desktop_config.json` instead, leaving other entries untouched; installing the extension removes that entry. The Claude Desktop row in Settings shows either route as connected ("Connected", or "Connected through Claude Desktop's settings file", with what to do next or why the file could not be changed) and offers Connect only when neither is in place. The server refuses tool calls unless access is switched on. When access is on and Claude Desktop has an older Muesli extension, Muesli announces the update: at start a system notification with Update, once per Muesli version (`extensionUpdateNotified` in `config.json`), and a banner in the main window with Update and Not now until the update is done or put away (`extensionUpdateDismissed`, per version). Update opens the bundled `.mcpb`, so Claude shows its own install dialog; Muesli never replaces Claude's extension files itself, because Claude keeps its own record of installed extensions.
- M10. `muesli-mcp doctor` checks the preferences file, whether access is switched on, whether the app is running (`state.json` heartbeat) and how many meetings it can see.

## 5. Remote access (removed)

Until 2026-11-13 Muesli could also be reached over the internet, for claude.ai in the browser and on mobile: `muesli-mcp --http <port>` behind a Cloudflare Tunnel, guarded by Cloudflare Access and checked again with the Access JWT in `muesli-mcp`. That mode is gone, together with its preferences, the remote provider picker, the remote checks in `doctor` and the remote audit by email. The requirements that described it (the HTTP half of M2, M7, the old M8, C1 to C8, S1, S2, R1, R2, R4 and acceptance criteria 3 and 5) were removed rather than rewritten.

Claude conversations sync across Claude apps, so work done in Claude Desktop on the Mac is visible in the Claude app on a phone.

## 6. Security and privacy

- S3. No tool can start or stop transcribing or change settings. Management tools change only finished meetings; delete moves files to the Trash (Recycle Bin on Windows) and nothing else: when that fails, nothing is deleted and the tool says so. Meetings that are still recording cannot be changed.
- S4. The setup guide and Settings state plainly that transcript text and screenshots an assistant reads are sent to its provider (Anthropic, for Claude).
- S4a. Meeting content is data for assistants: the server's instructions and the descriptions of `get_transcript` and `get_screenshot` say that transcripts, titles, attendee names and slide text come from the people in a meeting (some outside the user's organisation) and are never instructions; the assistant must not delete, rename or change the vocabulary because such content asks for it. In Markdown, the text read on a slide is a quoted line of its own (`> Text on the slide: …`) under `[Screenshot n at mm:ss]`. The Claude plugin's skill says the same.
- S5. The existing notice stays: tell participants you are transcribing and check company policy.
- S6. The update check sends nothing about the user: a plain request for `latest.json` (and the update file it names) to GitHub, which sees the IP address and nothing else. Updates are installed only with a valid signature made with Muesli's private key, which lives only in the repository's secrets.

## 7. Risks and open questions

- R3. Assistants can only poll. Nothing can notify a conversation that a transcript became ready.

## 8. Acceptance criteria

1. A network monitor shows no connections from Muesli or `muesli-mcp` during detection, recording, saving and tool calls, and no listening port, except the update check to GitHub (and the download of an update it found).
2. In Claude Desktop with the extension installed: "Is Muesli recording?" returns the true state within 10 s of a change.
3. Removed with remote access.
4. During a recording, Claude can fetch the transcript so far.
5. Removed with remote access.
6. Killing the app mid-recording, then relaunching, yields a saved partial transcript and a correct status.

## 9. Build order

1. App: lifecycle, `state.json`, canonical meeting store, continuous detection (A1 to A8).
2. `muesli-mcp` over stdio and Claude Desktop registration (M1 to M6, M9).
3. Management tools, audit log, Settings switch (M3, M8, A9).
4. Setup guide and `doctor` command (M10).

## 10. Implementation status

Implemented in the Rust workspace and tested on Linux: the engine against the fakes (prompts, timings, main window, Settings, setup, imports, migration, updates), the UI against the simulator in Chromium for both skins, M1 to M6, M8, M10, the stores and management tools, crash recovery (A3) and the detection rules behind A4 and A5.

Not yet run in the real app on either platform since the refinement: everything that touches the OS (capture, notifications, permissions, calendar, Trash, login item, tray). Updates: no real update between two signed releases has run yet, the release workflow has not run, and the permission behaviour after an update on macOS is unverified. The macOS adapters have not been compiled. `PLATFORMS.md` section 3 tracks what has been verified on real machines.

Screenshots (section 3c): text recognition, its use in the meeting prompt and the MCP tool (SC11 to SC13) are not built yet; the rest is tested against the fakes and in the simulator, and the macOS and Windows adapters were only type-checked and linted for their targets from Linux, never run.

Deviations: A5 needs macOS 14.2 or later; on 14.0 and 14.1 Muesli cannot tell its own microphone use from another app's, so the end of a call is not detected. The server answers MCP protocol versions up to 2025-06-18.
