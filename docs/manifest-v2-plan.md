# Manifest v2: kế hoạch triển khai

> Trạng thái: **đã làm đủ 4 giai đoạn** (MCP công khai: xem `docs/public-mcp.md`). Viết ngày 2026-12-13 từ bộ câu hỏi đã chốt
> (artifact "Manifest v2 câu hỏi"). Phần chưa làm ở v2 được ghi trong `task.md`, mục "Backlog sau Manifest v2".

## Quyết định đã chốt

| Mảng | Quyết định |
|---|---|
| Phạm vi | 4 giai đoạn: (1) nền tảng, (2) App, (3) Gadget, (4) Public MCP. Mỗi giai đoạn một nhánh / PR. |
| Manifest | `"manifestVersion": 2`, `type` gồm `skin`, `gadget`, `app`, `theme`. Mỗi gói một type. Thiếu `manifestVersion` = v1 = skin. |
| Module / asset | Import CSS và JSON, `fetch()` file của chính addon, helper asset, thêm định dạng file. |
| SDK | Class gốc `MieAddon` → `MieCat`, `MieGadget`, `MieApp`. API chung: storage, settings, notify, theme, events, clipboard (chỉ ghi). |
| Quyền | Khai báo trong manifest, gom thành **bộ quyền**, hỏi người dùng khi cài / mở lần đầu. |
| Công cụ dev | Lab chung, file `.d.ts`, lệnh tạo template, hot reload. |
| Gadget | Dính desktop (tuỳ chọn luôn trên cùng), nhiều bản, mỗi bản một cửa sổ, click được + kéo bằng tay cầm, form cài đặt sinh từ schema. Dữ liệu: đồng hồ, CPU/RAM/ổ đĩa/mạng, pin, fetch domain khai báo, task/lịch của Mie. |
| App | Cửa sổ riêng, khung + UI kit chung, kích thước theo manifest, gọi được con mèo qua API. |
| Menu | Menu khay + rail launcher. Một trang quản lý addon có tab. Thư mục `addons\`. Cài từ zip, kéo thả zip, copy thủ công. |
| Public MCP | Client trên cùng máy, stdio + Streamable HTTP, chọn từng tool (mặc định an toàn), token cho từng client, ghi nguồn `external:<client>`. |
| Tương thích | Skin v1 chạy y nguyên. Có cơ chế migrate có hỏi người dùng. Giữ giới hạn skin 220×200. |
| Addon mẫu | App 2048, gadget đồng hồ, gadget CPU/RAM, skin catgirl. |

## Kiến trúc chung

```
%APPDATA%\com.miecat.app\
  addons\<id>\            ← gói cài đặt (manifest.json + mọi file), có thể bị ghi đè khi cập nhật
  addon-data\<id>\        ← dữ liệu, không mất khi cập nhật / cài lại
    storage.json            this.storage
    settings.json           cài đặt người dùng (theo schema)
    instances\<n>.json      riêng từng bản gadget (vị trí, cài đặt)
  addons.json             ← trạng thái: bật/tắt, quyền đã cấp, phiên bản, các bản gadget đang mở
  cats\                   ← thư mục cũ, vẫn đọc để tương thích (xem 1.2)
