<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/brand/logo/lockup-on-dark.svg">
    <img src="assets/brand/logo/lockup.svg" alt="muesli" width="360">
  </picture>
</p>

<p align="center"><strong>Granola's raw, unbaked cousin</strong></p>

<p align="center">An open-source meeting transcriber for macOS and Windows that runs entirely on your computer.</p>

---

Muesli sits in your menu bar (macOS) or system tray (Windows), notices when a call or meeting starts, and offers to transcribe it. When the meeting is over you have a plain text transcript in a folder. No bot joins your call, no audio leaves your computer, and there is no account to create.

## What it does

- **Notices meetings.** Muesli watches your microphone, and on macOS your calendar too. When a meeting starts or a call is under way, it asks whether to transcribe.
- **Transcribes on your computer.** Speech is turned into text by Whisper running locally. For each stretch of speech it picks the language being spoken from the languages you chose, so a meeting that drifts between Dutch, English and French is fine.
- **Captures both sides without a bot.** Your microphone is labelled "You" and the call audio is labelled "Others". Nobody sees a recorder join.
- **Writes a file and steps aside.** Each meeting becomes a readable Markdown file and a JSON file with the same content. What you do with them is up to you.
- **Knows when the call ends.** When the microphone has been quiet for a minute, Muesli asks whether to stop and save. If you do not answer within 5 minutes, it stops, saves and tells you.
- **Shows what it wrote.** Muesli's window lists your transcripts, newest first, and shows the text, also live while a meeting is being transcribed. Rename or delete a transcript there.
- **Keeps what was shown, if you want.** Muesli can keep screenshots of what is shared in a call: when you take one, or one of every new slide. They sit in the transcript at the moment they were taken. This is off until you choose it.
- **Works with Claude and other AI assistants, if you want.** An assistant can see whether Muesli is transcribing, read your transcripts, and tidy them up: rename a meeting, set the attendees, add notes and links. This is off until you switch it on.
- **Works from the terminal.** The `muesli` command starts and stops transcribing, follows the live text and reads your transcripts.

## Private by design

- Audio is never stored. Only the transcript is written, with screenshots of shared content if you switched them on.
- Transcription happens on your computer. Muesli goes online only to download the speech model (on a Mac also its Neural Engine version) and to check for updates.
- No account, no sign-up, no telemetry.
- Transcripts are ordinary files in a folder you choose.

The one exception is the optional AI assistant connection: a transcript or screenshot an assistant reads is sent to its provider (Anthropic, for Claude), as with anything else you share with it.

Please tell the people you meet with that you are transcribing (and keeping screenshots, if you do), and check your company's policy first.

## Install

