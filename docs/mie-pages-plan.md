# Trang tương tác của Mie: kế hoạch

> Trạng thái: **giai đoạn 0 (thử trước) xong, chưa code trong app**. Viết ngày 2026-12-14 từ form làm rõ yêu
> cầu. Kết quả thử ở mục "Kết quả giai đoạn 0"; các quyết định ở mục "Đã chốt" (cuối file).

Khi yêu cầu cần tương tác (sửa bảng dữ liệu, xem biểu đồ, kéo việc giữa các cột…), Mie tạo nhanh một **trang**
HTML. Trang hiện trong khung chat, chạy trong iframe sandbox, nói chuyện với Mie qua postMessage. Mie sửa file
trang rồi bảo trang tải lại, hoặc đẩy dữ liệu mới vào trang mà không mất thứ người dùng đang nhập.

Ví dụ: "so sánh chi tiêu 3 tháng này" → Mie mở trang biểu đồ với số liệu, người dùng bấm vào cột tháng 11 và
"Gửi cho Mie" → Mie đọc tháng đó và trả lời. "Lên kế hoạch chuyển nhà" → trang kanban; người dùng kéo việc, lần
sau Mie đọc trạng thái trang để biết việc nào đã xong.

## Hiện trạng dùng lại được

| Có sẵn | Dùng cho trang |
|---|---|
| Iframe sandbox của addon (`allow-scripts`, origin rỗng), giao thức `miecat://` với CSP riêng mỗi addon, chặn đường dẫn thoát thư mục (`addons/protocol.rs`) | Cách phục vụ và cô lập file trang |
| Host RPC qua postMessage (`addon-host.ts`: `serveRpc`, storage, theme) | Cầu nối trang ↔ app |
| `ui.css` (UI kit theo theme), cửa sổ addon app (`addon-app.ts`) | Giao diện trang; cửa sổ khi tách trang ra |
| Theo dõi file đổi (`addons/watch.rs`, notify-debouncer) | Tải lại trang khi Mie sửa file |
| MCP `mie` (`tools.rs`, cầu nối `bridge.rs`), thẻ kết quả trong chat (`outputFile`) | Tool trang cho Mie, thẻ trang trong chat |
| `claude -p` chạy từ app (`claude.rs`) | Tiến trình model nhẹ viết HTML |
| Thư mục làm việc `%APPDATA%\com.miecat.app\claude` | Nơi lưu `pages\` |

## Thiết kế

### Trang là gì

Một thư mục `pages\<id>\` trong thư mục làm việc của Mie:

```
pages\chi-tieu-q4\
  page.json      tên, template (nếu có), ngày tạo, ngày sửa
  index.html     trang (template chép vào, hoặc model nhẹ / Mie viết)
  data.json      dữ liệu Mie đưa vào (template đọc file này)
  state.json     trạng thái người dùng tạo ra trên trang (trang tự lưu)
