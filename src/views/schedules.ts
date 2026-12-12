// Công cụ "Lịch chạy": việc Mie tự làm theo giờ + nhật ký chạy.
import { jobsApi, type Job, type JobAction, type JobInput, type JobRepeat, type Run } from "../api";
import { t, weekdayShort, type Key } from "../i18n";
import { ago, h, ICON, switchEl, toast, toLocalInput, when } from "../ui";

let jobs: Job[] = [];
let runs: Run[] = [];
let listEl: HTMLElement;
let logEl: HTMLElement;
let subEl: HTMLElement;
let formWrap: HTMLElement;
let nameInput: HTMLInputElement;

const ACTIONS: { value: JobAction; label: Key; placeholder: Key; icon: string }[] = [
  { value: "remind", label: "actRemind", placeholder: "phRemind", icon: ICON.bell },
  { value: "open_url", label: "actUrl", placeholder: "phUrl", icon: ICON.web },
  { value: "open_in_vscode", label: "actCode", placeholder: "phCode", icon: ICON.code },
  { value: "run_command", label: "actCmd", placeholder: "phCmd", icon: ICON.terminal },
];
const REPEATS: { value: JobRepeat; label: Key }[] = [
  { value: "daily", label: "repDaily" },
  { value: "weekdays", label: "repWeekdays" },
  { value: "weekly", label: "repWeekly" },
  { value: "interval", label: "repInterval" },
  { value: "once", label: "repOnce" },
];
/** ISO 1 = thứ Hai … 7 = Chủ Nhật → tên ngắn */
const isoDay = (d: number) => weekdayShort(d % 7);

export function describe(j: Pick<Job, "repeat" | "time" | "days" | "at" | "everyMin">): string {
  switch (j.repeat) {
    case "daily":
      return t("descDaily", { t: j.time ?? "" });
    case "weekdays":
      return t("descWeekdays", { t: j.time ?? "" });
    case "weekly":
      return t("descWeekly", { d: [...j.days].sort().map(isoDay).join(", "), t: j.time ?? "" });
    case "interval":
      return t("descInterval", { n: j.everyMin ?? 0 });
    default:
      return j.at ? t("descOnce", { w: when(j.at) }) : t("descOnceBare");
  }
}

const actionInfo = (a: JobAction) => ACTIONS.find((x) => x.value === a) ?? ACTIONS[0];

function jobRow(j: Job): HTMLElement {
  const info = actionInfo(j.action);
  const next = j.enabled && j.nextRun && j.nextRun < 8e15 ? t("nextRun", { w: when(j.nextRun) }) : t("paused");
  const last = j.lastRun !== null ? t(j.lastOk ? "lastOk" : "lastFail", { a: ago(j.lastRun) }) : "";
  return h(
    `div.item.job${j.enabled ? "" : ".done"}`,
    {},
    h("span.ico-box", { html: info.icon }),
    h("div.item-body", {}, h("div.item-title", {}, j.name), h("div.item-sub.mono", { title: j.target }, `${t(info.label)} · ${j.target}`)),
    h("div.when-col", {}, h("div", {}, describe(j)), h("div.item-sub", {}, next + last)),
    h(
      "div.item-actions",
      {},
      h("button.mini", {
        type: "button", title: t("aRunNow"), "aria-label": t("runNowItem", { n: j.name }), html: ICON.play,
        onclick: () => jobsApi.runNow(j.id).then(() => toast(t("tRunning", { n: j.name }))),
      }),
      h("button.mini", { type: "button", title: t("aDelete"), "aria-label": t("deleteItem", { t: j.name }), html: ICON.trash, onclick: () => jobsApi.remove(j.id) }),
    ),
    switchEl(j.enabled, t("enableSched", { n: j.name }), (on) => jobsApi.setEnabled(j.id, on)),
  );
}

export function render() {
  if (!listEl) return;
  listEl.replaceChildren();
  if (!jobs.length) listEl.append(h("div.empty", { html: t("schedEmpty") }));
  [...jobs]
    .sort((a, b) => Number(b.enabled) - Number(a.enabled) || (a.nextRun ?? 0) - (b.nextRun ?? 0))
    .forEach((j) => listEl.append(jobRow(j)));

  logEl.replaceChildren();
  const recent = [...runs].sort((a, b) => b.at - a.at).slice(0, 15);
  if (recent.length) {
    logEl.append(h("div.group", {}, t("runLog")));
    const box = h("div.log");
    for (const r of recent) {
      box.append(
        h(
          "div.log-row",
          { title: r.message },
          h("span.log-time", {}, ago(r.at)),
          h("span.log-name", {}, `${r.name} · ${r.message.split("\n")[0]}`),
          h(`span.badge${r.ok ? ".ok" : ".err"}`, {}, r.ok ? t("success") : t("failed")),
        ),
      );
    }
    logEl.append(box);
  }
  const active = jobs.filter((j) => j.enabled).length;
  subEl.textContent = jobs.length ? t("subSched", { a: active, n: jobs.length }) : t("subSchedEmpty");
}

