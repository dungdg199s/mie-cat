// Tiện ích giao diện dùng chung cho launcher và các màn công cụ.
import { dateShort, t } from "./i18n";

export const $ = <T extends HTMLElement = HTMLElement>(sel: string, root: ParentNode = document) =>
  root.querySelector<T>(sel)!;

type TagOf<S extends string> = S extends `${infer T}.${string}` ? T : S;
type ElOf<S extends string> = TagOf<S> extends keyof HTMLElementTagNameMap ? HTMLElementTagNameMap[TagOf<S>] : HTMLElement;

/** Tạo phần tử: h("div.row", { onclick }, "text", child) */
export function h<S extends string>(
  tagAndClass: S,
  props: Partial<Record<string, unknown>> = {},
  ...children: (Node | string | null | undefined | false)[]
): ElOf<S> {
  const [tag, ...classes] = tagAndClass.split(".");
  const el = document.createElement(tag) as ElOf<S>;
  if (classes.length) el.className = classes.join(" ");
  for (const [k, v] of Object.entries(props)) {
    if (v === undefined || v === null || v === false) continue;
    if (k.startsWith("on") && typeof v === "function") el.addEventListener(k.slice(2), v as EventListener);
    else if (k === "html") el.innerHTML = String(v);
    else if (k in el && typeof v !== "string") (el as unknown as Record<string, unknown>)[k] = v;
    else el.setAttribute(k, v === true ? "" : String(v));
  }
  for (const c of children) if (c !== null && c !== undefined && c !== false) el.append(c);
  return el;
}

export function esc(s: string): string {
  return s.replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]!);
}

export const norm = (s: string) =>
  s.normalize("NFD").replace(/[̀-ͯ]/g, "").replace(/[đĐ]/g, "d").toLowerCase();

export function matches(hay: string, tokens: string[]): boolean {
  const words = norm(hay).split(/[^a-z0-9]+/);
  return tokens.every((t) => words.some((w) => w.startsWith(t)));
}

export const hm = (d: Date) => `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
export const startOfDay = (ms: number) => new Date(ms).setHours(0, 0, 0, 0);

/** "Today", "Tomorrow", "Yesterday", "Mon Dec 14" (theo ngôn ngữ) */
export function dayLabel(ms: number, now = Date.now()): string {
  const days = Math.round((startOfDay(ms) - startOfDay(now)) / 86_400_000);
  if (days === 0) return t("today");
  if (days === 1) return t("tomorrow");
  if (days === -1) return t("yesterday");
  return dateShort(new Date(ms));
}

/** "09:30 today", "09:30 tomorrow", "09:30 Mon Dec 14" (theo ngôn ngữ) */
export function when(ms: number, now = Date.now()): string {
  const days = Math.round((startOfDay(ms) - startOfDay(now)) / 86_400_000);
  const time = hm(new Date(ms));
  if (days === 0) return t("atToday", { t: time });
  if (days === 1) return t("atTomorrow", { t: time });
  if (days === -1) return t("atYesterday", { t: time });
  return t("atDay", { t: time, d: dateShort(new Date(ms)) });
}

/** Hạn nhắc: "in 25 min" nếu dưới 1 giờ nữa, không thì như when() */
export function formatDue(due: number, now = Date.now()): string {
  const diffMin = Math.round((due - now) / 60_000);
  if (diffMin > 0 && diffMin < 60) return t("inMin", { n: diffMin });
  return when(due, now);
}

export function ago(at: number, now = Date.now()): string {
  const min = Math.floor((now - at) / 60_000);
  if (min < 1) return t("justNow");
  if (min < 60) return t("minAgo", { n: min });
  return when(at, now);
}

/** epoch ms → giá trị cho <input type="datetime-local"> */
export function toLocalInput(ms: number): string {
  const d = new Date(ms);
  const p = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}T${p(d.getHours())}:${p(d.getMinutes())}`;
}