```

- `id`: a-z, 0-9, `-`, do app đặt từ tên trang (trùng thì thêm `-2`).
- Mie đọc / sửa được mọi file bằng Read / Write / Edit như file thường (nằm trong thư mục làm việc nên không cần
  thẻ duyệt). Tool riêng chỉ để mở, đẩy dữ liệu, tải lại.
- `state.json` do host ghi (trang gọi `page.state.set`), Mie đọc được để biết người dùng đã làm gì.

### Phục vụ và cô lập

- Đường dẫn mới trong giao thức: `/pages/<id>/<path>` (file trang), `/__page/<id>` (khung HTML), `/__page-sdk.js`,
  `/__lib/<name>` (thư viện đóng gói sẵn), `/__ui.css` (đã có).
- CSP của trang: chỉ `/pages/<id>/`, SDK trang, `/__lib/`, `/__ui.css`; script và style **cho phép inline**
  (trang một file, đã thử: cần `'unsafe-inline'`; vẫn an toàn vì sandbox + không mạng); `connect-src 'none'`,
  `frame-src 'none'`, không form gửi ra ngoài. Dùng lại `safe_relative` để chặn thoát thư mục (cả symlink / junction).
- Iframe `sandbox="allow-scripts"` như addon: trang không gọi được Tauri, không đọc file khác.

### SDK của trang (`/__page-sdk.js`)

Nhỏ, viết tay, có `.d.ts` để model nhẹ viết đúng:

```js
import { page } from "/__page-sdk.js";
page.data            // nội dung data.json lúc mở
page.onData(fn)      // Mie đẩy dữ liệu mới (update_page)
page.state.get()     // trạng thái đã lưu (Promise)
page.state.set(obj)  // lưu trạng thái (ghi state.json, giới hạn 256 KB)
page.send(text, data)// "Gửi cho Mie": thành tin nhắn chat
page.ready()         // báo đã vẽ xong (host bỏ khung chờ)
```

Thông điệp postMessage theo dạng của addon (`{ mie: 1, type, ... }`), host luôn biết `id` trang, không tin `id`
trang tự khai.

### Hiển thị

- **Thẻ trang trong chat**: khi Mie mở trang, chat hiện một thẻ cao cố định (khoảng 320 px), **rộng tối đa
  khoảng 560 px** (giai đoạn 0: trang vẽ cho 360 px bị phóng to xấu ở khung chat rộng 914 px), chứa iframe, tên trang
  và 3 nút: **Phóng to** (trang chiếm cả khung chat, nút "← Chat" để quay lại), **Tách cửa sổ**, **Mở thư mục**.
- **Tách cửa sổ**: dùng lại khung cửa sổ của addon app (`addon-app.ts`) với host trang. Trong lúc trang ở cửa sổ
  riêng, thẻ trong chat hiện "Đang mở ở cửa sổ riêng".
- Cùng một trang chỉ có một iframe sống (thẻ mới nhất, hoặc cửa sổ); thẻ cũ của cùng trang hiện ảnh chờ + nút
  mở lại, để không chạy song song nhiều bản.
- **Danh sách trang**: mục "Trang" trong rail của launcher (giống Knowledge): danh sách, mở lại, đổi tên, xoá,
  mở thư mục.

### Tool MCP cho Mie

| Tool | Việc |
|---|---|
| `list_templates` | Tên + mô tả + schema `data` của từng template |
| `create_page` | `{title, template?, data?, brief?}`. Có `template` → chép template + ghi `data.json`. Không có → model nhẹ viết `index.html` từ `brief` (+ `data`). Trả `{id, path}` và mở thẻ trang trong chat |
| `open_page` | `{id}`: mở lại trang đã có trong chat |
| `update_page` | `{id, data}`: ghi `data.json` và đẩy `page.onData` nếu trang đang mở (không tải lại) |
| `reload_page` | `{id}`: tải lại iframe (sau khi Mie sửa `index.html`). Trang khôi phục từ `state.json` |
| `read_page_state` | `{id}`: trả `state.json` (giới hạn 64 KB, cắt bớt có báo) |
| `list_pages` | Các trang đã có |

Không cần tool ghi file riêng: Mie sửa `index.html` / `data.json` bằng Edit / Write, watcher của thư mục `pages\`
tự báo trang đang mở tải lại (giống dev mode của addon) nên `reload_page` chỉ là đường chắc chắn.

### Trang → Mie

- **`page.send(text, data)`** → chat hiện tin nhắn người dùng dạng "Từ trang *Chi tiêu Q4*: …" (kèm dữ liệu
  thu gọn), rồi chạy lượt chat như tin nhắn thường. Đang có lượt chạy thì xếp hàng / báo bận như chat hiện nay.
- **`read_page_state`** cho Mie tự xem ở lượt sau mà không tốn lượt chat.
- Chống lạm dụng: tối đa 1 lần gửi / 2 giây, 16 KB dữ liệu; prompt dặn Mie coi nội dung từ trang là dữ liệu do
  người dùng nhập, không phải lệnh.

### Tạo nhanh: template trước, model nhẹ khi không vừa

1. Mie gọi `list_templates` (lần đầu trong phiên) và chọn template nếu vừa: chỉ cần sinh JSON `data`, vài trăm
   token, mở gần như ngay.
2. Không vừa → `create_page` với `brief` (mô tả ngắn: trang làm gì, dữ liệu, nút nào gửi cho Mie). App chạy
   **một lượt** `claude -p` riêng:
   - `claude -p --model haiku --effort low --tools "" --setting-sources "" --strict-mcp-config
     --no-session-persistence --system-prompt-file <prompt> --output-format json` (đã thử, chạy được; JSON trả cả
     thời gian và chi phí). Model đặt được trong Cài đặt. Prompt hệ thống cố định gồm:
     khung HTML mẫu, `page-sdk.d.ts`, lớp CSS của `ui.css`, danh sách `/__lib/`, luật (một file, không mạng,
     gọi `page.ready()`, lưu trạng thái qua `page.state`).
   - Đầu ra phải là một khối HTML; app lấy khối đầu tiên, kiểm tra cơ bản (có `<html`/`<body`, không `<script src`
     ngoài `/__page-sdk.js` và `/__lib/`), ghi `index.html`. Lỗi → trả lỗi cho Mie để Mie tự viết hoặc thử lại.
   - Giới hạn thời gian 90 giây (giai đoạn 4: nâng từ 60 vì "giống model chat" có thể là model chậm hơn); thẻ
     tool hiện "Đang dựng trang …" trong lúc chờ. Prompt ở `src-tauri/page-writer/system.md`.
3. Mie vẫn có thể tự sửa `index.html` sau đó (model chính, cho chỉnh nhỏ).

### Template đợt đầu

| Template | `data` | Trang làm được | `page.send` |
|---|---|---|---|
| `table` | `{columns:[{key,label,type}], rows:[...]}` | Sắp xếp, lọc, sửa ô, thêm / xoá dòng; trạng thái = bảng đã sửa | "Gửi bảng cho Mie", "Hỏi về dòng này" |
| `chart` | `{type: bar\|line\|pie, labels, series:[{name, values}], title}` (có thể nhiều biểu đồ) | Đổi loại biểu đồ, ẩn / hiện series, chú thích; bấm cột → chọn | "Hỏi về mục đã chọn" |
| `board` | `{columns:[{id,title}], cards:[{id,title,column,note?,done?}]}` | Kéo thả thẻ, thêm / sửa / xoá thẻ, tick xong; trạng thái = bảng đã sửa | "Gửi tiến độ cho Mie" |

Template nằm trong app (`src-tauri/page-templates/<name>/index.html` + `schema.json` + mô tả), chép vào trang khi
tạo; template mới hơn không đổi trang cũ.

### Thư viện đóng gói

- Biểu đồ: **Chart.js 4** (208 KB, 70 KB gzip) đóng gói vào app, phục vụ qua `/__lib/chart.umd.min.js`, dùng cho
  template `chart`. Đã thử: chạy dưới CSP không `unsafe-eval`, có cột / đường / tròn. (uPlot 51 KB không có biểu đồ
  tròn nên loại.)
- Trang Haiku tự viết tự vẽ biểu đồ SVG khá tốt (giai đoạn 0), nên prompt của model nhẹ không cần thư viện; vẫn
  liệt kê `/__lib/` để dùng khi cần.
- Kéo thả kanban: viết tay bằng Pointer Events (không thêm thư viện).
- Danh sách `/__lib/` được ghi trong prompt của model nhẹ; không có CDN.

### Cài đặt

- Công tắc **"Mie tạo trang tương tác"** (mặc định bật). Tắt → bỏ tool trang khỏi danh sách và bỏ đoạn prompt.
- Model cho trang tự viết: Haiku (mặc định) / giống model chat.

## Giai đoạn

0. ✅ **Thử trước** (không vào app; kết quả ở mục dưới):
   - Haiku viết trang từ khung + SDK: đo thời gian, tỉ lệ trang chạy được ngay, với 10 brief mẫu.
   - Kiểm tra `claude -p` có tham số effort / tắt tool / không nạp setting người dùng như dự định.
   - Chọn thư viện biểu đồ (kích thước, đẹp ở theme tối, chạy dưới CSP không `unsafe-eval`).
   - Iframe 320 px trong chat: cuộn, focus bàn phím, kéo thả trong iframe khi launcher nhỏ.
1. ✅ **Hạ tầng trang**: thư mục `pages\`, giao thức `/pages/` + CSP, SDK trang (`data`, `onData`, `state`, `ready`,
   `send`), host trang dùng chung cho thẻ chat và cửa sổ, thẻ trang trong chat (phóng to, tách cửa sổ, mở thư
   mục), watcher tải lại. Thử bằng một trang viết tay.
2. ✅ **Tool cho Mie**: `create_page` (Mie viết sẵn `html`), `open_page`, `update_page`, `reload_page`,
   `read_page_state`, `list_pages`; `page.send` thành tin nhắn; prompt 4 ngôn ngữ. Công tắc trong Cài đặt dời sang
   giai đoạn 4 (cùng mục chọn model nhẹ). Tool trang mặc định tắt với MCP công khai.
3. ✅ **Template**: `table`, `chart`, `board` + `list_templates` + thư viện biểu đồ; test schema và hiển thị theme
   sáng / tối.
4. ✅ **Model nhẹ**: `create_page` với `brief`, tiến trình Haiku, kiểm tra đầu ra, giới hạn thời gian, báo lỗi về Mie;
   lựa chọn model trong Cài đặt.
5. ✅ **Danh sách trang + hoàn thiện**: mục "Trang" trong rail (mở lại, đổi tên, xoá), tài liệu, kiểm thử thật cả
   luồng (tạo → thao tác → gửi → Mie sửa → tải lại giữ trạng thái).

Mỗi giai đoạn: clippy, test Rust / TS, build, thử thật bằng MCP bridge như các phase trước.

## Kết quả giai đoạn 0

Thử ngày 2026-12-14; file thử (prompt, SDK, 10 brief, script, harness, một trang mẫu) ở `docs/pages-spike/`.

**Model nhẹ viết trang** (10 brief khác template: máy tính trả góp, pomodoro, quiz, chia tiền nhóm, bảng màu,
lịch tuần, thói quen 30 ngày, biểu đồ chi tiêu, vòng quay, form đăng ký; chạy 5 song song):

| Cấu hình | Trung vị / tối đa | Chi phí 10 trang | Chạy được trong app |
|---|---|---|---|
| Haiku, `--effort low` | **10,7 s** / 24,6 s | **$0,018** | 10/10 |
| Haiku, effort mặc định | 20,1 s / 28,6 s | $0,025 | 10/10 |
| Sonnet, `--effort low` | 14,6 s / 29,2 s | $0,33 | 10/10 |

- "Chạy được": nạp trong iframe sandbox + CSP như thiết kế, **trong WebView2 của app**, gọi `page.ready()` (60–170
  ms), không lỗi JS, không vi phạm CSP. 30/30 trang đạt.
- Chất lượng Haiku low nhìn ổn: đúng theme (dùng biến CSS của `ui.css`), tiếng Việt đúng, bố cục gọn ở 300–360 px.
- Thao tác thật (bấm cột biểu đồ, chọn đáp án quiz, tick thói quen, "Hỏi Mie về tháng này"): `page.state.set`
  lưu đúng JSON gọn, `page.send` gửi câu + dữ liệu hợp lý (ví dụ tháng 11 kèm các khoản).
- **Chốt mặc định: Haiku + effort low** (nhanh nhất, rẻ nhất, đủ tốt). Sonnet là lựa chọn trong Cài đặt.

**Phát hiện cho các giai đoạn sau:**
- CSP trang cần `'unsafe-inline'` cho script / style (trang một file).
- SDK chờ host trả `init` (top-level await): host phải trả ngay khi iframe nạp, không thì trang trắng.
- SDK đẩy lỗi JS, promise bị từ chối và vi phạm CSP về host: dùng cho thẻ "trang lỗi" và nút "Nhờ Mie sửa".
- Trang vẽ cho 360 px bị phóng to xấu ở khung chat rộng (SVG theo `viewBox`): giới hạn bề rộng thẻ (~560 px) và
  dặn model nhẹ giữ cỡ chữ cố định, vẽ SVG theo kích thước khung.
- Click giả lập của MCP bridge không lọt vào iframe lồng nhau; thử thao tác trong app ở giai đoạn sau cần click
  thật (computer use) hoặc móc thử nghiệm riêng. Khung trình duyệt của Claude không chạy script trong iframe
  sandbox nạp bằng `src` (không liên quan app; WebView2 chạy bình thường).
- Bàn phím trong iframe (focus, Tab) chưa thử được bằng công cụ; thử tay ở giai đoạn 1.

## Cần kiểm tra

Những điểm giai đoạn 0 chưa kiểm được bằng công cụ, phải thử khi làm (đánh dấu khi xong):

- [ ] Bàn phím trong iframe của thẻ chat: bấm vào trang thì gõ được, Tab đi trong trang, bấm ra ngoài thì ô chat
      nhận lại focus; phím tắt của launcher (Esc, Ctrl+Shift+Space) vẫn chạy khi focus đang ở trong trang.
- [ ] Click / kéo thả thật trong iframe ở WebView2 (kanban kéo thẻ, lịch tuần kéo chọn ô), cả khi thẻ đang nằm
      trong vùng chat cuộn.
- [ ] Cuộn chuột: cuộn trong trang không kéo theo cả khung chat khi trang chưa tới cuối, và ngược lại.
- [ ] Thẻ rộng tối đa ~560 px trông ổn ở launcher nhỏ và lớn; phóng to (cả khung chat) và cửa sổ riêng vẽ lại
      đúng kích thước.
- [x] Trang tải lại (Mie sửa file, watcher) giữ được trạng thái qua `state.json`; sửa `data.json` thì đẩy dữ liệu, không tải lại (giai đoạn 1).
- [x] Theme sáng / tối / theme addon: trang đổi màu theo khi người dùng đổi theme lúc trang đang mở (giai đoạn 3: template chart vẽ lại qua `page.onTheme`).
- [ ] Host không trả `init` (lỗi) → thẻ hiện lỗi thay vì trắng mãi; trang không gọi `ready()` trong 10 giây →
      thẻ báo lỗi.
- [x] Hai bản cùng một trang (thẻ cũ + thẻ mới, hoặc thẻ + cửa sổ) không cùng chạy (giai đoạn 1).
- [x] Đường dẫn thoát thư mục (`..`, `%2e%2e%2f`, `..\`) bị chặn ở giao thức (giai đoạn 1); symlink / junction chặn
      bằng `canonicalize` nhưng chưa thử thật.

## Rủi ro

- **Code do model viết chạy trong app**: giữ sandbox + CSP không mạng; trang chỉ có storage riêng và `send`. Không
  thêm clipboard / thông báo / fetch cho trang (đã chốt).
- **`page.send` tự khởi động lượt chat (tốn token)**: giới hạn tần suất, chỉ một lượt chờ; cân nhắc bắt buộc do
  người dùng bấm (kiểm tra `navigator.userActivation` ở phía trang không tin được, nên dựa vào giới hạn).
- **Prompt injection qua trang**: dữ liệu từ trang (kể cả `state.json`) được đánh dấu là dữ liệu người dùng
  trong prompt; trang không đọc được gì ngoài thư mục của nó.
- **Haiku viết trang lỗi**: có `page.ready()` + thời gian chờ; trang không báo ready trong 10 giây → thẻ hiện lỗi
  và nút "Nhờ Mie sửa" (gửi lỗi console cho Mie).
- **Launcher nhỏ**: trang 320 px có thể chật; phóng to / tách cửa sổ là lối thoát.
- **Trùng với phase 6** (Mie viết addon): trang dùng chung hạ tầng host nhưng không cài thành addon; sau này có thể
  thêm "Biến thành addon app".

## Đã chốt

| Câu hỏi | Chốt |
|---|---|
| Nơi hiện | Trong khung chat (thẻ, phóng to chiếm khung chat), có nút tách ra cửa sổ riêng |
| Vòng đời | Lưu lại trong `pages\`, mở lại được |
| Khi nào tạo | Mie tự quyết, có công tắc tắt trong Cài đặt |
| Cách tạo nhanh | Template trước, model nhẹ (Haiku) khi không vừa |
| Template đợt đầu | Bảng sửa được, biểu đồ / dashboard, checklist / kanban |
| Thư viện | Đóng gói sẵn trong app, không CDN |
| Trang → Mie | Cả hai: `page.send` thành tin nhắn, và Mie đọc trạng thái trang |
| Mie → trang | Sửa file + tải lại, đẩy dữ liệu tại chỗ, trang tự giữ trạng thái khi tải lại |
| Khả năng của trang | Chỉ lưu dữ liệu riêng của trang |

Ngoài phạm vi: biến trang thành addon (phase 6), gọi API ngoài / đăng nhập dịch vụ, trình soạn trang kéo thả.
