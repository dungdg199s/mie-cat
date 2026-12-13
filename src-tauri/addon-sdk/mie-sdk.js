// Mie Cat — addon SDK (manifest v2).
//
// An addon (skin, gadget, app) is an ES module whose default export is a class extending one of the
// classes below. It runs inside a sandboxed iframe: it can draw (DOM / SVG / CSS / images / sounds /
// fonts from its own folder) and load its own files, but cannot reach the app, Tauri or the network.
// It talks to Mie through the API below. See README.md and mie-sdk.d.ts in the addons folder.

const send = (msg) => parent.postMessage({ mie: 1, ...msg }, "*");

const SOUNDS = ["mew", "meow", "done", "reminder", "event"];
/** Sound files an addon may play from its own folder: a relative path such as "sounds/purr.wav". */
const SOUND_FILE = /^(?!.*\.\.)(?!\/)[\w\-./]+\.(wav|mp3|ogg)$/i;
/** Own files: relative path, no "..", no scheme. */
const OWN_FILE = /^(?!.*\.\.)(?!\/)(?![a-z][a-z0-9+.-]*:)[^\\?#]+$/i;
const MAX_VOICES = 4;
const MOODS = ["idle", "happy", "alert", "sleep"];
const RPC_TIMEOUT_MS = 10000;

// ---------- RPC to the host ----------

let rpcSeq = 0;
const pending = new Map();

/** Ask the host to do something; resolves with its answer. */
function call(method, params = {}) {
  return new Promise((resolve, reject) => {
    const id = ++rpcSeq;
    const timer = setTimeout(() => {
      pending.delete(id);
      reject(new Error(`${method}: no answer from Mie`));
    }, RPC_TIMEOUT_MS);
    pending.set(id, { resolve, reject, timer });
    send({ type: "rpc", id, method, params });
  });
}

function settle(m) {
  const p = pending.get(m.id);
  if (!p) return;
  pending.delete(m.id);
  clearTimeout(p.timer);
  if (m.ok) p.resolve(m.result);
  else p.reject(new Error(String(m.error ?? "error")));
}

/** Small event list: `on()` returns a function that removes the listener. */
class Listeners {
  constructor() {
    this.map = new Map();
  }
  on(name, fn) {
    if (typeof fn !== "function") return () => {};
    if (!this.map.has(name)) this.map.set(name, new Set());
    this.map.get(name).add(fn);
    return () => this.map.get(name)?.delete(fn);
  }
  emit(name, ...args) {
    for (const fn of this.map.get(name) ?? []) {
      try {
        fn(...args);
      } catch (e) {
        send({ type: "error", message: String(e) });
      }
    }
  }
}

/**
 * Data saved for this addon (kept when the addon is updated). Values are JSON. Limits: 5 MB per addon,
 * 1 MB per value. Every method returns a Promise.
 */
class AddonStorage {
  constructor() {
    this._l = new Listeners();
  }
  /** The saved value, or `fallback` when there is none. */
  async get(key, fallback = null) {
    const v = await call("storage.get", { key: String(key) });
    return v === null || v === undefined ? fallback : v;
  }
  set(key, value) {
    return call("storage.set", { key: String(key), value: value === undefined ? null : value });
  }
  remove(key) {
    return call("storage.remove", { key: String(key) });
  }
  keys() {
    return call("storage.keys");
  }
  clear() {
    return call("storage.clear");
  }
  /** Another window of the same addon (or "Clear data") changed a value. `key` is null after clear. */
  onChange(fn) {
    return this._l.on("change", fn);
  }
}

/** URL of an addon file (module function so a subclass field named `asset` cannot break it). */
function assetUrl(addon, path) {
  if (!OWN_FILE.test(String(path))) throw new Error(`Not a file of this addon: ${path}`);
  return new URL(String(path), new URL(addon.ctx.base ?? "./", location.href)).href;
}

// ---------- Base class ----------

export class MieAddon {
  /**
   * @param {HTMLElement} root  Element to draw into (fills the frame).
   * @param {object} ctx  { lang, width, height, base, type, settings, theme }
   */
  constructor(root, ctx) {
    this.root = root;
    this.ctx = ctx;
    /** App volume for the addon's own sounds (0–1, 0 when sound is off in Settings). */
    this.volume = 0;
    /** Values of the `settings` declared in manifest.json, as set by the user (read-only). */
    this.settings = Object.freeze({ ...(ctx.settings ?? {}) });
    /** Mie's theme: { id, vars: { "--bg": "#fff", … } }. */
    this.theme = ctx.theme ?? { id: "", vars: {} };
    this.storage = new AddonStorage();
    /** Write text to the clipboard. Needs "clipboard" in manifest permissions. */
    this.clipboard = { write: (text) => call("clipboard.write", { text: String(text) }) };
    this._events = new Listeners();
    this._audio = new Map();
    this._voices = new Set();
  }

  /** Draw into `this.root`. Called once; may be async. */
  mount() {}

  /** Current UI language: "en" | "vi" | "zh" | "ja". */
  get lang() {
    return this.ctx.lang;
  }

  /** Pick the right language from "text" or { en, vi, zh, ja }. */
  text(value) {
    if (value && typeof value === "object") return value[this.ctx.lang] ?? value.en ?? Object.values(value)[0] ?? "";
    return String(value ?? "");
  }

  // ---------- Files of this addon ----------

  /** Absolute URL of a file in this addon's folder: `this.asset("img/cat.png")`. */
  asset(path) {
    return assetUrl(this, path);
  }

  /** Add a stylesheet from this addon's folder. Resolves when it is loaded. */
  loadCss(path) {
    return new Promise((resolve, reject) => {
      const link = document.createElement("link");
      link.rel = "stylesheet";
      link.href = assetUrl(this, path);
      link.onload = () => resolve(link);
      link.onerror = () => reject(new Error(`Could not load ${path}`));
      document.head.append(link);
    });
  }

  /** Read a JSON file from this addon's folder. */
  async loadJson(path) {
    const r = await fetch(assetUrl(this, path));
    if (!r.ok) throw new Error(`Could not load ${path} (${r.status})`);
    return r.json();
  }

  /** Read a text file from this addon's folder. */
  async loadText(path) {
    const r = await fetch(assetUrl(this, path));
    if (!r.ok) throw new Error(`Could not load ${path} (${r.status})`);
    return r.text();
  }

  /** Load an SVG file as an inline <svg> element (so CSS can recolor it). */
  async loadSvg(path) {
    const doc = new DOMParser().parseFromString(await this.loadText(path), "image/svg+xml");
    const el = doc.documentElement;
    if (el.nodeName.toLowerCase() !== "svg") throw new Error(`${path} is not an SVG file`);
    el.querySelectorAll("script, foreignObject").forEach((n) => n.remove());
    return document.importNode(el, true);
  }

  // ---------- Sound ----------

  /**
   * Play a sound. Either one of Mie's sounds ("mew" | "meow" | "done" | "reminder" | "event"), or a
   * file from the addon's own folder ("sounds/purr.wav"; .wav, .mp3 or .ogg). Files follow the app's
   * sound setting and volume; `opts.volume` (0–1) makes this sound quieter.
   */
  sound(name, opts = {}) {
    if (SOUNDS.includes(name)) return send({ type: "sound", name });
    if (!SOUND_FILE.test(String(name))) return send({ type: "error", message: `Bad sound name: ${name}` });
    const vol = this.volume * Math.min(1, Math.max(0, opts.volume ?? 1));
    if (vol <= 0 || this._voices.size >= MAX_VOICES) return;
    let proto = this._audio.get(name);
    if (!proto) {
      proto = new Audio(assetUrl(this, name));
      proto.preload = "auto";
      this._audio.set(name, proto);
    }
    const a = proto.cloneNode();
    a.volume = vol;
    this._voices.add(a);
    const done = () => this._voices.delete(a);
    a.addEventListener("ended", done);
    a.addEventListener("error", done);
    a.play().catch(done);
  }

  /** Load sound files ahead of time so the first play has no delay. */
  preload(...names) {
    for (const n of names) {
      if (!SOUND_FILE.test(String(n)) || this._audio.has(n)) continue;
      const a = new Audio(assetUrl(this, n));
      a.preload = "auto";
      this._audio.set(n, a);
    }
  }

  // ---------- Talking to Mie ----------

  /** Show a speech bubble above the cat (max 120 characters). */
  say(text, ms = 3000) {
    send({ type: "say", text: String(text).slice(0, 120), ms: Math.min(Math.max(ms, 500), 10000) });
  }

  /** System notification titled with this addon's name (at most one every 5 seconds). */
  notify(text) {
    return call("notify", { text: String(text).slice(0, 200) });
  }

  /** The user changed this addon's settings. */
  onSettings(fn) {
    return this._events.on("settings", fn);
  }

  /** Mie's theme changed. */
  onTheme(fn) {
    return this._events.on("theme", fn);
  }

  /**
   * Listen to Mie's events: "chat", "taskAdded", "taskDone", "reminder", "break", "time", "launcher",
   * "dragStart", "dragEnd", "hover", "doubleClick". Returns a function that stops listening.
   */
  on(name, fn) {
    return this._events.on(String(name), fn);
  }

  /** Called for every event (before the listeners from `on`). */
  onEvent(name, data) {}
}

// ---------- Skin ----------

export class MieCat extends MieAddon {
  /**
   * Custom actions shown in Mie's cat picker and played at random when idle.
   * `{ id: "Label" }` or `{ id: { en: "Label", vi: "Nhãn", zh: "标签", ja: "ラベル" } }`.
   * Each id must be a method of the class (or handle it in `onAction`).
   */
  static actions = {};

  constructor(root, ctx) {
    super(root, ctx);
    /** @type {"idle" | "happy" | "alert" | "sleep"} */
    this.mood = "idle";
    /** @type {"morning" | "noon" | "afternoon" | "evening" | "night" | null} */
    this.period = null;
    this._flashTimer = 0;
  }

  // ---------- Override these ----------

  /** Mood changed: "idle" | "happy" | "alert" | "sleep". */
  onMood(mood, previous) {}

  /** The user petted the cat (left click). Default: happy for 1.5 s. */
  onPet() {
    if (this.mood !== "alert") this.flash("happy", 1500);
  }

  /**
   * The mouse moved. `x`, `y` are in this frame's CSS pixels (may be far outside it);
   * both are null when the cat should look straight ahead.
   */
  onLook(x, y) {}

  /** The user starts dragging the cat around. */
  onDragStart() {}

  /** The cat was dropped. */
  onDragEnd() {}

  /** The mouse entered (`true`) or left (`false`) the cat. */
  onHover(over) {}

  /** Double click on the cat. Default: play a random custom action. */
  onDoubleClick() {
    const ids = Object.keys(this.constructor.actions ?? {});
    if (ids.length) this.onAction(ids[Math.floor(Math.random() * ids.length)]);
  }

  /**
   * Claude (chat) state: "thinking" (message sent), "talking" (reply streaming), "tool" (using a tool,
   * `tool` is its name, e.g. "create_task"), "done", "error" or "stopped".
   */
  onChat(state, tool) {}

  /** A task was added (from the launcher, the chat or a schedule). */
  onTaskAdded(text) {}

  /** A task was marked as done. Default: happy for 1.5 s. */
  onTaskDone(text) {
    if (this.mood !== "alert") this.flash("happy", 1500);
  }

  /** Something is due: kind "task" | "event" | "schedule". The mood also becomes "alert". */
  onReminder(kind, text) {}

  /** Stretch-break reminder (every N minutes, from Settings). */
  onBreak(minutes) {}

  /** Time of day: "morning" | "noon" | "afternoon" | "evening" | "night" (at start and on change). */
  onTime(period) {}

  /** The launcher (Ctrl + Shift + Space) opened (`true`) or closed (`false`). */
  onLauncher(open) {}

  /** A custom action was requested. Default: call the method with that name. */
  onAction(id) {
    if (typeof this[id] === "function") return this[id]();
  }

  /**
   * The clickable area, in frame pixels. Clicks outside it go through to the desktop.
   * Default: the element marked `data-hit`, else the first child of `root`.
   */
  hitBox() {
    const el = this.root.querySelector("[data-hit]") ?? this.root.firstElementChild;
    return el ? el.getBoundingClientRect() : null;
  }

  // ---------- Helpers ----------

  /** Switch to `mood` for `ms` milliseconds, then go back to the previous mood. */
  flash(mood, ms) {
    clearTimeout(this._flashTimer);
    const back = this.mood === "sleep" || this.mood === mood ? "idle" : this.mood;
    this._setMood(mood);
    this._flashTimer = setTimeout(() => this._setMood(back), ms);
  }

  _setMood(mood) {
    if (!MOODS.includes(mood) || mood === this.mood) return;
    const prev = this.mood;
    this.mood = mood;
    this.onMood(mood, prev);
    report(this);
  }
}

// ---------- App ----------

/** Things an app or gadget can ask the cat to do (rate limited by Mie). */
function catApi() {
  return {
    /** Speech bubble above the cat (max 120 characters, 0.5–10 s). */
    say: (text, ms = 3000) => call("cat.say", { text: String(text).slice(0, 120), ms: Number(ms) || 3000 }),
    /** Change the cat's mood for a while: "happy" | "alert" | "sleep" | "idle". */
    mood: (mood, ms = 2000) => call("cat.mood", { mood: String(mood), ms: Number(ms) || 2000 }),
    /** Run one of the current skin's actions (see its "actions"); does nothing if the skin has no such action. */
    action: (id) => call("cat.action", { id: String(id) }),
  };
}

/** An app: opens in its own window with Mie's title bar. Mie's UI kit (ui.css) is already loaded. */
export class MieApp extends MieAddon {
  constructor(root, ctx) {
    super(root, ctx);
    /** Talk to the cat: `this.cat.say("2048!")`, `this.cat.mood("happy", 3000)`, `this.cat.action("dance")`. */
    this.cat = catApi();
  }

  /** Speech bubble above the cat (same as `this.cat.say`). */
  say(text, ms = 3000) {
    this.cat.say(text, ms).catch(() => {});
  }

  /** The window was shown / restored. */
  onShow() {}

  /** The window was minimized or hidden. */
  onHide() {}

  /**
   * The user wants to close the window. Return false (or a Promise of false) to keep it open, for
   * example to ask "Quit the game?" first; call `this.close()` later to close it.
   */
  onClose() {
    return true;
  }

  /** Text after the app's name in the title bar ("" to clear). */
  setTitle(text) {
    send({ type: "title", text: String(text ?? "").slice(0, 80) });
  }

  /** Close the window (does not call `onClose`). */
  close() {
    send({ type: "close" });
  }
}

/** A gadget: a small widget on the desktop. */
export class MieGadget extends MieAddon {}

// ---------- Boot ----------

let addon = null;
let starting = false;
let pendingVolume = null;

function dispatchCat(c, name, d) {
  switch (name) {
    case "dragStart": return c.onDragStart();
    case "dragEnd": return c.onDragEnd();
    case "hover": return c.onHover(!!d.over);
    case "doubleClick": return c.onDoubleClick();
    case "chat": return c.onChat(String(d.state ?? ""), d.tool ? String(d.tool) : undefined);
    case "taskAdded": return c.onTaskAdded(String(d.text ?? ""));
    case "taskDone": return c.onTaskDone(String(d.text ?? ""));
    case "reminder": return c.onReminder(String(d.kind ?? ""), String(d.text ?? ""));
    case "break": return c.onBreak(Number(d.minutes) || 0);
    case "time":
      c.period = d.period ?? null;
      return c.onTime(c.period);
    case "launcher": return c.onLauncher(!!d.open);
  }
}

function report(c) {
  if (!(c instanceof MieCat)) return;
  try {
    const r = c.hitBox();
    if (r && r.width && r.height) send({ type: "hit", rect: { x: r.left, y: r.top, w: r.width, h: r.height } });
  } catch (e) {
    send({ type: "error", message: String(e) });
  }
}

/** Apps and gadgets: Mie's UI kit and theme colors as CSS variables. */
function loadUiKit() {
  return new Promise((resolve) => {
    const link = document.createElement("link");
    link.rel = "stylesheet";
    link.href = new URL("/__sdk/ui.css", import.meta.url).href;
    link.onload = link.onerror = () => resolve();
    document.head.append(link);
  });
}

function applyTheme(theme) {
  const root = document.documentElement;
  for (const p of [...root.style]) if (p.startsWith("--")) root.style.removeProperty(p);
  for (const [k, v] of Object.entries(theme?.vars ?? {})) if (/^--[a-z0-9-]+$/.test(k)) root.style.setProperty(k, String(v));
}

async function start(AddonClass, kind, m) {
  const theme = m.theme && typeof m.theme === "object" ? m.theme : { id: "", vars: {} };
  if (kind !== "skin") {
    applyTheme(theme);
    await loadUiKit();
  }
  addon = new AddonClass(document.getElementById("root"), {
    lang: m.lang,
    width: m.width,
    height: m.height,
    base: typeof m.base === "string" ? m.base : "./",
    type: kind,
    settings: m.settings && typeof m.settings === "object" ? m.settings : {},
    theme,
  });
  if (pendingVolume !== null) addon.volume = pendingVolume;
  Promise.resolve()
    .then(() => addon.mount())
    .then(() => {
      const actions = Object.entries(AddonClass.actions ?? {}).map(([id, label]) => ({ id, label: MieAddon.prototype.text.call(addon, label) }));
      send({ type: "ready", actions });
      report(addon);
      if (addon instanceof MieCat) setInterval(() => report(addon), 500);
    })
    .catch((e) => send({ type: "error", message: `mount: ${e?.message ?? e}` }));
}

function handle(AddonClass, kind, m) {
  if (m.type === "rpc-result") return settle(m);
  if (m.type === "init") {
    if (!addon && !starting) {
      starting = true;
      start(AddonClass, kind, m).catch((e) => send({ type: "error", message: `start: ${e?.message ?? e}` }));
    }
    return;
  }
  if (m.type === "audio") {
    const v = Math.min(1, Math.max(0, Number(m.volume) || 0));
    if (addon) addon.volume = v;
    else pendingVolume = v;
    return;
  }
  if (!addon) return;
  switch (m.type) {
    case "settings":
      if (m.values && typeof m.values === "object") {
        addon.settings = Object.freeze({ ...m.values });
        addon._events.emit("settings", addon.settings);
      }
      return;
    case "theme":
      if (m.theme && typeof m.theme === "object") {
        addon.theme = m.theme;
        if (kind !== "skin") applyTheme(m.theme);
        addon._events.emit("theme", m.theme);
      }
      return;
    case "storage":
      if (addon.storage instanceof AddonStorage) addon.storage._l.emit("change", m.key ?? null, m.value ?? null);
      return;
    case "event": {
      const name = String(m.name);
      const data = m.data ?? {};
      addon.onEvent(name, data);
      if (addon instanceof MieCat) dispatchCat(addon, name, data);
      addon._events.emit(name, data);
      return;
    }
  }
  if (addon instanceof MieApp) {
    if (m.type === "show") addon.onShow();
    else if (m.type === "hide") addon.onHide();
    else if (m.type === "close-request")
      Promise.resolve()
        .then(() => addon.onClose())
        .then(
          (ok) => send({ type: "close-answer", ok: ok !== false }),
          (e) => {
            send({ type: "error", message: `onClose: ${e?.message ?? e}` });
            send({ type: "close-answer", ok: true });
          },
        );
    return;
  }
  if (!(addon instanceof MieCat)) return;
  if (m.type === "mood") {
    clearTimeout(addon._flashTimer);
    addon._setMood(m.mood);
  } else if (m.type === "pet") addon.onPet();
  else if (m.type === "look") addon.onLook(m.x, m.y);
  else if (m.type === "action" && Object.hasOwn(AddonClass.actions ?? {}, m.id)) addon.onAction(m.id);
}

/** Dev only: cat-lab.html runs skins in its own page and answers their calls with this. */
export const __dev = { settle };

/** Called by Mie's boot script with the addon's default export and its type. */
export function boot(AddonClass, kind = "skin") {
  window.addEventListener("error", (e) => send({ type: "error", message: `${e.message} (${e.filename}:${e.lineno})` }));
  window.addEventListener("unhandledrejection", (e) => send({ type: "error", message: String(e.reason?.message ?? e.reason) }));

  window.addEventListener("message", (e) => {
    if (e.source !== parent || !e.data || e.data.mie !== 1) return;
    try {
      handle(AddonClass, kind, e.data);
    } catch (err) {
      send({ type: "error", message: String(err) });
    }
  });

  send({ type: "hello" });
}
