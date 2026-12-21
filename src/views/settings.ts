// Công cụ "Cài đặt": ngôn ngữ, âm thanh, nhắc nghỉ, khởi động cùng Windows, Claude Code.
import { chatApi, settingsApi, windowApi, type Settings } from "../api";
import { getLang, LANGS, t } from "../i18n";
import { play } from "../sound";
import { h, switchEl, toast } from "../ui";
import { addonsApi } from "../api";
import * as publicMcp from "./public-mcp";

let settings: Settings | null = null;
let bodyEl: HTMLElement;
let tabsEl: HTMLElement;

// Trang dài nên chia tab (giống trang Addon). Tab đang mở được nhớ lại.
const TABS = [
  { id: "general", key: "setTabGeneral" },
  { id: "cat", key: "setTabCat" },
  { id: "addons", key: "setTabAddons" },
  { id: "claude", key: "setTabClaude" },
] as const;
type SettingsTab = (typeof TABS)[number]["id"];
const TAB_KEY = "mie.settingsTab";
let tab: SettingsTab = (TABS.find((x) => x.id === localStorage.getItem(TAB_KEY))?.id ?? "general") as SettingsTab;

function renderTabs() {
  tabsEl.replaceChildren(
    ...TABS.map((x) =>
      h("button.tab", { type: "button", role: "tab", "aria-selected": String(x.id === tab), onclick: () => selectTab(x.id) }, t(x.key)),
    ),
  );
}

