// Host page of one gadget copy (window label "gadget-<id>-<n>"): a transparent window holding the
// gadget's sandboxed iframe. Answers the SDK's calls, forwards this copy's settings and lock state,
// starts dragging when the gadget reports a press on its drag handle, and opens the right-click menu.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { addonsApi, inTauri, settingsApi, type Json } from "./api";
import { ADDON_ORIGIN, forwardChanges, initMessage, serveRpc, type Rpc } from "./addon-host";
import { getLang, syncLanguage, t } from "./i18n";
import { audioVolume, onAudioVolume, play, type SoundName } from "./sound";

const READY_TIMEOUT_MS = 10000;
const SOUNDS = new Set(["mew", "meow", "done", "reminder", "event"]);
const STORAGE_OPS = new Set(["get", "set", "remove", "keys", "clear"]);

interface Info {
  id: string;
  n: number;
  name: Json;
  width: number;
  height: number;
  locked: boolean;
  dragHandle: string;
  settings: Record<string, Json>;
  granted: string[];
}

const params = new URLSearchParams(location.search);
const id = params.get("id") ?? "";
const status = document.querySelector<HTMLElement>(".gadget-status")!;
const win = getCurrentWebviewWindow();

let frame: HTMLIFrameElement | null = null;
let ready = false;
let info: Info | null = null;

const post = (msg: Record<string, unknown>) => frame?.contentWindow?.postMessage({ mie: 1, ...msg }, "*");

function log(msg: string) {
  const where = `gadget "${id}" #${params.get("n") ?? "?"}`;
  if (inTauri) invoke("addon_error", { id, msg: `${where}: ${msg}` }).catch(() => {});
  else console.log(where, msg);
}

function fail(message: string) {
  log(message);
  status.textContent = message;
  status.hidden = false;
}

// Dragging: send only the latest move, one call at a time (calls could finish out of order).
let dragging = false;
let moving = false;
let pendingMove: { dx: number; dy: number } | null = null;

function flushMove() {
  if (!dragging || moving || !pendingMove) return;
  const move = pendingMove;
  pendingMove = null;
  moving = true;
  invoke("gadget_drag_move", move)
    .catch(() => {})
    .finally(() => {
      moving = false;
      flushMove();
    });
}

/** this.instance.storage.* → storage of this copy only (Rust takes id + n from the window label). */
function hostRpc(rpc: Rpc): Promise<unknown> | undefined {
  if (!rpc.method.startsWith("instance.storage.")) return undefined;
  const op = rpc.method.slice(17);
  if (!STORAGE_OPS.has(op)) return Promise.reject(new Error(`Unknown call: ${rpc.method}`));
  const p = rpc.params ?? {};
  return invoke("gadget_storage", { op, key: typeof p.key === "string" ? p.key : null, value: p.value ?? null });
}

function onMessage(e: MessageEvent) {
  if (!frame || !info || e.source !== frame.contentWindow || !e.data || e.data.mie !== 1) return;
  const m = e.data as Record<string, unknown>;
  switch (m.type) {
    case "hello":
      initMessage(id, getLang(), window.innerWidth, window.innerHeight).then((init) => {
        post({ ...init, settings: info!.settings, instance: { n: info!.n, locked: info!.locked, dragHandle: info!.dragHandle } });
        post({ type: "audio", volume: audioVolume() });
      });
      break;
    case "ready":
      ready = true;
      status.hidden = true;
      break;
    case "rpc":
      serveRpc(id, m, post, hostRpc);
      break;
    case "say":
      if (typeof m.text === "string") void addonsApi.cat(id, "say", { text: m.text, ms: m.ms }).catch(() => {});
      break;
    case "sound":
      if (typeof m.name === "string" && SOUNDS.has(m.name)) play(m.name as SoundName);
      break;
    case "drag-start":
      dragging = false;
      pendingMove = null;
      void invoke<boolean>("gadget_drag_start").then(
        (ok) => {
          dragging = ok;
          flushMove();
        },
        (err) => log(String(err)),
      );
      break;
    case "drag-move":
      if (typeof m.dx === "number" && typeof m.dy === "number") {
        pendingMove = { dx: m.dx, dy: m.dy };
        flushMove();
      }
      break;
    case "drag-end":
      dragging = false;
      pendingMove = null;
      void invoke("gadget_drag_end").catch(() => {});
      break;
    case "menu":
      void invoke("gadget_menu").catch((err) => log(String(err)));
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
  try {
    info = await invoke<Info>("gadget_info");
  } catch (e) {
    return fail(String(e));
  }
  frame = document.createElement("iframe");
  frame.setAttribute("sandbox", "allow-scripts");
  frame.setAttribute("allowtransparency", "true");
  frame.src = `${ADDON_ORIGIN}/__frame/${encodeURIComponent(id)}`;
  document.body.append(frame);
  window.addEventListener("message", onMessage);
  onAudioVolume((volume) => post({ type: "audio", volume }));
  forwardChanges(id, post, undefined, { settings: false });
  // Settings / lock of this copy (sent only to this window).
  void win.listen<{ values: Record<string, Json> }>("gadget-settings", (e) => {
    if (info) info.settings = e.payload.values;
    post({ type: "settings", values: e.payload.values });
  });
  void win.listen<{ locked: boolean }>("gadget-state", (e) => {
    if (info) info.locked = e.payload.locked;
    post({ type: "lock", locked: e.payload.locked });
  });
  // Mie's tasks / events changed: tell gadgets that may read them.
  if (info.granted.includes("mie:tasks")) void listen("tasks-changed", () => post({ type: "event", name: "tasksChanged", data: {} }));
  if (info.granted.includes("mie:events")) void listen("events-changed", () => post({ type: "event", name: "eventsChanged", data: {} }));
  window.setTimeout(() => !ready && fail(t("appTimeout", { n: READY_TIMEOUT_MS / 1000 })), READY_TIMEOUT_MS);

  // Edited in dev mode: reload this copy.
  void addonsApi.onChanged((e) => {
    if (e.dev && (!e.ids.length || e.ids.includes(id))) location.reload();
  });
}

// The iframe covers the window; a right click on the error card still opens the menu.
document.addEventListener("contextmenu", (e) => {
  e.preventDefault();
  void invoke("gadget_menu").catch(() => {});
});

syncLanguage(
  () => settingsApi.get().then((x) => x.language),
  (fn) => settingsApi.onChanged((x) => fn(x.language)),
);
void start();
