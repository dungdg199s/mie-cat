// Host side of add-on skins: runs a skin from %APPDATA%\com.miecat.app\addons\<id>\ in a sandboxed iframe
// served by the app's miecat:// protocol (see src-tauri/src/addons/ and addon-sdk/mie-sdk.js).
// The iframe never receives pointer events: dragging / petting stay in the host, which forwards
// moods, petting and the mouse position as messages. The host also answers the SDK's RPC calls
// (storage, notify, clipboard) on behalf of the add-on: the add-on id comes from the host, never from
// the add-on itself.
import type { CatAction, CatHooks, CatView, Mood } from "./cat";
import { addonsApi, parseThemeVars, settingsApi, type Json } from "../api";
import { audioVolume, onAudioVolume } from "../sound";

export interface SkinInfo {
  id: string;
  name: unknown;
  author: string;
  version: string;
  description: unknown;
  width: number;
  height: number;
}

/** Base URL of the miecat:// protocol (Windows/Android use http://<scheme>.localhost). */
export const SKIN_BASE = /Windows|Android/i.test(navigator.userAgent) ? "http://miecat.localhost" : "miecat://localhost";

const SOUNDS = new Set(["mew", "meow", "done", "reminder", "event"]);
const READY_TIMEOUT_MS = 8000;

/** Theme for add-ons: id + variables. */
async function currentTheme(): Promise<{ id: string; vars: Record<string, string> }> {
  try {
    const [s, css] = await Promise.all([settingsApi.get(), addonsApi.themeCss()]);
    return { id: s.theme ?? "", vars: parseThemeVars(css) };
  } catch {
    return { id: "", vars: {} };
  }
}

type Rpc = { id: number; method: string; params: Record<string, unknown> };

/** Answer one SDK call for add-on `id`. */
async function answer(id: string, rpc: Rpc): Promise<unknown> {
  const p = rpc.params ?? {};
  const key = typeof p.key === "string" ? p.key : undefined;
  switch (rpc.method) {
    case "storage.get":
    case "storage.set":
    case "storage.remove":
    case "storage.keys":
    case "storage.clear":
      return addonsApi.storage(id, rpc.method.slice(8), key, (p.value ?? null) as Json);
    case "notify":
      return addonsApi.notify(id, String(p.text ?? ""));
    case "clipboard.write":
      return addonsApi.clipboardWrite(id, String(p.text ?? ""));
    default:
      throw new Error(`Unknown call: ${rpc.method}`);
  }
}

