import {
  api,
  approvalApi,
  chatApi,
  eventsApi,
  historyApi,
  isDueNow,
  jobsApi,
  runTool,
  windowApi,
  type Action,
  type ApprovalRequest,
  type CalEvent,
  type ChatEvent,
  type Job,
  type LauncherView,
  type Task,
} from "./api";
import { play } from "./sound";
import { parseTask } from "./timeparse";
import { applyDom, dateShort, t, syncLanguage, type Key } from "./i18n";
import { settingsApi } from "./api";
import { $, ago, CAT, esc, formatDue, h, ICON, iconBtn, matches, norm, openDialogIn, setToast, toast, when } from "./ui";
import * as todoView from "./views/todo";
import * as eventsView from "./views/events";
import * as schedulesView from "./views/schedules";
import * as settingsView from "./views/settings";
import * as addonsView from "./views/addons";
import * as knowledgeView from "./views/knowledge";
import * as pagesView from "./views/pages";
import { addonsApi, attachApi, memoryApi, pagesApi, parseThemeVars, schemeOf, type Attachment, type Json, type MemorySkill, type PageInfo } from "./api";
import { mountPage, sendText, type PageView } from "./page-host";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getCurrentWindow } from "@tauri-apps/api/window";

type View = "search" | "chat" | "todo" | "events" | "schedules" | "settings" | "addons" | "knowledge" | "pages";
const TOOL_VIEWS = { todo: todoView, events: eventsView, schedules: schedulesView, settings: settingsView, addons: addonsView, knowledge: knowledgeView, pages: pagesView };

// ---------- Trạng thái ----------
let tasks: Task[] = [];
let history: Action[] = [];
let events: CalEvent[] = [];
let jobs: Job[] = [];
let sel = 0;
let items: Item[] = [];
let claudeVersion = "";
let sessionId: string | null = null;
let currentView: View = "search";

const qInput = $<HTMLInputElement>("#q");
const resultsEl = $<HTMLDivElement>("#results");
const previewEl = $<HTMLElement>("#preview");

// ---------- Chân trang: trạng thái + thông báo ngắn ----------
let toastTimer: number | undefined;
setToast((text) => {
  $("#status-text").textContent = text;
  $("#status-dot").className = "dot ok";
  window.clearTimeout(toastTimer);
  toastTimer = window.setTimeout(renderStatus, 3500);
});

function renderStatus() {
  $("#status-dot").className = "dot " + (claudeVersion ? "ok" : "bad");
  $("#status-text").textContent = claudeVersion
    ? t("claudeReady", { v: claudeVersion.split(" ")[0] })
    : t("claudeMissing");
}

// ---------- Điều hướng ----------
function showView(v: View) {
  currentView = v;
  for (const id of ["search", "chat", "todo", "events", "schedules", "settings", "addons", "knowledge", "pages"]) {
    $(`#view-${id}`).hidden = id !== v;
  }
  markRail(v);
  $("#hints-keys").hidden = v !== "search";
  if (v === "search") {
    renderSearch();
    qInput.focus();
  } else if (v === "chat") {
    renderChat();
    msgInput.focus();
  } else {
    TOOL_VIEWS[v].render();
    TOOL_VIEWS[v].focus();
  }
}

/** Add-ons page tabs that have their own rail button. */
const RAIL_TABS: Partial<Record<string, string>> = { app: "apps", gadget: "gadgets" };

function markRail(v: View) {
  for (const b of document.querySelectorAll<HTMLButtonElement>(".rail-btn[data-nav]")) {
    const nav = b.dataset.nav;
    // The Apps / Gadgets buttons light up instead of Add-ons while their tab is open.
    const railTab = v === "addons" ? RAIL_TABS[addonsView.currentTab()] : undefined;
    const active = (nav === v && !(nav === "addons" && railTab)) || (!!railTab && nav === railTab);
    b.classList.toggle("active", active);
    if (active) b.setAttribute("aria-current", "page");
    else b.removeAttribute("aria-current");
  }
}

for (const b of document.querySelectorAll<HTMLButtonElement>(".rail-btn[data-nav]")) {
  b.addEventListener("click", () => {
    const nav = b.dataset.nav!;
    if (nav === "apps" || nav === "gadgets") {
      addonsView.selectTab(nav === "apps" ? "app" : "gadget");
      showView("addons");
    } else showView(nav as View);
  });
}
// Đổi tab trong trang Addon → nút App / Addon trên rail sáng đúng.
addonsView.onTabChange(() => markRail(currentView));
// Bấm logo con mèo: mở trang Addon ở tab chọn mèo.
$("#logo-btn").addEventListener("click", () => {
  addonsView.selectTab("skin");
  showView("addons");
});

// Sidebar mở rộng / thu gọn (nhớ trong máy)
const rail = $("#rail");
function setRailExpanded(on: boolean) {
  rail.classList.toggle("expanded", on);
  const pin = $("#rail-pin");
  pin.setAttribute("aria-expanded", String(on));
  pin.setAttribute("aria-label", on ? t("railCollapse") : t("railExpand"));
  pin.title = on ? t("railCollapseShort") : t("railExpandShort");
  $("#rail-pin-icon").innerHTML = on ? ICON.collapse : ICON.expand;
  localStorage.setItem("mie.rail", on ? "1" : "0");
}
$("#rail-pin").addEventListener("click", () => setRailExpanded(!rail.classList.contains("expanded")));
setRailExpanded(localStorage.getItem("mie.rail") === "1");

function renderCounts() {
  const now = Date.now();
  const open = tasks.filter((t) => !t.done);
  const due = open.filter((t) => isDueNow(t, now)).length;
  $("#count-todo").textContent = open.length ? String(open.length) : "";
  $("#count-todo").classList.toggle("hot", due > 0);
  const upcoming = events.filter((e) => (e.end ?? e.start + 3_600_000) >= now).length;
  $("#count-events").textContent = upcoming ? String(upcoming) : "";
  const active = jobs.filter((j) => j.enabled).length;
  $("#count-schedules").textContent = active ? String(active) : "";
}

// ---------- Kết quả tìm kiếm ----------
interface ItemAction {
  label: string;
  primary?: boolean;
  run: () => void;
}
interface Item {
  icon: string;
  title: string;
  meta?: string;
  metaClass?: string;
  kindLabel: string;
  lines: { k: string; v: string }[];
  actions: ItemAction[];
  /** Bấm vào dòng là chạy luôn (lệnh, hỏi Mie) thay vì chỉ chọn. */
  clickRuns?: boolean;
}

const fmtFull = (ms: number) =>
  new Date(ms).toLocaleString("vi-VN", { hour: "2-digit", minute: "2-digit", day: "2-digit", month: "2-digit", year: "numeric" });

const URL_RE = /^(https?:\/\/)?[\w-]+(\.[\w-]+)+(:\d+)?(\/\S*)?$/i;
const PATH_RE = /^[a-z]:[\\/]/i;
const baseName = (p: string) => p.split(/[\\/]/).filter(Boolean).pop() ?? p;

function taskItem(task: Task): Item {
  const overdue = isDueNow(task);
  const actions: ItemAction[] = [
    {
      label: t("aDone"),
      primary: true,
      run: () => {
        play("done");
        api.setDone(task.id, true).then(() => toast(t("tDoneTask", { t: task.text })));
      },
    },
  ];
  if (task.due !== null) actions.push({ label: t("aSnooze"), run: () => api.snooze(task.id, 10).then(() => toast(t("tSnoozed"))) });
  actions.push({ label: t("aAskAbout"), run: () => openChat(t("askAboutTask", { t: task.text }), false) });
  return {
    icon: ICON.task,
    title: task.text,
    meta: task.due !== null ? (overdue ? t("dueNow") : formatDue(task.due)) : t("noDue"),
    metaClass: overdue ? "overdue" : "",
    kindLabel: t("kTask"),
    lines: [
      { k: t("fDue"), v: task.due !== null ? formatDue(task.due) : t("noDue") },
      { k: t("fCreated"), v: ago(task.createdAt) },
    ],
    actions,
  };
}