Download the latest version from the [Releases page](https://github.com/bdhoine/muesli/releases/latest):

- **macOS 14.4 or later** (Apple Silicon): `Muesli_<version>_aarch64.dmg`. Open it and drag Muesli to **Applications**.
- **Windows 10 or 11** (64-bit): `Muesli_<version>_x64-setup.exe`. It installs for your user account, without asking for an administrator. The `.msi` next to it installs the same app.

After that Muesli keeps itself up to date (see [Updates](#updates)).

**The first time you open it.** Muesli is not yet notarised by Apple or signed with a Windows code-signing certificate, so your computer asks you to confirm once:

- **macOS** blocks it the first time:
  1. Open the `.dmg`. If macOS says it cannot be opened, open **System Settings → Privacy & Security**, scroll down to the message about it and click **Open Anyway**, then confirm with your password or Touch ID.
  2. Drag Muesli to **Applications** and open it from there. macOS blocks the app itself once more: go back to **Privacy & Security**, click **Open Anyway** for Muesli and confirm again.
- **Windows** SmartScreen shows "Windows protected your PC": click **More info**, then **Run anyway**.

You only do this once per install.

| | macOS | Windows |
|---|---|---|
| Lives in | The menu bar | The system tray |
| Other side of the call | System audio recording (one permission) | System audio loopback (no permission) |
| Notices meetings from | Calendar, microphone in use, Teams | Microphone in use, Teams (Windows has no system calendar) |
| Deleted transcripts go to | Trash | Recycle Bin |
| Transcribes on | The GPU (Metal) | The graphics card (Vulkan) when its driver supports it, otherwise the processor |

[Why the two differ](docs/PLATFORMS.md). Want to build Muesli yourself? [CONTRIBUTING.md](CONTRIBUTING.md#build-and-run) explains how.

## First start

A short setup in six screens: a welcome, your languages, the permissions (all on one screen), screenshots (off unless you choose them), your AI assistant and done.

The AI assistant screen turns on "Let AI assistants use Muesli" (you can switch it off there) and, when Claude Desktop is installed, connects it with one button; otherwise it shows how to add Muesli to Claude Code, Codex, Gemini CLI, VS Code or Cursor. **Skip for now** leaves that for Settings.

Muesli uses one speech model, Whisper Large v3 Turbo (574 MB), and a small voice activity model (under 1 MB) that keeps Whisper from inventing text for silence and noise. Both start downloading on the welcome screen, and until they are ready transcribing is switched off and the menu says **Getting Ready**. If the download fails, Settings shows why and the address it tried, with **Try again** on that line.

On a Mac, Muesli then also downloads a version of the speech model for Apple's Neural Engine (1.2 GB), which makes transcribing about three times faster; you can already transcribe while it downloads. The first time it is used, macOS prepares it for your Mac, which takes about a minute and a half; Muesli does that in the background right after the download and at each start, and Settings → Transcription shows how far it is.

On macOS these permissions are asked for, each only when you press **Allow…**:

| Permission | Why | |
|---|---|---|
| Microphone | To transcribe your side of the conversation | Required |
| System Audio Recording | To capture the other side of the call. This is the "System Audio Recording Only" permission: sound only, never your screen or video. | Required |
| Calendar | To notice meetings as they start, and to name the transcript | Optional |
| Notifications | To ask whether to start and stop transcribing (without them a small Muesli window asks) | Optional |
| Screen Recording | To take screenshots of what is shared in a call, only when you switched them on (asked on the Screenshots screen) | Required for screenshots |

On Windows only the microphone needs permission (Settings → Privacy & security → Microphone). Settings → Permissions shows what the system currently allows, with a button to the system settings.

## Screenshots of shared screens

Choose in setup or in Settings → **Screenshots**:

- **Off** (the default): Muesli takes no screenshots.
- **When I take one**: while Muesli transcribes, take a screenshot with **Take Screenshot** in the menu, the camera button next to **Stop and Save** in Muesli's window, or the keyboard shortcut (⌥⇧⌘S on a Mac, Ctrl+Alt+Shift+S on Windows; Settings offers others, or none). It works from any app. A small note in Muesli's window confirms it.
- **Automatic slide detection**: the same, and Muesli also keeps one screenshot of each new slide by itself. It waits until a slide has stayed on screen for two seconds, keeps each slide once (also when the presenter goes back to it), and skips videos and anything else that keeps moving.

What is captured: while you share in Microsoft Teams, the screen you share; while someone else shares, Teams' meeting window; without a Teams window, the screen you are working on (with **Automatic slide detection**, Muesli's window then says "Taking screenshots of your screen", since anything on it can be kept). Muesli's own windows stay out of the picture on a Mac. Content that apps protect from capture comes out black and is skipped.

Muesli reads the text on each screenshot, on your computer, from the full-resolution picture and with your vocabulary's names in mind (Vision on a Mac; on Windows, the text recognition that comes with your display language). The screenshot is then stored at up to 1920 pixels wide to save space. The text is kept with the screenshot in the transcript's JSON file, and the names and terms on the latest slides help Muesli spell them right in that meeting (they are not added to your vocabulary).

Screenshots are JPEG files kept with the meeting. In the transcript files they sit in a folder next to the Markdown file, and the Markdown shows each one at its time. Muesli's window shows them among the lines; click one to see it large, and delete one there (or right-click it) if you do not want to keep it: it goes to the Trash, and **Undo** brings it back for a few seconds. Deleting a transcript deletes its screenshots too.

On a Mac this needs the **Screen Recording** permission, asked only when you press **Allow…**. macOS may ask from time to time whether Muesli may keep recording the screen; that is macOS, for every app that captures the screen. Windows asks for no permission.

## Audio files

Besides live calls, Muesli transcribes recordings you already have (mp3, m4a, wav, flac, ogg). Use **Transcribe Audio File…** in the menu, or drop the files on Muesli's window. Their progress shows at the top of the list, with Cancel. Muesli never moves or deletes your audio files, and nothing leaves your computer.

## What you get

One pair of files per meeting, in `~/Documents/MeetingTranscripts/` unless you choose another folder:

```
2026-11-10_1430_Weekly-sync.md
2026-11-10_1430_Weekly-sync.json
2026-11-10_1430_Weekly-sync screenshots/    (only when screenshots are on)
```

```markdown
# Weekly sync

- Started: 2026-11-10T14:30:00Z
- Ended: 2026-11-10T15:02:00Z
- Duration: 32 min
- Source: calendar
- Attendees: Ann, Bob
- Metadata:
  - Ticket: https://example.com/tickets/42

## Transcript

[00:00] **You**: Shall we start with the roadmap?

[00:04] **Others**: Yes. Two things changed since last week.

![Screenshot 00:06](<2026-11-10_1430_Weekly-sync screenshots/001.jpg>)
```

If Muesli is quit or your computer restarts in the middle of a meeting, the part that was already transcribed is saved the next time Muesli opens.

## Using Muesli

Muesli lives in the menu bar (macOS) or the system tray (Windows) and starts when you log in. Starting it yourself on a Mac, from Applications or Spotlight, also opens its window, which has a Settings button (⌘,).

1. When a meeting starts, a notification asks: **Looks like a meeting: Weekly sync. Start transcribing?** Muesli never starts by itself. If notifications are off, a small Muesli window asks instead.
2. While Muesli transcribes, its icon shows a red dot and the menu shows **Transcribing · Weekly sync** with **Stop and Save**. Muesli's window shows the text as it grows, a few seconds after each sentence, with "Listening" below the last line.
3. When the call is over, Muesli asks whether to stop and save. The transcript appears in your folder, in Muesli's window and among the three latest transcripts in the menu.

The menu: **Start Transcribing** (or **Stop and Save**, and **Take Screenshot** when screenshots are on), **Open Muesli**, **Transcribe Audio File…**, your three latest transcripts under **Recent Transcripts**, each with its length, day and start time ("32 min · Today 14:30"; while transcribing, **Stop and Save** shows how long it has run, on a Mac), **Settings…** (⌘,) and **Quit Muesli** (⌘Q); on a Mac each item has an icon. On Windows a left click on the tray icon opens Muesli's window and a right click shows the menu. On a Mac, Muesli has a Dock icon only while one of its windows is open.

**Muesli's window** lists your transcripts, newest first, with the one being transcribed at the top. Choose one to read it. A finished transcript can be renamed (its files are renamed too) or deleted: it goes to the Trash (Recycle Bin on Windows), and **Undo** brings it back for a few seconds. You can also right-click a transcript in the list and choose **Delete…**; Muesli asks before deleting. A round **Start transcribing** button sits in the corner of the window, and the gear next to "Transcripts" opens Settings (also ⌘, on a Mac, Ctrl+, on Windows).

**Settings** is one page, every section in view: **General** (transcripts folder, start at login), **AI assistants** (Claude Desktop with Connect or Disconnect, and the setup for other apps), **Terminal** (the Terminal control switch, installing the `muesli` command, lines for your shell), **Screenshots** (a switch for screenshots of shared screens and, while it is on, **Automatic slide detection** and the keyboard shortcut), **Vocabulary**, **Languages**, **Permissions** (optional ones carry a small badge), **Transcription** (what Muesli has ready: speech recognition, extra speed on a Mac's Neural Engine, and working without headphones) and **Updates**, with the version at the foot.

By default Muesli listens for your computer's language plus English. Add the other languages your meetings use in Settings, and **Reset** goes back to the default. Keep the list short: the fewer languages, the fewer mistakes.

## Updates

Muesli keeps itself up to date. Thirty seconds after it starts, and once a day after that, it asks GitHub whether a newer version of Muesli has been released, and downloads it in the background. Only finished releases count, never test versions, and Muesli never goes back to an older version. An update is installed only if it carries Muesli's signature; anything else is thrown away. GitHub sees your IP address when Muesli checks; nothing else is sent.

When an update is ready, the menu's first item says **Restart to Update to <version>**, the menu bar or tray icon gets a small green dot, Muesli's window shows a banner (with **Restart**, **What's new** and **Not now**) and you get one notification. While Muesli transcribes a meeting, imports an audio file or downloads the speech model, all of that waits until it is done. **Restart** installs the update and opens the new version; quitting Muesli with an update ready installs it too. On Windows the update runs the installer for your user account, without asking for an administrator.

The foot of Settings shows your version with **What's new**; Settings → General has **Check for Updates** with when Muesli last checked and the switch **Check for updates automatically**. After an update Muesli tells you once, with **What's new**. On a Mac, macOS may ask for the microphone and system audio permissions (and Screen Recording, when screenshots are on) again after an update (Muesli is not signed with an Apple certificate yet); if so, Muesli opens the permissions screen for you.

## Muesli and AI assistants

Muesli speaks the Model Context Protocol (MCP), so Claude and other assistants (Claude Code, Codex, Gemini CLI, VS Code, Cursor) can read it. Switch on **Let AI assistants use Muesli** in Settings, then ask things like:

- "Is Muesli transcribing right now?"
- "Is the transcript of my last meeting ready?"
- "Summarise this morning's weekly sync and list the action items."

Everything stays on your computer: the assistant starts Muesli's MCP server itself and talks to it directly, and nothing is exposed to the network. Claude Desktop gets Muesli as an extension, with its name and icon, in one click (if Windows has nothing that opens the extension file, Muesli shows it and says how to install it from Claude's settings), and when a new version of Muesli comes with a newer extension, a notification and a banner in Muesli's window offer the update. For the other assistants, Settings shows the command or config to copy. On your phone there is no direct connection, but a Claude conversation started on your computer syncs to the Claude app.

Assistants can read transcripts, look at a meeting's screenshots with the text on them, and manage finished meetings: rename them, set attendees, add notes and links (a ticket, the meeting's document), rename speakers and delete them (deleted files go to the Trash). Notes and links show under the meeting's title in Muesli; click a link to open it in your browser. They can also add names and terms to Muesli's vocabulary; with the [Claude plugin](https://github.com/bdhoine/muesli-claude-plugin), Claude does that when you correct a misheard name. They cannot start or stop transcribing, and they have to ask: Muesli cannot notify a conversation when a transcript is ready. What an assistant reads, screenshots included, is sent to its provider.

Muesli also tells assistants how to work with a meeting, so every summary has the same shape. Ask your assistant to summarise a meeting (a one-line TL;DR, the topics, decisions, action items per person and open questions), list its action items, draft a follow-up email (a draft, never sent) or tidy a meeting, and it first asks Muesli for its guidance (the `get_guidance` tool). After reading a meeting, the assistant gives it a clear title if it had a generic one, and sets the attendees and the kind of meeting (1:1, standup, customer call…). If it saved the summary somewhere with a web address, such as a wiki page, it adds a **Summary** link under the meeting's title in Muesli. Then it tells you in one line what it changed.

Setup steps are in [docs/CLAUDE_SETUP.md](docs/CLAUDE_SETUP.md).

**Plugin.** For Claude Code and Cowork there is a Claude plugin, in its own repository: [muesli-claude-plugin](https://github.com/bdhoine/muesli-claude-plugin). It starts the `muesli-mcp` server of the installed app (it needs Node.js) and teaches Claude how to use its tools.

## Terminal

The `muesli` command does from a shell what the app does with its windows: start and stop transcribing, follow the live text, transcribe audio files, take a screenshot, and list, read and manage your transcripts.

**Install it** in Settings → **Terminal** with **Install**. On a Mac that links `~/.local/bin/muesli` to the command inside Muesli (if `~/.local/bin` is not on your PATH, Settings shows the line to add to your shell's startup file); on Windows it adds Muesli's command folder to your user `Path`. **Remove** undoes exactly that, and it keeps working after updates. Or copy the lines for zsh, bash, fish or PowerShell from the same section. `muesli completions zsh` (or `bash`, `fish`, `powershell`) prints completions.

Two switches in Settings decide what the command may do:

- **Let AI assistants use Muesli** (AI assistants): needed to list, read and manage transcripts and for `status` and `follow`. Those work from your files, even with Muesli closed.
- **Terminal control** (Terminal, off until you turn it on): needed to `start`, `stop`, `pause`, `resume`, `import` and take a `screenshot`. Muesli has to be running; the command never opens it. Turning it on lets any program on this computer that can run `muesli` start and stop transcribing. The command never asks for a permission and never changes a setting.

```sh
muesli list                          # newest first; --limit, --since, --state
muesli get 7F3A…                     # a transcript (Markdown); --json for JSON
muesli start --title "Weekly sync" --follow   # prints the meeting id, then the live text
muesli follow                        # the live text; Ctrl+C only stops following
muesli pause                         # lets go of the microphone and the call's audio; muesli resume goes on
muesli stop                          # saves; prints the id and the transcript's path
muesli import call.m4a --follow      # transcribe an audio file, with progress
muesli rename 7F3A… "Roadmap"        # also: attendees, speaker, vocabulary, delete
muesli meta set 7F3A… Ticket https://example.com/42   # a note or link under the title; meta remove to drop it
muesli doctor                        # checks that everything is in place
```

Every command takes `--json` (`follow` then prints one JSON event per line). Exit codes: 0 success, 1 refused or failed, 2 wrong usage; messages go to stderr. Management calls are noted in `audit.log` with the source `cli`.

## Good to know

- Speakers are "You" and "Others". Muesli does not tell the other participants apart.
- Headphones are not needed. Without them your microphone also hears the call from the speakers; Muesli removes that copy before transcribing, so the others' words appear once, as Others, even when you talk at the same time.
- Muesli goes over the meeting once more, in longer stretches and more carefully, and replaces the live text with the better version. It does this during the call, a little behind the live text: when someone pauses for a moment, the lines before the pause are improved, so you may see them change. When the call is over, only the last stretch is left, and the menu shows how far it is ("Improving the transcript… 40%"). On a slower computer that cannot keep up, more is left for the end. Starting the next meeting stops it and keeps the live text for what was not improved yet.
- Settings has a **Vocabulary**: names and terms Muesli should spell right (people, products, jargon). The meeting's title and the calendar attendees are used too.
- Text appears a few seconds after each sentence. During a long stretch without a pause it comes every ten seconds or so, and on a slower computer in larger steps, up to thirty seconds.
- Meetings in your calendar are recognised when they have other attendees or a Teams, Zoom, Google Meet or Webex link.
- On Windows, meetings are noticed from other apps using the microphone and from Teams. There is no calendar detection, because Windows has no system calendar that apps can read; an in-person meeting has to be started by hand. [Why the two apps differ](docs/PLATFORMS.md).
- **Pause** (in the menu, next to **Stop and Save** in Muesli's window, or `muesli pause`) lets go of the microphone and the call's audio, so nothing is heard until you **Resume**. The transcript shows where it was paused. After 15 minutes Muesli reminds you once; after an hour paused it stops and saves the transcript.
- Muesli transcribes. It does not summarise or write notes; that is what the files, and Claude, are for.

## Status

Muesli is young. Transcription works and has been tested on real meetings. The app for macOS and Windows, its window, setup and Settings are newer and have had less testing on real machines; [docs/PLATFORMS.md](docs/PLATFORMS.md#3-same-by-design-verification-status) lists what has been checked on each. Please [report what breaks](https://github.com/bdhoine/muesli/issues).

## Changelog

What changed in each version is in [CHANGELOG.md](CHANGELOG.md).

## Contributing

Bug reports and pull requests are welcome. [CONTRIBUTING.md](CONTRIBUTING.md) covers building, testing and how the code is organised.

## License

[MIT](LICENSE).

Muesli bundles [LocalVQE](https://github.com/localai-org/LocalVQE) (Apache-2.0) for echo cancellation and, on Windows, the [Vulkan loader](https://github.com/KhronosGroup/Vulkan-Loader) (Apache-2.0 and MIT); their licences ship with the app.
