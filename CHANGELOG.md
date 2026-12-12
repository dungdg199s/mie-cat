# Changelog

All notable changes to this project are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

### Added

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
