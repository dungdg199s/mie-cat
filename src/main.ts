import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { addonsApi, api, inTauri, isDueNow, settingsApi, skinsApi, windowApi, type Task } from "./api";
import { play } from "./sound";
import { getLang, syncLanguage, t } from "./i18n";
import { CAT_EVENTS, cachedSkin, createCat, isBuiltIn, type CatEventName, type CatHooks, type CatView } from "./cat";

const catEl = document.querySelector<HTMLDivElement>("#cat")!;
const bubbleEl = document.querySelector<HTMLDivElement>("#bubble")!;

// Đẩy lỗi JS ra terminal của `tauri dev` (WebView không có console để xem).
function log(msg: string) {
  if (inTauri) invoke("js_log", { msg }).catch(() => {});
  else console.log(msg);
}
window.addEventListener("error", (e) => log(`JS error: ${e.message} @ ${e.filename}:${e.lineno}`));
window.addEventListener("unhandledrejection", (e) => log(`Unhandled: ${e.reason}`));

// ---------- Con mèo ----------
// Kiểu mèo: "mie" (vẽ tay, mặc định), "classic" (Lottie) hoặc id một skin addon trong thư mục addons.
// Đổi kiểu (launcher → bấm logo) → cửa sổ tải lại.
const skinId = cachedSkin();
const hooks: CatHooks = {
  lang: getLang(),
  say: (text, ms) => !alerting.length && say(text, ms),
  sound: (name) => play(name as Parameters<typeof play>[0]),
  onReady: () => sendTime(true),
  onError: (message, fatal) => {
    log(`skin "${skinId}": ${message}`);
    if (fatal) {
      cat.destroy();
      cat = createCat(catEl, "mie");
      sendTime(true);
    }
  },
};
// Skin plugin cần thông tin từ manifest: vẽ mèo mặc định trước, có thông tin thì thay.
let cat: CatView = createCat(catEl, isBuiltIn(skinId) ? skinId : "mie");
if (!isBuiltIn(skinId)) {
  skinsApi.list().then((skins) => {
    const info = skins.find((s) => s.id === skinId);
    if (!info) return log(`skin "${skinId}" not found, using the default cat`);
    cat.destroy();
    cat = createCat(catEl, skinId, info, hooks);
  });
}

// ---------- Vùng bấm được (click-through ở mọi chỗ khác) ----------
const HIT_PADDING = 6;

function reportHitRect() {
  const r = cat.hitBox();
  // Skin tải xong / đổi dáng sau khi bong bóng đã hiện: kéo bong bóng theo đầu mèo.
  if (r && bubbleEl.classList.contains("show")) placeBubble();
  if (!r || !inTauri) return;
  invoke("set_hit_rect", {
    x: r.left - HIT_PADDING,
    y: r.top - HIT_PADDING,
    w: r.width + HIT_PADDING * 2,
    h: r.height + HIT_PADDING * 2,
  }).catch((err) => log(`set_hit_rect: ${err}`));
}

window.addEventListener("resize", reportHitRect);
// Đuôi ve vẩy / mèo nhún nhảy làm khung bao đổi, cập nhật định kỳ cho chắc.
setInterval(reportHitRect, 500);
window.setTimeout(reportHitRect, 300);

// ---------- Mắt nhìn theo chuột, tự ngủ khi vắng người ----------
const SLEEP_AFTER_MS = 10 * 60 * 1000;
/** Ban đêm mèo buồn ngủ hơn. */
const SLEEP_AFTER_NIGHT_MS = 5 * 60 * 1000;
let lastActive = Date.now();
const wake = () => (lastActive = Date.now());

// Chuột vào / rời mèo → sự kiện "hover".
let hovering = false;

function onCursor(x: number, y: number) {
  cat.lookAt(x, y);
  const box = cat.hitBox();
  const over = !!box && x >= box.left && x <= box.right && y >= box.top && y <= box.bottom;
  if (over !== hovering) {
    hovering = over;
    cat.emit("hover", { over });
  }
  // Chuột lại gần mèo cũng tính là có người.
  const r = catEl.getBoundingClientRect();
  if (Math.hypot(x - (r.left + r.width / 2), y - (r.top + r.height / 2)) < 220) wake();
}

