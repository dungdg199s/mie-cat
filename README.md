# Mie Cat 🐾

A little black cat that lives on your Windows taskbar. Mie reminds you of tasks and events on time,
runs things on a schedule, and — through **[Claude Code](https://claude.com/claude-code) running on your
own computer** — can chat with you and do small jobs for you (create tasks, open sites or projects, run a
command after you approve it).

Built with **Tauri 2 + TypeScript**. Interface available in **English**, **Tiếng Việt**, **中文** and **日本語**.

![Mie on the desktop](docs/screenshot.png)

## Features

- **A cat on your desktop** — transparent, always on top, click-through everywhere except the cat itself.
  Mie breathes, blinks, twitches its ears, **follows your mouse with its eyes**, purrs with hearts when you
  pet it, hops with a "!" when something is due, and naps (Zzz) when nobody has been around for a while.
  Drag it anywhere.
- **Cat skins you can mod** — click the cat logo in the launcher to pick a cat. Besides Mie and the
  original Lottie cat, skins are plain JavaScript classes (`class MyCat extends MieCat`) in a folder:
  draw your own cat, handle its moods and add **custom actions** (two examples are bundled:
  Ginger, an orange tabby, and Mochi, an anime-style chibi cat with sparkly eyes, a dozen expressions
  and actions like wave, nya pose, wink, dance, spin and yawn). Skins run in a sandbox. See [docs/addons.md](docs/addons.md).
- **Spotlight-style launcher** — press **Ctrl + Shift + Space** anywhere. One search box for commands,
  tasks, events, schedules and the history of everything Mie has done. Type a URL to open it, a path to
  open it in VS Code, or a sentence with a time to add it as a task right away.
- **To-do with reminders** — write naturally: `team meeting at 3:30pm`, `call mom in 30 minutes`,
  `gym tomorrow morning`, `demo next monday 10am` (also works in Vietnamese, Chinese and Japanese).
  When it's due Mie chimes, hops and shows a bubble, plus a Windows notification.
- **Events** — meetings, appointments, birthdays, with a reminder 0 min – 1 day before.
- **Schedules** — let Mie remind you, open a site, open a project or run a `cmd` command on a timer
  (once, daily, weekdays, weekly, every N minutes), with a run log.
- **Chat with Mie** — powered by the Claude Code CLI on your machine. Mie has its own tools (tasks, events,
  schedules, open URL / VS Code, search history, web search) and shows a result card for every action,
  with **Undo** where possible.
- **Interactive pages** — when an answer is something to click or fill in (table, chart, checklist board,
  calculator, quiz…), Mie shows a small page right in the chat, from a template or written by a fast model in
  seconds. Buttons on the page can send the result back to Mie. See [docs/pages.md](docs/pages.md).
- **Mie writes add-ons** — with add-on Dev mode on, ask "make me a countdown gadget" and Mie builds it,
  checks it and opens it; every file it writes needs your OK on an approval card.
- **You stay in control** — Mie can only run a command after you click **Allow** on an approval card.
  Claude Code's own file-editing and shell tools are disabled.
- **Multilingual** — interface and Mie's replies follow the language picked in Settings.

## Requirements

- Windows 10 / 11 (WebView2 is preinstalled on Windows 11)
- [Node.js](https://nodejs.org/) 20+ and [Rust](https://rustup.rs/) (stable, MSVC toolchain) to build
- Optional, for chat: [Claude Code](https://claude.com/claude-code) installed and signed in, with `claude`
  on your `PATH`. Everything except chat works without it.
- Optional: [VS Code](https://code.visualstudio.com/) for the "open in VS Code" action

## Getting started

```powershell
git clone <this repository>
cd mie-cat
npm install
npm run tauri dev
```

Build an installer (`.msi` / `.exe` in `src-tauri/target/release/bundle`):

```powershell
npm run tauri build
```

Run the checks:

```powershell
npm test               # time-parser tests (4 languages)
npm run typecheck
cd src-tauri; cargo clippy --all-targets -- -D warnings; cargo fmt --check
```

## Using Mie

| Action | Result |
|---|---|
| **Ctrl + Shift + Space** | Open Mie with the cursor in the search box |
| **Left-click** the cat | Pet Mie. While Mie is alerting: stop and open what needs your attention |
| **Right-click** the cat | Reopen Mie where you left off |
| Drag the cat | Move it anywhere |
| Tray icon | Left-click shows / hides the cat; the menu opens each tool |
| **Esc** / click outside | Hide the launcher |

In the launcher: **↑ ↓** select, **Enter** run, **Tab** ask Mie (chat), **Esc** clear / close.
The sidebar shows icons only; click the pin button to show labels.

## How the chat works

Mie does not call any API itself. Each chat message runs the **Claude Code CLI** that is already on your
computer, in a dedicated working folder:

```
launcher ──chat_send──▶ Rust ──spawn──▶ claude -p --output-format stream-json --resume <session>
   ▲                                       │  cwd: %APPDATA%\com.miecat.app\claude
   └──── "chat" events (streamed text, tool cards) ◀─┘
                                           │ --mcp-config mcp.json
                                           ▼
                              mie-cat.exe --mcp   (MCP server over stdio)
                                           │ TCP 127.0.0.1:<random port> + random token
                                           ▼
                              running Mie app → tasks, events, schedules, open URL / VS Code,
                                                approval card (waits for you) → run command
```

- Claude Code is started with `--tools WebSearch,WebFetch`, `--strict-mcp-config`,
  `--allowedTools mcp__mie WebSearch WebFetch` and `--permission-mode dontAsk`, so it can only use Mie's
  tools and the web. Its built-in Bash / Edit / Read tools are not available.
- Mie's instructions are passed with `--append-system-prompt-file` in the language you chose
  (`src-tauri/prompts/*.md`).
- `CLAUDE.md` in the working folder is **your** notes for Mie (your name, projects, preferences).
  Open it from Settings → Session folder.
- The conversation continues across launches (`--resume`); use **New session** to start over.

## Data and privacy

Everything is stored locally in `%APPDATA%\com.miecat.app\`:

| File | Content |
|---|---|
| `tasks.json`, `events.json`, `schedules.json` | Your tasks, events and schedules |
| `runs.json` | Last 200 schedule runs |
| `history.json` | Last 500 actions, **including the text of your chat questions** |
| `settings.json` | Settings |
| `cats\` | Cat skins (`<id>\manifest.json` + `cat.js`), plus a README on making your own |
| `claude\pages\` | Interactive pages Mie made (one folder per page; deleted ones in `.trash\`) |
| `claude\` | Claude Code working folder: `CLAUDE.md`, `mcp.json` (contains the per-launch bridge token), current session id |

Mie itself sends nothing over the network. Chat messages are processed by Claude Code under your own
Claude account and its terms. If a file gets corrupted, it is backed up as `*.json.bad-*` before a new one
is created.

See [SECURITY.md](SECURITY.md) for the security model.

## Project structure

| Path | Purpose |
|---|---|
| `src-tauri/src/lib.rs` | Windows, tray, global shortcut, cat click-through, wiring |
| `src-tauri/src/todo.rs`, `events.rs`, `schedule.rs` | Tasks, events, schedules, reminder loop and scheduler |
| `src-tauri/src/tools.rs` | Mie's tools (shared by Claude, the launcher and schedules) |
| `src-tauri/src/approval.rs` | Approval cards: a tool call waits for the user |
| `src-tauri/src/claude.rs` | Runs the Claude CLI, parses stream-json, keeps the session |
| `src-tauri/src/mcp.rs`, `bridge.rs` | `--mcp` stdio server and the local TCP bridge back to the app |
| `src-tauri/src/i18n.rs`, `prompts/` | Rust-side translations and per-language system prompts |
| `src-tauri/src/history.rs`, `settings.rs`, `store.rs` | History, settings, shared JSON store |
| `index.html`, `src/main.ts` | The cat window: dragging, speech bubble, alerts, napping, sounds |
| `src/cat/` | Cat skins: the drawn cat (SVG + CSS moods), the classic Lottie cat, and the host for plugin skins |
| `src/views/cats.ts` | Cat picker (click the logo) with live previews and skin actions |
| `src-tauri/src/addons/` | Add-ons (manifest v2): `miecat://` protocol, list, install from zip, storage, themes |
| `src-tauri/addon-sdk/` | Add-on SDK (`MieAddon`, `MieCat`), its `.d.ts`, templates and the Ginger and Mochi example skins |
| `cat-lab.html` | Dev-only page to preview the cat's moods (`npm run dev` → `/cat-lab.html`) |
| `launcher.html`, `src/launcher.ts` | Launcher: search, chat, navigation |
| `src/views/*.ts` | Tools: to-do, events, schedules, settings |
| `src/i18n.ts` | UI translations (en, vi, zh, ja) |
| `src/timeparse.ts`, `src/time/` | Natural-language time parsing in 4 languages (+ tests) |
| `src/api.ts` | Calls into Rust; in a plain browser it uses mock data so the UI can be previewed |
| `public/sounds/` | Sounds (CC0) |

Code comments are currently mostly in Vietnamese; contributions translating them are welcome.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Ideas for what's next are in [task.md](task.md) (plugin system).

## Credits

Mie (the drawn cat) and the app icon were made for this project. The classic cat animation and the
sounds are by other authors under free licenses — see [CREDITS.md](CREDITS.md).

## License

[MIT](LICENSE) for the source code. Bundled assets keep their own licenses (see [CREDITS.md](CREDITS.md)).

Mie Cat is an independent project and is not affiliated with or endorsed by Anthropic. "Claude" and
"Claude Code" are trademarks of Anthropic.