```

- **Mọi addon chạy trong `<iframe sandbox="allow-scripts">`** (origin rỗng), giống skin hiện nay. Addon không gọi
  Tauri; chỉ nói chuyện với host qua `postMessage`.
- **Host** là trang nằm trong bundle Vite của app: cửa sổ mèo (skin), `addon-app.html` (app),
  `addon-gadget.html` (gadget). Host gắn id addon dựa vào iframe gửi tin, không tin id addon tự khai.
- **Kiểm tra quyền ở Rust**, không chỉ ở host: mọi lệnh `addon_*` nhận id addon, tra `addons.json` xem quyền đã cấp.
- SDK có thêm lớp **RPC** (yêu cầu có id → Promise trả lời). Hiện SDK chỉ gửi tin một chiều.

### Manifest v2 mẫu

```jsonc
{
  "manifestVersion": 2,
  "type": "app",                     // skin | gadget | app | theme
  "id": "game-2048",                 // tuỳ chọn; mặc định = tên thư mục
  "name": { "en": "2048", "vi": "2048" },
  "version": "1.0.0",
  "author": "Mie",
  "description": "…",
  "icon": "icon.svg",
  "entry": "index.js",               // mặc định: skin → cat.js, app/gadget → index.js, theme → theme.css
  "minAppVersion": "0.1.0",
  "permissions": ["storage", "notify"],
  "window": { "width": 420, "height": 520, "resizable": true, "minWidth": 320, "minHeight": 420 },  // app
  "gadget": { "width": 200, "height": 120, "layer": "desktop", "dragHandle": "[data-drag]" },        // gadget
  "settings": [                      // app / gadget: app tự vẽ form
    { "key": "city", "type": "string", "label": { "en": "City", "vi": "Thành phố" }, "default": "Hanoi" },
    { "key": "h24", "type": "boolean", "label": "24h", "default": true }
  ],
  "tools": []                        // CHỪA SẴN, chưa dùng ở v2 (xem Backlog)
}
```

### Bộ quyền

Người dùng không thấy danh sách quyền kỹ thuật. App gom quyền thành **bộ** có tên dễ hiểu và hiện trên màn hình xác nhận.

| Bộ quyền (hiện cho user) | Quyền trong manifest | Mặc định |
|---|---|---|
| Lưu dữ liệu của addon | `storage` | tự cấp, không hỏi |
| Hiện thông báo / gọi con mèo | `notify`, `cat` | tự cấp |
| Ghi clipboard | `clipboard` | hỏi |
| Thông tin hệ thống (CPU, RAM, ổ đĩa, mạng, pin) | `system`, `battery` | hỏi |
| Kết nối mạng tới: api.x.com, … | `network:<domain>` | hỏi, liệt kê từng domain |
| Đọc việc cần làm và lịch của Mie | `mie:tasks`, `mie:events` (chỉ đọc) | hỏi |

- Hỏi khi cài và khi mở lần đầu nếu chưa cấp. Lưu vào `addons.json`.
- Bản cập nhật xin thêm quyền thì hỏi lại phần mới. Thu hồi được trong trang quản lý.
- Gọi API chưa được cấp quyền → SDK trả lỗi `PermissionDenied`, không treo.

### Storage (đọc / ghi dữ liệu)

```js
const best = await this.storage.get("best", 0);
await this.storage.set("best", 4096);
await this.storage.remove("best"); await this.storage.keys(); await this.storage.clear();
this.storage.onChange((key, value) => {});        // cửa sổ khác của cùng addon ghi
this.settings.city; this.onSettings(s => {});     // chỉ đọc
this.instance.storage                              // gadget: riêng từng bản
```

- Rust ghi atomic (file tạm rồi đổi tên), gom lần ghi liên tiếp, khoá theo addon.
- Giới hạn: khoảng 5 MB / addon, 1 MB / giá trị; vượt thì trả lỗi.
- Gỡ addon: hỏi có giữ dữ liệu không. Trang quản lý hiện dung lượng, có nút xoá dữ liệu.

---

## Giai đoạn 1: Nền tảng (manifest v2, SDK, quản lý addon)

Nhánh đề xuất: `feat/manifest-v2-core`.

### 1.1 Manifest v2 và loader (Rust)
- Đổi `catskins.rs` thành module `addons/` (`manifest.rs`, `protocol.rs`, `store.rs`, `install.rs`, `migrate.rs`).
- Parse manifest: v1 (thiếu `manifestVersion`) → `type: skin`, entry `cat.js`, giữ giới hạn 220×200.
  v2 kiểm tra `type`, `entry` theo type, kích thước theo type, `permissions` hợp lệ, `minAppVersion`.
- Addon lỗi manifest vẫn hiện trong trang quản lý với lý do lỗi (không biến mất im lặng như hiện nay).
- Lệnh Tauri: `list_addons(type?)`, `set_addon_enabled`, `uninstall_addon`, `grant_permissions`, `addon_storage_*`,
  `addon_settings_*`.

### 1.2 Thư mục `addons\`
- Lần chạy đầu sau khi cập nhật: chuyển skin trong `cats\` sang `addons\` (copy rồi đánh dấu, không xoá ngay);
  vẫn đọc `cats\` trong vài bản để an toàn. `install_examples` ghi mẫu vào `addons\`.
- Setting `cat_skin` giữ nguyên id nên người dùng không mất skin đang chọn.

### 1.3 Giao thức `miecat://`
- Đường dẫn mới `/addons/<id>/<path>`; giữ `/skins/<id>/...` làm alias cho skin v1.
- `/__frame/<type>/<id>` sinh trang frame theo type; `/__boot/<id>.js` import đúng class SDK.
- CSP của frame: thêm `connect-src http://miecat.localhost/addons/<id>/` để `fetch()` được file của chính addon,
  không mở mạng ngoài (mạng ngoài đi qua proxy Rust ở giai đoạn 3).