if (inTauri) void listen<{ x: number; y: number }>("cursor", (e) => onCursor(e.payload.x, e.payload.y));
else window.addEventListener("mousemove", (e) => onCursor(e.clientX, e.clientY));

// Buổi trong ngày → sự kiện "time" (lúc đầu và mỗi khi đổi buổi).
type Period = "morning" | "noon" | "afternoon" | "evening" | "night";
function periodNow(): Period {
  const h = new Date().getHours();
  if (h >= 5 && h < 11) return "morning";
  if (h >= 11 && h < 13) return "noon";
  if (h >= 13 && h < 18) return "afternoon";
  if (h >= 18 && h < 22) return "evening";
  return "night";
}
let period: Period | null = null;
function sendTime(force = false) {
  const p = periodNow();
  if (force || p !== period) {
    period = p;
    cat.emit("time", { period: p });
  }
}
sendTime(true);
setInterval(() => sendTime(), 60_000);

setInterval(() => {
  const limit = period === "night" ? SLEEP_AFTER_NIGHT_MS : SLEEP_AFTER_MS;
  if (cat.getMood() === "idle" && Date.now() - lastActive > limit) cat.setMood("sleep");
}, 30_000);

// Sự kiện từ phía Rust: chat (Claude), taskAdded, taskDone, launcher.
if (inTauri)
  void listen<{ name: string; data: Record<string, unknown> }>("cat-event", (e) => {
    const name = e.payload.name as CatEventName;
    if (!CAT_EVENTS.includes(name)) return;
    if (name === "chat" || name === "taskDone") wake();
    if (name === "launcher") launcherOpen = !!e.payload.data?.open;
    cat.emit(name, e.payload.data ?? {});
  });

// App / gadget của addon nhờ mèo (Rust đã kiểm tra và giới hạn tần suất).
let moodTimer: number | undefined;
if (inTauri)
  void listen<{ op: string; text?: string; mood?: string; ms?: number; id?: string }>("cat-command", (e) => {
    const c = e.payload;
    wake();
    if (c.op === "say" && c.text) hooks.say?.(c.text, c.ms ?? 3000);
    else if (c.op === "mood" && c.mood && !alerting.length) {
      window.clearTimeout(moodTimer);
      const mood = c.mood as Parameters<CatView["setMood"]>[0];
      if (mood === "happy") cat.pet();
      else {
        cat.setMood(mood);
        moodTimer = window.setTimeout(() => cat.getMood() === mood && cat.setMood("idle"), c.ms ?? 2000);
      }
    } else if (c.op === "action" && c.id) {
      if (cat.getMood() === "sleep") cat.setMood("idle");
      cat.doAction(c.id);
    }
  });

// Skin có hành động riêng: launcher bấm nút → chạy; lúc rảnh thì thỉnh thoảng tự làm một cái.
if (inTauri) void listen<string>("cat-action", (e) => {
  wake();
  if (cat.getMood() === "sleep") cat.setMood("idle");
  cat.doAction(e.payload);
});
const idleActionLoop = () => {
  const list = cat.actions();
  if (list.length && cat.getMood() === "idle" && !alerting.length) cat.doAction(list[Math.floor(Math.random() * list.length)].id);
  window.setTimeout(idleActionLoop, (3 + Math.random() * 4) * 60_000);
};
window.setTimeout(idleActionLoop, 2 * 60_000);

// ---------- Bong bóng thoại ----------
let bubbleTimer: number | undefined;

/** Hiện bong bóng; `ms = 0` thì giữ nguyên tới khi có câu khác. */
/** Cỡ mèo (Cài đặt): cửa sổ mèo phóng theo, bong bóng thì không. */
let catScale = 1;
// Câu chào lúc mở app hiện trước khi cài đặt tải xong: tải xong thì đặt lại bong bóng đang hiện.
const setCatScale = (v?: number) => {
  catScale = v ?? 1;
  if (bubbleEl.classList.contains("show")) placeBubble();
};
settingsApi.get().then((s) => setCatScale(s.catScale)).catch(() => {});
settingsApi.onChanged((s) => setCatScale(s.catScale));