function buildForm(): HTMLElement {
  nameInput = h("input.field", { id: "job-name", placeholder: t("phName"), autocomplete: "off" });
  const actionSel = h("select.field", { id: "job-action" });
  ACTIONS.forEach((a) => actionSel.append(h("option", { value: a.value }, t(a.label))));
  const target = h("input.field.mono", { id: "job-target", autocomplete: "off", spellcheck: "false", placeholder: t(ACTIONS[0].placeholder) });
  const repeatSel = h("select.field", { id: "job-repeat" });
  REPEATS.forEach((r) => repeatSel.append(h("option", { value: r.value }, t(r.label))));
  const time = h("input.field.narrow", { id: "job-time", type: "time", value: "09:00" });
  const at = h("input.field", { id: "job-at", type: "datetime-local", value: toLocalInput(Date.now() + 3_600_000) });
  const every = h("input.field.narrow", { id: "job-every", type: "number", min: "1", value: "60" });
  const days = h("div.days", { role: "group", "aria-label": t("daysGroup") });
  const dayCbs = [1, 2, 3, 4, 5, 6, 7].map((iso) => {
    const cb = h("input", { type: "checkbox", id: `job-day-${iso}`, checked: iso <= 5 });
    days.append(h("label.day", { for: `job-day-${iso}` }, cb, isoDay(iso)));
    return cb;
  });
  const warn = h("div.form-note", {}, t("cmdNote"));
  const err = h("div.form-error", { role: "alert" });

  const field = (label: string, id: string, ...els: HTMLElement[]) => h("div.form-field", {}, h("label", { for: id }, label), ...els);
  const timeField = field(t("fieldTime"), "job-time", time);
  const atField = field(t("fieldAt"), "job-at", at);
  const everyField = field(t("fieldEvery"), "job-every", every);
  const daysField = h("div.form-field", {}, h("span.label", {}, t("fieldDays")), days);

  const sync = () => {
    const r = repeatSel.value as JobRepeat;
    timeField.hidden = !["daily", "weekdays", "weekly"].includes(r);
    daysField.hidden = r !== "weekly";
    atField.hidden = r !== "once";
    everyField.hidden = r !== "interval";
    target.placeholder = t(actionInfo(actionSel.value as JobAction).placeholder);
    warn.hidden = actionSel.value !== "run_command";
  };
  actionSel.addEventListener("change", sync);
  repeatSel.addEventListener("change", sync);

  const form = h(
    "form.job-form",
    {},
    h("div.form-grid", {}, field(t("fieldName"), "job-name", nameInput), field(t("fieldAction"), "job-action", actionSel), field(t("fieldTarget"), "job-target", target)),
    h("div.form-grid", {}, field(t("fieldRepeat"), "job-repeat", repeatSel), timeField, atField, everyField, daysField),
    warn,
    err,
    h(
      "div.form-actions",
      {},
      h("button.btn", { type: "button", onclick: () => (formWrap.hidden = true) }, t("cancel")),
      h("button.btn.primary", { type: "submit" }, t("save")),
    ),
  );
  form.addEventListener("submit", async (e) => {
    e.preventDefault();
    const repeat = repeatSel.value as JobRepeat;
    const input: JobInput = {
      name: nameInput.value.trim(),
      action: actionSel.value as JobAction,
      target: target.value.trim(),
      repeat,
      time: ["daily", "weekdays", "weekly"].includes(repeat) ? time.value : null,
      days: repeat === "weekly" ? dayCbs.flatMap((cb, i) => (cb.checked ? [i + 1] : [])) : [],
      at: repeat === "once" && at.value ? new Date(at.value).getTime() : null,
      everyMin: repeat === "interval" ? Number(every.value) : null,
    };
    try {
      await jobsApi.add(input);
      err.textContent = "";
      formWrap.hidden = true;
      form.reset();
      time.value = "09:00";
      sync();
      toast(t("tScheduled", { n: input.name, w: describe(input) }));
    } catch (ex) {
      err.textContent = String(ex);
    }
  });
  sync();
  return form;
}

export function focus() {
  (formWrap.hidden ? listEl : nameInput).focus?.();
}

export function init(section: HTMLElement) {
  subEl = h("div.sub");
  formWrap = h("div.tool-form.card", { hidden: true }, buildForm());
  const newBtn = h(
    "button.btn.primary",
    {
      type: "button",
      onclick: () => {
        formWrap.hidden = !formWrap.hidden;
        if (!formWrap.hidden) nameInput.focus();
      },
    },
    t("newSchedule"),
  );
  listEl = h("div.tool-list", { tabindex: "-1" });
  logEl = h("div.run-log");
  section.append(
    h("header.tool-head", {}, h("div.tool-title", {}, h("h1", {}, t("schedTitle")), subEl), newBtn),
    formWrap,
    h("div.tool-scroll", {}, listEl, logEl),
  );
  jobsApi.onChanged((x) => {
    jobs = x;
    render();
  });
  jobsApi.onRuns((x) => {
    runs = x;
    render();
  });
  Promise.all([jobsApi.list(), jobsApi.runs()]).then(([j, r]) => {
    jobs = j;
    runs = r;
    render();
  });
  setInterval(render, 60_000);
}