// ---------- Icon (stroke SVG) ----------
const svg = (body: string) => `<svg viewBox="0 0 24 24" aria-hidden="true">${body}</svg>`;
export const CAT =
  '<svg class="cat" viewBox="0 0 24 24" aria-hidden="true"><path d="M4 3.5l4.2 4h7.6l4.2-4V13a8 8 0 0 1-16 0z" style="fill:var(--fg)"/><circle cx="9" cy="12.5" r="1.3" style="fill:var(--bg)"/><circle cx="15" cy="12.5" r="1.3" style="fill:var(--bg)"/></svg>';
export const ICON = {
  cmd: svg('<path d="M13 3L5 14h6l-1 7 8-11h-6z"/>'),
  task: svg('<rect x="4" y="4" width="16" height="16" rx="3"/><path d="M8 12l3 3 5-6"/>'),
  event: svg('<rect x="4" y="5" width="16" height="15" rx="2"/><path d="M4 10h16M9 3v4M15 3v4"/>'),
  schedule: svg('<circle cx="12" cy="12" r="8"/><path d="M12 8v4l3 2"/>'),
  history: svg('<path d="M4 12a8 8 0 1 0 2.5-5.8"/><path d="M4 4v4h4"/><path d="M12 8v4l3 2"/>'),
  web: svg('<circle cx="12" cy="12" r="8"/><path d="M4 12h16M12 4c2.5 2.5 2.5 13.5 0 16M12 4c-2.5 2.5-2.5 13.5 0 16"/>'),
  code: svg('<path d="M8 8l-4 4 4 4M16 8l4 4-4 4M13.5 5l-3 14"/>'),
  terminal: svg('<rect x="3" y="5" width="18" height="14" rx="2"/><path d="M7 10l3 2-3 2M13 15h4"/>'),
  bell: svg('<path d="M6 16v-5a6 6 0 0 1 12 0v5l1.5 2h-15z"/><path d="M10 20a2 2 0 0 0 4 0"/>'),
  clip: svg('<path d="M20 11.5l-7.8 7.8a5 5 0 0 1-7.1-7.1l8.1-8.1a3.3 3.3 0 0 1 4.7 4.7l-8.1 8.1a1.7 1.7 0 0 1-2.4-2.4l7.4-7.4"/>'),
  file: svg('<path d="M6 3h8l4 4v14H6z"/><path d="M14 3v4h4"/>'),
  mic: svg('<rect x="9" y="3" width="6" height="11" rx="3"/><path d="M5.5 11a6.5 6.5 0 0 0 13 0M12 17.5V21"/>'),
  plus: svg('<path d="M12 5v14M5 12h14"/>'),
  chat: svg('<path d="M4 5h16v11H9l-5 4z"/>'),
  folder: svg('<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>'),
  settings: svg('<circle cx="12" cy="12" r="3"/><path d="M12 3v2.5M12 18.5V21M3 12h2.5M18.5 12H21M5.6 5.6l1.8 1.8M16.6 16.6l1.8 1.8M5.6 18.4l1.8-1.8M16.6 7.4l1.8-1.8"/>'),
  check: svg('<path d="M6 12l4 4 8-9"/>'),
  x: svg('<path d="M7 7l10 10M17 7L7 17"/>'),
  edit: svg('<path d="M5 19l1-4L16 5l3 3L9 18z"/><path d="M14 7l3 3"/>'),
  page: svg('<rect x="4" y="4" width="16" height="16" rx="3"/><path d="M4 9h16M9 13h6M9 16h4"/>'),
  window: svg('<rect x="3" y="5" width="18" height="14" rx="2"/><path d="M3 9h18"/>'),
  trash: svg('<path d="M5 7h14M10 7V5h4v2M7 7l1 12h8l1-12"/>'),
  play: svg('<path d="M8 5l11 7-11 7z"/>'),
  spin: '<svg class="spin" viewBox="0 0 24 24" aria-hidden="true"><path d="M12 4a8 8 0 1 0 8 8"/></svg>',
  send: svg('<path d="M5 12h14M13 6l6 6-6 6"/>'),
  stop: '<svg viewBox="0 0 24 24" aria-hidden="true"><rect x="7" y="7" width="10" height="10" rx="2" fill="currentColor" stroke="none"/></svg>',
  back: svg('<path d="M15 6l-6 6 6 6"/>'),
  expand: svg('<rect x="4" y="4" width="16" height="16" rx="3"/><path d="M9 4v16M13 10l2 2-2 2"/>'),
  collapse: svg('<rect x="4" y="4" width="16" height="16" rx="3"/><path d="M9 4v16M15 10l-2 2 2 2"/>'),
  /** Phóng to / thu nhỏ (thẻ trang). */
  maximize: svg('<path d="M14 4h6v6M10 20H4v-6M20 4l-6.5 6.5M4 20l6.5-6.5"/>'),
  minimize: svg('<path d="M20 4l-6 6M14 5v5h5M4 20l6-6M10 19v-5H5"/>'),
  reload: svg('<path d="M20 12a8 8 0 1 1-2.3-5.7"/><path d="M20 4v5h-5"/>'),
  more: '<svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="6" cy="12" r="1.6" fill="currentColor" stroke="none"/><circle cx="12" cy="12" r="1.6" fill="currentColor" stroke="none"/><circle cx="18" cy="12" r="1.6" fill="currentColor" stroke="none"/></svg>',
  shield: svg('<path d="M12 3l7 3v5c0 4.5-3 8-7 10-4-2-7-5.5-7-10V6z"/><path d="M9 12l2 2 4-4"/>'),
  /** Gọn phiên (nén hội thoại). */
  compact: svg('<path d="M4 6h16M4 18h16M12 9v6M9 12l3 3 3-3"/>'),
  /** Phiên chat mới. */
  newChat: svg('<path d="M20 12.5V18a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h5.5"/><path d="M15 4h5v5M20 4l-8 8"/>'),
};

