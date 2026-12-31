# Changelog

All notable changes to Muesli that you can see or use are listed here, newest first. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses [Semantic Versioning](https://semver.org/) (while the version starts with 0, anything can still change).

## [Unreleased]

### Changed
- macOS: Muesli is now signed and notarised by Apple, so it opens like any other downloaded app, without **Open Anyway** in Privacy & Security. After this update macOS may ask once more for the microphone, system audio and Screen Recording permissions; later updates keep them.

## [0.0.6] - 2026-12-08

### Added
- Pause and resume transcribing: **Pause Transcribing** in the menu, the Pause button next to **Stop and Save** in Muesli's window, or `muesli pause` in the terminal. Muesli lets go of the microphone and the call's audio until you resume, and the transcript shows where it was paused ("Paused until 10:40").
- After 15 minutes paused, Muesli reminds you once, with a **Resume** button. After an hour paused, it stops and saves the transcript.
- `muesli resume`, and `muesli status` and `muesli follow` say when transcribing is paused.
- AI assistants follow Muesli's own guidance when you ask them to summarise a meeting (a one-line TL;DR, the topics, decisions, action items per person and open questions), list its action items, draft a follow-up email or tidy a meeting. After reading a meeting, an assistant gives it a clear title if it had a generic one, sets the attendees and the kind of meeting, adds a **Summary** link when it saved the summary on the web, and tells you what it changed.

### Changed
- Saving a transcript after a call is quicker. Muesli now improves the transcript during the call, a little behind the live text, so lines change to their better version a moment after you see them. After you stop, only the last few seconds are left to improve.
- Improving the transcript is faster: it reuses the language Muesli already heard in the live text instead of working it out again, and it uses a faster way of running the speech model on the graphics card.

### Fixed
- macOS: the time under **Stop and Save** in the menu bar menu now keeps counting while the menu is open, instead of standing still at the moment you opened it.

## [0.0.5] - 2026-12-02

### Added
- The `muesli` command for the terminal: list, read and manage your transcripts (even with Muesli closed), follow the live text, start and stop transcribing, transcribe audio files and take a screenshot. Run `muesli --help`, and `muesli doctor` if something does not work.
- Notes and links on a meeting: an AI assistant (`set_metadata`, `remove_metadata`) or the terminal (`muesli meta set` / `muesli meta remove`) can add named items such as a ticket, a document or the room. They show under the meeting's title in Muesli, where a web address is a link that opens in your browser, and in the exported transcript.
- The README explains how to open Muesli the first time on a Mac (**Open Anyway** in Privacy & Security), since it is not notarised yet.
- Settings has a new **Terminal** section: the **Terminal control** switch (off until you turn it on), a button that installs the `muesli` command (and removes it), and lines to copy for zsh, bash, fish and PowerShell (pick your shell, one set of lines shows).

### Changed
- Settings lists its sections in a new order: General, AI assistants, Screenshots, Vocabulary, Languages, Terminal, Permissions, Transcription, Updates.

## [0.0.4] - 2026-12-01

### Added
- While transcribing, Muesli tells you when it is running behind ("Running behind · about 2 min of speech still to transcribe"), and catches up with longer blocks.
- Screenshots of what is shared in a call, off until you choose them in setup or Settings → **Screenshots**. **When I take one**: while transcribing, use **Take Screenshot** in the menu, the camera button next to **Stop and Save**, or the keyboard shortcut (⌥⇧⌘S on a Mac, Ctrl+Alt+Shift+S on Windows; Settings offers others). **Automatic slide detection**: Muesli also keeps one screenshot of each new slide by itself, and skips videos.
- With Microsoft Teams, Muesli captures the screen you share, or the meeting window while someone else shares. Automatic slide detection skips the meeting window when nobody shares (only video tiles and chat). Without a Teams window, Automatic slide detection watches your screen and Muesli's window says so.
- Screenshots appear among the lines of the transcript in Muesli's window; click one to see it large, and delete one with **Undo**. The exported Markdown shows each at its time, from a folder next to it.
- On a Mac, setup and Settings ask for the Screen Recording permission when you switch screenshots on.
- Muesli reads the text on each screenshot, on your computer, and keeps it with the screenshot in the transcript's JSON file.
- Names and terms on the slides of a meeting help Muesli spell them right in that meeting's transcript. Slide titles count most; headings, menu bars and footers repeated on every slide are left out.
- AI assistants see a meeting's screenshots and the text on them: `get_transcript` lists them, and the new `get_screenshot` shows one. Screenshots an assistant looks at are sent to its provider, like transcripts.

### Changed
- Muesli downloads its models from a fixed version and checks each file's fingerprint before using it, so a changed or tampered file is never used.
- The Claude plugin for Claude Code and Cowork moved to its own repository: install it with `/plugin install muesli --marketplace bdhoine/muesli-claude-plugin`. The Claude Desktop extension in Settings → AI Assistants is unchanged.
- Setup has one more screen, for screenshots: six screens, four steps.
- Settings lists its sections in a new order: General, AI assistants, Screenshots, Vocabulary, Languages, Permissions, Transcription, Updates.
- Settings → Screenshots is a switch, with **Automatic slide detection** and the keyboard shortcut beneath it while screenshots are on. The Screen Recording permission shows once, under Permissions, and says it is only needed for screenshots.

### Fixed
- On Windows, **Connect** for Claude Desktop no longer stops at "Application not found" when nothing on the PC opens the extension file. Muesli shows the file in Explorer and says how to install it from Claude Desktop's own settings.
- On Windows, Muesli finds the packaged version of Claude Desktop, and its extensions and settings file in the folder that version uses.
- Muesli now offers to update its Claude Desktop extension when one from an early build (version 0.1.0) is installed; it was taken for newer and never updated. The extension also lists the new screenshot tool.
- "Allow…" first shows the system's own question; System Settings opens only when you press it again or a permission was refused, instead of both at once.
- On a Mac, Muesli's window no longer stops updating (the live transcript seemed frozen) after you drag it by its title bar.
- Meeting rooms, mailing lists and email addresses from a calendar invite no longer count as attendee names, and "Last, First" names read as "First Last".
- In meetings with many attendees, the names and terms in your vocabulary no longer drop out of what helps Muesli spell them: they always get their share, also while Muesli improves the transcript after the meeting.
- When a transcript or screenshot cannot go to the Trash or Recycle Bin (for example in a network folder), Muesli keeps it and says so, instead of deleting it for good. The same goes for AI assistants deleting a transcript.
- On macOS 26 the strip under the title of Muesli's windows lines up with the window buttons and the title again.

## [0.0.3] - 2026-11-27

### Added
- Setup has a step for your AI assistant: connect Claude Desktop with one button, or see how to add Muesli to Claude Code, Codex, Gemini CLI, VS Code or Cursor.

### Changed
- Settings → Transcription shows **Try again** only on a line whose download failed, instead of a "Download again" button that was always there.

### Fixed
- Setup no longer stops responding to clicks and the language list while the speech model downloads.

## [0.0.2] - 2026-11-27

### Added
- Settings: **Disconnect** for Claude Desktop. If Muesli connected through Claude Desktop's settings file it removes that; for the extension it opens Claude Desktop and shows where to uninstall it.
- Right-click a transcript in the list and choose **Delete…** to delete it; Muesli asks first, and **Undo** still brings it back. Right-click does nothing anywhere else in Muesli's windows.
- Windows: Muesli's window opens when you start Muesli yourself (or open it again while it runs), or Getting started if you have not finished it. The automatic start when you sign in stays in the system tray. Ctrl+, opens Settings.

### Changed
- Settings shows every section at once, in a clearer order: General, Transcription, Languages, Vocabulary, Permissions, AI assistants and Updates. Nothing is folded away any more.
- Settings → Transcription says in plain words what Muesli has ready: speech recognition, extra speed on a Mac's Neural Engine, and working without headphones.
- Optional permissions carry a small "Optional" badge.
- Mac and Windows windows look the same.
- Windows: Muesli's window looks like the Mac version: no toolbar, a Settings gear next to "Transcripts" and a round **Start transcribing** button. The title bar has the window's colour. **Transcribe Audio File…** is in the tray menu, and you can still drop files on the window.
- Windows: a bigger app icon in the taskbar and Start menu, the same size as other apps' icons.

### Fixed
- Windows: a transcript that Muesli or an AI assistant was saving at that moment no longer goes missing from the list for a moment.
- macOS: after you allow the calendar, Settings shows it as allowed straight away instead of still offering **Allow…**.
- Windows: uninstalling with "Delete the application data" ticked now deletes Muesli's settings and downloaded models (not your transcripts), so Getting started shows again after reinstalling.

## [0.0.1] - 2026-11-26

The first release of Muesli, an on-device meeting transcriber for macOS (14.4 or later, Apple Silicon) and Windows.

### Added

**Noticing meetings**
- Muesli lives in the macOS menu bar or the Windows system tray. It notices a meeting from other apps using the microphone, from Teams and, on a Mac, from your calendar, and asks "Looks like a meeting… Start transcribing?". It never starts by itself, and asks only once per call.
- When the call seems to be over, Muesli asks "Stop and save the transcript?". Without an answer within 5 minutes it stops, saves and tells you so. Without notifications, a small Muesli window asks the same questions.

**Transcribing on your computer**
- Whisper Large v3 Turbo transcribes on your own computer; nothing is sent anywhere. Your microphone is labelled "You" and the call audio "Others".
- Live text appears a few seconds after each sentence. When the call is over, Muesli goes over the whole meeting once more, more carefully, and replaces the live text with the better version.
- Without headphones, your microphone's copy of the call is removed, so the others' words show up once, as Others.
- Silence and background noise are never sent to the speech model, so it does not invent text such as "Thank you.".
- The language is picked per stretch of speech from the languages you choose (by default your system's language and English); a short reply keeps the language of what was said before it.
- A **Vocabulary** of names and terms Muesli should spell right; the meeting's title and calendar attendees help too.
- On a Mac, transcription uses the graphics chip and, after an extra download (1.2 GB), Apple's Neural Engine, about three times faster. On Windows, transcription uses the graphics card (Vulkan) when its driver supports it.
- Audio files: **Transcribe Audio File…** in the menu, or drop files (mp3, m4a, wav, flac, ogg) on Muesli's window, with progress and Cancel.

**Transcripts**
- Every meeting becomes a Markdown file and a JSON file in a transcripts folder you choose. The transcript is saved while transcribing, so a crash keeps what was transcribed.
- Muesli's window lists your transcripts, newest first, with the text beside them. Rename a transcript (its files are renamed too) or move it to the Trash or Recycle Bin.
- The menu shows your three latest transcripts with their length, day and start time, and while transcribing, how long it has run (macOS). The menu bar or tray icon shows a red dot while Muesli transcribes.

**Setup and Settings**
- A short setup: welcome, languages, permissions (all on one screen) and done. The speech model downloads while you go through it, and transcribing waits until it is ready.
- Settings on one page: transcripts folder, start at login, languages, vocabulary, AI assistants and, folded away, the speech model and permissions. Permissions are asked only when you press **Allow…**; if that cannot get one, Muesli opens the right page of the system settings.
- Dark mode follows your system.

**AI assistants**
- An MCP server lets AI assistants read your transcripts on your computer: status, list and read transcripts, rename a meeting, set attendees, rename a speaker, delete to the Trash, and read and extend the vocabulary. It cannot start or stop transcribing, and it is off until you switch it on in Settings.
- Claude Desktop connects in one click with Muesli's extension, or through Claude Desktop's settings file for organisations that block extensions. Settings shows how it is connected, and Muesli tells you when Claude Desktop has an older extension.
- Copy-and-paste setup for Claude Code, Codex CLI, Gemini CLI, VS Code (Copilot) and Cursor, and a Claude plugin for Claude Code and Cowork with a skill and a meeting summary template.

**Updates**
- Muesli keeps itself up to date from its GitHub releases: once a day it checks, downloads in the background and offers **Restart to Update**; nothing interrupts a meeting you are transcribing. Only updates signed by Muesli are installed. Settings has **Check for Updates** and a switch to turn automatic checks off; the version and **What's new** sit at the bottom of Settings.

[Unreleased]: https://github.com/bdhoine/muesli/compare/v0.0.6...HEAD
[0.0.6]: https://github.com/bdhoine/muesli/compare/v0.0.5...v0.0.6
[0.0.5]: https://github.com/bdhoine/muesli/compare/v0.0.4...v0.0.5
[0.0.4]: https://github.com/bdhoine/muesli/compare/v0.0.3...v0.0.4
[0.0.3]: https://github.com/bdhoine/muesli/compare/v0.0.2...v0.0.3
[0.0.2]: https://github.com/bdhoine/muesli/compare/v0.0.1...v0.0.2
[0.0.1]: https://github.com/bdhoine/muesli/releases/tag/v0.0.1
