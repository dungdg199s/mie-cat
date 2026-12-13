// Cài đặt → MCP công khai: cho app AI khác trên máy dùng công cụ của Mie (mỗi app một token).
import { publicMcpApi, type PublicMcpInfo, type PublicMcpLog } from "../api";
import { getLang } from "../i18n";
import { ago, h, openDialogIn, switchEl, toast } from "../ui";

const en = {
  title: "Public MCP",
  intro: "Let other AI apps on this computer (Claude Desktop, Claude Code, Cursor…) use Mie's tools: tasks, events, history. Each app gets its own token.",
  enable: "Allow outside apps",
  enableHint: "Off by default. Only apps on this computer can connect.",
  port: "HTTP port",
  portHint: "Streamable HTTP endpoint: {url}",
  portSave: "Save",
  running: "Listening",
  stopped: "Off",
  portError: "Could not open port {p}: {e}",
  tools: "Tools",
  toolsHint: "Safe tools are on by default. Tools marked “asks first” always show an approval card, even when on.",
  asks: "asks first",
  clients: "Clients",
  clientsHint: "One client per app. The token is shown once; revoke it to cut the app off.",
  noClients: "No clients yet.",
  addClient: "Add client",
  clientName: "App name",
  clientNamePh: "e.g. Claude Desktop",
  create: "Create",
  cancel: "Cancel",
  close: "Done",
  neverUsed: "never used",
  lastUsed: "used {t} · {tool}",
  revoke: "Revoke",
  revokeTitle: "Revoke “{n}”?",
  revokeBody: "The app will be refused from its next call. This cannot be undone; you can add a new client later.",
  revoked: "Revoked {n}",
  tokenTitle: "Token for {n}",
  tokenNote: "Copy it now: Mie keeps only a fingerprint and cannot show it again.",
  copy: "Copy",
  copied: "Copied",
  cfgClaudeCode: "Claude Code (stdio)",
  cfgClaudeCodeHttp: "Claude Code (HTTP)",
  cfgJson: "Claude Desktop / Cursor (stdio, JSON)",
  cfgJsonHttp: "Cursor and other HTTP clients (JSON)",
  log: "Call log",
  logHint: "Calls from outside apps, kept 14 days.",
  logShow: "Show log",
  logHide: "Hide log",
  logClear: "Clear",
  logEmpty: "No calls yet.",
  ok: "ok",
  failed: "failed",
  error: "Error: {e}",
};

