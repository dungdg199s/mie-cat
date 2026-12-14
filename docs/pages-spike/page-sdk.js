// Mie page SDK (spike). Pages import { page } from "/__page-sdk.js".
const pending = new Map();
let seq = 0;
const dataFns = [];
const post = (m) => parent.postMessage({ mie: 1, ...m }, "*");
const call = (method, params = {}) =>
  new Promise((ok, fail) => { const id = ++seq; pending.set(id, { ok, fail }); post({ type: "rpc", id, method, params }); });
addEventListener("message", (e) => {
  const m = e.data;
  if (e.source !== parent || m?.mie !== 1) return;
  if (m.type === "reply") { const p = pending.get(m.id); pending.delete(m.id); m.error ? p?.fail(new Error(m.error)) : p?.ok(m.result); }
  else if (m.type === "data") { page.data = m.data; for (const f of dataFns) try { f(m.data); } catch (err) { report(err); } }
  else if (m.type === "theme") applyTheme(m.vars);
});
function applyTheme(vars = {}) { for (const [k, v] of Object.entries(vars)) document.documentElement.style.setProperty(k, v); }
function report(err) { post({ type: "error", message: String(err?.stack || err?.message || err) }); }
addEventListener("error", (e) => report(e.error || e.message));
addEventListener("unhandledrejection", (e) => report(e.reason));
addEventListener("securitypolicyviolation", (e) => report(`CSP blocked ${e.violatedDirective}: ${e.blockedURI}`));
const link = document.createElement("link"); link.rel = "stylesheet"; link.href = new URL("/__ui.css", import.meta.url).href; document.head.prepend(link);
const init = await call("init");
applyTheme(init.theme);
export const page = {
  data: init.data ?? null,
  onData(fn) { dataFns.push(fn); },
  state: { get: () => call("state.get"), set: (value) => call("state.set", { value }) },
  send: (text, data) => call("send", { text: String(text ?? ""), data: data ?? null }),
  ready: () => post({ type: "ready" }),
};