function eventItem(e: CalEvent): Item {
  return {
    icon: ICON.event,
    title: e.title,
    meta: e.allDay ? t("allDayShort", { d: dateShort(new Date(e.start), false) }) : when(e.start),
    kindLabel: t("kEvent"),
    lines: [
      { k: t("fWhen"), v: e.allDay ? t("allDayLong", { d: dateShort(new Date(e.start)) }) : fmtFull(e.start) },
      { k: t("fRemind"), v: e.allDay ? t("remind8am") : e.remindBefore ? t("remindBeforeN", { n: e.remindBefore }) : t("remindOnTime") },
    ],
    actions: [
      { label: t("aOpenEvents"), primary: true, run: () => showView("events") },
      { label: t("aDelete"), run: () => eventsApi.remove(e.id).then(() => toast(t("tDeleted", { t: e.title }))) },
    ],
  };
}

function jobItem(j: Job): Item {
  return {
    icon: ICON.schedule,
    title: j.name,
    meta: schedulesView.describe(j),
    kindLabel: t("kSchedule"),
    lines: [
      { k: t("fAction"), v: `${j.action} · ${j.target}` },
      { k: t("fNext"), v: j.enabled && j.nextRun && j.nextRun < 8e15 ? when(j.nextRun) : t("paused") },
      { k: t("fLast"), v: j.lastRun ? `${j.lastOk ? t("success") : t("failed")} · ${ago(j.lastRun)}` : t("neverRun") },
    ],
    actions: [
      { label: t("aRunNow"), primary: true, run: () => jobsApi.runNow(j.id).then(() => toast(t("tRunning", { n: j.name }))) },
      { label: j.enabled ? t("aPause") : t("aResume"), run: () => jobsApi.setEnabled(j.id, !j.enabled) },
      { label: t("aOpenSchedules"), run: () => showView("schedules") },
    ],
  };
}

function historyItem(a: Action): Item {
  const actions: ItemAction[] = [];
  if (a.target && (a.tool === "open_url" || a.tool === "open_in_vscode")) {
    const args = a.tool === "open_url" ? { url: a.target } : { path: a.target };
    actions.push({ label: t("aRedo"), primary: true, run: () => doTool(a.tool, args) });
  }
  if (a.tool === "chat" && a.target) actions.push({ label: t("aAskAgain"), primary: true, run: () => openChat(a.target!, true) });
  actions.push({ label: t("aAskAbout"), run: () => openChat(t("askAbout", { t: a.title }), false) });
  const icon =
    { open_url: ICON.web, open_in_vscode: ICON.code, chat: ICON.chat, run_command: ICON.terminal, schedule: ICON.schedule, create_event: ICON.event }[a.tool] ??
    ICON.history;
  const by =
    a.by === "claude"
      ? t("byClaude")
      : a.by === "schedule"
        ? t("bySchedule")
        : a.by?.startsWith("external:")
          ? t("byExternal", { n: a.by.slice(9) })
          : t("byUser");
  return {
    icon,
    title: a.title,
    meta: ago(a.at),
    kindLabel: t("kHistory"),
    lines: [
      { k: t("fAt"), v: fmtFull(a.at) },
      { k: t("fTool"), v: a.tool },
      { k: t("fBy"), v: by },
    ],
    actions,
  };
}

function askItem(query: string): Item {
  const q = query.trim();
  return {
    icon: CAT,
    title: q ? t("askTitle", { q }) : t("chatWithMie"),
    meta: "Tab",
    kindLabel: t("kAsk"),
    lines: [
      { k: t("fMieWill"), v: t("askWill") },
      { k: t("fMieCan"), v: t("askCan") },
    ],
    actions: [{ label: t("aAsk"), primary: true, run: () => openChat(q, true) }],
    clickRuns: true,
  };
}

function cmd(icon: string, title: string, what: string, label: string, run: () => void, kindLabel = t("kCommand")): Item {
  return { icon, title, meta: t("kCommand"), kindLabel, lines: [{ k: t("fWhat"), v: what }], actions: [{ label, primary: true, run }], clickRuns: true };
}

function staticCommands(): Item[] {
  const cmds: Item[] = [
    cmd(ICON.task, t("cTodo"), t("cTodoWhat"), t("aOpen"), () => showView("todo")),
    cmd(ICON.event, t("cEvent"), t("cEventWhat"), t("aOpen"), () => showView("events")),
    cmd(ICON.schedule, t("cSchedule"), t("cScheduleWhat"), t("aOpen"), () => showView("schedules")),
    cmd(ICON.chat, t("cNewChat"), t("cNewChatWhat"), t("aStart"), () => confirmNewSession()),
    cmd(ICON.folder, t("cSessionDir"), t("cSessionDirWhat"), t("aOpenFolder"), () => chatApi.openDir()),
    cmd(ICON.settings, t("cSettings"), t("cSettingsWhat"), t("aOpen"), () => showView("settings")),
  ];
  const seen = new Set<string>();
  for (const a of [...history].reverse()) {
    if (a.tool !== "open_in_vscode" || !a.target || seen.has(a.target)) continue;
    seen.add(a.target);
    const path = a.target;
    cmds.push({
      icon: ICON.code, title: t("openProjectTitle", { name: baseName(path) }), meta: "VS Code", kindLabel: t("kRecentProject"),
      lines: [{ k: t("fPath"), v: path }, { k: t("fLastOpened"), v: ago(a.at) }],
      actions: [{ label: t("aOpenVscode"), primary: true, run: () => doTool("open_in_vscode", { path }) }], clickRuns: true,
    });
    if (seen.size >= 5) break;
  }
  return cmds;
}

/** Lệnh suy ra từ chính câu đang gõ: mở web, mở thư mục, thêm việc. */
function contextualCommands(query: string): Item[] {
  const q = query.trim();
  if (!q) return [];
  const out: Item[] = [];
  if (URL_RE.test(q)) {
    const url = /^https?:\/\//i.test(q) ? q : `https://${q}`;
    out.push({
      icon: ICON.web, title: t("openUrlTitle", { url }), meta: t("metaBrowser"), kindLabel: t("kOpenWeb"), lines: [{ k: t("fAddress"), v: url }],
      actions: [{ label: t("aOpen"), primary: true, run: () => doTool("open_url", { url }) }], clickRuns: true,
    });
  }
  if (PATH_RE.test(q)) {
    out.push({
      icon: ICON.code, title: t("openPathTitle", { p: q }), meta: "VS Code", kindLabel: t("kOpenProject"), lines: [{ k: t("fPath"), v: q }],
      actions: [{ label: t("aOpen"), primary: true, run: () => doTool("open_in_vscode", { path: q }) }], clickRuns: true,
    });
  }
  const parsed = parseTask(q);
  const text = parsed.text || q;
  out.push({
    icon: ICON.plus, title: t("addTaskTitle", { t: text }), meta: parsed.due ? formatDue(parsed.due) : t("noDue"), kindLabel: t("kAddTask"),
    lines: [
      { k: t("fText"), v: text },
      { k: t("fRemindAt"), v: parsed.due ? formatDue(parsed.due) : t("noDueLong") },
    ],
    actions: [{
      label: t("aAddTask"), primary: true,
      run: () => api.add(text, parsed.due).then(() => {
        qInput.value = "";
        toast(t("tTaskAdded", { t: text }) + (parsed.due ? ` · ${formatDue(parsed.due)}` : ""));
        renderSearch();
      }),
    }],
    clickRuns: true,
  });
  if (parsed.due) {
    out.push({
      icon: ICON.event, title: t("addEventTitle", { t: text }), meta: when(parsed.due), kindLabel: t("kAddEvent"),
      lines: [{ k: t("fName"), v: text }, { k: t("fStart"), v: when(parsed.due) }, { k: t("fRemind"), v: t("remindBeforeN", { n: 15 }) }],
      actions: [{
        label: t("aAddEvent"), primary: true,
        run: () => eventsApi.add(text, parsed.due!, null, false, 15).then(() => {
          qInput.value = "";
          toast(`${t("tEventAdded", { t: text })} · ${when(parsed.due!)}`);
          renderSearch();
        }),
      }],
      clickRuns: true,
    });
  }
  return out;
}

