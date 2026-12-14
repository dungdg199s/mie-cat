// Mie page SDK: served at /__page-sdk.js. A page does `import { page } from "/__page-sdk.js";`.
// The page runs in a sandboxed iframe (no network, no Tauri); everything goes through its host
// (a chat card or a page window) with postMessage { mie: 1, type, ... }. The host knows which page
// it shows, so a page cannot speak for another one.
const pending = new Map();
let seq = 0;
const dataFns = [];
const themeFns = [];
const post = (m) => parent.postMessage({ mie: 1, ...m }, "*");
const call = (method, params = {}) =>
  new Promise((ok, fail) => {
    const id = ++seq;
    pending.set(id, { ok, fail });
    post({ type: "rpc", id, method, params });
  });

function report(err) {
  post({ type: "error", message: String(err?.stack || err?.message || err).slice(0, 2000) });
}

function applyTheme(theme) {
  const root = document.documentElement.style;
  for (const [k, v] of Object.entries(theme?.vars ?? {})) if (/^--[a-z0-9-]+$/.test(k)) root.setProperty(k, String(v));
}

addEventListener("message", (e) => {
  const m = e.data;
  if (e.source !== parent || !m || m.mie !== 1) return;
  if (m.type === "rpc-result") {
    const p = pending.get(m.id);
    pending.delete(m.id);
    if (m.ok) p?.ok(m.result);
    else p?.fail(new Error(m.error));
  } else if (m.type === "data") {
    page.data = m.data;
    for (const f of dataFns) {
      try {
        f(m.data);
      } catch (err) {
        report(err);
      }
    }
  } else if (m.type === "theme") {
    applyTheme(m.theme);
    for (const f of themeFns) {
      try {
        f();
      } catch (err) {
        report(err);
      }
    }
  }
});
addEventListener("error", (e) => report(e.error || e.message));
addEventListener("unhandledrejection", (e) => report(e.reason));
addEventListener("securitypolicyviolation", (e) => report(`CSP blocked ${e.violatedDirective}: ${e.blockedURI}`));

const link = document.createElement("link");
link.rel = "stylesheet";
link.href = new URL("/__ui.css", import.meta.url).href;
document.head.prepend(link);

const init = await call("init");
applyTheme(init.theme);

export const page = {
  /** Contents of data.json when the page opened (null if none). */
  data: init.data ?? null,
  /** Page title (page.json). */
  title: init.title ?? "",
  /** Mie's language: "en", "vi", "zh" or "ja". */
  lang: init.lang ?? "en",
  /** Mie's colors changed (the CSS variables are already updated): redraw what reads them. */
  onTheme(fn) {
    themeFns.push(fn);
  },
  /** Mie pushed new data (the page is not reloaded). */
  onData(fn) {
    dataFns.push(fn);
  },
  state: {
    /** Saved state (null if none). */
    get: () => call("state.get"),
    /** Save state (JSON, at most 256 KB). */
    set: (value) => call("state.set", { value }),
  },
  /** Send a message to Mie in the chat ("Gửi cho Mie"). */
  send: (text, data) => call("send", { text: String(text ?? ""), data: data ?? null }),
  /** The page has drawn itself: the host removes its loading veil. */
  ready: () => post({ type: "ready" }),
};