/** Nút icon chuẩn (28 px, tooltip = nhãn). `cls`: thêm lớp, ví dụ ".danger". */
export function iconBtn(icon: string, label: string, onclick: (e: MouseEvent) => unknown, cls = ""): HTMLButtonElement {
  return h(`button.ibtn${cls}`, { type: "button", title: label, "aria-label": label, html: icon, onclick }) as HTMLButtonElement;
}

/** Công tắc bật/tắt (button role=switch). */
export function switchEl(on: boolean, label: string, onToggle: (on: boolean) => void): HTMLButtonElement {
  const b = h("button.switch", { type: "button", role: "switch", "aria-checked": String(on), "aria-label": label });
  b.append(h("span.knob"));
  b.addEventListener("click", () => onToggle(!on));
  return b;
}

/** Thông báo ngắn ở chân launcher. */
let toastFn: (text: string) => void = () => {};
export const setToast = (fn: (text: string) => void) => (toastFn = fn);
export const toast = (text: string) => toastFn(text);

// ---------- Hộp thoại (dùng chung cho trang Addon và Cài đặt) ----------

export interface DialogButton {
  label: string;
  primary?: boolean;
  danger?: boolean;
  /** Return false to keep the dialog open. */
  run?: () => unknown | Promise<unknown>;
}

export function openDialogIn(
  parent: HTMLElement,
  title: string,
  body: (Node | string)[],
  buttons: DialogButton[],
  onError: (e: unknown) => void,
): HTMLDialogElement {
  const dlg = h("dialog.addon-dialog", { "aria-label": title });
  const actions = h("div.form-actions");
  for (const b of buttons) {
    const btn = h(`button.btn${b.primary ? ".primary" : ""}${b.danger ? ".danger" : ""}`, { type: "button" }, b.label);
    btn.addEventListener("click", async () => {
      btn.disabled = true;
      try {
        const keep = (await b.run?.()) === false;
        if (!keep) dlg.close();
      } catch (e) {
        onError(e);
      } finally {
        btn.disabled = false;
      }
    });
    actions.append(btn);
  }
  dlg.append(h("h2", {}, title), h("div.dlg-body", {}, ...body), actions);
  dlg.addEventListener("close", () => dlg.remove());
  parent.append(dlg);
  dlg.showModal();
  (dlg.querySelector<HTMLElement>("input, select, button.primary") ?? (actions.lastElementChild as HTMLElement))?.focus();
  return dlg;
}
