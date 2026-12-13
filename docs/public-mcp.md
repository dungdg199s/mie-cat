# MCP công khai

Cho app AI khác **trên cùng máy** (Claude Desktop, Claude Code, Cursor…) dùng công cụ của Mie: việc cần làm,
sự kiện, lịch sử. Mặc định tắt.

## Bật

1. Mie → **Cài đặt → MCP công khai** → bật **Cho phép app bên ngoài**.
2. **Thêm client**, đặt tên app (ví dụ "Claude Desktop"). Mie hiện token **một lần** cùng các đoạn cấu hình
   bên dưới (đã điền sẵn token và đường dẫn `mie-cat.exe`). Mỗi app nên có client riêng.
3. Chọn tool được dùng ở mục **Công cụ**.

Thu hồi client thì token đó bị từ chối ngay từ lần gọi sau. Mie chỉ lưu băm SHA-256 của token.

## Tool

| Tool | Mặc định | Ghi chú |
|---|---|---|
| `list_tasks`, `create_task`, `complete_task` | bật | |
| `list_events`, `create_event` | bật | |
| `search_history` | bật | |
| `list_addons`, `open_addon` | bật | mở app / thêm gadget / đổi skin, theme; addon thiếu quyền thì chỉ mở trang Addon |
| `close_addon`, `set_addon_enabled`, `get_addon_settings`, `set_addon_settings` | tắt | |
| `read_office` | tắt | đọc Excel / Word; file ngoài thư mục của Mie thì hiện thẻ duyệt |
| `write_xlsx`, `write_docx` | tắt | tạo file Excel / Word trong `outputs\` của thư mục làm việc |
| `list_schedules` | tắt | chỉ đọc |
| `run_command`, `open_url`, `open_in_vscode` | tắt | **luôn hỏi trước** |
| `create_schedule`, `toggle_schedule`, `delete_schedule`, `delete_event` | tắt | **luôn hỏi trước** |

"Hỏi trước": kể cả khi đã bật, mỗi lần gọi đều hiện thẻ duyệt trong launcher, ghi rõ app nào xin. Không ai trả
lời trong 5 phút thì coi như từ chối. Tool đang tắt thì không có trong `tools/list`, gọi thẳng thì báo lỗi rõ ràng.

Mỗi client gọi tối đa 60 lần mỗi phút. Mọi lần gọi ghi vào **Nhật ký gọi** (giữ 14 ngày) và lịch sử của Mie
(nguồn "tên app (app bên ngoài)"). Mèo báo ngắn khi có app dùng Mie.

## Cấu hình mẫu

Thay `<TOKEN>` bằng token của client, `<EXE>` bằng đường dẫn `mie-cat.exe`
(ví dụ `C:\Program Files\Mie Cat\mie-cat.exe`). Cổng HTTP mặc định `47821`, đổi được trong Cài đặt.

### stdio

Mie phải đang chạy: `mie-cat.exe --mcp` chỉ chuyển lời gọi sang app (tìm app qua
`%APPDATA%\com.miecat.app\mcp-endpoint.json`).

Claude Code:

```powershell
claude mcp add mie --env MIE_CLIENT_TOKEN=<TOKEN> -- "<EXE>" --mcp
```

Claude Desktop (`claude_desktop_config.json`) hoặc Cursor (`.cursor/mcp.json`):

```json
{
  "mcpServers": {
    "mie": {
      "command": "<EXE>",
      "args": ["--mcp"],
      "env": { "MIE_CLIENT_TOKEN": "<TOKEN>" }
    }
  }
}
```

### Streamable HTTP

`POST http://127.0.0.1:47821/mcp`, header `Authorization: Bearer <TOKEN>`.

Claude Code:

```powershell
claude mcp add --transport http mie http://127.0.0.1:47821/mcp --header "Authorization: Bearer <TOKEN>"
```

Cursor:

```json
{
  "mcpServers": {
    "mie": {
      "url": "http://127.0.0.1:47821/mcp",
      "headers": { "Authorization": "Bearer <TOKEN>" }
    }
  }
}
```

## Bảo mật

- Chỉ nghe `127.0.0.1`. Header `Host` phải là loopback đúng cổng (chống DNS rebinding); request có `Origin` của
  trang web bị từ chối, không có CORS: trang web mở trong trình duyệt không gọi được Mie.
- Body tối đa 1 MB. Trả JSON, không SSE, không phiên.
- Token 256-bit, so sánh thời gian hằng, lưu dạng băm. `mie-cat.exe --mcp` kiểm tra tiến trình ghi
  `mcp-endpoint.json` còn sống và đúng là Mie trước khi gửi token.
- Claude chạy bên trong Mie vẫn dùng token nội bộ riêng của mỗi lần chạy app, không liên quan tới client ở đây.
