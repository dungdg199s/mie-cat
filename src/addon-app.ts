// Host page of an add-on app window (label "app-<id>"): Mie's title bar around the app's sandboxed
// iframe. Answers the SDK's calls for this app, forwards theme / settings / storage changes, and asks
// the app before closing (MieApp.onClose).
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { addonsApi, inTauri, localized, settingsApi } from "./api";
import { ADDON_ORIGIN, currentTheme, forwardChanges, initMessage, serveRpc, type Theme } from "./addon-host";
import { getLang, syncLanguage, t } from "./i18n";
import { audioVolume, onAudioVolume, play, type SoundName } from "./sound";

const READY_TIMEOUT_MS = 10000;
/** The app must answer a close request within this time, or the window closes anyway. */
const CLOSE_ANSWER_MS = 3000;
const SOUNDS = new Set(["mew", "meow", "done", "reminder", "event"]);

const id = new URLSearchParams(location.search).get("id") ?? "";
const win = getCurrentWindow();
const body = document.querySelector<HTMLElement>(".app-body")!;
const status = document.querySelector<HTMLElement>(".app-status")!;
const nameEl = document.querySelector<HTMLElement>(".app-name")!;
const subEl = document.querySelector<HTMLElement>(".app-sub")!;
const iconEl = document.querySelector<HTMLImageElement>(".app-icon")!;
const minBtn = document.querySelector<HTMLButtonElement>("#tb-min")!;
const maxBtn = document.querySelector<HTMLButtonElement>("#tb-max")!;
const closeBtn = document.querySelector<HTMLButtonElement>("#tb-close")!;

function log(msg: string) {
  if (inTauri) invoke("js_log", { msg: `app "${id}": ${msg}` }).catch(() => {});
  else console.log(msg);
}

function applyTheme(theme: Theme) {
  const css = Object.entries(theme.vars)
    .filter(([k]) => /^--[a-z0-9-]+$/.test(k))
    .map(([k, v]) => `${k}:${v};`)
    .join("");
  // Đặt cuối <head> để đứng sau CSS của trang (Vite chèn CSS sau thẻ có sẵn trong HTML).
  const el = document.getElementById("theme-vars")!;
  if (el !== document.head.lastElementChild) document.head.append(el);
  el.textContent = css ? `:root{${css}}` : "";
}

let frame: HTMLIFrameElement | null = null;
let ready = false;
let closing = false;
let closeTimer: number | undefined;
let appName = id;

const post = (msg: Record<string, unknown>) => frame?.contentWindow?.postMessage({ mie: 1, ...msg }, "*");

function showWindow() {
  void addonsApi.appShown();
}

function fail(message: string) {
  log(message);
  status.textContent = message;
  status.classList.add("error");
  showWindow();
}

function closeNow() {
  closing = true;
  window.clearTimeout(closeTimer);
  void win.close();
}

/** Ask the app (MieApp.onClose) before closing; it can say no. */
function requestClose() {
  if (closing) return;
  if (!ready) return closeNow();
  window.clearTimeout(closeTimer);
  closeTimer = window.setTimeout(closeNow, CLOSE_ANSWER_MS);
  post({ type: "close-request" });
}

function setSub(text: string) {
  subEl.textContent = text;
  void win.setTitle(text ? `${appName} — ${text}` : appName);
}

function onMessage(e: MessageEvent) {
  if (!frame || e.source !== frame.contentWindow || !e.data || e.data.mie !== 1) return;
  const m = e.data as Record<string, unknown>;
  switch (m.type) {
    case "hello":
      initMessage(id, getLang(), body.clientWidth, body.clientHeight).then((init) => {
        post(init);
        post({ type: "audio", volume: audioVolume() });
      });
      break;
    case "ready":
      ready = true;
      status.textContent = "";
      showWindow();
      frame.focus();
      break;
    case "rpc":
      serveRpc(id, m, post);
      break;
    case "say":
      if (typeof m.text === "string") void addonsApi.cat(id, "say", { text: m.text, ms: m.ms }).catch(() => {});
      break;
    case "sound":
      if (typeof m.name === "string" && SOUNDS.has(m.name)) play(m.name as SoundName);
      break;
    case "title":
      setSub(String(m.text ?? "").slice(0, 80));
      break;
    case "close":
      closeNow();
      break;
    case "close-answer":
      window.clearTimeout(closeTimer);
      if (m.ok) closeNow();
      break;
    case "error": {
      const msg = String(m.message ?? "error").slice(0, 500);
      if (ready) log(msg);
      else fail(`${t("appFailed")}\n${msg}`);
      break;
    }
  }
}

async function start() {
  minBtn.title = minBtn.ariaLabel = t("winMinimize");
  maxBtn.title = maxBtn.ariaLabel = t("winMaximize");
  closeBtn.title = closeBtn.ariaLabel = t("winClose");
  status.textContent = t("loading");

  applyTheme(await currentTheme());
  let info: Awaited<ReturnType<typeof addonsApi.appInfo>>;
  try {
    info = await addonsApi.appInfo(id);
  } catch (e) {
    return fail(String(e));
  }
  appName = localized(info.name, getLang()) || id;
  nameEl.textContent = appName;
  document.title = appName;
  if (info.icon) {
    iconEl.src = `${ADDON_ORIGIN}${info.icon}`;
    iconEl.hidden = false;
    iconEl.onerror = () => (iconEl.hidden = true);
  }
  maxBtn.hidden = !info.resizable;

  frame = document.createElement("iframe");
  frame.setAttribute("sandbox", "allow-scripts");
  frame.setAttribute("title", appName);
  frame.src = `${ADDON_ORIGIN}/__frame/${encodeURIComponent(id)}`;
  body.append(frame);
  window.addEventListener("message", onMessage);
  onAudioVolume((volume) => post({ type: "audio", volume }));
  forwardChanges(id, post, applyTheme);
  window.setTimeout(() => !ready && fail(t("appTimeout", { n: READY_TIMEOUT_MS / 1000 })), READY_TIMEOUT_MS);

  // The app was turned off / uninstalled / edited in dev mode.
  void addonsApi.onChanged((e) => {
    if (e.ids.length && !e.ids.includes(id)) return;
    if (e.dev) location.reload();
  });
}

minBtn.addEventListener("click", () => void win.minimize());
maxBtn.addEventListener("click", () => void win.toggleMaximize());
closeBtn.addEventListener("click", requestClose);
// Alt+F4, the taskbar's "Close window" … go through the app too.
if (inTauri)
  void win.onCloseRequested((e) => {
    if (closing) return;
    e.preventDefault();
    requestClose();
  });
document.addEventListener("visibilitychange", () => ready && post({ type: document.hidden ? "hide" : "show" }));

syncLanguage(
  () => settingsApi.get().then((x) => x.language),
  (fn) => settingsApi.onChanged((x) => fn(x.language)),
);
void start();
