// Type definitions for the Mie Cat addon SDK (manifest v2).
// Use from plain JS with:   /// <reference path="../mie-sdk.d.ts" />
// and import from "/__sdk.js" (Mie serves the SDK at that path).

declare module "/__sdk.js" {
  export type Lang = "en" | "vi" | "zh" | "ja";
  /** A plain string, or one string per language. */
  export type Text = string | Partial<Record<Lang, string>>;
  export type AddonType = "skin" | "gadget" | "app" | "theme";
  export type Mood = "idle" | "happy" | "alert" | "sleep";
  export type Period = "morning" | "noon" | "afternoon" | "evening" | "night";
  export type ChatState = "thinking" | "talking" | "tool" | "done" | "error" | "stopped";
  export type MieSound = "mew" | "meow" | "done" | "reminder" | "event";
  export type Json = null | boolean | number | string | Json[] | { [key: string]: Json };
  export type Unsubscribe = () => void;

  export interface AddonContext {
    lang: Lang;
    /** Frame size in CSS px. */
    width: number;
    height: number;
    /** URL path of this addon's folder, e.g. "/addons/my-skin/". */
    base: string;
    type: AddonType;
    settings: Record<string, Json>;
    theme: Theme;
  }

  export interface Theme {
    /** id of the theme addon in use ("" = Mie's default colors). */
    id: string;
    /** Theme variables, e.g. { "--bg": "#fffaf3", "--accent": "#b4561c" }. */
    vars: Record<string, string>;
  }

  /** Events from `on(name, fn)` and their data. */
  export interface MieEvents {
    chat: { state: ChatState; tool?: string };
    taskAdded: { text: string };
    taskDone: { text: string };
    reminder: { kind: "task" | "event" | "schedule"; text: string };
    break: { minutes: number };
    time: { period: Period };
    launcher: { open: boolean };
    dragStart: Record<string, never>;
    dragEnd: Record<string, never>;
    hover: { over: boolean };
    doubleClick: Record<string, never>;
    /** Apps / gadgets with "mie:tasks": the to-do list changed. */
    tasksChanged: Record<string, never>;
    /** Apps / gadgets with "mie:events": the calendar changed. */
    eventsChanged: Record<string, never>;
  }

  /** Data saved for this addon; kept when the addon is updated. Max 5 MB per addon, 1 MB per value. */
  export interface AddonStorage {
    get<T extends Json = Json>(key: string, fallback?: T): Promise<T>;
    set(key: string, value: Json): Promise<void>;
    remove(key: string): Promise<void>;
    keys(): Promise<string[]>;
    clear(): Promise<void>;
    /** Another window of this addon (or "Clear data" in Mie) changed a value; `key` is null after clear. */
    onChange(fn: (key: string | null, value: Json) => void): Unsubscribe;
  }

  export class MieAddon {
    constructor(root: HTMLElement, ctx: AddonContext);
    /** Element to draw into (fills the frame). */
    readonly root: HTMLElement;
    readonly ctx: AddonContext;
    readonly lang: Lang;
    /** App volume for the addon's own sounds (0–1, 0 when sound is off). */
    volume: number;
    /** Values of the `settings` declared in manifest.json, as set by the user. Read-only. */
    readonly settings: Readonly<Record<string, Json>>;
    readonly theme: Theme;
    readonly storage: AddonStorage;
    /** Needs "clipboard" in manifest `permissions` (the user is asked once). */
    readonly clipboard: { write(text: string): Promise<void> };

    /** Draw into `root`. Called once; may be async. */
    mount(): void | Promise<void>;
    /** Pick the right language. */
    text(value: Text): string;

    /** Absolute URL of a file in this addon's folder. */
    asset(path: string): string;
    /** Add a stylesheet from this addon's folder. */
    loadCss(path: string): Promise<HTMLLinkElement>;
    loadJson<T = Json>(path: string): Promise<T>;
    loadText(path: string): Promise<string>;
    /** An SVG file as an inline element (scripts removed), so CSS can style it. */
    loadSvg(path: string): Promise<SVGSVGElement>;

    /** One of Mie's sounds, or a .wav/.mp3/.ogg file from this addon's folder. */
    sound(name: MieSound | string, opts?: { volume?: number }): void;
    preload(...files: string[]): void;

    /** Speech bubble above the cat (max 120 characters). */
    say(text: string, ms?: number): void;
    /** System notification titled with the addon's name (max one every 5 s). */
    notify(text: string): Promise<void>;
    onSettings(fn: (settings: Readonly<Record<string, Json>>) => void): Unsubscribe;
    onTheme(fn: (theme: Theme) => void): Unsubscribe;
    on<K extends keyof MieEvents>(name: K, fn: (data: MieEvents[K]) => void): Unsubscribe;
    /** Called for every event before the listeners from `on`. */
    onEvent(name: string, data: unknown): void;
  }

