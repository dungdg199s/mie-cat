// Công cụ "Cài đặt": ngôn ngữ, âm thanh, nhắc nghỉ, khởi động cùng Windows, Claude Code.
import { chatApi, settingsApi, windowApi, type Settings } from "../api";
import { getLang, LANGS, t } from "../i18n";
import { play } from "../sound";
import { h, switchEl, toast } from "../ui";

let settings: Settings | null = null;
let bodyEl: HTMLElement;
let claudeVersion = "";
let sessionDir = "";

async function save(patch: Partial<Settings>) {
  if (!settings) return;
  try {
    settings = await settingsApi.set({ ...settings, ...patch });
    render();
  } catch (e) {
    toast(String(e));
    render();
  }
}

const section = (title: string, ...rows: HTMLElement[]) => h("section.set-section", {}, h("h2", {}, title), ...rows);

const setRow = (label: string, hint: string, control: HTMLElement) =>
  h("div.set-row", {}, h("div.set-text", {}, h("div.set-label", {}, label), hint ? h("div.item-sub", {}, hint) : null), control);

export function render() {
  if (!bodyEl || !settings) return;
  const s = settings;

  const langSel = h("select.field.narrow", { "aria-label": t("langLabel") });
  for (const l of LANGS) langSel.append(h("option", { value: l.code }, l.name));
  langSel.value = s.language ?? getLang();
  // Đổi ngôn ngữ: Rust lưu và báo "settings-changed" → mọi cửa sổ tự tải lại.
  langSel.addEventListener("change", () => save({ language: langSel.value }));

  const skinBtn = h("button.btn", { type: "button", onclick: () => windowApi.openLauncher("cats") }, t("changeCat"));

  const volume = h("input.range", {
    type: "range", min: "0", max: "100", step: "5", value: String(Math.round(s.volume * 100)),
    "aria-label": t("volume"), disabled: !s.sound,
  });
  volume.addEventListener("change", () => save({ volume: Number(volume.value) / 100 }));

  const breakSel = h("select.field.narrow", { "aria-label": t("breakLabel") });
  for (const m of [0, 30, 45, 60, 90]) breakSel.append(h("option", { value: String(m) }, m ? t("minutesN", { n: m }) : t("off")));
  breakSel.value = String(s.breakMin);
  breakSel.addEventListener("change", () => save({ breakMin: Number(breakSel.value) }));

  bodyEl.replaceChildren(
    section(t("secLanguage"), setRow(t("langLabel"), t("langHint"), langSel)),
    section(t("secCat"), setRow(t("catSkin"), t("catSkinHint"), skinBtn)),
    section(
      t("secSound"),
      setRow(t("soundOn"), t("soundHint"), switchEl(s.sound, t("soundOn"), (on) => save({ sound: on }))),
      setRow(t("volume"), "", h("div.inline", {}, volume, h("button.btn", { type: "button", onclick: () => play("reminder", true) }, t("test")))),
    ),
    section(t("secReminders"), setRow(t("breakLabel"), t("breakHint"), breakSel)),
    section(t("secStartup"), setRow(t("autostart"), t("autostartHint"), switchEl(s.autostart, t("autostart"), (on) => save({ autostart: on })))),
    section(
      t("secClaude"),
      setRow(t("version"), claudeVersion ? t("claudeFound") : t("claudeNotFound"), h("span.pill", {}, claudeVersion || "—")),
      setRow(
        t("sessionFolder"),
        sessionDir,
        h(
          "div.inline",
          {},
          h("button.btn", { type: "button", onclick: () => chatApi.openDir() }, t("aOpenFolder")),
          h("button.btn", { type: "button", onclick: () => chatApi.newSession().then(() => toast(t("tNewSessionNext"))) }, t("newSession")),
        ),
      ),
    ),
    section(
      t("secShortcuts"),
      setRow("Ctrl + Shift + Space", t("scHotkeyHint"), h("span")),
      setRow(t("scLeft"), t("scLeftHint"), h("span")),
      setRow(t("scRight"), t("scRightHint"), h("span")),
    ),
    section(t("secAbout"), h("p.about", {}, t("aboutText"))),
  );
}

export function focus() {
  bodyEl.focus();
}

export function init(sectionEl: HTMLElement) {
  bodyEl = h("div.tool-scroll.settings", { tabindex: "-1" });
  sectionEl.append(h("header.tool-head", {}, h("div.tool-title", {}, h("h1", {}, t("settingsTitle")), h("div.sub", {}, t("settingsSub")))), bodyEl);
  settingsApi.get().then((s) => {
    settings = s;
    render();
  });
  settingsApi.onChanged((s) => {
    settings = s;
    render();
  });
  chatApi.status().then((v) => (claudeVersion = v)).catch(() => {}).finally(render);
  chatApi.info().then((i) => (sessionDir = i.dir)).finally(render);
}