export function createPluginCat(container: HTMLElement, info: SkinInfo, hooks: CatHooks = {}): CatView {
  container.style.width = `${info.width}px`;
  container.style.height = `${info.height}px`;
  const frame = document.createElement("iframe");
  frame.setAttribute("sandbox", "allow-scripts");
  frame.setAttribute("title", typeof info.name === "string" ? info.name : info.id);
  frame.setAttribute("aria-hidden", "true");
  frame.tabIndex = -1;
  frame.src = `${SKIN_BASE}/__frame/${encodeURIComponent(info.id)}`;
  Object.assign(frame.style, {
    border: "0",
    width: "100%",
    height: "100%",
    background: "transparent",
    colorScheme: "normal",
    pointerEvents: "none",
    display: "block",
  });
  container.replaceChildren(frame);

  let mood: Mood = "idle";
  let rest: Mood = "idle";
  let happyTimer: number | undefined;
  let hit: { x: number; y: number; w: number; h: number } | null = null;
  let actions: CatAction[] = [];
  let ready = false;
  let destroyed = false;
  let lastSay = 0;

  const post = (msg: Record<string, unknown>) => frame.contentWindow?.postMessage({ mie: 1, ...msg }, "*");

  const readyTimer = window.setTimeout(() => {
    if (!ready) hooks.onError?.(`Skin "${info.id}" did not start within ${READY_TIMEOUT_MS / 1000}s`, true);
  }, READY_TIMEOUT_MS);

  const onMessage = (e: MessageEvent) => {
    if (e.source !== frame.contentWindow || !e.data || e.data.mie !== 1) return;
    const m = e.data as Record<string, unknown>;
    switch (m.type) {
      case "hello":
        Promise.all([addonsApi.settingsGet(info.id).catch(() => ({})), currentTheme()]).then(([settings, theme]) => {
          if (destroyed) return;
          post({
            type: "init",
            lang: hooks.lang ?? "en",
            width: info.width,
            height: info.height,
            base: `/addons/${encodeURIComponent(info.id)}/`,
            settings,
            theme,
          });
          post({ type: "audio", volume: audioVolume() });
          post({ type: "mood", mood });
        });
        break;
      case "ready":
        ready = true;
        window.clearTimeout(readyTimer);
        actions = (Array.isArray(m.actions) ? m.actions : [])
          .filter((a): a is CatAction => !!a && typeof a.id === "string" && typeof a.label === "string")
          .slice(0, 12)
          .map((a) => ({ id: a.id.slice(0, 40), label: a.label.slice(0, 40) }));
        hooks.onReady?.(actions);
        break;
      case "hit": {
        const r = m.rect as Record<string, unknown> | undefined;
        const nums = r && ["x", "y", "w", "h"].every((k) => typeof r[k] === "number" && Number.isFinite(r[k]));
        if (nums) hit = r as unknown as typeof hit;
        break;
      }
      case "say": {
        const now = Date.now();
        if (typeof m.text === "string" && now - lastSay > 1000) {
          lastSay = now;
          hooks.say?.(m.text.slice(0, 120), typeof m.ms === "number" ? Math.min(Math.max(m.ms, 500), 10000) : 3000);
        }
        break;
      }
      case "sound":
        if (typeof m.name === "string" && SOUNDS.has(m.name)) hooks.sound?.(m.name);
        break;
      case "rpc": {
        const rpc = m as unknown as Rpc;
        if (typeof rpc.id !== "number" || typeof rpc.method !== "string") break;
        answer(info.id, rpc).then(
          (result) => post({ type: "rpc-result", id: rpc.id, ok: true, result: result ?? null }),
          (err) => post({ type: "rpc-result", id: rpc.id, ok: false, error: String(err?.message ?? err) }),
        );
        break;
      }
      case "error":
        hooks.onError?.(String(m.message ?? "error").slice(0, 300), !ready);
        break;
    }
  };
  window.addEventListener("message", onMessage);
  // Skins play their own sound files inside the frame, at the app's volume (0 when sound is off).
  const offVolume = onAudioVolume((volume) => post({ type: "audio", volume }));
  // Changes made elsewhere (another window, the Add-ons page) reach the add-on.
  const unlisten: Promise<() => void>[] = [
    addonsApi.onStorage((e) => e.id === info.id && post({ type: "storage", key: e.key, value: e.value })),
    addonsApi.onSettings((e) => e.id === info.id && post({ type: "settings", values: e.values })),
  ];
  let lastThemeId: string | null = null;
  settingsApi.onChanged((s) => {
    if (destroyed || s.theme === lastThemeId) return;
    lastThemeId = s.theme;
    currentTheme().then((theme) => !destroyed && post({ type: "theme", theme }));
  });

  return {
    setMood(next) {
      window.clearTimeout(happyTimer);
      if (next !== "happy") rest = next;
      mood = next;
      post({ type: "mood", mood: next });
    },
    getMood: () => mood,
    pet() {
      if (mood === "alert") return;
      window.clearTimeout(happyTimer);
      if (mood !== "happy") rest = mood === "sleep" ? "idle" : mood;
      mood = "happy";
      post({ type: "pet" });
      happyTimer = window.setTimeout(() => (mood = rest), 1600);
    },
    lookAt(x, y) {
      if (x === null || y === undefined) return post({ type: "look", x: null, y: null });
      const r = frame.getBoundingClientRect();
      post({ type: "look", x: x - r.left, y: y - r.top });
    },
    hitBox() {
      if (!hit) return null;
      const r = frame.getBoundingClientRect();
      return new DOMRect(r.left + hit.x, r.top + hit.y, hit.w, hit.h);
    },
    actions: () => actions,
    emit(name, data = {}) {
      post({ type: "event", name, data });
    },
    doAction(id) {
      if (actions.some((a) => a.id === id)) post({ type: "action", id });
    },
    destroy() {
      destroyed = true;
      window.clearTimeout(readyTimer);
      window.removeEventListener("message", onMessage);
      offVolume();
      unlisten.forEach((p) => p.then((f) => f()));
      frame.remove();
    },
  };
}