interface Group {
  label: string;
  items: Item[];
}

function buildGroups(query: string): { groups: Group[]; emptyNote: false | "ask" | "act" } {
  const q = norm(query.trim());
  const tokens = q.split(/\s+/).filter(Boolean);
  const now = Date.now();
  const openTasks = tasks.filter((t) => !t.done).sort((a, b) => (a.due ?? Infinity) - (b.due ?? Infinity) || a.createdAt - b.createdAt);
  const upcomingEvents = events.filter((e) => (e.end ?? e.start + 3_600_000) >= now).sort((a, b) => a.start - b.start);
  const recent = [...history].reverse();

  if (!q) {
    const groups: Group[] = [{ label: t("gSuggest"), items: staticCommands().slice(0, 3) }];
    const soon = [
      ...openTasks.filter((t) => t.due !== null).slice(0, 3).map((t) => ({ at: t.due!, item: taskItem(t) })),
      ...upcomingEvents.slice(0, 3).map((e) => ({ at: e.start, item: eventItem(e) })),
    ].sort((a, b) => a.at - b.at).slice(0, 4).map((x) => x.item);
    if (soon.length) groups.push({ label: t("gUpcoming"), items: soon });
    const last = recent.slice(0, 3).map(historyItem);
    if (last.length) groups.push({ label: t("gRecent"), items: last });
    groups.push({ label: t("gAsk"), items: [askItem("")] });
    return { groups, emptyNote: false };
  }

  const hitCmds = staticCommands().filter((c) => matches(c.title + " " + c.kindLabel, tokens));
  const hitTasks = openTasks.filter((t) => matches(t.text, tokens)).map(taskItem);
  const hitEvents = upcomingEvents.filter((e) => matches(e.title, tokens)).map(eventItem);
  const hitJobs = jobs.filter((j) => matches(`${j.name} ${j.target}`, tokens)).map(jobItem);
  const hitHistory = recent.filter((a) => matches(a.title + " " + a.tool, tokens)).slice(0, 8).map(historyItem);
  const ctx = contextualCommands(query);
  const ask = askItem(query);
  const realHits = hitCmds.length + hitTasks.length + hitEvents.length + hitJobs.length + hitHistory.length;
  // Ý định rõ ràng (gõ địa chỉ web, đường dẫn, câu có giờ) thì đưa lệnh đó lên đầu.
  const clearIntent = URL_RE.test(query.trim()) || PATH_RE.test(query.trim()) || parseTask(query).due !== null;

  const groups: Group[] = [];
  if (clearIntent) groups.push({ label: t("gDoNow"), items: ctx });
  if (realHits === 0 && !clearIntent) groups.push({ label: t("gAsk"), items: [ask] });
  if (hitCmds.length) groups.push({ label: t("gCommands"), items: hitCmds });
  if (hitTasks.length) groups.push({ label: t("gTasks"), items: hitTasks });
  if (hitEvents.length) groups.push({ label: t("gEvents"), items: hitEvents });
  if (hitJobs.length) groups.push({ label: t("gSchedules"), items: hitJobs });
  if (hitHistory.length) groups.push({ label: t("gDoneRecently"), items: hitHistory });
  if (!clearIntent) groups.push({ label: t("gDoNow"), items: ctx });
  if (realHits > 0 || clearIntent) groups.push({ label: t("gAsk"), items: [ask] });
  return { groups, emptyNote: realHits === 0 ? (clearIntent ? "act" : "ask") : false };
}

function renderSearch() {
  if (currentView !== "search") return;
  const query = qInput.value;
  const { groups, emptyNote } = buildGroups(query);
  items = groups.flatMap((g) => g.items);
  sel = Math.min(Math.max(sel, 0), items.length - 1);

  resultsEl.replaceChildren();
  if (emptyNote) {
    const hint = emptyNote === "act" ? t("emptyHintAct") : t("emptyHintAsk");
    resultsEl.append(
      h("div.empty-note", { html: `<b>${esc(t("emptyTitle", { q: query.trim() }))}</b>${esc(t("emptyBody"))} ${esc(hint)}` }),
    );
  }
  let idx = 0;
  for (const g of groups) {
    if (!g.items.length) continue;
    resultsEl.append(h("div.group", {}, g.label));
    for (const it of g.items) {
      const i = idx++;
      const row = h(
        `button.row${i === sel ? ".sel" : ""}`,
        { type: "button", role: "option", "aria-selected": String(i === sel) },
        h("span.ico", { html: it.icon }),
        h("span.title", {}, it.title),
        h(`span.meta${it.metaClass ? "." + it.metaClass : ""}`, {}, it.meta ?? ""),
      );
      row.addEventListener("click", () => {
        sel = i;
        if (it.clickRuns) it.actions[0]?.run();
        else renderSearch();
      });
      row.addEventListener("dblclick", () => it.actions[0]?.run());
      resultsEl.append(row);
    }
  }
  resultsEl.querySelector(".row.sel")?.scrollIntoView({ block: "nearest" });
  renderPreview(items[sel]);
}

function renderPreview(it: Item | undefined) {
  previewEl.replaceChildren();
  if (!it) return;
  previewEl.append(
    h("div.kind", {}, it.kindLabel),
    h("div.ptitle", {}, it.title),
    h("div.lines", {}, ...it.lines.map((ln) => h("div", {}, h("span.k", {}, ln.k), h("span.v", {}, ln.v)))),
    h("div.actions", {}, ...it.actions.map((a) => h(`button.btn${a.primary ? ".primary" : ""}`, { type: "button", onclick: a.run }, a.label))),
  );
}

async function doTool(name: string, args: Record<string, unknown>) {
  try {
    const r = await runTool(name, args);
    toast(r.summary ?? "Xong");
  } catch (e) {
    toast(t("tError", { e: String(e) }));
  }
}

qInput.addEventListener("input", () => {
  sel = 0;
  renderSearch();
});

qInput.addEventListener("keydown", (e) => {
  if (e.key === "ArrowDown") {
    e.preventDefault();
    sel = Math.min(sel + 1, items.length - 1);
    renderSearch();
  } else if (e.key === "ArrowUp") {
    e.preventDefault();
    sel = Math.max(sel - 1, 0);
    renderSearch();
  } else if (e.key === "Enter") {
    e.preventDefault();
    items[sel]?.actions[0]?.run();
  } else if (e.key === "Tab") {
    e.preventDefault();
    openChat(qInput.value.trim(), true);
  }
});

// Esc: xoá ô tìm → ẩn launcher; ở trang khác thì về Tìm & hỏi.
window.addEventListener("keydown", (e) => {
  if (e.key !== "Escape" || e.defaultPrevented) return;
  // Hộp thoại đang mở: Esc chỉ đóng hộp thoại.
  if (document.querySelector("dialog[open]")) return;
  e.preventDefault();
  if (expandedPage) return setExpanded(null);
  if (currentView === "search") {
    if (qInput.value) {
      qInput.value = "";
      sel = 0;
      renderSearch();
    } else windowApi.hideLauncher();
  } else {
    showView("search");
  }
});