- Import CSS / JSON: dùng import attributes của Chromium (`with { type: "css" }` / `"json"`), MIME đã đúng.
  Kiểm tra trên WebView2 thật trước khi ghi vào tài liệu.
- Thêm MIME: `woff`, `ttf`, `otf`, `mp4`, `webm`, `avif`, `ico`, `txt`, `md`.

### 1.4 SDK
- `mie-cat-sdk.js` tách thành các module dưới `/__sdk/` (`core.js`, `cat.js`, `app.js`, `gadget.js`, `ui.css`);
  `/__sdk.js` vẫn export `MieCat` + `boot` như cũ để skin v1 không phải sửa.
- `MieAddon`: `ctx`, `lang`, `text()`, `sound()`, `preload()`, `asset(path)`, `css(path)`, `svg(path)`,
  `storage`, `settings` + `onSettings`, `notify(text)`, `theme` + `onTheme`, `on(event, cb)` (task/nhắc việc/chat),
  `clipboard.write(text)`, `call()` RPC nội bộ.
- `MieCat extends MieAddon`: giữ nguyên API hiện tại.
- Host TS: `src/addons/host.ts` (broker chung cho mọi type), `plugin.ts` dùng lại broker này.

### 1.5 Trang quản lý addon (launcher)
- Thay trang "Mèo" bằng trang **Addons** có tab Skin / Gadget / App / Theme: tên, phiên bản, tác giả, quyền,
  dung lượng dữ liệu, bật/tắt, gỡ, mở thư mục, xoá dữ liệu, migrate (1.7).
- Rail launcher: thêm mục **Apps** và **Gadgets** (danh sách nhanh để mở / bật). Mục Addons nằm cạnh Settings.
- Menu khay: submenu **Apps** (mở app) và **Gadgets** (bật/tắt từng bản), dựng lại khi danh sách addon đổi.
  (Submenu có mục khi giai đoạn 2 / 3 xong; giai đoạn 1 chỉ dựng khung.)