type K = keyof typeof en;
const vi: Record<K, string> = {
  title: "MCP công khai",
  intro: "Cho app AI khác trên máy này (Claude Desktop, Claude Code, Cursor…) dùng công cụ của Mie: việc cần làm, sự kiện, lịch sử. Mỗi app một token riêng.",
  enable: "Cho phép app bên ngoài",
  enableHint: "Mặc định tắt. Chỉ app trên chính máy này kết nối được.",
  port: "Cổng HTTP",
  portHint: "Địa chỉ Streamable HTTP: {url}",
  portSave: "Lưu",
  running: "Đang nghe",
  stopped: "Tắt",
  portError: "Không mở được cổng {p}: {e}",
  tools: "Công cụ",
  toolsHint: "Công cụ an toàn bật sẵn. Công cụ có nhãn “hỏi trước” luôn hiện thẻ duyệt, kể cả khi đã bật.",
  asks: "hỏi trước",
  clients: "Client",
  clientsHint: "Mỗi app một client. Token chỉ hiện một lần; thu hồi để cắt quyền app đó.",
  noClients: "Chưa có client nào.",
  addClient: "Thêm client",
  clientName: "Tên app",
  clientNamePh: "ví dụ Claude Desktop",
  create: "Tạo",
  cancel: "Huỷ",
  close: "Xong",
  neverUsed: "chưa dùng",
  lastUsed: "dùng {t} · {tool}",
  revoke: "Thu hồi",
  revokeTitle: "Thu hồi “{n}”?",
  revokeBody: "App này sẽ bị từ chối từ lần gọi tiếp theo. Không hoàn tác được; bạn có thể thêm client mới sau.",
  revoked: "Đã thu hồi {n}",
  tokenTitle: "Token của {n}",
  tokenNote: "Chép ngay bây giờ: Mie chỉ giữ dấu vân tay của token, không hiện lại được.",
  copy: "Chép",
  copied: "Đã chép",
  cfgClaudeCode: "Claude Code (stdio)",
  cfgClaudeCodeHttp: "Claude Code (HTTP)",
  cfgJson: "Claude Desktop / Cursor (stdio, JSON)",
  cfgJsonHttp: "Cursor và client HTTP khác (JSON)",
  log: "Nhật ký gọi",
  logHint: "Các lần app bên ngoài gọi Mie, giữ 14 ngày.",
  logShow: "Xem nhật ký",
  logHide: "Ẩn nhật ký",
  logClear: "Xoá",
  logEmpty: "Chưa có lần gọi nào.",
  ok: "ok",
  failed: "lỗi",
  error: "Lỗi: {e}",
};
const zh: Record<K, string> = {
  title: "公开 MCP",
  intro: "让这台电脑上的其他 AI 应用(Claude Desktop、Claude Code、Cursor…)使用 Mie 的工具:任务、日程、历史。每个应用一个独立令牌。",
  enable: "允许外部应用",
  enableHint: "默认关闭。只有本机上的应用可以连接。",
  port: "HTTP 端口",
  portHint: "Streamable HTTP 地址:{url}",
  portSave: "保存",
  running: "正在监听",
  stopped: "关闭",
  portError: "无法打开端口 {p}:{e}",
  tools: "工具",
  toolsHint: "安全的工具默认开启。标有“先询问”的工具即使开启也总会显示审批卡片。",
  asks: "先询问",
  clients: "客户端",
  clientsHint: "每个应用一个客户端。令牌只显示一次;撤销即可切断该应用。",
  noClients: "还没有客户端。",
  addClient: "添加客户端",
  clientName: "应用名称",
  clientNamePh: "例如 Claude Desktop",
  create: "创建",
  cancel: "取消",
  close: "完成",
  neverUsed: "从未使用",
  lastUsed: "{t} 使用 · {tool}",
  revoke: "撤销",
  revokeTitle: "撤销“{n}”?",
  revokeBody: "该应用下次调用时将被拒绝。此操作无法撤回;之后可以添加新客户端。",
  revoked: "已撤销 {n}",
  tokenTitle: "{n} 的令牌",
  tokenNote: "请立即复制:Mie 只保存指纹,无法再次显示。",
  copy: "复制",
  copied: "已复制",
  cfgClaudeCode: "Claude Code(stdio)",
  cfgClaudeCodeHttp: "Claude Code(HTTP)",
  cfgJson: "Claude Desktop / Cursor(stdio,JSON)",
  cfgJsonHttp: "Cursor 及其他 HTTP 客户端(JSON)",
  log: "调用日志",
  logHint: "外部应用的调用,保留 14 天。",
  logShow: "查看日志",
  logHide: "隐藏日志",
  logClear: "清除",
  logEmpty: "还没有调用。",
  ok: "成功",
  failed: "失败",
  error: "错误:{e}",
};
const ja: Record<K, string> = {
  title: "公開 MCP",
  intro: "この PC の他の AI アプリ(Claude Desktop、Claude Code、Cursor…)が Mie のツール(タスク、予定、履歴)を使えるようにします。アプリごとに専用トークンを発行します。",
  enable: "外部アプリを許可",
  enableHint: "既定はオフ。この PC 上のアプリだけが接続できます。",
  port: "HTTP ポート",
  portHint: "Streamable HTTP のアドレス:{url}",
  portSave: "保存",
  running: "待ち受け中",
  stopped: "オフ",
  portError: "ポート {p} を開けません:{e}",
  tools: "ツール",
  toolsHint: "安全なツールは既定でオン。「先に確認」のツールはオンでも必ず承認カードが出ます。",
  asks: "先に確認",
  clients: "クライアント",
  clientsHint: "アプリごとに 1 クライアント。トークンは一度だけ表示されます。取り消すとそのアプリは使えなくなります。",
  noClients: "クライアントはまだありません。",
  addClient: "クライアントを追加",
  clientName: "アプリ名",
  clientNamePh: "例:Claude Desktop",
  create: "作成",
  cancel: "キャンセル",
  close: "完了",
  neverUsed: "未使用",
  lastUsed: "{t} に使用 · {tool}",
  revoke: "取り消す",
  revokeTitle: "「{n}」を取り消しますか?",
  revokeBody: "次の呼び出しから拒否されます。元に戻せません。新しいクライアントは後で追加できます。",
  revoked: "{n} を取り消しました",
  tokenTitle: "{n} のトークン",
  tokenNote: "今すぐコピーしてください。Mie は指紋しか保存しないので、再表示できません。",
  copy: "コピー",
  copied: "コピーしました",
  cfgClaudeCode: "Claude Code(stdio)",
  cfgClaudeCodeHttp: "Claude Code(HTTP)",
  cfgJson: "Claude Desktop / Cursor(stdio、JSON)",
  cfgJsonHttp: "Cursor などの HTTP クライアント(JSON)",
  log: "呼び出しログ",
  logHint: "外部アプリからの呼び出し。14 日間保存。",
  logShow: "ログを見る",
  logHide: "ログを隠す",
  logClear: "消去",
  logEmpty: "まだ呼び出しはありません。",
  ok: "成功",
  failed: "失敗",
  error: "エラー:{e}",
};

