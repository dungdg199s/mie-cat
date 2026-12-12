import lottie from "lottie-web/build/player/lottie_light";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { api, inTauri, isDueNow, settingsApi, windowApi, type Task } from "./api";
import { play } from "./sound";
import { syncLanguage, t } from "./i18n";
import blackCat from "./assets/cats/black-cat.json";

const catEl = document.querySelector<HTMLDivElement>("#cat")!;
const bubbleEl = document.querySelector<HTMLDivElement>("#bubble")!;

// Đẩy lỗi JS ra terminal của `tauri dev` (WebView không có console để xem).
function log(msg: string) {
  if (inTauri) invoke("js_log", { msg }).catch(() => {});
  else console.log(msg);
}
window.addEventListener("error", (e) => log(`JS error: ${e.message} @ ${e.filename}:${e.lineno}`));
window.addEventListener("unhandledrejection", (e) => log(`Unhandled: ${e.reason}`));

// ---------- Hoạt ảnh ----------
const anim = lottie.loadAnimation({
  container: catEl,
  renderer: "svg",
  loop: true,
  autoplay: true,
  animationData: blackCat,
});

// ---------- Vùng bấm được (click-through ở mọi chỗ khác) ----------
const HIT_PADDING = 6;

/** Khung bao phần hình mèo thật sự được vẽ (gộp các nét vẽ), không tính phần canvas trong suốt. */
function drawnBox(): DOMRect | null {
  let l = Infinity, t = Infinity, r = -Infinity, b = -Infinity;
  for (const p of catEl.querySelectorAll("svg path")) {
    if (p.closest("defs")) continue;
    const box = p.getBoundingClientRect();
    if (box.width === 0 && box.height === 0) continue;
    l = Math.min(l, box.left);
    t = Math.min(t, box.top);
    r = Math.max(r, box.right);
    b = Math.max(b, box.bottom);
  }
  return l === Infinity ? null : new DOMRect(l, t, r - l, b - t);
}

function reportHitRect() {
  const r = drawnBox();
  if (!r || !inTauri) return;
  invoke("set_hit_rect", {
    x: r.left - HIT_PADDING,
    y: r.top - HIT_PADDING,
    w: r.width + HIT_PADDING * 2,
    h: r.height + HIT_PADDING * 2,
  }).catch((err) => log(`set_hit_rect: ${err}`));
}

anim.addEventListener("DOMLoaded", reportHitRect);
window.addEventListener("resize", reportHitRect);
// Đuôi ve vẩy / mèo nhún nhảy làm khung bao đổi, cập nhật định kỳ cho chắc.
setInterval(reportHitRect, 500);

// ---------- Bong bóng thoại ----------
let bubbleTimer: number | undefined;

/** Hiện bong bóng; `ms = 0` thì giữ nguyên tới khi có câu khác. */
function say(text: string, ms = 3000) {
  bubbleEl.textContent = text;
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
  catEl.classList.toggle("alert", on);
  anim.setSpeed(on ? 2.5 : 1);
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
    play(r.kind === "event" ? "event" : "reminder");
    // Tiếng mèo kêu theo sau tiếng chuông cho dễ thương.
    window.setTimeout(() => play("meow"), 900);
    showAlert();
  });
}

// ---------- Bấm vào mèo ----------
function onCatClick() {
  if (alerting.length) {
    // Đang réo: thôi réo và mở đúng công cụ để bạn xử lý.
    const kind = alerting[alerting.length - 1].kind;
    alerting = [];
    setAlertMode(false);
    hush();
    windowApi.openLauncher(kind === "event" ? "events" : kind === "schedule" ? "schedules" : "todo");
    return;
  }
  const open = tasks.filter((t) => !t.done).length;
  say(Math.random() < 0.4 && open ? t("tasksLeft", { n: open }) : pick(PET_LINES), 2000);
  play("mew");
  anim.setSpeed(2);
  window.setTimeout(() => !alerting.length && anim.setSpeed(1), 1500);
}

// Chuột phải vào mèo: mở lại launcher ở màn hình trước đó.
catEl.addEventListener("contextmenu", (e) => {
  e.preventDefault();
  windowApi.openLauncher("previous");
});

// ---------- Kéo thả vs. bấm ----------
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
    if (!alerting.length) say(t("breakMsg", { n: minutes }), 8000);
  }, minutes * 60 * 1000);
}

settingsApi.get().then((s) => scheduleBreak(s.breakMin)).catch(() => scheduleBreak(45));
settingsApi.onChanged((s) => scheduleBreak(s.breakMin));

syncLanguage(
  () => settingsApi.get().then((x) => x.language),
  (fn) => settingsApi.onChanged((x) => fn(x.language)),
);
say(t("greet"), 4000);
