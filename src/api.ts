// Cầu nối tới phần Rust. Khi mở trong trình duyệt thường (không có Tauri) thì dùng
// kho giả trong bộ nhớ để vẫn xem thử / test được giao diện.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export interface Task {
  id: number;
  text: string;
  due: number | null;
  done: boolean;
  notified: boolean;
  createdAt: number;
  doneAt: number | null;
}

export const inTauri = "__TAURI_INTERNALS__" in window;

// ---------- Kho giả cho trình duyệt ----------
let mockTasks: Task[] = [];
const mockListeners = new Set<(t: Task[]) => void>();
function mockChanged() {
  const snap = structuredClone(mockTasks);
  mockListeners.forEach((fn) => fn(snap));
}
function mockMutate(fn: (t: Task[]) => void) {
  fn(mockTasks);
  mockChanged();
}

export const api = {
  list: (): Promise<Task[]> =>
    inTauri ? invoke("list_tasks") : Promise.resolve(structuredClone(mockTasks)),

  add: async (text: string, due: number | null): Promise<void> => {
    if (inTauri) return void (await invoke("add_task", { text, due }));
    mockMutate((t) =>
      t.push({
        id: Math.max(0, ...t.map((x) => x.id)) + 1,
        text, due, done: false, notified: false, createdAt: Date.now(), doneAt: null,
      }),
    );
  },

  setDone: async (id: number, done: boolean): Promise<void> => {
    if (inTauri) return invoke("set_task_done", { id, done });
    mockMutate((t) => {
      const x = t.find((x) => x.id === id);
      if (x) Object.assign(x, { done, doneAt: done ? Date.now() : null });
    });
  },

  remove: async (id: number): Promise<void> => {
    if (inTauri) return invoke("delete_task", { id });
    mockMutate((t) => t.splice(0, t.length, ...t.filter((x) => x.id !== id)));
  },

  snooze: async (id: number, minutes: number): Promise<void> => {
    if (inTauri) return invoke("snooze_task", { id, minutes });
    mockMutate((t) => {
      const x = t.find((x) => x.id === id);
      if (x) Object.assign(x, { due: Date.now() + minutes * 60_000, notified: false, done: false });
    });
  },

  clearDone: async (): Promise<void> => {
    if (inTauri) return invoke("clear_done");
    mockMutate((t) => t.splice(0, t.length, ...t.filter((x) => !x.done)));
  },

  onChanged: (fn: (tasks: Task[]) => void): void => {
    if (inTauri) void listen<Task[]>("tasks-changed", (e) => fn(e.payload));
    else mockListeners.add(fn);
  },
};

// ---------- Kho giả dùng chung cho trình duyệt ----------
function mockList<T extends { id: number }>() {
  let items: T[] = [];
  const listeners = new Set<(x: T[]) => void>();
  return {
    get: () => structuredClone(items),
    set: (next: T[]) => {
      items = next;
      listeners.forEach((fn) => fn(structuredClone(items)));
    },
    nextId: () => Math.max(0, ...items.map((x) => x.id)) + 1,
    listen: (fn: (x: T[]) => void) => listeners.add(fn),
  };
}

// ---------- Sự kiện ----------
export interface CalEvent {
  id: number;
  title: string;
  start: number;
  end: number | null;
  allDay: boolean;
  remindBefore: number;
  notified: boolean;
  createdAt: number;
}

const mockEvents = mockList<CalEvent>();

export const eventsApi = {
  list: (): Promise<CalEvent[]> => (inTauri ? invoke("list_events") : Promise.resolve(mockEvents.get())),
  add: async (title: string, start: number, end: number | null, allDay: boolean, remindBefore: number): Promise<void> => {
    if (inTauri) return void (await invoke("add_event", { title, start, end, allDay, remindBefore }));
    mockEvents.set([...mockEvents.get(), { id: mockEvents.nextId(), title, start, end, allDay, remindBefore, notified: false, createdAt: Date.now() }]);
  },
  remove: async (id: number): Promise<void> => {
    if (inTauri) return invoke("delete_event", { id });
    mockEvents.set(mockEvents.get().filter((e) => e.id !== id));
  },
  onChanged: (fn: (x: CalEvent[]) => void): void => {
    if (inTauri) void listen<CalEvent[]>("events-changed", (e) => fn(e.payload));
    else mockEvents.listen(fn);
  },
};

