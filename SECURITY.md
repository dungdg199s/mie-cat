# Security

Mie can open web pages, open folders in VS Code and — after you approve — run commands on your computer.
This document explains how that is kept under your control, and how to report a problem.

## Reporting a vulnerability

Please **do not open a public issue** for security problems. Use GitHub's
**Security → Report a vulnerability** (private vulnerability reporting) on this repository.
Include steps to reproduce and the version / commit you tested. We aim to reply within a week.

## Security model

### What Claude can do

Chat messages run the Claude Code CLI on your machine with a locked-down configuration
(`src-tauri/src/claude.rs`):

- `--tools WebSearch,WebFetch` — Claude Code's own Bash, Read, Edit, Write… tools are **not** available.
- `--strict-mcp-config --mcp-config mcp.json` — only Mie's MCP server is loaded, not your other MCP servers.
- `--allowedTools mcp__mie WebSearch WebFetch` + `--permission-mode dontAsk` — anything else is refused
  without prompting.
- Working folder: `%APPDATA%\com.miecat.app\claude`.

Mie's tools (`src-tauri/src/tools.rs`) can create / list / complete tasks, create / list / delete events,
create / list / pause / delete schedules, open `http(s)` URLs, open an existing path in VS Code, search
Mie's history and **run a `cmd.exe` command**.

### Approval for commands

- `run_command`, and `create_schedule` with a `run_command` action, **block until you click Allow or Don't
  allow** on an approval card that shows the exact command (`src-tauri/src/approval.rs`). No answer within
  5 minutes counts as "Don't allow".
- The command is run exactly as displayed (via `cmd.exe /S /C`), in your user folder, with a 2-minute limit.
- The UI cannot call `run_command` directly: the `run_tool` command exposed to the webview only allows
  `open_url` and `open_in_vscode`.
- Schedules you create yourself in the Schedules screen run the command you typed without another prompt.

### Local bridge

`mie-cat.exe --mcp` (started by Claude Code) talks to the running app over TCP:

- Listens on `127.0.0.1` only, on a random port.
- Each launch generates a 256-bit token from the OS CSPRNG; it is compared in constant time.
  The token is written to `%APPDATA%\com.miecat.app\claude\mcp.json` so Claude Code can pass it to the
  MCP process.
- Requests are limited to 1 MB per line.

Any program already running as your Windows user can read that file and talk to the bridge — but such a
program could equally run commands itself, so this does not cross a privilege boundary. Calls through the
bridge are always treated as coming from Claude, so they still require approval for commands.

### Webview hardening

- Strict Content Security Policy in production (`src-tauri/tauri.conf.json`): scripts only from the app
  bundle, no remote content, frames only from the `miecat://` skin protocol, no form posts.
- Minimal Tauri capabilities (`src-tauri/capabilities/default.json`): listen to app events and drag the
  cat window. No file-system, shell or opener permissions are granted to the webview.
- Text from Claude, tool results and history is escaped or inserted as text — never as raw HTML.

### Cat skins (plugins)

Skins from `%APPDATA%\com.miecat.app\cats\` are third-party code, so they are isolated:

- Each skin runs in an `<iframe sandbox="allow-scripts">` (opaque origin): no access to the app's
  window, Tauri IPC, cookies or storage of the app.
- The skin page's Content Security Policy only allows resources from the `miecat://` protocol and blocks
  every network request, form and navigation.
- The protocol only serves files inside the skin's own folder (no `..`, absolute paths or links pointing
  outside it).
- A skin can only ask the app to show a short speech bubble, play one of the built-in sounds and report
  its clickable area — all validated and rate-limited by the host (`src/cat/plugin.ts`).

## Known limitations

- **Prompt injection.** Text that Claude reads on the web could try to make it misuse Mie's tools. The
  approval card is your safeguard for commands — read the command, not only the reason Claude gives.
  Opening URLs and creating tasks / events / non-command schedules do not ask for approval.
- **Web tools can send data out.** `WebFetch` / `WebSearch` let Claude contact websites; a malicious page
  could try to make Claude include your data (for example task titles) in a request.
- **Plain-text local data.** Tasks, events, schedules and chat history (`history.json` includes the text of
  your questions) are stored unencrypted in `%APPDATA%\com.miecat.app\`.
- **Skins can still annoy.** A skin can draw anything in its 220 × 200 area, use CPU with heavy
  animations, or show silly speech bubbles. Only install skins you trust; remove a folder to uninstall.
- **Windows only.** Other platforms are not tested.

## Supported versions

Only the latest release / `main` branch receives security fixes.
