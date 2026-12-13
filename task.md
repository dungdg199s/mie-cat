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

---

# Backlog sau Manifest v2

> Những thứ đã bàn khi chốt Manifest v2 (2026-12-13) nhưng **không làm ở v2**, ghi lại để khỏi sót.
> Kế hoạch v2: `docs/manifest-v2-plan.md`.

## Addon / SDK
- [ ] **Addon khai báo tool cho Claude (MCP):** manifest đã chừa trường `"tools"`; cần runtime JS trong Rust
      (QuickJS, xem phần "Proposed design" ở trên) và gộp tool vào MCP `mie`.
- [ ] Gói nhiều type trong một addon (`"contributes": { skins, gadgets, apps }`).
- [ ] Template Vite / npm để dev dùng thư viện npm rồi build ra thư mục addon.
- [ ] `this.files`: đọc/ghi file nhị phân lớn trong `addon-data\<id>\files\` (quyền `files`).
- [ ] Đọc clipboard (v2 chỉ cho ghi).
- [ ] Chia sẻ dữ liệu giữa các addon (v2: cách ly hoàn toàn).
- [ ] Ghi vào dữ liệu của Mie từ addon (v2: chỉ đọc task/lịch; ghi phải qua tool + thẻ duyệt).
- [ ] Ký số / xác minh tác giả addon.
- [ ] **Autocomplete cho SDK chưa chạy:** TypeScript coi `"/__sdk.js"` là đường dẫn tương đối nên
      `declare module "/__sdk.js"` trong `mie-sdk.d.ts` không có tác dụng. Hướng sửa: import map trong trang
      `/__frame/<id>` (`"mie-sdk"` → `/__sdk.js`, CSP dùng hash) rồi khai báo `declare module "mie-sdk"`; vẫn giữ
      `"/__sdk.js"` cho addon cũ.
- [ ] Gỡ addon mẫu (ginger, mochi, game-2048) giờ không bị cài lại; cần nút "Cài lại mẫu" trong trang Addon.

## UI kit mở rộng (App)
- [ ] Bộ component JS đầy đủ: dialog, tab, list ảo, toast, menu, date picker, form validation.
- [ ] Icon set dùng chung.
- [ ] Hoạt ảnh / chuyển cảnh chuẩn.
- [ ] Tuỳ chọn mở app dạng view trong launcher (`"display": "launcher"`).

## Gadget
- [ ] Nguồn dữ liệu: media đang phát (Windows media session), GPU, nhiệt độ.
- [ ] Một cửa sổ phủ màn hình cho nhiều gadget (tiết kiệm RAM) nếu đo thấy cần.
- [ ] Bố cục / profile gadget (lưu và đổi nhanh cả bộ).
- [ ] **Win+D / "Show desktop":** gadget dùng `always_on_bottom` của Tauri, chưa gắn vào `WorkerW` như
      Rainmeter, nên Win+D có thể ẩn gadget. Thử trên máy thật; nếu cần thì gắn cửa sổ vào `WorkerW` (Win32).
- [ ] Đo RAM thực tế với 5 gadget (mỗi bản một WebView2) rồi chỉnh giới hạn 8 bản / gadget nếu cần.
- [ ] Gadget đổi cỡ được (`gadget.resizable`, `onResize`).

## Theme
- [ ] `src/launcher.css` còn hơn chục màu đặt cứng (vạch kẻ `#f1e8dc`, nền `#f3e9dc`, chữ `#8f4214`,
      `#7a6f65`…) không theo theme: trông lệch khi dùng theme tối. Thay bằng biến (`--line`, `--hover`,
      `--accent`…) hoặc `color-mix()`.

## Menu / cài đặt
- [ ] Menu chuột phải trên con mèo.
- [ ] Phím tắt mở từng app.
- [ ] Kho addon online (danh sách từ GitHub, cập nhật tự động).

## Public MCP
- [ ] Gọi từ máy khác trong LAN (HTTPS + token).
- [ ] Gọi qua Internet (tunnel / reverse proxy).

## Skin
- [ ] Skin lớn hơn 220×200 (cửa sổ thú cưng co giãn, xử lý lại vị trí bong bóng chat).