// ---------- Lịch chạy ----------
export type JobAction = "remind" | "open_url" | "open_in_vscode" | "run_command";
export type JobRepeat = "once" | "daily" | "weekdays" | "weekly" | "interval";

export interface JobInput {
  name: string;
  action: JobAction;
  target: string;
  repeat: JobRepeat;
  time: string | null;
  days: number[];
  at: number | null;
  everyMin: number | null;
}

export interface Job extends JobInput {
  id: number;
  enabled: boolean;
  nextRun: number | null;
  lastRun: number | null;
  lastOk: boolean | null;
  createdAt: number;
}

export interface Run {
  id: number;
  jobId: number;
  name: string;
  at: number;
  ok: boolean;
  message: string;
}

const mockJobs = mockList<Job>();
const mockRuns = mockList<Run>();

export const jobsApi = {
  list: (): Promise<Job[]> => (inTauri ? invoke("list_jobs") : Promise.resolve(mockJobs.get())),
  runs: (): Promise<Run[]> => (inTauri ? invoke("list_runs") : Promise.resolve(mockRuns.get())),
  add: async (input: JobInput): Promise<void> => {
    if (inTauri) return void (await invoke("add_job", { input }));
    mockJobs.set([...mockJobs.get(), { ...input, id: mockJobs.nextId(), enabled: true, nextRun: Date.now() + 3_600_000, lastRun: null, lastOk: null, createdAt: Date.now() }]);
  },
  setEnabled: async (id: number, enabled: boolean): Promise<void> => {
    if (inTauri) return invoke("set_job_enabled", { id, enabled });
    mockJobs.set(mockJobs.get().map((j) => (j.id === id ? { ...j, enabled } : j)));
  },
  remove: async (id: number): Promise<void> => {
    if (inTauri) return invoke("delete_job", { id });
    mockJobs.set(mockJobs.get().filter((j) => j.id !== id));
  },
  runNow: async (id: number): Promise<void> => {
    if (inTauri) return invoke("run_job_now", { id });
    const j = mockJobs.get().find((x) => x.id === id);
    if (j) mockRuns.set([...mockRuns.get(), { id: mockRuns.nextId(), jobId: id, name: j.name, at: Date.now(), ok: true, message: "[mock] Done" }]);
  },
  onChanged: (fn: (x: Job[]) => void): void => {
    if (inTauri) void listen<Job[]>("jobs-changed", (e) => fn(e.payload));
    else mockJobs.listen(fn);
  },
  onRuns: (fn: (x: Run[]) => void): void => {
    if (inTauri) void listen<Run[]>("runs-changed", (e) => fn(e.payload));
    else mockRuns.listen(fn);
  },
};

// ---------- Cài đặt ----------
export interface Settings {
  sound: boolean;
  volume: number;
  breakMin: number;
  autostart: boolean;
  /** "en" | "vi" | "zh" | "ja" */
  language: string;
  /** "mie" (drawn) | "classic" (Lottie) */
  catSkin: string;
  /** Cat size multiplier, 0.6 – 1.6 (1 = 220x210 window). */
  catScale: number;
  /** id of the theme add-on in use; "" = default colors. */
  theme: string;
  /** Reload add-ons automatically when their files change. */
  addonDevMode: boolean;
  /** Mie makes interactive pages (page tools + prompt). */
  pagesEnabled: boolean;
  /** Pages may use the internet (https fetch, images, scripts) and embed outside sites in iframes. */
  pagesWeb: boolean;
  /** Model that writes pages from a brief: "haiku" or "same" (the chat's default model). */
  pageModel: string;
}

let mockSettings: Settings = { sound: true, volume: 0.7, breakMin: 45, autostart: false, language: "en", catSkin: "mie", catScale: 1, theme: "", addonDevMode: false, pagesEnabled: true, pagesWeb: true, pageModel: "haiku" };
const settingsListeners = new Set<(s: Settings) => void>();

