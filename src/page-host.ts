// Host of an interactive page (pages\<id>\index.html): used by the chat card and the page window.
// Runs the page in a sandboxed iframe and answers its SDK (/__page-sdk.js): init, state, send.
// The page id always comes from the host, never from the page.
import { invoke } from "@tauri-apps/api/core";
import { inTauri, pagesApi, type Json, type PageInfo } from "./api";
import { ADDON_ORIGIN, currentTheme, forwardChanges, serveRpc, type Rpc } from "./addon-host";
import { getLang, t } from "./i18n";

const READY_TIMEOUT_MS = 10000;
const SEND_GAP_MS = 2000;
const SEND_MAX_BYTES = 16 * 1024;

export type PageHostOpts = {
  /** page.send(text, data): turn it into a chat message (reject to tell the page it failed). */
  onSend: (info: PageInfo, text: string, data: Json) => Promise<void>;
  /** The page drew itself (or failed): the host can focus it, show the window… */
  onReady?: () => void;
};

export type PageView = {
  info: PageInfo;
  /** Last error the page reported (JS error, rejected promise, CSP block). */
  lastError: () => string | null;
  reload: () => void;
  focus: () => void;
  destroy: () => void;
};

function log(id: string, msg: string) {
  if (inTauri) invoke("js_log", { msg: `page "${id}": ${msg}` }).catch(() => {});
  else console.log(msg);
}

/** Mount page `info` into `box` (emptied first). */
export function mountPage(box: HTMLElement, info: PageInfo, opts: PageHostOpts): PageView {
  const id = info.id;
  let frame: HTMLIFrameElement | null = null;
  let ready = false;
  let lastErr: string | null = null;
  let lastSend = 0;
  let timer: number | undefined;
  let gen = 0;
  const veil = document.createElement("div");
  veil.className = "page-veil";

  const post = (msg: Record<string, unknown>) => frame?.contentWindow?.postMessage({ mie: 1, ...msg }, "*");

  function fail(message: string) {
    log(id, message);
    veil.textContent = `${t("pageFailed")}\n${message}`;
    veil.classList.add("error");
    veil.hidden = false;
    opts.onReady?.();
  }

  function load() {
    gen++;
    ready = false;
    lastErr = null;
    window.clearTimeout(timer);
    frame?.remove();
    veil.textContent = t("loading");
    veil.classList.remove("error");
    veil.hidden = false;
    frame = document.createElement("iframe");
    frame.setAttribute("sandbox", "allow-scripts");
    frame.setAttribute("title", info.title);
    // A new URL each time so the WebView never shows a cached copy after Mie edits the file.
    frame.src = `${ADDON_ORIGIN}/pages/${encodeURIComponent(id)}/index.html?v=${Date.now().toString(36)}`;
    box.append(frame);
    const g = gen;
    timer = window.setTimeout(() => g === gen && !ready && fail(lastErr ?? t("pageTimeout", { n: READY_TIMEOUT_MS / 1000 })), READY_TIMEOUT_MS);
  }

  async function extra(rpc: Rpc): Promise<unknown> {
    const p = rpc.params ?? {};
    switch (rpc.method) {
      case "init": {
        const [data, theme] = await Promise.all([pagesApi.data(id).catch(() => null), currentTheme()]);
        return { data, theme, title: info.title, lang: getLang() };
      }
      case "state.get":
        return pagesApi.stateGet(id);
      case "state.set":
        return pagesApi.stateSet(id, (p.value ?? null) as Json);
      case "send": {
        const now = Date.now();
        if (now - lastSend < SEND_GAP_MS) throw new Error("too many page.send calls (one every 2 s)");
        const text = String(p.text ?? "").slice(0, 2000);
        const data = (p.data ?? null) as Json;
        if (JSON.stringify(data).length > SEND_MAX_BYTES) throw new Error("page.send data is too big (max 16 KB)");
        if (!text.trim() && data === null) throw new Error("page.send needs text or data");
        lastSend = now;
        return opts.onSend(info, text, data);
      }
      default:
        throw new Error(`Unknown call: ${rpc.method}`);
    }
  }

  function onMessage(e: MessageEvent) {
    if (!frame || e.source !== frame.contentWindow || !e.data || e.data.mie !== 1) return;
    const m = e.data as Record<string, unknown>;
    if (m.type === "rpc") serveRpc(id, m, post, extra);
    else if (m.type === "ready") {
      if (ready) return;
      ready = true;
      window.clearTimeout(timer);
      veil.hidden = true;
      opts.onReady?.();
    } else if (m.type === "error") {
      lastErr = String(m.message ?? "error").slice(0, 2000);
      log(id, lastErr);
    }
  }

  window.addEventListener("message", onMessage);
  // Theme changes ("page:" prefix: never matches an add-on's storage / settings events).
  const stopTheme = forwardChanges(`page:${id}`, post, undefined, { settings: false });
  const unChanged = pagesApi.onChanged((list) => {
    const c = list.find((x) => x.id === id);
    if (!c) return;
    if (c.data_only && ready) void pagesApi.data(id).then((data) => post({ type: "data", data }));
    else load();
  });

  const unReload = pagesApi.onReload((e) => e.id === id && load());

  box.replaceChildren(veil);
  load();

  return {
    info,
    lastError: () => lastErr,
    reload: load,
    focus: () => frame?.focus(),
    destroy() {
      gen++;
      window.clearTimeout(timer);
      window.removeEventListener("message", onMessage);
      stopTheme();
      void unChanged.then((f) => f());
      void unReload.then((f) => f());
      frame?.remove();
      frame = null;
    },
  };
}

/** The chat text for page.send: what the user sees and what Mie reads. */
export function sendText(info: PageInfo, text: string, data: Json): string {
  const head = t("pageSendHead", { t: info.title, id: info.id });
  const body = text.trim();
  const json = data === null ? "" : `\n${t("pageSendData")}\n\`\`\`json\n${JSON.stringify(data)}\n\`\`\``;
  return `${head}${body ? ` ${body}` : ""}${json}`;
}