export function selectTab(id: SettingsTab) {
  tab = id;
  localStorage.setItem(TAB_KEY, id);
  renderTabs();
  render();
  bodyEl.scrollTop = 0;
}
let claudeVersion = "";
let sessionDir = "";
let sizeTimer: number | undefined;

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
  // Đang kéo / bấm phím trên thanh cỡ mèo: đừng dựng lại (mất thanh đang kéo), rời đi thì vẽ lại.
  if (document.activeElement?.id === "cat-size") return;
  const s = settings;

  const langSel = h("select.field.narrow", { "aria-label": t("langLabel") });
  for (const l of LANGS) langSel.append(h("option", { value: l.code }, l.name));
  langSel.value = s.language ?? getLang();
  // Đổi ngôn ngữ: Rust lưu và báo "settings-changed" → mọi cửa sổ tự tải lại.
  langSel.addEventListener("change", () => save({ language: langSel.value }));

  const skinBtn = h("button.btn", { type: "button", onclick: () => windowApi.openLauncher("cats") }, t("changeCat"));

  // Cỡ mèo: kéo là đổi ngay (lưu sau khi ngừng kéo một chút), Rust phóng cửa sổ mèo theo.
  const scale = s.catScale ?? 1;
  const sizeVal = h("span.pill", {}, `${Math.round(scale * 100)}%`);
  const size = h("input.range", {
    type: "range", min: "60", max: "160", step: "5", value: String(Math.round(scale * 100)),
    id: "cat-size", "aria-label": t("catSize"),
  });
  size.addEventListener("blur", () => {
    window.clearTimeout(sizeTimer);
    const v = Number(size.value) / 100;
    if (v !== settings?.catScale) void save({ catScale: v });
    else render();
  });
  size.addEventListener("input", () => {
    sizeVal.textContent = `${size.value}%`;
    window.clearTimeout(sizeTimer);
    sizeTimer = window.setTimeout(() => save({ catScale: Number(size.value) / 100 }), 120);
  });
  const sizeReset = h("button.btn", { type: "button", disabled: Math.round(scale * 100) === 100, onclick: () => save({ catScale: 1 }) }, t("catSizeReset"));

  const volume = h("input.range", {
    type: "range", min: "0", max: "100", step: "5", value: String(Math.round(s.volume * 100)),
    "aria-label": t("volume"), disabled: !s.sound,
  });
  volume.addEventListener("change", () => save({ volume: Number(volume.value) / 100 }));

  const breakSel = h("select.field.narrow", { "aria-label": t("breakLabel") });
  for (const m of [0, 30, 45, 60, 90]) breakSel.append(h("option", { value: String(m) }, m ? t("minutesN", { n: m }) : t("off")));
  breakSel.value = String(s.breakMin);
  breakSel.addEventListener("change", () => save({ breakMin: Number(breakSel.value) }));

  const pageModelSel = h("select.field.narrow", { "aria-label": t("pageModel"), disabled: s.pagesEnabled === false });
  for (const [v, k] of [["haiku", "pageModelHaiku"], ["same", "pageModelSame"]] as const) pageModelSel.append(h("option", { value: v }, t(k)));
  pageModelSel.value = s.pageModel === "same" ? "same" : "haiku";
  pageModelSel.addEventListener("change", () => save({ pageModel: pageModelSel.value }));

  const groups: Record<SettingsTab, HTMLElement[]> = {
    general: [
      section(t("secLanguage"), setRow(t("langLabel"), t("langHint"), langSel)),
      section(t("secStartup"), setRow(t("autostart"), t("autostartHint"), switchEl(s.autostart, t("autostart"), (on) => save({ autostart: on })))),
      section(
        t("secShortcuts"),
        setRow("Ctrl + Shift + Space", t("scHotkeyHint"), h("span")),
        setRow(t("scLeft"), t("scLeftHint"), h("span")),
        setRow(t("scRight"), t("scRightHint"), h("span")),
      ),
      section(t("secAbout"), h("p.about", {}, t("aboutText"))),
    ],
    cat: [
      section(
        t("secCat"),
        setRow(t("catSkin"), t("catSkinHint"), skinBtn),
        setRow(t("catSize"), t("catSizeHint"), h("div.inline", {}, size, sizeVal, sizeReset)),
      ),
      section(
        t("secSound"),
        setRow(t("soundOn"), t("soundHint"), switchEl(s.sound, t("soundOn"), (on) => save({ sound: on }))),
        setRow(t("volume"), "", h("div.inline", {}, volume, h("button.btn", { type: "button", onclick: () => play("reminder", true) }, t("test")))),
      ),
      section(t("secReminders"), setRow(t("breakLabel"), t("breakHint"), breakSel)),
    ],
    addons: [
      section(
        t("secAddons"),
        setRow(t("addonsManage"), t("addonsManageHint"), h("div.inline", {}, h("button.btn", { type: "button", onclick: () => windowApi.openLauncher("addons") }, t("navAddons")), h("button.btn", { type: "button", onclick: () => addonsApi.openDir().catch((e) => toast(String(e))) }, t("aOpenFolder")))),
        setRow(t("addonDev"), t("addonDevHint"), switchEl(!!s.addonDevMode, t("addonDev"), (on) => save({ addonDevMode: on }))),
      ),
    ],
    claude: [
      section(
        t("secPages"),
        setRow(t("pagesOn"), t("pagesOnHint"), switchEl(s.pagesEnabled !== false, t("pagesOn"), (on) => save({ pagesEnabled: on }))),
        setRow(t("pagesWeb"), t("pagesWebHint"), switchEl(s.pagesWeb !== false, t("pagesWeb"), (on) => save({ pagesWeb: on }))),
        setRow(t("pageModel"), t("pageModelHint"), pageModelSel),
      ),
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
      publicMcp.section(),
    ],
  };
  bodyEl.replaceChildren(...groups[tab]);
}

export function focus() {
  bodyEl.focus();
}

export function init(sectionEl: HTMLElement) {
  bodyEl = h("div.tool-scroll.settings", { tabindex: "-1" });
  tabsEl = h("div.tabs", { role: "tablist", "aria-label": t("settingsTitle") });
  renderTabs();
  sectionEl.append(h("header.tool-head", {}, h("div.tool-title", {}, h("h1", {}, t("settingsTitle")), h("div.sub", {}, t("settingsSub")))), tabsEl, bodyEl);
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