const DICTS: Record<string, Record<K, string>> = { en, vi, zh, ja };
const m = (key: K, vars: Record<string, string | number> = {}) =>
  (DICTS[getLang()]?.[key] ?? en[key]).replace(/\{(\w+)\}/g, (_, k) => String(vars[k] ?? `{${k}}`));

const fail = (e: unknown) => toast(m("error", { e: String((e as Error)?.message ?? e) }));

let info: PublicMcpInfo | null = null;
let logOpen = false;
let log: PublicMcpLog[] = [];
let el: HTMLElement | null = null;

const row = (label: string, hint: string, control: HTMLElement | null) =>
  h("div.set-row", {}, h("div.set-text", {}, h("div.set-label", {}, label), hint ? h("div.item-sub", {}, hint) : null), control ?? h("span"));

const url = () => `http://127.0.0.1:${info?.port ?? 47821}/mcp`;

async function copy(text: string) {
  await navigator.clipboard.writeText(text);
  toast(m("copied"));
}

/** Đoạn cấu hình mẫu cho các app hay dùng. */
function configs(token: string): [string, string][] {
  const exe = info?.exe || "mie-cat.exe";
  return [
    [m("cfgClaudeCode"), `claude mcp add mie --env MIE_CLIENT_TOKEN=${token} -- "${exe}" --mcp`],
    [m("cfgClaudeCodeHttp"), `claude mcp add --transport http mie ${url()} --header "Authorization: Bearer ${token}"`],
    [
      m("cfgJson"),
      JSON.stringify({ mcpServers: { mie: { command: exe, args: ["--mcp"], env: { MIE_CLIENT_TOKEN: token } } } }, null, 2),
    ],
    [m("cfgJsonHttp"), JSON.stringify({ mcpServers: { mie: { url: url(), headers: { Authorization: `Bearer ${token}` } } } }, null, 2)],
  ];
}

function codeBlock(label: string, text: string): HTMLElement {
  return h(
    "div.mcp-snippet",
    {},
    h("div.mcp-snippet-head", {}, h("span", {}, label), h("button.btn.small", { type: "button", onclick: () => copy(text).catch(fail) }, m("copy"))),
    h("pre.mcp-code", {}, text),
  );
}

function addClientDialog() {
  const input = h("input.field", { type: "text", maxlength: "40", placeholder: m("clientNamePh"), "aria-label": m("clientName") }) as HTMLInputElement;
  openDialogIn(
    el!,
    m("addClient"),
    [h("label.form-label", {}, m("clientName")), input],
    [
      { label: m("cancel") },
      {
        label: m("create"),
        primary: true,
        run: async () => {
          const { client, token } = await publicMcpApi.addClient(input.value);
          await refresh();
          showToken(client.name, token);
        },
      },
    ],
    fail,
  );
  input.addEventListener("keydown", (e) => {
    if (e.key === "Enter") (input.closest("dialog")?.querySelector("button.primary") as HTMLButtonElement | null)?.click();
  });
}

function showToken(name: string, token: string) {
  openDialogIn(
    el!,
    m("tokenTitle", { n: name }),
    [
      h("p.form-note", {}, m("tokenNote")),
      codeBlock("MIE_CLIENT_TOKEN", token),
      ...configs(token).map(([label, text]) => codeBlock(label, text)),
    ],
    [{ label: m("close"), primary: true }],
    fail,
  ).classList.add("wide");
}

function revokeDialog(id: string, name: string) {
  openDialogIn(
    el!,
    m("revokeTitle", { n: name }),
    [h("p", {}, m("revokeBody"))],
    [
      { label: m("cancel") },
      {
        label: m("revoke"),
        danger: true,
        run: async () => {
          info = await publicMcpApi.revoke(id);
          toast(m("revoked", { n: name }));
          render();
        },
      },
    ],
    fail,
  );
}