### 1.6 Cài addon
- Từ file `.zip` (nút "Cài từ zip") và kéo thả zip vào launcher; copy thư mục thủ công vẫn chạy.
- Kiểm tra: chặn zip-slip, giới hạn dung lượng / số file, có đúng một `manifest.json` (gốc hoặc trong một thư mục con),
  id hợp lệ, trùng id thì hỏi cập nhật / ghi đè. Hiện màn hình xác nhận bộ quyền trước khi giải nén vào `addons\`.
- Cần thêm crate `zip`.

### 1.7 Migrate có hỏi
- Bảng migration trong app: `v1-to-v2` (sau này `v2-to-v3`…).
- Khi phát hiện addon có `manifestVersion` cũ hơn bản hiện hành **và** app có migration tương ứng: trang Addons hiện
  thẻ "Có thể chuyển sang v2" và hỏi người dùng. Không tự migrate.
- `v1-to-v2`: sao lưu `manifest.json` → `manifest.v1.json`, thêm `"manifestVersion": 2, "type": "skin"`,
  giữ `entry` / kích thước. Không sửa code JS. Có nút hoàn tác (khôi phục bản sao lưu).
- Nếu chưa migrate, skin v1 vẫn chạy y nguyên.

### 1.8 Theme (type thứ 4, nhỏ)
- `entry: theme.css` chỉ được khai báo biến CSS trong danh sách cho phép (`--bg`, `--fg`, `--accent`…), không JS.
- Áp vào launcher, khung app và UI kit. Chọn theme trong Settings. Làm cuối giai đoạn 1 hoặc cùng UI kit ở giai đoạn 2.

### 1.9 Công cụ dev
- `addon-lab.html` (mở rộng `cat-lab.html`): nạp addon bất kỳ type, giả lập sự kiện, đổi theme / ngôn ngữ, xem log RPC.
- `mie-sdk.d.ts` cài kèm vào `addons\` cạnh README; addon dùng qua JSDoc `/// <reference path="../mie-sdk.d.ts" />`.
- Nút "Tạo addon mới" trong trang Addons: chọn type → sinh thư mục mẫu → mở thư mục.
- Hot reload: bật trong Settings (chế độ dev), Rust theo dõi `addons\` (crate `notify`) → nạp lại addon đã đổi.
- Tài liệu `docs/addons.md` thay `docs/cat-skins.md` (giữ phần skin v1).

**Xong giai đoạn 1 khi:** ginger, mochi, catgirl chạy y nguyên; skin v2 dùng `import css`, `fetch()` JSON,
`this.storage`; cài được skin từ zip với màn hình quyền; migrate v1→v2 có hỏi và hoàn tác được; CI xanh.

---

## Giai đoạn 2: App

Nhánh đề xuất: `feat/manifest-v2-app`.

- **Cửa sổ:** `WebviewWindowBuilder` nhãn `app-<id>`, trang host `addon-app.html` (thanh tiêu đề Mie: icon, tên,
  thu nhỏ, đóng, theo theme) + iframe sandbox chứa app. Một app một cửa sổ; mở lại thì focus. Kích thước / giới hạn /
  resizable theo `window` trong manifest; nhớ vị trí + cỡ trong `addon-data`.
- **Capabilities:** thêm `app-*` vào `capabilities/default.json` chỉ với quyền tối thiểu (kéo cửa sổ, sự kiện).
- **SDK `MieApp`:** `mount()`, `onShow/onHide`, `onClose()` (trả `false` để hỏi trước khi đóng), `setTitle()`,
  `this.cat.say(text)`, `this.cat.mood("happy", ms)`, `this.cat.action(id)` (giới hạn tần suất).
- **UI kit:** `/__sdk/ui.css`: token màu theo theme, nút, input, select, checkbox, thẻ, tab, danh sách, dialog đơn giản.
  Thứ có thể phát triển sau: xem Backlog "UI kit mở rộng".
- **Menu:** submenu Apps ở khay + mục Apps trong rail có danh sách app đã bật.
- **Mẫu:** app **2048** (bàn phím + vuốt, điểm cao lưu bằng `storage`, đạt 2048 thì mèo vui).
- Theme (1.8) nếu chưa làm.

**Xong khi:** 2048 cài từ zip, mở từ khay / rail, nhớ cỡ cửa sổ và điểm cao, mèo phản ứng, đổi theme thì khung đổi theo.

---

## Giai đoạn 3: Gadget

Nhánh đề xuất: `feat/manifest-v2-gadget`.

- **Cửa sổ mỗi bản:** nhãn `gadget-<id>-<n>`, trong suốt, không viền, `skipTaskbar`, host `addon-gadget.html`.
- **Lớp:** mặc định nằm dưới mọi cửa sổ (Win32 `SetWindowPos(HWND_BOTTOM)`, giữ lại khi được focus); tuỳ chọn
  "luôn trên cùng". Cần thử nghiệm hành vi với Win+D / "Show desktop" (Rainmeter gắn vào `WorkerW`): **spike trước**.
- **Tương tác:** click vào nội dung; kéo bằng vùng `dragHandle` khai báo trong manifest (host gọi `startDragging`).
  Menu chuột phải của host: cài đặt, khoá vị trí, luôn trên cùng, thêm bản mới, đóng bản này.
- **Nhiều bản:** mỗi bản có `instances\<n>.json` (vị trí, cài đặt, lớp). Mở lại app thì khôi phục các bản đang bật.
- **Form cài đặt:** sinh từ `settings` trong manifest (string, number, boolean, select, color), mở trong launcher.
- **Nguồn dữ liệu (Rust, theo quyền):**
  - Đồng hồ / ngày: chạy trong iframe, không cần quyền.
  - `system`: crate `sysinfo`, một bộ đếm chung trong Rust, gadget đăng ký nhận (`this.system.subscribe(["cpu","ram"], 1000, cb)`).
  - `battery`: Win32 `GetSystemPowerStatus` (crate `windows`).
  - `network:<domain>`: `this.fetch(url)` qua proxy Rust (crate `ureq` hoặc `reqwest`), chỉ domain khai báo,
    chỉ HTTPS, giới hạn kích thước phản hồi và tần suất.
  - `mie:tasks`, `mie:events`: đọc danh sách + nhận sự kiện thay đổi.
- **SDK `MieGadget`:** `mount()`, `onSettings()`, `onResize()`, `instance` (id, storage), `system`, `fetch`, `mie`.
- **Menu:** submenu Gadgets ở khay (bật/tắt từng bản, "Ẩn tất cả gadget") + mục Gadgets trong rail.
- **Mẫu:** gadget **đồng hồ** (múi giờ trong cài đặt, chạy nhiều bản) và **CPU/RAM**.
- Hiệu năng: mỗi cửa sổ là một WebView2; đo RAM với 5 gadget, ghi khuyến nghị vào tài liệu.

**Xong khi:** hai đồng hồ hai múi giờ + một CPU/RAM chạy cùng lúc, nằm dưới cửa sổ, kéo bằng tay cầm,
khôi phục vị trí sau khi khởi động lại, màn hình bộ quyền hiện khi mở lần đầu.

---

## Giai đoạn 4: Public MCP ✅

Nhánh: `feat/public-mcp`. Hướng dẫn dùng: `docs/public-mcp.md`. Khác plan: cổng HTTP mặc định 47821; tool
`list_schedules` (chỉ đọc) tắt sẵn nhưng không cần duyệt; client gọi tối đa 60 lần mỗi phút.

- **Cài đặt → MCP công khai:** công tắc (mặc định tắt), danh sách tool với từng ô bật/tắt, danh sách client.
- **Tool mặc định an toàn:** bật sẵn `list_tasks`, `create_task`, `complete_task`, `list_events`, `create_event`,
  `search_history`. Tắt sẵn `run_command`, `open_url`, `open_in_vscode`, các tool schedule, `delete_*`;
  nếu bật thì **luôn qua thẻ duyệt**, kể cả khi lời gọi trong Mie không cần.
- **Client và token:** tạo client (tên), sinh token 256-bit, chỉ hiện một lần; thu hồi; ghi lần gọi cuối.
  Lưu băm của token, không lưu bản rõ.
- **stdio:** `mie-cat.exe --mcp` đọc token từ biến môi trường `MIE_CLIENT_TOKEN`; tìm app đang chạy qua file
  `%APPDATA%\com.miecat.app\mcp-endpoint.json` (cổng bridge, chỉ user hiện tại đọc được). Token nội bộ của Claude
  trong Mie giữ nguyên.
- **Streamable HTTP:** `http://127.0.0.1:<cổng cấu hình>/mcp`, header `Authorization: Bearer <token>`, chỉ nghe
  loopback, kiểm tra `Host` / `Origin` chống DNS rebinding, giới hạn kích thước và tần suất.