export const settingsApi = {
  get: (): Promise<Settings> => (inTauri ? invoke("get_settings") : Promise.resolve({ ...mockSettings })),
  set: async (settings: Settings): Promise<Settings> => {
    if (inTauri) return invoke("set_settings", { settings });
    mockSettings = { ...settings };
    settingsListeners.forEach((fn) => fn({ ...mockSettings }));
    return { ...mockSettings };
  },
  onChanged: (fn: (s: Settings) => void): void => {
    if (inTauri) void listen<Settings>("settings-changed", (e) => fn(e.payload));
    else settingsListeners.add(fn);
  },
};

// ---------- Duyệt lệnh ----------
export interface ApprovalRequest {
  id: number;
  tool: string;
  title: string;
  command: string;
  detail: string;
  /** App bên ngoài đang xin (MCP công khai). */
  client?: string | null;
}

export const approvalApi = {
  resolve: (id: number, allow: boolean): Promise<void> =>
    inTauri ? invoke("resolve_approval", { id, allow }) : Promise.resolve(),
  onRequest: (fn: (r: ApprovalRequest) => void): void => {
    if (inTauri) void listen<ApprovalRequest>("approval", (e) => fn(e.payload));
  },
  onDone: (fn: (r: { id: number; allowed: boolean }) => void): void => {
    if (inTauri) void listen<{ id: number; allowed: boolean }>("approval-done", (e) => fn(e.payload));
  },
};

// ---------- MCP công khai ----------
export interface PublicMcpClient {
  id: string;
  name: string;
  created: number;
  lastUsed?: number | null;
  lastTool?: string | null;
}

export interface PublicMcpInfo {
  enabled: boolean;
  port: number;
  tools: { name: string; on: boolean; risky: boolean }[];
  clients: PublicMcpClient[];
  httpRunning: boolean;
  httpError?: string | null;
  exe: string;
}

export interface PublicMcpLog {
  at: number;
  client: string;
  tool: string;
  ok: boolean;
  error?: string | null;
}

const mockMcp: PublicMcpInfo = { enabled: false, port: 47821, tools: [], clients: [], httpRunning: false, exe: "mie-cat.exe" };

export const publicMcpApi = {
  get: (): Promise<PublicMcpInfo> => (inTauri ? invoke("public_mcp_get") : Promise.resolve(mockMcp)),
  set: (enabled: boolean, port: number): Promise<PublicMcpInfo> => invoke("public_mcp_set", { enabled, port }),
  tool: (name: string, on: boolean): Promise<PublicMcpInfo> => invoke("public_mcp_tool", { name, on }),
  addClient: (name: string): Promise<{ client: PublicMcpClient; token: string }> => invoke("public_mcp_client_add", { name }),
  revoke: (id: string): Promise<PublicMcpInfo> => invoke("public_mcp_client_revoke", { id }),
  log: (): Promise<PublicMcpLog[]> => (inTauri ? invoke("public_mcp_log") : Promise.resolve([])),
  clearLog: (): Promise<void> => invoke("public_mcp_log_clear"),
  onChanged: (fn: () => void): void => {
    if (inTauri) void listen("public-mcp-changed", () => fn());
  },
};

// ---------- Lịch sử hành động ----------
export interface Action {
  id: number;
  at: number;
  tool: string;
  title: string;
  target: string | null;
  by: string;
}

let mockHistory: Action[] = [];

export const historyApi = {
  list: (): Promise<Action[]> =>
    inTauri ? invoke("list_history") : Promise.resolve(structuredClone(mockHistory)),
  onChanged: (fn: (items: Action[]) => void): void => {
    if (inTauri) void listen<Action[]>("history-changed", (e) => fn(e.payload));
  },
};

/** Chạy công cụ của Mie (mở web, mở VS Code...) do người dùng bấm. */
export async function runTool(name: string, args: Record<string, unknown>): Promise<{ summary?: string }> {
  if (inTauri) return invoke("run_tool", { name, args });
  const summary = `[mock] ${name} ${JSON.stringify(args)}`;
  mockHistory.push({ id: mockHistory.length + 1, at: Date.now(), tool: name, title: summary, target: null, by: "user" });
  return { summary };
}

