# Idea: every feature as a dynamic plugin — and Mie editing itself

> Status: **later** — to try once the app is more mature. Written on 2026-12-11.

## Verdict

| Direction | Feasibility | Recommendation |
|---|---|---|
| Every feature is a **dynamic plugin** (add / change / remove while the app runs) | High | Do it |
| Mie **writes / edits plugins itself** (from chat) | High, given a sandbox + approval card | Do it, after the plugin framework exists |
| Mie **edits its own core** (Rust / TS) and rebuilds | Possible but risky | Dev mode only, off by default |

## Today (why it is not dynamic yet)

- Tools are hard-coded in a `match` in `src-tauri/src/tools.rs` → adding a tool means recompiling.
- Tool screens `src/views/*.ts` are bundled into the exe by Vite → a release build cannot add UI at runtime.
- Good news: the MCP → TCP → app bridge already exists (`mcp.rs`, `bridge.rs`). `tools/list` only needs to
  ask the app for the current list instead of returning a fixed one. Claude CLI restarts for every message,
  so a new plugin is usable from the very next message.

## Proposed design: sandboxed plugins

Each plugin is a folder `%APPDATA%\com.miecat.app\plugins\<name>\`:

```
pomodoro/
  manifest.json   ← name, sidebar icon, version, PERMISSIONS (network: [...], run_command, notify, storage)
  tools.js        ← tool definitions for Claude + logic
  view.html       ← tool screen UI (optional)
  prompt.md       ← instructions appended to the system prompt
```

| Part | Runs in | Why |
|---|---|---|
| Logic & tools | JS inside **QuickJS embedded in Rust** (`rquickjs` crate) | No file, network or command access by default. The app only exposes the host functions the manifest declares: `storage`, `notify`, `remind`, `fetch` (domain allow-list), `runCommand` (always through the approval card) |
| UI | `<iframe sandbox>` inside the launcher, talking via `postMessage` | The plugin cannot reach Tauri directly, only the API the app allows |
| Tools for Claude | The `mie` MCP server merges the tools of all enabled plugins | Still one MCP server, no extra process per plugin |
| Sidebar | Built from manifests | The "Add tool" button from the mockup becomes real |

- To-do, Events and Schedules can gradually become "built-in plugins" so the app dog-foods the plugin API.
- The core keeps: the cat, the launcher, chat, the plugin loader, approval cards.

## Mie writing / editing plugins

1. The user asks: "Mie, make me a Pomodoro tool".
2. Claude writes the plugin into a **draft** folder with a `plugin_draft` tool — never directly into a live plugin.
3. The app checks the draft: valid manifest, JS compiles, tools run against sample input.
4. A **plugin approval card** shows the diff, requested permissions (e.g. "network access:
   api.openweathermap.org") and the dry-run result. The user clicks Install / Don't install.
5. Installed plugins hot-reload without restarting the app. Every change is a version you can roll back to.

A plugin that crashes at runtime is disabled automatically and reported, without affecting the app.

## Editing the core (dev mode, optional)

Open a separate Claude Code session with the repository as the working folder, enable Edit, change code →
`npm run tauri build` → restart.

Problems to solve:

- Only works on a machine with the source code and the toolchain; installed copies elsewhere can't do it.
- A build takes minutes, and a broken build "kills" Mie. It needs:
  - a git commit before every change,
  - automatic rollback when the build or tests fail,
  - replacing the old app only after the new one has started successfully.
- Biggest security risk: content Claude reads on the web could trick it into editing the approval card or
  the permission system itself. So this mode is off by default, enabled manually each time, and every
  change goes through a diff review.

## General risks

- AI-written plugins are still code: sandbox + permissions declared in the manifest + approval step.
  "Claude writes carefully" is not enough on its own.
- Latency: each chat message already spends a few seconds starting the Claude CLI. Sharing one MCP server
  keeps plugins from adding more.
- A "Plugins" screen is needed to see permissions and versions, and to disable or remove each plugin.

## Roadmap

- [ ] **Step 1 — Plugin framework:** manifest, QuickJS loader, dynamic sidebar, dynamic tools via MCP,
      sample Pomodoro plugin. *(the heaviest step)*
- [ ] **Step 2 — Plugin UI:** `view.html` in a sandboxed iframe, per-plugin storage, plugin manager screen.
- [ ] **Step 3 — Mie writes plugins:** draft → checks → approval card (diff + permissions) → hot reload →
      roll back to a previous version. The "Add tool" button opens the chat.
- [ ] **Step 4 — Dev mode that edits the core** *(optional, last)*: git checkpoint, build, automatic rollback.