function render() {
  if (!el || !info) return;
  const i = info;
  const port = h("input.field.narrow", { type: "number", min: "1024", max: "65535", value: String(i.port), "aria-label": m("port") }) as HTMLInputElement;
  const savePort = h(
    "button.btn",
    {
      type: "button",
      onclick: async () => {
        try {
          info = await publicMcpApi.set(i.enabled, Number(port.value));
          render();
        } catch (e) {
          fail(e);
        }
      },
    },
    m("portSave"),
  );
  const status = i.httpError
    ? h("span.pill.err", {}, m("portError", { p: i.port, e: i.httpError }))
    : h("span.pill", {}, i.httpRunning ? m("running") : m("stopped"));

  const tools = h(
    "div.mcp-tools",
    {},
    ...i.tools.map((tl) => {
      const box = h("input", { type: "checkbox" }) as HTMLInputElement;
      box.checked = tl.on;
      box.addEventListener("change", async () => {
        try {
          info = await publicMcpApi.tool(tl.name, box.checked);
          render();
        } catch (e) {
          fail(e);
        }
      });
      return h("label.mcp-tool", {}, box, h("code", {}, tl.name), tl.risky ? h("span.mcp-risky", {}, m("asks")) : null);
    }),
  );

  const clients = i.clients.length
    ? h(
        "div.mcp-clients",
        {},
        ...i.clients.map((c) =>
          h(
            "div.mcp-client",
            {},
            h(
              "div.set-text",
              {},
              h("div.set-label", {}, c.name),
              h("div.item-sub", {}, c.lastUsed ? m("lastUsed", { t: ago(c.lastUsed), tool: c.lastTool ?? "" }) : m("neverUsed")),
            ),
            h("button.btn.danger", { type: "button", onclick: () => revokeDialog(c.id, c.name) }, m("revoke")),
          ),
        ),
      )
    : h("p.item-sub", {}, m("noClients"));

  const logBox = logOpen
    ? log.length
      ? h(
          "div.mcp-log",
          {},
          ...log.slice(0, 100).map((e) =>
            h(
              "div.mcp-log-row",
              { title: e.error ?? "" },
              h("span.mcp-log-time", {}, new Date(e.at).toLocaleString()),
              h("span", {}, e.client),
              h("code", {}, e.tool),
              h(`span.mcp-log-${e.ok ? "ok" : "err"}`, {}, e.ok ? m("ok") : `${m("failed")}: ${e.error ?? ""}`),
            ),
          ),
        )
      : h("p.item-sub", {}, m("logEmpty"))
    : null;

  el.replaceChildren(
    h("h2", {}, m("title")),
    h("p.about", {}, m("intro")),
    row(
      m("enable"),
      m("enableHint"),
      switchEl(i.enabled, m("enable"), async (on) => {
        try {
          info = await publicMcpApi.set(on, i.port);
          render();
        } catch (e) {
          fail(e);
        }
      }),
    ),
    row(m("port"), m("portHint", { url: url() }), h("div.inline", {}, port, savePort, status)),
    row(m("clients"), m("clientsHint"), h("button.btn.primary", { type: "button", onclick: addClientDialog }, m("addClient"))),
    clients,
    row(m("tools"), m("toolsHint"), null),
    tools,
    row(
      m("log"),
      m("logHint"),
      h(
        "div.inline",
        {},
        h(
          "button.btn",
          {
            type: "button",
            onclick: async () => {
              logOpen = !logOpen;
              if (logOpen) log = await publicMcpApi.log().catch(() => []);
              render();
            },
          },
          logOpen ? m("logHide") : m("logShow"),
        ),
        logOpen && log.length
          ? h(
              "button.btn",
              {
                type: "button",
                onclick: async () => {
                  await publicMcpApi.clearLog().catch(fail);
                  log = [];
                  render();
                },
              },
              m("logClear"),
            )
          : null,
      ),
    ),
    logBox ?? h("span"),
  );
}

async function refresh() {
  info = await publicMcpApi.get();
  if (logOpen) log = await publicMcpApi.log().catch(() => []);
  render();
}

/** Mục "MCP công khai" của trang Cài đặt. Phần tử giữ nguyên khi trang Cài đặt vẽ lại. */
export function section(): HTMLElement {
  if (!el) {
    el = h("section.set-section.public-mcp");
    refresh().catch(fail);
    publicMcpApi.onChanged(() => void refresh().catch(() => {}));
  }
  return el;
}