// ---------- Chat với Claude ----------
export type ChatEvent =
  | { type: "session"; id: string }
  | { type: "delta"; text: string }
  | { type: "tool"; id: string; name: string; input: Record<string, unknown> }
  | { type: "tool_result"; id: string; isError: boolean; text: string }
  | { type: "done"; isError: boolean; text: string }
  | { type: "notice"; text: string }
  | { type: "error"; text: string }
  | { type: "stopped" }
  | { type: "compacting" }
  | { type: "compacted"; pre?: number; post?: number }
  | { type: "memo" }
  | { type: "memo_done" }
  | { type: "skill"; name: string; dir: string; created: boolean };

const chatListeners = new Set<(e: ChatEvent) => void>();
let mockTimers: number[] = [];

/** Trong trình duyệt: giả lập một lượt trả lời để xem thử giao diện. */
function mockReply(text: string) {
  const emit = (e: ChatEvent, ms: number) =>
    mockTimers.push(window.setTimeout(() => chatListeners.forEach((fn) => fn(e)), ms));
  emit({ type: "session", id: "mock-session" }, 200);
  const words = `Meow! Mie got “${text}”. This is a **mock** reply for previewing the UI in a browser.`.split(" ");
  words.forEach((w, i) => emit({ type: "delta", text: w + " " }, 500 + i * 60));
  const t = 500 + words.length * 60;
  emit({ type: "tool", id: "t1", name: "mcp__mie__create_task", input: { text: "Call mom", due: "2026-12-11T20:00" } }, t + 100);
  emit({ type: "tool_result", id: "t1", isError: false, text: JSON.stringify({ summary: "Created task “Call mom” · remind at 20:00, Dec 11 2026", taskId: 1 }) }, t + 700);
  emit({ type: "delta", text: "Done!" }, t + 900);
  emit({ type: "done", isError: false, text: "" }, t + 1000);
}

export const chatApi = {
  send: async (text: string, attachments: string[] = []): Promise<void> => {
    if (inTauri) return invoke("chat_send", { text, attachments });
    mockReply(text);
  },
  stop: async (): Promise<void> => {
    if (inTauri) return invoke("chat_stop");
    mockTimers.forEach(clearTimeout);
    mockTimers = [];
    chatListeners.forEach((fn) => fn({ type: "stopped" }));
  },
  /** `true`: Mie đang chạy lượt ẩn lưu điều cần nhớ của phiên cũ (xong thì có event `memo_done`). */
  newSession: async (): Promise<boolean> => (inTauri ? invoke("chat_new_session") : false),
  compact: async (): Promise<void> => (inTauri ? invoke("chat_compact") : undefined),
  /** Bật / tắt Voice typing của Windows (Win+H) cho ô đang focus. */
  voiceTyping: async (): Promise<void> => (inTauri ? invoke("voice_typing") : undefined),
  info: async (): Promise<{ dir: string; session: string | null; busy: boolean }> =>
    inTauri ? invoke("chat_info") : { dir: "%APPDATA%\\com.miecat.app\\claude", session: null, busy: false },
  status: async (): Promise<string> => (inTauri ? invoke("claude_status") : "mock (browser)"),
  openDir: async (): Promise<void> => (inTauri ? invoke("chat_open_dir") : undefined),
  onEvent: (fn: (e: ChatEvent) => void): void => {
    if (inTauri) void listen<ChatEvent>("chat", (e) => fn(e.payload));
    else chatListeners.add(fn);
  },
};

// ---------- Skin mèo (plugin) ----------
import type { SkinInfo } from "./cat/plugin";

export const skinsApi = {
  list: (): Promise<SkinInfo[]> => (inTauri ? invoke("list_cat_skins") : Promise.resolve([])),
  /** Ask the desktop cat (main window) to play one of its custom actions. */
  action: (id: string): Promise<void> => (inTauri ? invoke("cat_action", { id }) : Promise.resolve()),
};

// ---------- Addon (manifest v2) ----------
export type AddonType = "skin" | "gadget" | "app" | "theme";
export type Json = null | boolean | number | string | Json[] | { [key: string]: Json };

export interface SettingDef {
  key: string;
  type: "string" | "number" | "boolean" | "select" | "color";
  label: unknown;
  default: Json;
  options?: Json[];
  min?: number;
  max?: number;
  step?: number;
}

export interface AddonInfo {
  id: string;
  type: AddonType;
  manifestVersion: number;
  name: unknown;
  author: string;
  version: string;
  description: unknown;
  icon: string | null;
  width: number;
  height: number;
  permissions: string[];
  missingGrants: string[];
  settings: SettingDef[];
  enabled: boolean;
  error: string | null;
  legacy: boolean;
  migration: string | null;
  canUndoMigration: boolean;
  dataBytes: number;
}

