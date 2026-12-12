// Công cụ "Việc cần làm" trong launcher.
import { api, isDueNow, type Task } from "../api";
import { t } from "../i18n";
import { play } from "../sound";
import { parseTask } from "../timeparse";
import { ago, formatDue, h, ICON, toast } from "../ui";

let tasks: Task[] = [];
let listEl: HTMLElement;
let subEl: HTMLElement;
let input: HTMLInputElement;
let preview: HTMLElement;
let clearBtn: HTMLButtonElement;

function updatePreview() {
  const raw = input.value.trim();
  preview.replaceChildren();
  if (!raw) return;
  const { text, due } = parseTask(raw);
  if (due) preview.append(`${t("pvRemindAt")} `, h("b", {}, formatDue(due)), text ? ` · ${text}` : "");
  else preview.append(t("pvNoDue"));
}

function sortOpen(a: Task, b: Task) {
  if (a.due !== null && b.due !== null) return a.due - b.due;
  if (a.due !== null) return -1;
  if (b.due !== null) return 1;
  return a.createdAt - b.createdAt;
}

function row(task: Task, now: number): HTMLElement {
  const dueNow = isDueNow(task, now);
  const cb = h("input", { type: "checkbox", checked: task.done, "aria-label": task.done ? t("markUndone") : t("markDone") });
  cb.addEventListener("change", () => {
    if (cb.checked) play("done");
    api.setDone(task.id, cb.checked);
  });
  const body = h("div.item-body", {}, h("div.item-title", {}, task.text));
  if (task.due !== null && !task.done) {
    body.append(h(`div.item-sub${dueNow ? ".danger" : ""}`, {}, (dueNow ? t("dueNowPrefix") : "") + formatDue(task.due, now)));
  } else if (task.done && task.doneAt) {
    body.append(h("div.item-sub", {}, t("doneAgo", { a: ago(task.doneAt, now) })));
  }
  const actions = h("div.item-actions");
  if (!task.done && task.due !== null) {
    actions.append(h("button.mini.accent", { type: "button", title: t("snoozeTitle"), onclick: () => api.snooze(task.id, 10) }, t("aSnooze")));
  }
  actions.append(
    h("button.mini", { type: "button", title: t("aDelete"), "aria-label": t("deleteItem", { t: task.text }), html: ICON.trash, onclick: () => api.remove(task.id) }),
  );
  return h(`div.item${task.done ? ".done" : ""}${dueNow ? ".due-now" : ""}`, {}, cb, body, actions);
}

export function render() {
  if (!listEl) return;
  const now = Date.now();
  const open = tasks.filter((x) => !x.done).sort(sortOpen);
  const done = tasks.filter((x) => x.done).sort((a, b) => (b.doneAt ?? 0) - (a.doneAt ?? 0));
  listEl.replaceChildren();
  if (!tasks.length) listEl.append(h("div.empty", { html: t("todoEmpty") }));
  if (open.length) {
    listEl.append(h("div.group", {}, t("gOpenN", { n: open.length })));
    open.forEach((x) => listEl.append(row(x, now)));
  }
  if (done.length) {
    listEl.append(h("div.group", {}, t("gDoneN", { n: done.length })));
    done.slice(0, 30).forEach((x) => listEl.append(row(x, now)));
  }
  const dueCount = open.filter((x) => isDueNow(x, now)).length;
  subEl.textContent = open.length
    ? t("subOpen", { n: open.length }) + (dueCount ? t("subDue", { n: dueCount }) : "")
    : tasks.length
      ? t("subAllDone")
      : t("subTodoEmpty");
  clearBtn.hidden = done.length === 0;
}

export function focus() {
  input.focus();
}

export function init(section: HTMLElement) {
  subEl = h("div.sub");
  clearBtn = h("button.btn", { type: "button", onclick: () => api.clearDone() }, t("clearDone"));
  input = h("input.field", { id: "todo-input", autocomplete: "off", placeholder: t("todoInputPh") });
  preview = h("div.preview-line", { "aria-live": "polite" });
  input.addEventListener("input", updatePreview);
  const form = h(
    "form.add-row",
    {},
    h("label.sr-only", { for: "todo-input" }, t("todoAddLabel")),
    input,
    h("button.btn.primary", { type: "submit" }, t("add")),
  );
  form.addEventListener("submit", async (e) => {
    e.preventDefault();
    const raw = input.value.trim();
    if (!raw) return;
    const { text, due } = parseTask(raw);
    await api.add(text || raw, due);
    toast(t("tTaskAdded", { t: text || raw }) + (due ? ` · ${formatDue(due)}` : ""));
    input.value = "";
    updatePreview();
  });
  listEl = h("div.tool-list");
  section.append(
    h("header.tool-head", {}, h("div.tool-title", {}, h("h1", {}, t("todoTitle")), subEl), clearBtn),
    h("div.tool-form", {}, form, preview),
    listEl,
  );
  api.onChanged((x) => {
    tasks = x;
    render();
  });
  api.list().then((x) => {
    tasks = x;
    render();
  });
  setInterval(render, 30_000);
}