- **Nguồn lời gọi:** `tools::run(..., by = "external:<tên client>")`; hiện trên thẻ duyệt và lịch sử; mèo báo
  ngắn khi có client gọi. Lời gọi từ ngoài không bao giờ được miễn thẻ duyệt với tool nguy hiểm.
- **Tài liệu:** đoạn cấu hình mẫu cho Claude Desktop, Claude Code, Cursor (stdio và HTTP).
- **Nhật ký:** trang xem các lần gọi từ ngoài (client, tool, thời gian, kết quả ok/lỗi), giữ N ngày.

**Xong khi:** Claude Code trên cùng máy gọi được `list_tasks` qua cả stdio và HTTP bằng token riêng; tool bị tắt
trả lỗi rõ ràng; `run_command` khi được bật vẫn hiện thẻ duyệt có tên client; thu hồi token thì gọi bị từ chối.

---

## Dependency mới (Rust)

| Crate | Dùng cho | Giai đoạn |
|---|---|---|
| `zip` | cài từ zip | 1 |
| `notify` | hot reload | 1 |
| `sysinfo` | CPU / RAM / ổ đĩa / mạng | 3 |
| `windows` | pin, lớp cửa sổ desktop | 3 |
| `ureq` hoặc `reqwest` | proxy fetch cho gadget | 3 |
| HTTP server nhỏ (`tiny_http` hoặc `axum`) | Streamable HTTP MCP | 4 |

## Rủi ro và việc cần thử trước

1. **Gadget nằm dưới cửa sổ trên Windows** (Win+D, đa màn hình, đổi DPI): spike nhỏ ở đầu giai đoạn 3.
2. **Import attributes CSS/JSON trong iframe origin rỗng** trên WebView2: thử ở đầu giai đoạn 1; nếu không ổn
   thì chỉ cung cấp helper `this.css()` / `this.json()` dùng `fetch`.
3. **RAM khi nhiều cửa sổ WebView2** (mỗi gadget một cửa sổ): đo và đặt giới hạn số bản nếu cần.
4. **Bảo mật MCP công khai**: review riêng phần token, Origin, thẻ duyệt trước khi phát hành.
5. **Đổi thư mục `cats\` → `addons\`**: phải có đường lui; không xoá `cats\` trong bản đầu.

## Addon mẫu

| Mẫu | Giai đoạn | Ghi chú |
|---|---|---|
| ginger, mochi (skin v1) | 1 | giữ v1 để kiểm tra tương thích |
| catgirl (skin) | 1 | lấy từ nhánh `poc/catgirl-skin` (chưa push); viết lại thành skin v2 |
| 2048 (app) | 2 | |
| Đồng hồ, CPU/RAM (gadget) | 3 | |