export interface InstallPreview {
  token: string;
  id: string;
  manifest: { type: AddonType; name: unknown; version: string; author: string; description: unknown; permissions: string[] };
  files: number;
  unpacked: number;
  existingVersion: string | null;
  permissions: string[];
}

const off = <T>(v: T) => Promise.resolve(v);

export const addonsApi = {
  list: (): Promise<AddonInfo[]> => (inTauri ? invoke("list_addons") : off([])),
  openDir: (id?: string): Promise<void> => (inTauri ? invoke("open_addons_dir", { id: id ?? null }) : off(undefined)),
  setEnabled: (id: string, enabled: boolean): Promise<void> => (inTauri ? invoke("set_addon_enabled", { id, enabled }) : off(undefined)),
  setPermissions: (id: string, permissions: string[], grant: boolean): Promise<void> =>
    inTauri ? invoke("set_addon_permissions", { id, permissions, grant }) : off(undefined),
  uninstall: (id: string, keepData: boolean): Promise<void> => (inTauri ? invoke("uninstall_addon", { id, keepData }) : off(undefined)),
  clearData: (id: string): Promise<void> => (inTauri ? invoke("addon_clear_data", { id }) : off(undefined)),
  storage: (id: string, op: string, key?: string, value?: Json): Promise<Json> =>
    inTauri ? invoke("addon_storage", { id, op, key: key ?? null, value: value ?? null }) : off(null),
  settingsGet: (id: string): Promise<Record<string, Json>> => (inTauri ? invoke("addon_settings_get", { id }) : off({})),
  settingsSet: (id: string, values: Record<string, Json>): Promise<Record<string, Json>> =>
    inTauri ? invoke("addon_settings_set", { id, values }) : off(values),
  notify: (id: string, text: string): Promise<void> => (inTauri ? invoke("addon_notify", { id, text }) : off(undefined)),
  clipboardWrite: (id: string, text: string): Promise<void> => (inTauri ? invoke("addon_clipboard_write", { id, text }) : off(undefined)),
  themeCss: (): Promise<string> => (inTauri ? invoke("get_theme_css") : off("")),
  inspectZip: async (file: File): Promise<InstallPreview> => {
    if (!inTauri) throw new Error("Only in the app");
    const bytes = new Uint8Array(await file.arrayBuffer());
    return invoke("addon_inspect_zip_bytes", bytes, { headers: { "x-file-name": file.name.replace(/[^\x20-\x7e]/g, "_") } });
  },
  inspectZipPath: (path: string): Promise<InstallPreview> => invoke("addon_inspect_zip_path", { path }),
  installConfirm: (token: string, grant: boolean): Promise<string> => invoke("addon_install_confirm", { token, grant }),
  installCancel: (token: string): Promise<void> => (inTauri ? invoke("addon_install_cancel", { token }) : off(undefined)),
  dropZip: (path: string): Promise<void> => invoke("addon_drop_zip", { path }),
  migrate: (id: string): Promise<void> => invoke("addon_migrate", { id }),
  migrateUndo: (id: string): Promise<void> => invoke("addon_migrate_undo", { id }),
  create: (kind: "skin" | "theme" | "app" | "gadget", name: string): Promise<string> => invoke("addon_create", { kind, name }),
  /** Open an app add-on in its own window (focus it if already open). */
  openApp: (id: string): Promise<void> => invoke("open_addon_app", { id }),
  appInfo: (id: string): Promise<{ id: string; name: Json; icon: string | null; resizable: boolean }> => invoke("addon_app_info", { id }),
  appShown: (): Promise<void> => (inTauri ? invoke("addon_app_shown") : off(undefined)),
  /** An app / gadget asks the cat: say, mood or action (rate limited in Rust). */
  cat: (id: string, op: "say" | "mood" | "action", params: Record<string, unknown>): Promise<void> =>
    inTauri ? invoke("addon_cat", { id, op, params }) : off(undefined),
  /** Permission-gated data for apps / gadgets (checked in Rust). */
  system: (id: string, fields: string[]): Promise<Json> => (inTauri ? invoke("addon_system", { id, fields }) : off({})),
  battery: (id: string): Promise<Json> => (inTauri ? invoke("addon_battery", { id }) : off(null)),
  fetch: (id: string, url: string, method?: string, headers?: Record<string, string>, body?: string): Promise<Json> =>
    invoke("addon_fetch", { id, url, method: method ?? null, headers: headers ?? null, body: body ?? null }),
  mie: (id: string, what: "tasks" | "events"): Promise<Json> => (inTauri ? invoke("addon_mie", { id, what }) : off([])),
  // ---------- Gadgets ----------
  gadgetAdd: (id: string): Promise<number> => invoke("gadget_add", { id }),
  gadgetRemove: (id: string, n: number): Promise<void> => invoke("gadget_remove", { id, n }),
  gadgetList: (): Promise<{ id: string; n: number }[]> => (inTauri ? invoke("gadget_list") : off([])),
  gadgetSettingsGet: (id: string, n: number): Promise<Record<string, Json>> => invoke("gadget_settings_get", { id, n }),
  gadgetSettingsSet: (id: string, n: number, values: Record<string, Json>): Promise<Record<string, Json>> =>
    invoke("gadget_settings_set", { id, n, values }),
  /** A gadget was added / removed (tray, right-click menu, Add-ons page). */
  onGadgetsChanged: (fn: () => void): Promise<() => void> => (inTauri ? listen("gadgets-changed", () => fn()) : off(() => {})),
  /** Right-click menu → Settings on a gadget: open its settings form in the launcher. */
  onGadgetSettingsOpen: (fn: (e: { id: string; n: number }) => void): Promise<() => void> =>
    inTauri ? listen<{ id: string; n: number }>("gadget-settings-open", (e) => fn(e.payload)) : off(() => {}),
  /** Tray asked to open an add-on that still needs permissions: ask here first. */
  onUseRequest: (fn: (e: { id: string }) => void): Promise<() => void> =>
    inTauri ? listen<{ id: string }>("addon-use", (e) => fn(e.payload)) : off(() => {}),
  /** Add-on list or files changed. `dev`: a file was edited (dev mode); `ids` empty = maybe all. */
  onChanged: (fn: (e: { ids: string[]; dev: boolean }) => void): Promise<() => void> =>
    inTauri ? listen<{ ids: string[]; dev: boolean }>("addons-changed", (e) => fn(e.payload)) : off(() => {}),
  onStorage: (fn: (e: { id: string; key: string | null; value: Json }) => void): Promise<() => void> =>
    inTauri ? listen<{ id: string; key: string | null; value: Json }>("addon-storage", (e) => fn(e.payload)) : off(() => {}),
  onSettings: (fn: (e: { id: string; values: Record<string, Json> }) => void): Promise<() => void> =>
    inTauri ? listen<{ id: string; values: Record<string, Json> }>("addon-settings", (e) => fn(e.payload)) : off(() => {}),
  onInstallRequest: (fn: (e: { preview?: InstallPreview; error?: string }) => void): Promise<() => void> =>
    inTauri ? listen<{ preview?: InstallPreview; error?: string }>("addon-install", (e) => fn(e.payload)) : off(() => {}),
};

