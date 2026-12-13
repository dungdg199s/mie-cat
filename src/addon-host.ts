// Shared host side of add-ons (cat skins, app windows): answers the SDK's RPC calls and forwards
// storage / settings / theme changes. The add-on id always comes from the host, never from the add-on.
import { addonsApi, parseThemeVars, settingsApi, type Json } from "./api";

/** Base URL of the miecat:// protocol (Windows/Android use http://<scheme>.localhost). */
export const ADDON_ORIGIN = /Windows|Android/i.test(navigator.userAgent) ? "http://miecat.localhost" : "miecat://localhost";

export type Theme = { id: string; vars: Record<string, string> };
export type Rpc = { id: number; method: string; params: Record<string, unknown> };

/** Theme for add-ons: id + variables. */
export async function currentTheme(): Promise<Theme> {
  try {
    const [s, css] = await Promise.all([settingsApi.get(), addonsApi.themeCss()]);
    return { id: s.theme ?? "", vars: parseThemeVars(css) };
  } catch {
    return { id: "", vars: {} };
  }
}

/** Answer one SDK call for add-on `id`. */
export async function answer(id: string, rpc: Rpc): Promise<unknown> {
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
    case "cat.say":
    case "cat.mood":
    case "cat.action":
      return addonsApi.cat(id, rpc.method.slice(4) as "say" | "mood" | "action", p);
    case "system":
      return addonsApi.system(id, Array.isArray(p.fields) ? p.fields.map(String).slice(0, 8) : []);
    case "battery":
      return addonsApi.battery(id);
    case "fetch": {
      const headers = p.headers && typeof p.headers === "object" ? (p.headers as Record<string, string>) : undefined;
      return addonsApi.fetch(id, String(p.url ?? ""), typeof p.method === "string" ? p.method : undefined, headers, typeof p.body === "string" ? p.body : undefined);
    }
    case "mie.tasks":
    case "mie.events":
      return addonsApi.mie(id, rpc.method.slice(4) as "tasks" | "events");
    default:
      throw new Error(`Unknown call: ${rpc.method}`);
  }
}

/** Run an RPC message and post the result back. `extra` answers host-specific calls first (or returns undefined). */
export function serveRpc(
  id: string,
  m: Record<string, unknown>,
  post: (msg: Record<string, unknown>) => void,
  extra?: (rpc: Rpc) => Promise<unknown> | undefined,
) {
  const rpc = m as unknown as Rpc;
  if (typeof rpc.id !== "number" || typeof rpc.method !== "string") return;
  (extra?.(rpc) ?? answer(id, rpc)).then(
    (result) => post({ type: "rpc-result", id: rpc.id, ok: true, result: result ?? null }),
    (err) => post({ type: "rpc-result", id: rpc.id, ok: false, error: String(err?.message ?? err) }),
  );
}

/** The "init" message an add-on gets after "hello". */
export async function initMessage(id: string, lang: string, width: number, height: number) {
  const [settings, theme] = await Promise.all([addonsApi.settingsGet(id).catch(() => ({})), currentTheme()]);
  return { type: "init", lang, width, height, base: `/addons/${encodeURIComponent(id)}/`, settings, theme };
}

/**
 * Forward changes made elsewhere (another window, the Add-ons page, a new theme) to the add-on.
 * `onTheme` also gets the new theme (for the host's own colors). Returns a function that stops it.
 */
export function forwardChanges(
  id: string,
  post: (msg: Record<string, unknown>) => void,
  onTheme?: (t: Theme) => void,
  opts: { settings?: boolean } = {},
): () => void {
  let stopped = false;
  let lastThemeId: string | null = null;
  const sendTheme = () =>
    currentTheme().then((theme) => {
      if (stopped) return;
      onTheme?.(theme);
      post({ type: "theme", theme });
    });
  const unlisten: Promise<() => void>[] = [
    addonsApi.onStorage((e) => e.id === id && post({ type: "storage", key: e.key, value: e.value })),
    // Gadgets have settings per copy (sent by their host), not per add-on.
    addonsApi.onSettings((e) => opts.settings !== false && e.id === id && post({ type: "settings", values: e.values })),
    // A theme add-on was edited (dev mode) or turned on / off.
    addonsApi.onChanged(() => void sendTheme()),
  ];
  // settingsApi.onChanged has no unsubscribe: the `stopped` flag mutes it.
  settingsApi.onChanged((s) => {
    if (stopped || s.theme === lastThemeId) return;
    lastThemeId = s.theme;
    void sendTheme();
  });
  return () => {
    stopped = true;
    unlisten.forEach((p) => p.then((f) => f()));
  };
}