// ---------- Chat ----------
type ToolBlock = {
  type: "tool";
  id: string;
  name: string;
  input: Record<string, unknown>;
  status: "running" | "ok" | "err";
  summary?: string;
  result?: Record<string, unknown>;
  undone?: boolean;
};
type ApprovalBlock = { type: "approval"; req: ApprovalRequest; status: "pending" | "allowed" | "denied" };
type Block = { type: "text"; text: string } | ToolBlock | ApprovalBlock;
type Msg =
  | { role: "user"; text: string; files?: Attachment[] }
  | { role: "mie"; blocks: Block[] }
  | { role: "notice"; text: string }
  | { role: "skill"; name: string; dir: string; created: boolean }
  | { role: "page"; info: PageInfo }
  | { role: "error"; text: string };

const messages: Msg[] = [];
let busy = false;
const messagesEl = $<HTMLDivElement>("#messages");
const msgInput = $<HTMLTextAreaElement>("#msg");
const sendBtn = $<HTMLButtonElement>("#send");

const toolLabel = (name: string) => {
  const key = `tool_${name}` as Key;
  const v = t(key);
  return v === key ? name : v;
};
const shortTool = (name: string) => name.replace(/^mcp__mie__/, "");

/** Markdown tối giản: đoạn, gạch đầu dòng, **đậm**, `code`. Escape trước nên an toàn. */
function md(src: string): string {
  const inline = (s: string) =>
    esc(s).replace(/`([^`]+)`/g, "<code>$1</code>").replace(/\*\*([^*]+)\*\*/g, "<strong>$1</strong>");
  const out: string[] = [];
  let list: string[] = [];
  let para: string[] = [];
  const flush = () => {
    if (para.length) out.push(`<p>${para.map(inline).join("<br>")}</p>`);
    if (list.length) out.push(`<ul>${list.map((l) => `<li>${inline(l)}</li>`).join("")}</ul>`);
    para = [];
    list = [];
  };
  for (const line of src.split("\n")) {
    const m = /^\s*[-*•]\s+(.*)$/.exec(line);
    if (m) {
      if (para.length) flush();
      list.push(m[1]);
    } else if (!line.trim()) flush();
    else {
      if (list.length) flush();
      para.push(line);
    }
  }
  flush();
  return out.join("");
}

/** Thư mục làm việc của Mie: đường dẫn trong đó hiện dạng tương đối cho gọn. */
let workDir = "";
const shortPath = (p: string) =>
  workDir && p.toLowerCase().startsWith(workDir.toLowerCase() + "\\") ? p.slice(workDir.length + 1) : p;

/** Tool có sẵn của Claude Code: kết quả là chữ thô, nên tiêu đề lấy từ đầu vào. */
const BUILTIN_TOOLS = new Set(["Read", "Write", "Edit", "Glob", "Grep", "PowerShell", "WebSearch", "WebFetch"]);

function toolTitle(b: ToolBlock): string {
  const name = shortTool(b.name);
  if (b.undone) return t("undone", { s: b.summary ?? "" });
  if (name === "create_page" && b.status === "running" && b.input.brief) return t("pageBuilding", { t: String(b.input.title ?? "") });
  const builtin = BUILTIN_TOOLS.has(name);
  if (b.status !== "running" && b.summary && !(builtin && b.status === "ok")) return b.summary;
  const i = b.input;
  const detail = shortPath(String(i.text ?? i.title ?? i.name ?? i.url ?? i.file_path ?? i.path ?? i.pattern ?? i.query ?? i.description ?? i.command ?? ""));
  const label = toolLabel(name);
  return `${label}${detail ? `: ${detail}` : ""}${b.status === "running" ? "…" : ""}`;
}

/** Mie tự ghi kiến thức thì im lặng (quyết định của người dùng): không hiện thẻ khi ghi xong. */
function isKnowledgeWrite(b: ToolBlock): boolean {
  if (b.status !== "ok" || !["Write", "Edit", "MultiEdit"].includes(b.name)) return false;
  const p = String(b.input.file_path ?? "").replace(/\//g, "\\");
  return shortPath(p).toLowerCase().startsWith("knowledge\\");
}

/** Đường dẫn file kết quả của một tool (nằm trong outputs\), nếu có. */
function outputFile(b: ToolBlock): string | null {
  const name = shortTool(b.name);
  if ((name === "write_xlsx" || name === "write_docx") && typeof b.result?.path === "string") return b.result.path;
  if (name === "Write" && typeof b.input.file_path === "string") {
    const p = b.input.file_path.replace(/\//g, "\\");
    if (shortPath(p).toLowerCase().startsWith("outputs\\")) return p;
  }
  return null;
}

function lastMie(): Extract<Msg, { role: "mie" }> {
  const last = messages[messages.length - 1];
  if (last && last.role === "mie") return last;
  const m: Msg = { role: "mie", blocks: [] };
  messages.push(m);
  return m;
}

function findBlock<T extends Block>(pred: (b: Block) => boolean): T | undefined {
  for (let i = messages.length - 1; i >= 0; i--) {
    const m = messages[i];
    if (m.role !== "mie") continue;
    const b = m.blocks.find(pred);
    if (b) return b as T;
  }
  return undefined;
}

function toolCard(b: ToolBlock): HTMLElement {
  const name = shortTool(b.name);
  const state = b.status === "running" ? ICON.spin : b.status === "ok" ? ICON.check : ICON.x;
  const card = h(
    `div.toolcard${b.status === "ok" ? ".ok" : b.status === "err" ? ".err" : ""}`,
    {},
    h("span.state", { html: state }),
    h("span.info", {}, h("span.t", {}, toolTitle(b)), h("span.n", {}, name)),
  );
  const r = b.result ?? {};
  let action: { label: string; run: () => void } | null = null;
  if (b.status === "ok" && !b.undone) {
    const undo = (fn: () => Promise<void>) => ({
      label: t("undo"),
      run: async () => {
        await fn();
        b.undone = true;
        renderChat();
      },
    });
    if (name === "create_task" && typeof r.taskId === "number") action = undo(() => api.remove(r.taskId as number));
    else if (name === "create_event" && typeof r.eventId === "number") action = undo(() => eventsApi.remove(r.eventId as number));
    else if (name === "create_schedule" && typeof r.scheduleId === "number") action = undo(() => jobsApi.remove(r.scheduleId as number));
    else if (name === "open_url" && typeof b.input.url === "string") action = { label: t("reopen"), run: () => doTool("open_url", { url: b.input.url }) };
    else if (name === "open_in_vscode" && typeof b.input.path === "string") action = { label: t("reopen"), run: () => doTool("open_in_vscode", { path: b.input.path }) };
    else if ((name === "create_page" || name === "open_page") && typeof r.id === "string") {
      const id = r.id;
      action = { label: t("reopen"), run: () => void pagesApi.open(id).catch((e) => toast(String(e))) };
    }
  }
  if (action) card.append(h("button.link", { type: "button", onclick: action.run }, action.label));
  // File kết quả (Excel, Word, file Mie ghi vào outputs\): mở file / mở thư mục.
  const out = b.status === "ok" ? outputFile(b) : null;
  if (out) {
    const open = (reveal: boolean) => () => attachApi.open(out, reveal).catch((e) => toast(String(e)));
    card.append(
      h("button.link", { type: "button", onclick: open(false) }, t("openFile")),
      h("button.link", { type: "button", onclick: open(true) }, t("showInFolder")),
    );
  }
  if (name === "run_command" && b.status !== "running" && typeof r.output === "string" && r.output.trim()) {
    return h("div.tool-wrap", {}, card, h("pre.output", {}, r.output));
  }
  return card;
}

function approvalCard(b: ApprovalBlock): HTMLElement {
  const { req } = b;
  const card = h(
    `div.approval${b.status !== "pending" ? ".resolved" : ""}`,
    {},
    h("div.ap-head", { html: `${ICON.terminal}<span>${esc(req.client ? t("needApprovalFrom", { tool: req.tool, c: req.client }) : t("needApproval", { tool: req.tool }))}</span>` }),
    h("div.ap-title", {}, req.title),
    req.detail ? h("div.ap-detail", {}, req.detail) : null,
    h("pre.ap-code", {}, req.command),
  );
  if (b.status === "pending") {
    const decide = (allow: boolean) => () => {
      approvalApi.resolve(req.id, allow).catch((e) => toast(String(e)));
    };
    card.append(
      h(
        "div.ap-actions",
        {},
        h("button.btn.primary", { type: "button", onclick: decide(true) }, t("allow")),
        h("button.btn", { type: "button", onclick: decide(false) }, t("deny")),
      ),
    );
  } else {
    card.append(h(`div.ap-result${b.status === "allowed" ? ".ok" : ".err"}`, {}, b.status === "allowed" ? t("allowed") : t("denied")));
  }
  return card;
}

// ---------- Page cards (interactive pages in the chat) ----------
type PageMsg = Extract<Msg, { role: "page" }>;
type PageCard = { el: HTMLElement; body: HTMLElement; title: HTMLElement; expand: HTMLButtonElement; view: PageView | null; mode: string };
/** Cards stay the same DOM nodes across renders: moving / re-adding an iframe would reload the page. */
const pageCards = new Map<PageMsg, PageCard>();
/** Pages open in their own window: their chat cards step aside. */
const windowedPages = new Set<string>();
/** Pages deleted from the "Pages" view: their cards stop running. */
const deletedPages = new Set<string>();
let expandedPage: PageMsg | null = null;

/** Make `parent`'s children `nodes` without detaching nodes that are already there (keeps iframes alive). */
function syncChildren(parent: HTMLElement, nodes: HTMLElement[]) {
  const keep = new Set<Node>(nodes);
  for (const c of [...parent.childNodes]) if (!keep.has(c)) c.remove();
  let ref: ChildNode | null = parent.firstChild;
  for (const n of nodes) {
    if (n === ref) ref = ref.nextSibling;
    else parent.insertBefore(n, ref);
  }
}

/** The newest card of page `id` runs it (unless it has its own window); older ones show a note. */
function livePageMsg(id: string): PageMsg | undefined {
  for (let i = messages.length - 1; i >= 0; i--) {
    const m = messages[i];
    if (m.role === "page" && m.info.id === id) return m;
  }
  return undefined;
}

function setExpandBtn(b: HTMLButtonElement, expanded: boolean) {
  b.innerHTML = expanded ? ICON.minimize : ICON.maximize;
  b.title = b.ariaLabel = t(expanded ? "pageBack" : "pageExpand");
}

function setExpanded(m: PageMsg | null) {
  if (expandedPage === m) return;
  const prev = expandedPage && pageCards.get(expandedPage);
  if (prev) {
    prev.el.classList.remove("expanded");
    setExpandBtn(prev.expand, false);
  }
  expandedPage = m;
  const card = m && pageCards.get(m);
  if (card) {
    card.el.classList.add("expanded");
    setExpandBtn(card.expand, true);
    card.view?.focus();
  } else if (prev) prev.el.scrollIntoView({ block: "nearest" });
}

async function pageSend(info: PageInfo, text: string, data: Json) {
  if (busy) {
    toast(t("pageBusy"));
    throw new Error("Mie is busy");
  }
  setExpanded(null);
  await send(sendText(info, text, data));
}

function pageCard(m: PageMsg): HTMLElement {
  const old = pageCards.get(m);
  if (old) return old.el;
  const id = m.info.id;
  const body = h("div.page-body");
  const title = h("span.page-title", { title: m.info.title }, m.info.title);
  const expand = iconBtn(ICON.maximize, t("pageExpand"), () => setExpanded(expandedPage === m ? null : m));
  const el = h(
    "div.page-card",
    { "data-page": id },
    h(
      "div.page-head",
      {},
      title,
      h("span.grow"),
      h(
        "div.head-actions",
        {},
        expand,
        iconBtn(ICON.window, t("pageWindow"), () => pagesApi.openWindow(id).catch((e) => toast(String(e)))),
        iconBtn(ICON.folder, t("pageFolder"), () => pagesApi.reveal(id).catch((e) => toast(String(e)))),
      ),
    ),
    body,
  ) as HTMLElement;
  pageCards.set(m, { el, body, title, expand: expand as HTMLButtonElement, view: null, mode: "" });
  return el;
}

/** Mount / unmount each card's page after a render; forget cards of messages that are gone. */
function syncPageCards() {
  for (const [m, c] of pageCards) {
    if (messages.includes(m)) continue;
    c.view?.destroy();
    pageCards.delete(m);
    if (expandedPage === m) expandedPage = null;
  }
  for (const [m, c] of pageCards) {
    const id = m.info.id;
    const mode = deletedPages.has(id) ? "deleted" : windowedPages.has(id) ? "window" : livePageMsg(id) === m ? "live" : "elsewhere";
    if (mode === c.mode) continue;
    c.mode = mode;
    c.el.classList.toggle("idle", mode !== "live");
    c.expand.disabled = mode !== "live";
    if (mode === "live") {
      c.view = mountPage(c.body, m.info, { onSend: pageSend });
      continue;
    }
    c.view?.destroy();
    c.view = null;
    if (expandedPage === m) setExpanded(null);
    if (mode === "deleted") {
      c.body.replaceChildren(h("div.page-note", {}, h("span", {}, t("pageDeletedNote"))));
      continue;
    }
    const action =
      mode === "window"
        ? h("button.btn.small", { type: "button", onclick: () => pagesApi.openWindow(id).catch((e) => toast(String(e))) }, t("pageFocusWindow"))
        : h("button.btn.small", { type: "button", onclick: () => openPageCard(m.info) }, t("pageShowHere"));
    c.body.replaceChildren(h("div.page-note", {}, h("span", {}, t(mode === "window" ? "pageInWindow" : "pageElsewhere")), action));
  }
}

/** Show page `info` as a new card at the end of the chat. */
function openPageCard(info: PageInfo) {
  deletedPages.delete(info.id);
  messages.push({ role: "page", info });
  if (currentView !== "chat") showView("chat");
  else renderChat();
}

pagesApi.onOpen((info) => openPageCard(info));
pagesApi.onSend((e) => void pageSend(e.info, e.text, e.data).catch(() => {}));
pagesApi.onWindow((e) => {
  if (e.open) windowedPages.add(e.id);
  else windowedPages.delete(e.id);
  renderChat();
});
pagesApi.onMeta((info) => {
  for (const [m, c] of pageCards) {
    if (m.info.id !== info.id) continue;
    m.info = { ...m.info, title: info.title };
    c.title.textContent = c.title.title = info.title;
  }
});
pagesApi.onDeleted((e) => {
  deletedPages.add(e.id);
  renderChat();
});
void pagesApi.windows().then((ids) => ids.forEach((id) => windowedPages.add(id)));

function renderChat() {
  if (currentView !== "chat") return;
  const out: HTMLElement[] = [];
  if (!messages.length) {
    out.push(
      h("div.welcome", {
        html: `<b>${esc(t("welcomeTitle"))}</b>${esc(t("welcomeBody"))}`,
      }),
    );
  }
  for (const m of messages) {
    if (m.role === "user") {
      if (m.files?.length) out.push(h("div.msg-files", {}, ...m.files.map((f) => fileChip(f))));
      if (m.text) out.push(h("div.msg-user", {}, m.text));
    }
    else if (m.role === "notice") out.push(h("div.notice", {}, m.text));
    else if (m.role === "skill") {
      out.push(
        h(
          "div.skill-chip",
          {},
          h("span", { "aria-hidden": "true" }, "🧠"),
          h("span", {}, m.created ? t("skillAdded", { n: m.name }) : t("skillUpdated", { n: m.name })),
          h("button.btn.link.small", { type: "button", onclick: () => openSkill(m.dir) }, t("skillView")),
        ),
      );
    }
    else if (m.role === "error") out.push(h("div.error-box", {}, m.text));
    else if (m.role === "page") out.push(pageCard(m));
    else {
      const body = h("div.mie-body");
      for (const b of m.blocks) {
        if (b.type === "text") {
          if (b.text.trim()) body.append(h("div.mie-text", { html: md(b.text) }));
        } else if (b.type === "tool") {
          if (!isKnowledgeWrite(b)) body.append(toolCard(b));
        }
        else body.append(approvalCard(b));
      }
      const isLast = m === messages[messages.length - 1];
      if (!body.childElementCount && !(busy && isLast)) continue;
      const waiting = m.blocks.some((b) => b.type === "approval" && b.status === "pending");
      if (busy && isLast && !waiting && !m.blocks.some((b) => b.type === "text" && b.text.trim())) {
        body.append(h("div.thinking", { html: `<span class="dots" aria-hidden="true"><span></span><span></span><span></span></span>${esc(t("thinking"))}` }));
      }
      out.push(h("div.msg-mie", {}, h("div.avatar", { html: CAT }), body));
    }
  }
  syncChildren(messagesEl, out);
  syncPageCards();
  messagesEl.scrollTop = messagesEl.scrollHeight;
  // Nút vừa bấm bị vẽ lại thì focus rơi về body: đưa về ô nhập để gõ tiếp được.
  if (document.activeElement === document.body || !document.activeElement) msgInput.focus();
  sendBtn.innerHTML = busy ? ICON.stop : ICON.send;
  sendBtn.classList.toggle("stop", busy);
  sendBtn.setAttribute("aria-label", busy ? t("stop") : t("send"));
}

function renderChatSub() {
  $("#chat-dot").className = "dot " + (claudeVersion ? "ok" : "bad");
  const ver = claudeVersion ? t("claudeCode", { v: claudeVersion.split(" ")[0] }) : t("claudeMissing");
  $("#chat-sub").textContent = `${ver} · ${sessionId ? t("sessionShort", { id: sessionId.slice(0, 8) }) : t("sessionNew")}`;
}

async function send(text: string) {
  text = text.trim();
  if (busy || attaching || (!text && !pending.length)) return;
  const files = pending.splice(0);
  renderPending();
  messages.push({ role: "user", text, files }, { role: "mie", blocks: [] });
  busy = true;
  renderChat();
  try {
    await chatApi.send(text, files.map((f) => f.path));
  } catch (e) {
    busy = false;
    messages.push({ role: "error", text: String(e) });
    renderChat();
  }
}

/** Chuyển sang chat. `autoSend`: gửi luôn; không thì điền sẵn vào ô nhập. */
function openChat(text: string, autoSend: boolean) {
  qInput.value = "";
  showView("chat");
  if (autoSend && text) send(text);
  else {
    setMsg(text);
    msgInput.focus();
    msgInput.setSelectionRange(text.length, text.length);
  }
}

async function newSession() {
  if (busy) await chatApi.stop();
  const saving = await chatApi.newSession();
  sessionId = null;
  messages.length = 0;
  busy = saving;
  // Phiên cũ còn: Mie chạy một lượt ẩn ghi lại điều cần nhớ trước (event memo_done khi xong).
  if (saving) {
    memoNotice.text = t("memoSaving");
    messages.push(memoNotice);
  }
  renderChatSub();
  showView("chat");
}

const memoNotice: Extract<Msg, { role: "notice" }> = { role: "notice", text: "" };

/** Hỏi lại trước khi làm việc không hoàn tác được trên phiên chat. */
function confirmAction(title: string, body: string[], label: string, run: () => unknown) {
  openDialogIn(
    document.body,
    title,
    body.map((p) => h("p", {}, p)),
    [{ label: t("cancel") }, { label, primary: true, run: () => void run() }],
    (e) => toast(String(e)),
  );
}

/** Phiên mới: chat đang trống thì làm luôn, có nội dung thì hỏi lại. */
function confirmNewSession() {
  if (!sessionId && !messages.length) return void newSession();
  const body = [t("confirmNewBody")];
  if (busy) body.push(t("confirmNewBusy"));
  confirmAction(t("confirmNewTitle"), body, t("newSession"), newSession);
}

function confirmCompact() {
  if (!sessionId) return toast(t("confirmCompactEmpty"));
  if (busy) return toast(t("pageBusy"));
  confirmAction(t("confirmCompactTitle"), [t("compactTitle"), t("confirmCompactBody")], t("compact"), compact);
}

async function compact() {
  if (busy || !sessionId) return;
  busy = true;
  messages.push(compactNotice());
  renderChat();
  try {
    await chatApi.compact();
  } catch (e) {
    busy = false;
    messages.push({ role: "error", text: String(e) });
    renderChat();
  }
}

let lastCompact: Extract<Msg, { role: "notice" }> | null = null;
function compactNotice() {
  lastCompact = { role: "notice", text: t("compacting") };
  return lastCompact;
}

function openSkill(dir: string) {
  showView("knowledge");
  knowledgeView.openSkill(dir);
}

chatApi.onEvent((e: ChatEvent) => {
  switch (e.type) {
    case "session":
      sessionId = e.id;
      renderChatSub();
      return;
    case "delta": {
      const m = lastMie();
      const last = m.blocks[m.blocks.length - 1];
      if (last && last.type === "text") last.text += e.text;
      else m.blocks.push({ type: "text", text: e.text });
      break;
    }
    case "tool":
      lastMie().blocks.push({ type: "tool", id: e.id, name: e.name, input: e.input ?? {}, status: "running" });
      break;
    case "tool_result": {
      const b = findBlock<ToolBlock>((x) => x.type === "tool" && x.id === e.id);
      if (!b) break;
      b.status = e.isError ? "err" : "ok";
      try {
        const r = JSON.parse(e.text);
        b.result = r;
        b.summary = r.summary;
      } catch {
        b.summary = e.text.split("\n")[0].slice(0, 160);
      }
      break;
    }
    case "done": {
      busy = false;
      const last = messages[messages.length - 1];
      if (e.isError) messages.push({ role: "error", text: e.text || t("claudeErr") });
      else if (last?.role === "mie" && !last.blocks.some((b) => b.type === "text" && b.text.trim()) && e.text) last.blocks.push({ type: "text", text: e.text });
      break;
    }
    case "compacting":
      if (!lastCompact || !messages.includes(lastCompact)) messages.push(compactNotice());
      break;
    case "compacted":
      if (!lastCompact || !messages.includes(lastCompact)) messages.push(compactNotice());
      lastCompact!.text = t("compacted", { pre: e.pre ?? "?", post: e.post ?? "?" });
      lastCompact = null;
      break;
    case "memo":
      memoNotice.text = t("memoSaving");
      break;
    case "memo_done":
      busy = false;
      memoNotice.text = t("memoDone");
      break;
    case "skill":
      messages.push({ role: "skill", name: e.name, dir: e.dir, created: e.created });
      break;
    case "notice":
      messages.push({ role: "notice", text: e.text }, { role: "mie", blocks: [] });
      break;
    case "error":
      busy = false;
      messages.push({ role: "error", text: e.text });
      break;
    case "stopped":
      busy = false;
      messages.push({ role: "notice", text: t("stopped") });
      break;
  }
  renderChat();
});

// Claude xin chạy lệnh: hiện thẻ duyệt trong chat và đưa người dùng tới đó.
approvalApi.onRequest((req) => {
  lastMie().blocks.push({ type: "approval", req, status: "pending" });
  play("reminder");
  if (currentView !== "chat") showView("chat");
  else renderChat();
});
approvalApi.onDone(({ id, allowed }) => {
  const b = findBlock<ApprovalBlock>((x) => x.type === "approval" && x.req.id === id);
  if (b) b.status = allowed ? "allowed" : "denied";
  renderChat();
});
const hasPendingApproval = () =>
  messages.some((m) => m.role === "mie" && m.blocks.some((b) => b.type === "approval" && b.status === "pending"));

$<HTMLFormElement>("#composer").addEventListener("submit", (e) => {
  e.preventDefault();
  if (busy) {
    chatApi.stop();
    return;
  }
  const text = msgInput.value;
  setMsg("");
  send(text);
});

// ---------- Ô nhập: nhiều dòng + gợi ý ----------
const MSG_MAX_H = 160;
/** Ô nhập tự giãn theo nội dung, tối đa MSG_MAX_H rồi cuộn. */
function fitMsg() {
  msgInput.style.height = "auto";
  const h = Math.min(msgInput.scrollHeight, MSG_MAX_H);
  msgInput.style.height = `${h}px`;
  msgInput.style.overflowY = msgInput.scrollHeight > MSG_MAX_H ? "auto" : "hidden";
}
function setMsg(text: string) {
  msgInput.value = text;
  fitMsg();
  updateSuggest();
}

// Gợi ý chỉ mở khi ô nhập bắt đầu bằng "/" (một từ, chưa có khoảng trắng): lệnh của app + skill của Mie.
type Suggestion = { name: string; icon: string; title: string; what: string; kind?: string; run?: () => void; fill?: string };
const suggestEl = $<HTMLDivElement>("#suggest");
let suggestions: Suggestion[] = [];
let sgSel = 0;
/** Giá trị ô nhập lúc người dùng bấm Esc: giữ đóng tới khi gõ khác đi. */
let sgDismissed: string | null = null;
let skills: MemorySkill[] | null = null;

const loadSkills = () =>
  memoryApi.list().then((l) => {
    skills = l.skills;
    if (!suggestEl.hidden) updateSuggest();
  }, () => void (skills = []));
memoryApi.onChanged(() => void loadSkills());

function allSuggestions(): Suggestion[] {
  const view = (name: string, icon: string, v: View, title: Key, what: Key): Suggestion =>
    ({ name, icon, title: t(title), what: t(what), run: () => showView(v) });
  const out: Suggestion[] = [];
  if (busy) out.push({ name: "stop", icon: ICON.stop, title: t("stop"), what: t("sgStopWhat"), run: () => void chatApi.stop() });
  out.push(
    { name: "new", icon: ICON.newChat, title: t("cNewChat"), what: t("cNewChatWhat"), run: () => confirmNewSession() },
    { name: "compact", icon: ICON.compact, title: t("compact"), what: t("compactTitle"), run: () => confirmCompact() },
    { name: "folder", icon: ICON.folder, title: t("openSessionDir"), what: t("cSessionDirWhat"), run: () => void chatApi.openDir() },
    view("todo", ICON.task, "todo", "navTodo", "cTodoWhat"),
    view("events", ICON.event, "events", "navEvents", "cEventWhat"),
    view("schedules", ICON.schedule, "schedules", "navSchedules", "cScheduleWhat"),
    view("pages", ICON.page, "pages", "navPages", "navPagesFull"),
    view("knowledge", ICON.file, "knowledge", "navKnowledge", "navKnowledgeFull"),
    view("settings", ICON.settings, "settings", "navSettings", "cSettingsWhat"),
  );
  for (const sk of skills ?? [])
    out.push({ name: sk.dir, icon: ICON.cmd, title: sk.name, what: sk.description, kind: t("sgSkill"), fill: t("sgUseSkill", { n: sk.name }) });
  return out;
}

function updateSuggest() {
  const v = msgInput.value;
  const m = /^\/([^\s/]*)$/.exec(v);
  if (!m || v === sgDismissed) return closeSuggest();
  sgDismissed = null;
  if (skills === null) void loadSkills();
  const q = norm(m[1]);
  const all = allSuggestions();
  const list = q ? all.filter((s) => norm(s.name).startsWith(q)) : all;
  if (q) list.push(...all.filter((s) => !list.includes(s) && (norm(s.name).includes(q) || matches(s.title, [q]))));
  const keep = suggestions[sgSel]?.name;
  suggestions = list;
  sgSel = Math.max(0, list.findIndex((s) => s.name === keep));
  if (!list.length) return closeSuggest();
  renderSuggest();
}

function renderSuggest() {
  suggestEl.replaceChildren(
    ...suggestions.map((s, i) =>
      h(
        "div.sg-item" + (i === sgSel ? ".sel" : ""),
        {
          role: "option",
          id: `sg-${i}`,
          "aria-selected": i === sgSel ? "true" : "false",
          // mousedown: giữ focus ở ô nhập.
          onmousedown: (e: MouseEvent) => {
            e.preventDefault();
            sgSel = i;
            pickSuggest(true);
          },
          onmousemove: () => {
            if (sgSel === i) return;
            sgSel = i;
            renderSuggest();
          },
        },
        h("span.sg-icon", { html: s.icon }),
        h("span.sg-name", {}, `/${s.name}`),
        h("span.sg-title", {}, s.title),
        h("span.sg-what", {}, s.what),
        s.kind ? h("span.sg-kind", {}, s.kind) : null,
      ),
    ),
    h("div.sg-keys", {}, t("sgKeys")),
  );
  suggestEl.hidden = false;
  msgInput.setAttribute("aria-expanded", "true");
  msgInput.setAttribute("aria-activedescendant", `sg-${sgSel}`);
  suggestEl.querySelector(".sg-item.sel")?.scrollIntoView({ block: "nearest" });
}

function closeSuggest() {
  suggestions = [];
  sgSel = 0;
  suggestEl.hidden = true;
  suggestEl.replaceChildren();
  msgInput.setAttribute("aria-expanded", "false");
  msgInput.removeAttribute("aria-activedescendant");
}

/** `run`: Enter/bấm chuột → chạy lệnh; Tab → chỉ điền chữ vào ô nhập. */
function pickSuggest(run: boolean) {
  const s = suggestions[sgSel];
  if (!s) return;
  if (s.fill !== undefined) setMsg(s.fill);
  else if (run && s.run) {
    setMsg("");
    s.run();
  } else setMsg(`/${s.name}`);
  msgInput.focus();
  const n = msgInput.value.length;
  msgInput.setSelectionRange(n, n);
}

msgInput.addEventListener("input", () => {
  fitMsg();
  updateSuggest();
});
msgInput.addEventListener("blur", () => closeSuggest());

msgInput.addEventListener("keydown", (e) => {
  if (e.isComposing) return;
  if (!suggestEl.hidden && suggestions.length) {
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      const n = suggestions.length;
      sgSel = (sgSel + (e.key === "ArrowDown" ? 1 : n - 1)) % n;
      renderSuggest();
      return;
    }
    if (e.key === "Tab" || (e.key === "Enter" && !e.shiftKey)) {
      e.preventDefault();
      pickSuggest(e.key === "Enter");
      return;
    }
    if (e.key === "Escape") {
      e.preventDefault();
      sgDismissed = msgInput.value;
      closeSuggest();
      return;
    }
  }
  // Enter gửi, Shift+Enter xuống dòng.
  if (e.key === "Enter" && !e.shiftKey && !e.ctrlKey && !e.altKey) {
    e.preventDefault();
    $<HTMLFormElement>("#composer").requestSubmit();
  }
});

// ---------- Đính kèm: 📎, dán, kéo thả ----------
const pending: Attachment[] = [];
let attaching = 0;
const pendingEl = $<HTMLDivElement>("#attach-row");
const fileInput = $<HTMLInputElement>("#attach-input");

const fmtSize = (n: number) => (n >= 1048576 ? `${(n / 1048576).toFixed(1)} MB` : `${Math.max(1, Math.round(n / 1024))} KB`);

/** Một file đính kèm: ảnh thì hiện ảnh nhỏ, file khác thì icon + tên. `remove`: nút bỏ (lúc chưa gửi). */
function fileChip(f: Attachment, remove?: () => void): HTMLElement {
  const chip = f.preview
    ? h("div.file-chip.img", { title: f.name }, h("img", { src: f.preview, alt: f.name }))
    : h(
        "button.file-chip",
        { type: "button", title: f.path, onclick: () => attachApi.open(f.path).catch((e) => toast(String(e))) },
        h("span.fi", { html: ICON.file }),
        h("span.fn", {}, f.name),
        f.size ? h("span.fs", {}, fmtSize(f.size)) : null,
      );
  if (remove) chip.append(h("button.fx", { type: "button", "aria-label": t("removeAttachment", { n: f.name }), html: ICON.x, onclick: remove }));
  return chip;
}

function renderPending() {
  pendingEl.replaceChildren(
    ...pending.map((f, i) =>
      fileChip(f, () => {
        pending.splice(i, 1);
        renderPending();
      }),
    ),
  );
  if (attaching) pendingEl.append(h("div.notice", {}, t("attaching", { n: attaching })));
  pendingEl.hidden = !pending.length && !attaching;
}

async function attach(jobs: Promise<Attachment>[]) {
  attaching += jobs.length;
  renderPending();
  for (const job of jobs) {
    try {
      pending.push(await job);
    } catch (e) {
      toast(String(e));
    }
    attaching--;
    renderPending();
  }
  msgInput.focus();
}

$("#attach-btn").addEventListener("click", () => fileInput.click());
// 🎤: Voice typing có sẵn của Windows gõ chữ thẳng vào ô chat (người dùng sửa rồi mới gửi).
$("#mic-btn").addEventListener("click", async () => {
  msgInput.focus();
  try {
    await chatApi.voiceTyping();
    toast(t("voiceHint"));
  } catch (e) {
    toast(String(e));
  }
});
fileInput.addEventListener("change", () => {
  const files = [...(fileInput.files ?? [])];
  fileInput.value = "";
  if (files.length) void attach(files.map((f) => attachApi.file(f)));
});
// Dán ảnh / file từ clipboard vào ô chat.
msgInput.addEventListener("paste", (e) => {
  const files = [...(e.clipboardData?.files ?? [])];
  if (!files.length) return;
  e.preventDefault();
  const stamp = new Date().toISOString().slice(11, 19).replace(/:/g, "");
  void attach(
    files.map((f, i) => {
      const ext = f.type.split("/")[1]?.replace("jpeg", "jpg") || "bin";
      const name = f.name && f.name !== "image.png" ? f.name : `pasted-${stamp}${i ? `-${i + 1}` : ""}.${ext}`;
      return attachApi.file(f, name);
    }),
  );
});

$("#chat-new").addEventListener("click", () => confirmNewSession());
$("#chat-compact").addEventListener("click", () => confirmCompact());
$("#win-hide").addEventListener("click", () => windowApi.hideLauncher());
$("#chat-dir").addEventListener("click", () => chatApi.openDir());

// ---------- Dữ liệu ----------
function onData() {
  renderCounts();
  if (currentView === "search") renderSearch();
}

api.onChanged((t) => {
  tasks = t;
  onData();
});
historyApi.onChanged((x) => {
  history = x;
  onData();
});
eventsApi.onChanged((x) => {
  events = x;
  onData();
});
jobsApi.onChanged((x) => {
  jobs = x;
  onData();
});

async function refresh() {
  [tasks, history, events, jobs] = await Promise.all([api.list(), historyApi.list(), eventsApi.list(), jobsApi.list()]);
  onData();
}

// ---------- Mở launcher ----------
windowApi.onLauncherShown((view: LauncherView) => {
  refresh();
  if (hasPendingApproval()) {
    showView("chat");
    return;
  }
  if (view === "search") {
    // Phím tắt: luôn về ô tìm kiếm, chọn sẵn chữ cũ để gõ đè.
    showView("search");
    qInput.select();
  } else if (view === "previous") {
    showView(currentView);
  } else if (view === "cats") {
    addonsView.selectTab("skin");
    showView("addons");
  } else {
    showView(view);
  }
});

// ---------- Khởi động ----------
applyDom();
// Ngôn ngữ trong settings.json khác bản lưu tạm → tải lại cửa sổ theo ngôn ngữ mới.
syncLanguage(
  () => settingsApi.get().then((x) => x.language),
  (fn) => settingsApi.onChanged((x) => fn(x.language)),
);
for (const [name, view] of Object.entries(TOOL_VIEWS)) view.init($(`#view-${name}`));
chatApi
  .status()
  .then((v) => (claudeVersion = v))
  .catch(() => (claudeVersion = ""))
  .finally(() => {
    renderStatus();
    renderChatSub();
  });
