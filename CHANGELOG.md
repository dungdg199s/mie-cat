# Changelog

All notable changes to this project are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

## [0.0.1] - 2026-12-12

### Added

- Mie, a hand-drawn SVG cat (now the default skin) with moods: idle (breathing, blinking, ear twitches,
  eyes following the mouse), happy when petted (hearts), alert when something is due ("!") and asleep
  after 10 minutes without activity (Zzz). The Lottie cat stays available as the "Classic" skin.
- `cat-lab.html`, a dev page to preview the cat's moods.
- Moddable cat skins: plain JavaScript classes extending `MieCat` in `%APPDATA%\com.miecat.app\cats\`,
  with moods, mouse tracking and custom actions, running in a sandboxed iframe served by a `miecat://`
  protocol. Includes an SDK, docs (`docs/cat-skins.md`) and the example skin "Ginger".
- Cat picker: click the logo in the launcher to switch cats (live previews) and play the current
  skin's actions; skins also play an action at random when idle.
- Mochi, a new example skin: an anime-style chibi cat (sparkly eyes, pink bow, bell) with happy / star /
  wink / teary / flustered faces, reactions to every event (petting her five times in a row makes her
  shy) and six actions: wave, nya pose, wink, dance, spin, yawn & stretch.
- Skin sounds: skins can play their own `.wav` / `.mp3` / `.ogg` files with
  `this.sound("sounds/purr.wav", { volume })`, following the app's sound switch and volume. Mochi ships
  five original sounds (pop, purr, boing, whoosh, sparkle) wired through an editable `SOUNDS` table.
- `cat-lab.html` can preview plugin skins (`?skin=mochi`) with buttons for their actions.
- Cat size setting (Settings → Cat, 60 %–160 %): scales the desktop cat of every skin live, keeping
  its bottom edge in place; click-through, eye tracking and the speech bubble follow the new size.
- Cat events: the cat reacts to being dragged, hovered and double-clicked, to Claude thinking / talking /
  using a tool / finishing / failing, to tasks being added or done, reminders, break reminders, the time
  of day (bigger pupils and a shorter sleep timer at night) and the launcher opening. Skins get matching
  `onDragStart`, `onHover`, `onChat`, `onTaskDone`, `onTime`, … methods. The example skin is updated on
  upgrade unless you edited it.
- Desktop cat: transparent, always-on-top window with click-through outside the cat, drag to move,
  pet on left-click, tray icon.
- Launcher (Ctrl + Shift + Space): unified search over commands, tasks, events, schedules and history;
  contextual actions for URLs, paths and sentences with a time.
- To-do with natural-language times and reminders (chime, cat alert, Windows notification, snooze).
- Events with reminders before the start time.
- Schedules: remind, open URL, open in VS Code or run a `cmd` command — once, daily, weekdays, weekly or
  every N minutes — with a run log.
- Chat with Mie through the local Claude Code CLI, with Mie's own MCP tools, streamed replies, tool result
  cards with Undo, and session resume.
- Approval cards: commands requested by Claude wait for the user to allow them.
- Settings: language, sound and volume, stretch-break reminder, start with Windows.
- Interface, system prompt and time parsing in English (default), Vietnamese, Chinese and Japanese.
- CC0 sounds and a cat app icon.

### Security

- Strict Content Security Policy and minimal Tauri capabilities.
- Local bridge with a per-launch 256-bit token, constant-time comparison and request size limit.
- `run_command` cannot be called from the webview.

[Unreleased]: https://github.com/dungdg199s/mie-cat/compare/v0.0.1...HEAD
[0.0.1]: https://github.com/dungdg199s/mie-cat/releases/tag/v0.0.1