  /** A skin: draws the desktop cat (frame max 220 x 200 px). */
  export class MieCat extends MieAddon {
    /** Custom actions: `{ id: label }`; each id is a method name (or handle it in onAction). */
    static actions: Record<string, Text>;
    mood: Mood;
    period: Period | null;
    onMood(mood: Mood, previous: Mood): void;
    onPet(): void;
    /** Mouse position in frame px (may be outside); null = look straight ahead. */
    onLook(x: number | null, y: number | null): void;
    onDragStart(): void;
    onDragEnd(): void;
    onHover(over: boolean): void;
    onDoubleClick(): void;
    onChat(state: ChatState, tool?: string): void;
    onTaskAdded(text: string): void;
    onTaskDone(text: string): void;
    onReminder(kind: "task" | "event" | "schedule", text: string): void;
    onBreak(minutes: number): void;
    onTime(period: Period): void;
    onLauncher(open: boolean): void;
    onAction(id: string): unknown;
    /** Clickable area in frame px. Default: element with `data-hit`, else the first child of root. */
    hitBox(): DOMRect | null;
    /** Switch to `mood` for `ms`, then back. */
    flash(mood: Mood, ms: number): void;
  }

  /** Ask the cat to do something (rate limited by Mie). */
  export interface CatApi {
    /** Speech bubble above the cat: max 120 characters, 0.5–10 s; at most once every 2 s. */
    say(text: string, ms?: number): Promise<void>;
    /** Mood for a while (0.5–10 s); at most once a second. */
    mood(mood: Mood, ms?: number): Promise<void>;
    /** One of the current skin's actions, if it has it; at most once every 3 s. */
    action(id: string): Promise<void>;
  }

  /** One system reading (bytes; network in bytes per second). Fields you did not ask for are missing. */
  export interface SystemReading {
    cpu?: { usage: number; cores: number };
    ram?: { total: number; used: number };
    disk?: { name: string; mount: string; total: number; used: number }[];
    net?: { rx: number; tx: number };
  }
  export type SystemField = "cpu" | "ram" | "disk" | "net";

  /** CPU / RAM / disks / network. Needs the "system" permission. */
  export interface SystemApi {
    read(fields?: SystemField[]): Promise<SystemReading>;
    /** `fn` now and every `ms` (at least 1000); paused while hidden. Returns a function that stops it. */
    subscribe(fields: SystemField[], ms: number, fn: (r: SystemReading) => void): Unsubscribe;
  }

  export interface Battery {
    present: boolean;
    /** 0–100, null if unknown. */
    level?: number | null;
    charging?: boolean;
    plugged?: boolean;
    secondsLeft?: number | null;
  }

  export interface FetchResult {
    status: number;
    ok: boolean;
    contentType: string;
    body: string;
    text(): string;
    json<T = unknown>(): T;
  }

  /** Mie's to-do list and calendar, read only. Needs "mie:tasks" / "mie:events". */
  export interface MieDataApi {
    tasks(): Promise<{ id: number; text: string; due: number | null; done: boolean }[]>;
    events(): Promise<{ id: number; title: string; start: number; end: number | null; allDay: boolean }[]>;
    onTasks(fn: () => void): Unsubscribe;
    onEvents(fn: () => void): Unsubscribe;
  }

  /** APIs that need permissions (apps and gadgets). Without the permission they reject with "PermissionDenied: …". */
  interface DataApis {
    readonly system: SystemApi;
    /** Needs "battery". Null if unknown. */
    battery(): Promise<Battery | null>;
    /** https only, only domains in "network:<domain>" (or any with "network:*"), no CORS needed, no redirects, 1 MB, 30 a minute. */
    fetch(url: string, opts?: { method?: "GET" | "POST"; headers?: Record<string, string>; body?: string }): Promise<FetchResult>;
    readonly mie: MieDataApi;
  }

  /** An app: its own window with Mie's title bar. Mie's UI kit (ui.css) and theme colors are loaded. */
  export interface MieApp extends DataApis {}
  export class MieApp extends MieAddon {
    readonly cat: CatApi;
    /** The window was shown / restored. */
    onShow(): void;
    /** The window was minimized or hidden. */
    onHide(): void;
    /** The user wants to close the window; return false (or a Promise of false) to keep it open. */
    onClose(): boolean | void | Promise<boolean | void>;
    /** Text after the app's name in the title bar ("" to clear). */
    setTitle(text: string): void;
    /** Close the window without calling onClose. */
    close(): void;
  }
  /**
   * A desktop gadget. Each copy has its own window, settings and `instance.storage`. The window is
   * transparent (draw your own background, e.g. `.mie-gadget-card`). Drag by "dragHandle" (manifest
   * `gadget.dragHandle`, default `[data-drag]`); right click opens Mie's menu unless you preventDefault().
   */
  export interface MieGadget extends DataApis {}
  export class MieGadget extends MieAddon {
    readonly cat: CatApi;
    readonly instance: { readonly n: number; locked: boolean; readonly storage: AddonStorage };
    /** The position was locked / unlocked from the right-click menu. */
    onLock(locked: boolean): void;
  }

  export function boot(addon: typeof MieAddon, type?: AddonType): void;
}