chatApi.info().then((i) => {
  sessionId = i.session;
  workDir = i.dir;
  renderChatSub();
});
sendBtn.innerHTML = ICON.send;
$("#attach-btn").innerHTML = ICON.clip;
$("#win-hide").innerHTML = ICON.x;
$("#chat-dir").innerHTML = ICON.folder;
$("#chat-compact").innerHTML = ICON.compact;
$("#chat-new").innerHTML = ICON.newChat;
$("#mic-btn").innerHTML = ICON.mic;
refresh();
showView("search");

// ---------- Addon: theme, cài từ zip ----------
const themeStyle = h("style", { id: "theme-vars" });
document.head.append(themeStyle);
let themeId: string | null = null;
const applyTheme = () =>
  addonsApi
    .themeCss()
    .then((css) => {
      themeStyle.textContent = css;
      document.documentElement.style.colorScheme = schemeOf(parseThemeVars(css)["--bg"]);
    })
    .catch(() => {});
applyTheme();
settingsApi.onChanged((s) => {
  if (s.theme !== themeId) {
    themeId = s.theme;
    applyTheme();
  }
});
void addonsApi.onChanged(() => applyTheme());
// Thả file .zip lên con mèo → cửa sổ mèo nhờ Rust mở launcher và gửi bản xem trước sang đây.
void addonsApi.onInstallRequest((e) => {
  if (e.preview) addonsView.showInstall(e.preview);
  else if (e.error) addonsView.showInstallError(e.error);
});
// Thả file .zip vào launcher.
if ("__TAURI_INTERNALS__" in window) {
  void getCurrentWebview().onDragDropEvent((e) => {
    document.body.classList.toggle("dropping", e.payload.type === "enter" || e.payload.type === "over");
    if (e.payload.type !== "drop") return;
    const zip = e.payload.paths.find((p) => p.toLowerCase().endsWith(".zip"));
    // Trong chat (hoặc không phải gói addon): gửi file cho Mie.
    if (currentView === "chat" || !zip) {
      if (currentView !== "chat") showView("chat");
      void attach(e.payload.paths.map((p) => attachApi.path(p)));
      return;
    }
    addonsView.selectTab("skin");
    showView("addons");
    addonsView.installFromPath(zip);
  });
}

// ---------- Launcher là một cửa sổ: kéo đầu trang để dời, kéo viền để đổi cỡ ----------
// Viền: Tauri tự lo (cửa sổ không khung nhưng resizable). Đầu trang: chỗ trống trên thanh tiêu đề
// của từng màn hình, ô tìm kiếm và thanh bên trái. Bấm đúp → phóng to / thu lại.
const DRAG_AREAS = ".tool-head, .chat-head, .search-bar, .rail";
const NO_DRAG = "button, input, select, textarea, a, label, kbd, [contenteditable], .no-drag";
if ("__TAURI_INTERNALS__" in window) {
  const win = getCurrentWindow();
  document.addEventListener("mousedown", (e) => {
    if (e.button !== 0 || !(e.target instanceof Element)) return;
    if (!e.target.closest(DRAG_AREAS) || e.target.closest(NO_DRAG)) return;
    e.preventDefault();
    if (e.detail === 2) void win.toggleMaximize();
    else void win.startDragging();
  });
  // Phóng to: bỏ lề trong suốt và bo góc để thẻ phủ kín màn hình.
  const syncMax = async () => document.documentElement.classList.toggle("maximized", await win.isMaximized());
  void win.onResized(() => void syncMax());
  void syncMax();
}