/** Đặt bong bóng ngay trên đầu mèo; số dòng tối đa theo chỗ trống phía trên. */
function placeBubble() {
  const top = cat.hitBox()?.top ?? window.innerHeight - 160;
  const bottom = Math.max(0, window.innerHeight - top + 4);
  bubbleEl.style.bottom = `${bottom}px`;
  const bs = 1 / catScale;
  bubbleEl.style.setProperty("--bs", String(bs));
  const room = window.innerHeight - bottom - 6 - 14 * bs; // lề trên + padding
  bubbleEl.style.setProperty("--bubble-lines", String(Math.max(2, Math.floor(room / (19 * bs)))));
}

function say(text: string, ms = 3000) {
  placeBubble();
  bubbleEl.replaceChildren(Object.assign(document.createElement("div"), { className: "bubble-text", textContent: text }));
  bubbleEl.classList.add("show");
  window.clearTimeout(bubbleTimer);
  if (ms > 0) bubbleTimer = window.setTimeout(() => bubbleEl.classList.remove("show"), ms);
}

function hush() {
  window.clearTimeout(bubbleTimer);
  bubbleEl.classList.remove("show");
}

const PET_LINES = t("petLines").split("|");
const pick = <T>(xs: T[]) => xs[Math.floor(Math.random() * xs.length)];

// ---------- Nhắc nhở ----------
interface Reminder {
  kind: "task" | "event" | "schedule";
  id: number;
  text: string;
}

let tasks: Task[] = [];
/** Những nhắc nhở đang réo (chưa được bấm vào). */
let alerting: Reminder[] = [];

function setAlertMode(on: boolean) {
  wake();
  if (on) cat.setMood("alert");
  else if (cat.getMood() === "alert") cat.setMood("idle");
}

const ALERT_PREFIX: Record<Reminder["kind"], string> = {
  task: t("alertTask"),
  event: t("alertEvent"),
  schedule: t("alertSchedule"),
};

function showAlert() {
  if (alerting.length === 0) {
    setAlertMode(false);
    hush();
    return;
  }
  const latest = alerting[alerting.length - 1];
  const more = alerting.length > 1 ? ` (+${alerting.length - 1})` : "";
  setAlertMode(true);
  say(`${ALERT_PREFIX[latest.kind]}: ${latest.text}${more}`, 0);
}

function onTasksChanged(next: Task[]) {
  tasks = next;
  // Việc đã xong / bị xoá / bị hoãn thì thôi réo.
  const stillDue = new Set(tasks.filter((t) => isDueNow(t)).map((t) => t.id));
  const before = alerting.length;
  alerting = alerting.filter((a) => a.kind !== "task" || stillDue.has(a.id));
  if (alerting.length !== before) showAlert();
}

api.onChanged(onTasksChanged);
api.list().then(onTasksChanged);

if (inTauri) {
  void listen<Reminder>("reminder", (e) => {
    const r = e.payload;
    alerting = alerting.filter((a) => !(a.kind === r.kind && a.id === r.id)).concat(r);
    cat.emit("reminder", { kind: r.kind, text: r.text });
    play(r.kind === "event" ? "event" : "reminder");
    // Tiếng mèo kêu theo sau tiếng chuông cho dễ thương.
    window.setTimeout(() => play("meow"), 900);
    showAlert();
  });
}

// ---------- Bấm vào mèo ----------
let lastClickAt = 0;
/** Launcher đang mở: bấm mèo thì đóng nó (launcher không tự đóng khi bấm ra ngoài). */
let launcherOpen = false;

function onCatClick() {
  const now = Date.now();
  if (now - lastClickAt < 350) cat.emit("doubleClick");
  lastClickAt = now;
  if (alerting.length) {
    // Đang réo: thôi réo và mở đúng công cụ để bạn xử lý.
    const kind = alerting[alerting.length - 1].kind;
    alerting = [];
    setAlertMode(false);
    hush();
    windowApi.openLauncher(kind === "event" ? "events" : kind === "schedule" ? "schedules" : "todo");
    return;
  }
  if (launcherOpen) {
    launcherOpen = false;
    void windowApi.hideLauncher();
    return;
  }
  const open = tasks.filter((t) => !t.done).length;
  wake();
  say(Math.random() < 0.4 && open ? t("tasksLeft", { n: open }) : pick(PET_LINES), 2000);
  play("mew");
  cat.pet();
}