/** Pick the user's language from a manifest text ("x" or { en, vi, … }). */
export function localized(v: unknown, lang: string): string {
  if (typeof v === "string") return v;
  if (v && typeof v === "object") {
    const o = v as Record<string, unknown>;
    const s = o[lang] ?? o.en ?? Object.values(o)[0];
    return typeof s === "string" ? s : "";
  }
  return "";
}

/** Màu nền của theme sáng hay tối (để đặt `color-scheme`: thanh cuộn, select, lịch chọn ngày). */
export function schemeOf(bg: string | undefined): "light" | "dark" {
  const s = (bg ?? "").trim().toLowerCase();
  let rgb: number[] | null = null;
  const hex = s.match(/^#([0-9a-f]{3}|[0-9a-f]{6})([0-9a-f]{2})?$/);
  if (hex) {
    const x = hex[1].length === 3 ? [...hex[1]].map((c) => c + c).join("") : hex[1];
    rgb = [0, 2, 4].map((i) => parseInt(x.slice(i, i + 2), 16));
  } else {
    const m = s.match(/^rgba?\(\s*(\d+)[\s,]+(\d+)[\s,]+(\d+)/);
    if (m) rgb = [m[1], m[2], m[3]].map(Number);
  }
  if (!rgb) return "light";
  const [r, g, b] = rgb.map((v) => {
    const c = v / 255;
    return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b < 0.25 ? "dark" : "light";
}

/** ":root { --bg: #fff; }" → { "--bg": "#fff" } */
export function parseThemeVars(css: string): Record<string, string> {
  const out: Record<string, string> = {};
  for (const m of css.matchAll(/(--[a-z0-9-]+)\s*:\s*([^;}]+)/gi)) out[m[1]] = m[2].trim();
  return out;
}

export type LauncherView = "search" | "previous" | "chat" | "todo" | "events" | "schedules" | "settings" | "cats" | "addons";

export const windowApi = {
  hideLauncher: (): Promise<void> => (inTauri ? invoke("hide_launcher") : Promise.resolve()),
  openLauncher: (view: LauncherView): Promise<void> => (inTauri ? invoke("open_launcher", { view }) : Promise.resolve()),
  onLauncherShown: (fn: (view: LauncherView) => void): void => {
    if (inTauri) void listen<{ view: LauncherView }>("launcher-shown", (e) => fn(e.payload.view));
  },
};

/** Việc đến hạn mà chưa xong (đã nhắc). */
export const isDueNow = (t: Task, now = Date.now()) => !t.done && t.due !== null && t.due <= now;

// ---------- Trí nhớ của Mie (knowledge + skill) ----------
export type MemoryFile = { path: string; name: string; size: number; modified: number };
export type MemorySkill = { dir: string; name: string; description: string; files: string[]; modified: number };
export type MemoryList = { dir: string; knowledge: MemoryFile[]; skills: MemorySkill[] };

const mockMemory: Record<string, string> = {
  "knowledge/index.md": "# Index\n- About the user: knowledge/user.md\n",
  "knowledge/user.md": "# User\n- Name: (mock)\n",
  "skills/monthly-report/SKILL.md": "---\nname: Monthly report\ndescription: Build the monthly report from doc.xlsx\n---\n\n1. Read doc.xlsx\n",
};

export const memoryApi = {
  list: async (): Promise<MemoryList> => {
    if (inTauri) return invoke("memory_list");
    const knowledge = Object.keys(mockMemory)
      .filter((p) => p.startsWith("knowledge/"))
      .map((p) => ({ path: p, name: p.slice(10), size: mockMemory[p].length, modified: Date.now() }));
    const skills = [{ dir: "monthly-report", name: "Monthly report", description: "Build the monthly report from doc.xlsx", files: ["skills/monthly-report/SKILL.md"], modified: Date.now() }];
    return { dir: "%APPDATA%\\com.miecat.app\\claude", knowledge, skills };
  },
  read: async (path: string): Promise<string> => (inTauri ? invoke("memory_read", { path }) : (mockMemory[path] ?? "")),
  write: async (path: string, content: string): Promise<void> => {
    if (inTauri) return invoke("memory_write", { path, content });
    mockMemory[path] = content;
  },
  remove: async (path: string): Promise<void> => {
    if (inTauri) return invoke("memory_delete", { path });
    for (const k of Object.keys(mockMemory)) if (k === path || k.startsWith(path + "/")) delete mockMemory[k];
  },
  onChanged: (fn: () => void): void => {
    if (inTauri) void listen("memory-changed", () => fn());
  },
};

// ---------- Đính kèm (inbox) ----------
/** File đã chép vào `inbox\<ngày>\`: `path` tương đối với thư mục làm việc của Mie. */
export type Attachment = { path: string; name: string; size: number; image: boolean; preview: string | null };

const readPreview = (file: File): Promise<string | null> =>
  file.type.startsWith("image/") && file.size <= 4 * 1024 * 1024
    ? new Promise((r) => {
        const fr = new FileReader();
        fr.onload = () => r(String(fr.result));
        fr.onerror = () => r(null);
        fr.readAsDataURL(file);
      })
    : Promise.resolve(null);

export const attachApi = {
  /** Kéo thả: chép file ở đường dẫn này vào inbox. */
  path: async (path: string): Promise<Attachment> => {
    if (inTauri) return invoke("chat_attach_path", { path });
    const name = path.split(/[\\/]/).pop() ?? path;
    return { path: `inbox\\mock\\${name}`, name, size: 0, image: false, preview: null };
  },
  /** 📎 / dán: gửi nội dung file. */
  file: async (file: File, name = file.name): Promise<Attachment> => {
    if (inTauri) {
      const bytes = new Uint8Array(await file.arrayBuffer());
      return invoke("chat_attach_bytes", bytes, { headers: { "x-name": encodeURIComponent(name) } });
    }
    return { path: `inbox\\mock\\${name}`, name, size: file.size, image: file.type.startsWith("image/"), preview: await readPreview(file) };
  },
  /** Mở file trong thư mục làm việc của Mie (`reveal`: hiện trong Explorer). */
  open: async (path: string, reveal = false): Promise<void> => (inTauri ? invoke("chat_open_file", { path, reveal }) : undefined),
};

// ---------- Interactive pages (pages\<id>\ in Mie's working folder) ----------
export interface PageInfo {
  id: string;
  title: string;
  template: string | null;
  created: string | null;
  modified: string | null;
  path: string;
}
/** Files of a page changed. `data_only`: only data.json (push it, do not reload). */
export type PageChange = { id: string; data_only: boolean };

export const pagesApi = {
  list: (): Promise<PageInfo[]> => (inTauri ? invoke("pages_list") : off([])),
  info: (id: string): Promise<PageInfo> => invoke("page_info", { id }),
  data: (id: string): Promise<Json> => (inTauri ? invoke("page_data", { id }) : off(null)),
  stateGet: (id: string): Promise<Json> => (inTauri ? invoke("page_state", { id, value: null, set: false }) : off(null)),
  stateSet: (id: string, value: Json): Promise<void> => (inTauri ? invoke("page_state", { id, value, set: true }) : off(undefined)),
  /** Show the page as a card in the chat. */
  open: (id: string): Promise<PageInfo> => invoke("page_open", { id }),
  reveal: (id: string): Promise<void> => invoke("page_reveal", { id }),
  /** Open the page in its own window (focus it if already open). */
  openWindow: (id: string): Promise<void> => invoke("page_window", { id }),
  rename: (id: string, title: string): Promise<PageInfo> => invoke("page_rename", { id, title }),
  /** Move the page to pages/.trash (closes its window; chat cards stop running it). */
  remove: (id: string): Promise<void> => invoke("page_delete", { id }),
  /** A page's name changed. */
  onMeta: (fn: (p: PageInfo) => void): Promise<() => void> => (inTauri ? listen<PageInfo>("page-meta", (e) => fn(e.payload)) : off(() => {})),
  onDeleted: (fn: (e: { id: string }) => void): Promise<() => void> =>
    inTauri ? listen<{ id: string }>("page-deleted", (e) => fn(e.payload)) : off(() => {}),
  /** Pages that have their own window now. */
  windows: (): Promise<string[]> => (inTauri ? invoke("page_windows") : off([])),
  onOpen: (fn: (p: PageInfo) => void): Promise<() => void> => (inTauri ? listen<PageInfo>("page-open", (e) => fn(e.payload)) : off(() => {})),
  onWindow: (fn: (e: { id: string; open: boolean }) => void): Promise<() => void> =>
    inTauri ? listen<{ id: string; open: boolean }>("page-window", (e) => fn(e.payload)) : off(() => {}),
  onChanged: (fn: (c: PageChange[]) => void): Promise<() => void> =>
    inTauri ? listen<PageChange[]>("pages-changed", (e) => fn(e.payload)) : off(() => {}),
  /** Mie asked to reload page `id` (reload_page). */
  onReload: (fn: (e: { id: string }) => void): Promise<() => void> =>
    inTauri ? listen<{ id: string }>("page-reload", (e) => fn(e.payload)) : off(() => {}),
  /** page.send from a page window (its chat is the launcher's). */
  onSend: (fn: (e: { info: PageInfo; text: string; data: Json }) => void): Promise<() => void> =>
    inTauri ? listen<{ info: PageInfo; text: string; data: Json }>("page-send", (e) => fn(e.payload)) : off(() => {}),
};
