// Công cụ "Sự kiện": họp, hẹn, sinh nhật... có nhắc trước.
import { eventsApi, type CalEvent } from "../api";
import { t, type Key } from "../i18n";
import { parseTask } from "../timeparse";
import { dayLabel, h, hm, ICON, startOfDay, toast, when } from "../ui";

let events: CalEvent[] = [];
let listEl: HTMLElement;
let subEl: HTMLElement;
let input: HTMLInputElement;
let remindSel: HTMLSelectElement;
let allDayCb: HTMLInputElement;
let preview: HTMLElement;

const REMIND_OPTIONS: [number, Key][] = [
  [0, "rOnTime"],
  [5, "r5"],
  [15, "r15"],
  [30, "r30"],
  [60, "r60"],
  [1440, "r1440"],
];

function remindText(e: CalEvent): string {
  if (e.allDay) return t("remindAt8");
  const opt = REMIND_OPTIONS.find(([m]) => m === e.remindBefore);
  return opt ? t(opt[1]) : t("remindBeforeN", { n: e.remindBefore });
}

function parsed() {
  const raw = input.value.trim();
  if (!raw) return null;
  const { text, due } = parseTask(raw);
  return { title: text || raw, start: due };
}

function updatePreview() {
  preview.replaceChildren();
  const p = parsed();
  if (!p) return;
  if (!p.start) {
    preview.append(t("pvNeedTime"));
    return;
  }
  const label = allDayCb.checked ? t("allDayShort", { d: dayLabel(p.start) }) : when(p.start);
  preview.append(`${t("pvEvent")} `, h("b", {}, label), ` · ${p.title}`);
}

function row(e: CalEvent, past: boolean): HTMLElement {
  const time = e.allDay ? t("allDay") : hm(new Date(e.start)) + (e.end ? `–${hm(new Date(e.end))}` : "");
  return h(
    `div.item${past ? ".done" : ""}`,
    {},
    h("div.time-col", {}, time),
    h("div.item-body", {}, h("div.item-title", {}, e.title), h("div.item-sub", {}, past ? t("passed") : remindText(e))),
    h(
      "div.item-actions",
      {},
      h("button.mini", { type: "button", title: t("aDelete"), "aria-label": t("deleteItem", { t: e.title }), html: ICON.trash, onclick: () => eventsApi.remove(e.id) }),
    ),
  );
}

export function render() {
  if (!listEl) return;
  const now = Date.now();
  const endOf = (e: CalEvent) => e.end ?? (e.allDay ? e.start + 86_400_000 : e.start + 3_600_000);
  const upcoming = events.filter((e) => endOf(e) >= now).sort((a, b) => a.start - b.start);
  const past = events.filter((e) => endOf(e) < now && e.start > now - 7 * 86_400_000).sort((a, b) => b.start - a.start);
  listEl.replaceChildren();
  if (!upcoming.length && !past.length) listEl.append(h("div.empty", { html: t("eventsEmpty") }));
  let lastDay = -1;
  for (const e of upcoming) {
    const d = startOfDay(e.start);
    if (d !== lastDay) {
      listEl.append(h("div.group", {}, dayLabel(e.start, now)));
      lastDay = d;
    }
    listEl.append(row(e, false));
  }
  if (past.length) {
    listEl.append(h("div.group", {}, t("gPast")));
    past.forEach((e) => listEl.append(row(e, true)));
  }
  const today = upcoming.filter((e) => startOfDay(e.start) === startOfDay(now)).length;
  subEl.textContent = upcoming.length
    ? t("subEvents", { n: upcoming.length }) + (today ? t("subEventsToday", { n: today }) : "")
    : t("subEventsEmpty");
}

export function focus() {
  input.focus();
}

export function init(section: HTMLElement) {
  subEl = h("div.sub");
  input = h("input.field", { id: "event-input", autocomplete: "off", placeholder: t("eventInputPh") });
  remindSel = h("select.field.narrow", { "aria-label": t("remindBefore") });
  for (const [m, key] of REMIND_OPTIONS) remindSel.append(h("option", { value: String(m) }, t(key)));
  remindSel.value = "15";
  allDayCb = h("input", { type: "checkbox", id: "event-allday" });
  preview = h("div.preview-line", { "aria-live": "polite" });
  input.addEventListener("input", updatePreview);
  allDayCb.addEventListener("change", updatePreview);

  const form = h(
    "form.add-row",
    {},
    h("label.sr-only", { for: "event-input" }, t("eventAddLabel")),
    input,
    remindSel,
    h("label.check", { for: "event-allday" }, allDayCb, t("allDay")),
    h("button.btn.primary", { type: "submit" }, t("add")),
  );
  form.addEventListener("submit", async (ev) => {
    ev.preventDefault();
    const p = parsed();
    if (!p || !p.start) {
      toast(t("tNeedEventTime"));
      return;
    }
    const allDay = allDayCb.checked;
    const start = allDay ? startOfDay(p.start) : p.start;
    try {
      await eventsApi.add(p.title, start, null, allDay, Number(remindSel.value));
      toast(t("tEventAdded", { t: p.title }));
      input.value = "";
      allDayCb.checked = false;
      updatePreview();
    } catch (e) {
      toast(t("tError", { e: String(e) }));
    }
  });

  listEl = h("div.tool-list");
  section.append(
    h("header.tool-head", {}, h("div.tool-title", {}, h("h1", {}, t("eventsTitle")), subEl)),
    h("div.tool-form", {}, form, preview),
    listEl,
  );
  eventsApi.onChanged((x) => {
    events = x;
    render();
  });
  eventsApi.list().then((x) => {
    events = x;
    render();
  });
  setInterval(render, 60_000);
}
