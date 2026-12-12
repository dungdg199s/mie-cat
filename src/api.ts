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
}

let mockSettings: Settings = { sound: true, volume: 0.7, breakMin: 45, autostart: false, language: "en", catSkin: "mie", catScale: 1 };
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
  | { type: "stopped" };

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
  send: async (text: string): Promise<void> => {
    if (inTauri) return invoke("chat_send", { text });
    mockReply(text);
  },
  stop: async (): Promise<void> => {
    if (inTauri) return invoke("chat_stop");
    mockTimers.forEach(clearTimeout);
    mockTimers = [];
    chatListeners.forEach((fn) => fn({ type: "stopped" }));
  },
  newSession: async (): Promise<void> => (inTauri ? invoke("chat_new_session") : undefined),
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
  openDir: (): Promise<void> => (inTauri ? invoke("open_cats_dir") : Promise.resolve()),
  /** Ask the desktop cat (main window) to play one of its custom actions. */
  action: (id: string): Promise<void> => (inTauri ? invoke("cat_action", { id }) : Promise.resolve()),
};

export type LauncherView = "search" | "previous" | "chat" | "todo" | "events" | "schedules" | "settings" | "cats";

export const windowApi = {
  hideLauncher: (): Promise<void> => (inTauri ? invoke("hide_launcher") : Promise.resolve()),
  openLauncher: (view: LauncherView): Promise<void> => (inTauri ? invoke("open_launcher", { view }) : Promise.resolve()),
  onLauncherShown: (fn: (view: LauncherView) => void): void => {
    if (inTauri) void listen<{ view: LauncherView }>("launcher-shown", (e) => fn(e.payload.view));
  },
};

/** Việc đến hạn mà chưa xong (đã nhắc). */
export const isDueNow = (t: Task, now = Date.now()) => !t.done && t.due !== null && t.due <= now;
