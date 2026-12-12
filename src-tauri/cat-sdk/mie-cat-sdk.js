// Mie Cat — skin SDK.
//
// A skin is an ES module whose default export is a class extending `MieCat`. It runs inside a sandboxed
// iframe: it can draw (DOM / SVG / CSS / images from its own folder) but cannot reach the app, Tauri or
// the network. It talks to Mie through the small API below. See README.md in the skins folder.

const send = (msg) => parent.postMessage({ mie: 1, ...msg }, "*");

const SOUNDS = ["mew", "meow", "done", "reminder", "event"];
/** Sound files a skin may play from its own folder: a relative path such as "sounds/purr.wav". */
const SOUND_FILE = /^(?!.*\.\.)(?!\/)[\w\-./]+\.(wav|mp3|ogg)$/i;
const MAX_VOICES = 4;
const MOODS = ["idle", "happy", "alert", "sleep"];

export class MieCat {
  /**
   * Custom actions shown in Mie's cat picker and played at random when idle.
   * `{ id: "Label" }` or `{ id: { en: "Label", vi: "Nhãn", zh: "标签", ja: "ラベル" } }`.
   * Each id must be a method of the class (or handle it in `onAction`).
   */
  static actions = {};

  /**
   * @param {HTMLElement} root  Element to draw into (fills the frame).
   * @param {{ lang: string, width: number, height: number, base?: string }} ctx
   */
  constructor(root, ctx) {
    this.root = root;
    this.ctx = ctx;
    /** App volume for the skin's own sounds (0–1, 0 when sound is off in Settings). */
    this.volume = 0;
    this._audio = new Map();
    this._voices = new Set();
    /** @type {"idle" | "happy" | "alert" | "sleep"} */
    this.mood = "idle";
    /** @type {"morning" | "noon" | "afternoon" | "evening" | "night" | null} */
    this.period = null;
    this._flashTimer = 0;
  }

  // ---------- Override these ----------

  /** Draw the cat into `this.root`. Called once. */
  mount() {}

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

  // ---------- Events (override the ones you need; all optional) ----------

  /** Called for every event before the specific method below. */
  onEvent(name, data) {}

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

  /** Show a speech bubble above the cat (max 120 characters). */
  say(text, ms = 3000) {
    send({ type: "say", text: String(text).slice(0, 120), ms: Math.min(Math.max(ms, 500), 10000) });
  }

  /**
   * Play a sound. Either one of Mie's sounds ("mew" | "meow" | "done" | "reminder" | "event"), or a
   * file from the skin's own folder ("sounds/purr.wav"; .wav, .mp3 or .ogg). Files follow the app's
   * sound setting and volume; `opts.volume` (0–1) makes this sound quieter.
   */
  sound(name, opts = {}) {
    if (SOUNDS.includes(name)) return send({ type: "sound", name });
    if (!SOUND_FILE.test(String(name))) return send({ type: "error", message: `Bad sound name: ${name}` });
    const vol = this.volume * Math.min(1, Math.max(0, opts.volume ?? 1));
    if (vol <= 0 || this._voices.size >= MAX_VOICES) return;
    let proto = this._audio.get(name);
    if (!proto) {
      proto = new Audio(new URL(name, new URL(this.ctx.base ?? "./", location.href)).href);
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
      const a = new Audio(new URL(n, new URL(this.ctx.base ?? "./", location.href)).href);
      a.preload = "auto";
      this._audio.set(n, a);
    }
  }

  /** Switch to `mood` for `ms` milliseconds, then go back to the previous mood. */
  flash(mood, ms) {
    clearTimeout(this._flashTimer);
    const back = this.mood === "sleep" || this.mood === mood ? "idle" : this.mood;
    this._setMood(mood);
    this._flashTimer = setTimeout(() => this._setMood(back), ms);
  }

  /** Pick the right language from "text" or { en, vi, zh, ja }. */
  text(value) {
    if (value && typeof value === "object") return value[this.ctx.lang] ?? value.en ?? Object.values(value)[0] ?? "";
    return String(value ?? "");
  }

  /** Current UI language: "en" | "vi" | "zh" | "ja". */
  get lang() {
    return this.ctx.lang;
  }

  _setMood(mood) {
    if (!MOODS.includes(mood) || mood === this.mood) return;
    const prev = this.mood;
    this.mood = mood;
    this.onMood(mood, prev);
    report(this);
  }
}

let cat = null;
let pendingVolume = null;

function dispatch(c, name, d) {
  c.onEvent(name, d);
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
  try {
    const r = c.hitBox();
    if (r && r.width && r.height) send({ type: "hit", rect: { x: r.left, y: r.top, w: r.width, h: r.height } });
  } catch (e) {
    send({ type: "error", message: String(e) });
  }
}

/** Called by Mie's boot script with the skin's default export. */
export function boot(SkinClass) {
  window.addEventListener("error", (e) => send({ type: "error", message: `${e.message} (${e.filename}:${e.lineno})` }));
  window.addEventListener("unhandledrejection", (e) => send({ type: "error", message: String(e.reason) }));

  window.addEventListener("message", (e) => {
    if (e.source !== parent || !e.data || e.data.mie !== 1) return;
    const m = e.data;
    try {
      if (m.type === "init" && !cat) {
        cat = new SkinClass(document.getElementById("root"), {
          lang: m.lang,
          width: m.width,
          height: m.height,
          base: typeof m.base === "string" ? m.base : "./",
        });
        if (pendingVolume !== null) cat.volume = pendingVolume;
        cat.mount();
        const actions = Object.entries(SkinClass.actions ?? {}).map(([id, label]) => ({ id, label: cat.text(label) }));
        send({ type: "ready", actions });
        report(cat);
        setInterval(() => report(cat), 500);
        return;
      }
      if (m.type === "audio") {
        const v = Math.min(1, Math.max(0, Number(m.volume) || 0));
        if (cat) cat.volume = v;
        else pendingVolume = v;
        return;
      }
      if (!cat) return;
      if (m.type === "mood") {
        clearTimeout(cat._flashTimer);
        cat._setMood(m.mood);
      } else if (m.type === "pet") cat.onPet();
      else if (m.type === "look") cat.onLook(m.x, m.y);
      else if (m.type === "action" && Object.hasOwn(SkinClass.actions ?? {}, m.id)) cat.onAction(m.id);
      else if (m.type === "event") dispatch(cat, String(m.name), m.data ?? {});
    } catch (err) {
      send({ type: "error", message: String(err) });
    }
  });

  send({ type: "hello" });
}