// Chuột phải vào mèo: mở lại launcher ở màn hình trước đó.
catEl.addEventListener("contextmenu", (e) => {
  e.preventDefault();
  windowApi.openLauncher("previous");
});

// ---------- Kéo thả vs. bấm ----------
// Kéo bắt đầu khi chuột nhấn rồi di chuyển; kết thúc khi cửa sổ ngừng di chuyển một lúc
// (lúc hệ điều hành đang kéo cửa sổ, trang web không nhận được sự kiện mouseup).
let dragging = false;
let dragEndTimer: number | undefined;
function endDragSoon(ms: number) {
  window.clearTimeout(dragEndTimer);
  dragEndTimer = window.setTimeout(() => {
    if (!dragging) return;
    dragging = false;
    cat.emit("dragEnd");
    reportHitRect();
  }, ms);
}
function startDrag() {
  dragging = true;
  cat.emit("dragStart");
  endDragSoon(1500); // phòng khi cửa sổ không hề di chuyển
}
if (inTauri) void getCurrentWindow().onMoved(() => dragging && endDragSoon(300));

// Nhấn rồi kéo > 4px = di chuyển cửa sổ; nhấn rồi thả tại chỗ = bấm vào mèo.
const DRAG_THRESHOLD = 4;
let pressAt: { x: number; y: number } | null = null;

catEl.addEventListener("mousedown", (e) => {
  if (e.button !== 0) return;
  pressAt = { x: e.screenX, y: e.screenY };
});

window.addEventListener("mousemove", (e) => {
  if (!pressAt) return;
  if (
    Math.abs(e.screenX - pressAt.x) > DRAG_THRESHOLD ||
    Math.abs(e.screenY - pressAt.y) > DRAG_THRESHOLD
  ) {
    pressAt = null;
    wake();
    if (cat.getMood() === "sleep") cat.setMood("idle");
    startDrag();
    if (inTauri) getCurrentWindow().startDragging().catch((err) => log(`drag: ${err}`));
  }
});

window.addEventListener("mouseup", () => {
  if (!pressAt) return;
  pressAt = null;
  onCatClick();
});

// Chặn menu chuột phải mặc định của WebView.
window.addEventListener("contextmenu", (e) => e.preventDefault());

// ---------- Nhắc nghỉ giải lao (theo cài đặt) ----------
let breakTimer: number | undefined;

function scheduleBreak(minutes: number) {
  window.clearInterval(breakTimer);
  if (minutes <= 0) return;
  breakTimer = window.setInterval(() => {
    if (!alerting.length) {
      say(t("breakMsg", { n: minutes }), 8000);
      cat.emit("break", { minutes });
    }
  }, minutes * 60 * 1000);
}

settingsApi.get().then((s) => scheduleBreak(s.breakMin)).catch(() => scheduleBreak(45));
settingsApi.onChanged((s) => scheduleBreak(s.breakMin));

syncLanguage(
  () => settingsApi.get().then((x) => x.language),
  (fn) => settingsApi.onChanged((x) => fn(x.language)),
);

// Kiểu mèo trong settings.json khác bản đang vẽ → lưu lại và tải lại cửa sổ.
const syncSkin = (skin: string | undefined) => {
  const next = skin && /^[a-z0-9_-]{1,40}$/.test(skin) ? skin : "mie";
  if (next !== cachedSkin()) {
    localStorage.setItem("mie.skin", next);
    location.reload();
  }
};
settingsApi.get().then((x) => syncSkin(x.catSkin)).catch(() => {});
settingsApi.onChanged((x) => syncSkin(x.catSkin));

// Skin addon đang dùng bị sửa (chế độ dev), tắt, gỡ hay cài lại → tải lại cửa sổ.
if (!isBuiltIn(skinId)) {
  void addonsApi.onChanged((e) => {
    if (e.ids.length === 0 || e.ids.includes(skinId)) location.reload();
  });
}

// Thả file .zip lên con mèo → mở trang Addons với hộp xác nhận cài.
if (inTauri) {
  void getCurrentWebview().onDragDropEvent((e) => {
    if (e.payload.type !== "drop") return;
    const zip = e.payload.paths.find((p) => p.toLowerCase().endsWith(".zip"));
    if (zip) addonsApi.dropZip(zip).catch((err) => log(`drop zip: ${err}`));
  });
}
say(t("greet"), 4000);
