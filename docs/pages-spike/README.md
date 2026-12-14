# Thử trước: trang tương tác (giai đoạn 0)

File thử của `docs/mie-pages-plan.md`, giai đoạn 0. Không thuộc app.

- `sys.md`: prompt hệ thống cho model nhẹ viết trang. `page-sdk.js` / `page-sdk.d.ts`: SDK trang bản thử.
- `briefs.json`: 10 yêu cầu mẫu. `gen.py <model> <effort|->`: gọi `claude -p` viết trang vào `pages/<id>--<model>-<effort>/`,
  ghi thời gian / chi phí ra `gen-*.json` (kết quả đã chạy nằm sẵn ở đây).
- `server.py [port]`: phục vụ trang với CSP như thiết kế + SDK + `ui.css` (chép từ `src-tauri/addon-sdk/ui.css`) +
  thư viện ở `lib/`. `harness.html`: nạp mọi trang trong iframe sandbox, đo `ready`, lỗi, `state`, `send`
  (`?only=<model-effort>&p=<id,...>&nosandbox`).
- `sample/spend.html`: một trang Haiku (effort low) viết.
