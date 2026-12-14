// Window of an interactive page (label "page-<id>"): Mie's title bar around the page host.
// page.send goes to the launcher's chat (that is where Mie answers).
import { emitTo } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { pagesApi, settingsApi, windowApi, type Json, type PageInfo } from "./api";
import { currentTheme, forwardChanges, type Theme } from "./addon-host";
import { syncLanguage, t } from "./i18n";
import { mountPage } from "./page-host";

const id = new URLSearchParams(location.search).get("id") ?? "";
const win = getCurrentWindow();
const body = document.querySelector<HTMLElement>(".app-body")!;
const nameEl = document.querySelector<HTMLElement>(".app-name")!;

function applyTheme(theme: Theme) {
  const css = Object.entries(theme.vars)
    .filter(([k]) => /^--[a-z0-9-]+$/.test(k))
    .map(([k, v]) => `${k}:${v};`)
    .join("");
  const el = document.getElementById("theme-vars")!;
  if (el !== document.head.lastElementChild) document.head.append(el);
  el.textContent = css ? `:root{${css}}` : "";
}

async function onSend(info: PageInfo, text: string, data: Json) {
  await windowApi.openLauncher("chat");
  await emitTo("launcher", "page-send", { info, text, data });
}

async function start() {
  const btn = (sel: string, key: Parameters<typeof t>[0], fn: () => void) => {
    const b = document.querySelector<HTMLButtonElement>(sel)!;
    b.title = b.ariaLabel = t(key);
    b.addEventListener("click", fn);
  };
  btn("#tb-min", "winMinimize", () => void win.minimize());
  btn("#tb-max", "winMaximize", () => void win.toggleMaximize());
  btn("#tb-close", "winClose", () => void win.close());
  applyTheme(await currentTheme());
  forwardChanges("page-window", () => {}, applyTheme, { settings: false });
  let info: PageInfo;
  try {
    info = await pagesApi.info(id);
  } catch (e) {
    body.textContent = String(e);
    return;
  }
  nameEl.textContent = document.title = info.title;
  void pagesApi.onMeta((p) => {
    if (p.id === id) nameEl.textContent = document.title = p.title;
  });
  const view = mountPage(body, info, { onSend, onReady: () => view?.focus() });
}

syncLanguage(
  () => settingsApi.get().then((x) => x.language),
  (fn) => settingsApi.onChanged((x) => fn(x.language)),
);
void start();
