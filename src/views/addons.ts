// Add-ons page: cat skins (with live previews), themes, and the apps / gadgets that later versions run.
// Install from zip, create from a template, enable / disable, permissions, settings forms, upgrade a
// manifest v1 to v2, clear data, uninstall.
import {
  addonsApi,
  localized,
  settingsApi,
  skinsApi,
  type AddonInfo,
  type AddonType,
  type InstallPreview,
  type Json,
  type SettingDef,
} from "../api";
import { createCat, type CatAction, type CatView, type SkinInfo } from "../cat";
import { SKIN_BASE } from "../cat/plugin";
import { getLang } from "../i18n";
import { h, switchEl, toast } from "../ui";
import { at, fmtBytes, permissionBundles, type AKey } from "./addons-i18n";

type Tab = AddonType;
const TABS: { id: Tab; key: AKey }[] = [
  { id: "skin", key: "tabSkin" },
  { id: "theme", key: "tabTheme" },
  { id: "app", key: "tabApp" },
  { id: "gadget", key: "tabGadget" },
];

let section: HTMLElement;
let subEl: HTMLElement;
let tabsEl: HTMLElement;
let bodyEl: HTMLElement;
let fileInput: HTMLInputElement;
let tab: Tab = "skin";
let addons: AddonInfo[] = [];
let currentSkin = "mie";
let currentTheme = "";
let previews: { id: string; view: CatView; tile: HTMLElement }[] = [];
let loading: Promise<void> | null = null;
/** Gadget copies on the desktop. */
let copies: { id: string; n: number }[] = [];

const name = (a: { name: unknown; id?: string }) => localized(a.name, getLang()) || a.id || "";
const fail = (e: unknown) => toast(at("error", { e: String((e as Error)?.message ?? e) }));

// ---------- Dialog ----------

interface DialogButton {
  label: string;
  primary?: boolean;
  danger?: boolean;
  /** Return false to keep the dialog open. */
  run?: () => unknown | Promise<unknown>;
}

function openDialog(title: string, body: (Node | string)[], buttons: DialogButton[]): HTMLDialogElement {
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
        fail(e);
      } finally {
        btn.disabled = false;
      }
    });
    actions.append(btn);
  }
  dlg.append(h("h2", {}, title), h("div.dlg-body", {}, ...body), actions);
  dlg.addEventListener("close", () => dlg.remove());
  section.append(dlg);
  dlg.showModal();
  (dlg.querySelector<HTMLElement>("input, select, button.primary") ?? actions.lastElementChild as HTMLElement)?.focus();
  return dlg;
}

/** Ask for an add-on's missing permissions. Resolves true when allowed. */
function askPermissions(a: AddonInfo): Promise<boolean> {
  return new Promise((resolve) => {
    let allowed = false;
    const dlg = openDialog(
      at("permTitle", { n: name(a) }),
      [h("ul.perm-list", {}, ...permissionBundles(a.missingGrants).map((p) => h("li", {}, p))), h("p.form-note", {}, at("permNote"))],
      [
        { label: at("dlgNotNow") },
        {
          label: at("dlgAllow"),
          primary: true,
          run: async () => {
            await addonsApi.setPermissions(a.id, a.missingGrants, true);
            allowed = true;
          },
        },
      ],
    );
    dlg.addEventListener("close", () => resolve(allowed));
  });
}

function permissionsDialog(a: AddonInfo) {
  const granted = a.permissions.filter((p) => !a.missingGrants.includes(p) && p !== "storage" && p !== "notify");
  const body: (Node | string)[] = [];
  if (granted.length) body.push(h("div.group", {}, at("permGranted")), h("ul.perm-list", {}, ...permissionBundles(granted).map((p) => h("li", {}, p))));
  if (a.missingGrants.length) body.push(h("div.group", {}, at("needsGrant")), h("ul.perm-list", {}, ...permissionBundles(a.missingGrants).map((p) => h("li", {}, p))));
  if (!body.length) body.push(h("p", {}, at("permNone")));
  const buttons: DialogButton[] = [{ label: at("dlgCancel") }];
  if (granted.length) buttons.push({ label: at("permRevoke"), danger: true, run: () => addonsApi.setPermissions(a.id, granted, false) });
  if (a.missingGrants.length) buttons.push({ label: at("dlgAllow"), primary: true, run: () => addonsApi.setPermissions(a.id, a.missingGrants, true) });
  openDialog(at("permissions") + " · " + name(a), body, buttons);
}

function settingInput(def: SettingDef, value: Json): { el: HTMLElement; read: () => Json } {
  const id = `set-${def.key}`;
  const label = localized(def.label, getLang()) || def.key;
  if (def.type === "boolean") {
    const input = h("input", { type: "checkbox", id });
    input.checked = value === true;
    return { el: h("label.check-row", { for: id }, input, label), read: () => input.checked };
  }
  let input: HTMLInputElement | HTMLSelectElement;
  if (def.type === "select") {
    const sel = h("select.field", { id });
    for (const o of def.options ?? []) {
      const v = o && typeof o === "object" && !Array.isArray(o) ? (o as Record<string, Json>).value : o;
      const l = o && typeof o === "object" && !Array.isArray(o) ? localized((o as Record<string, Json>).label, getLang()) : "";
      const opt = h("option", { value: JSON.stringify(v) }, l || String(v));
      opt.selected = JSON.stringify(v) === JSON.stringify(value);
      sel.append(opt);
    }
    input = sel;
  } else {
    input = h("input.field", {
      id,
      type: def.type === "number" ? "number" : def.type === "color" ? "color" : "text",
      min: def.min,
      max: def.max,
      step: def.step,
      maxlength: def.type === "string" ? 500 : undefined,
    });
    input.value = value === null || value === undefined ? "" : String(value);
  }
  const read = (): Json => {
    if (def.type === "select") {
      try {
        return JSON.parse((input as HTMLSelectElement).value) as Json;
      } catch {
        return null;
      }
    }
    if (def.type === "number") return Number(input.value);
    return input.value;
  };
  return { el: h("div.form-field", {}, h("label", { for: id }, label), input), read };
}

/** Settings form from the manifest. `copy`: one gadget copy (gadgets have settings per copy). */
async function settingsDialog(a: AddonInfo, copy?: number) {
  const get = () => (copy === undefined ? addonsApi.settingsGet(a.id) : addonsApi.gadgetSettingsGet(a.id, copy));
  const set = (v: Record<string, Json>) => (copy === undefined ? addonsApi.settingsSet(a.id, v) : addonsApi.gadgetSettingsSet(a.id, copy, v));
  const values = await get();
  const fields = a.settings.map((d) => ({ def: d, ...settingInput(d, values[d.key] ?? d.default) }));
  const title = copy === undefined ? at("settingsTitle", { n: name(a) }) : at("copySettingsTitle", { n: name(a), k: copy });
  openDialog(title, [h("div.form-grid.one", {}, ...fields.map((f) => f.el))], [
    {
      label: at("dlgReset"),
      run: async () => {
        await set({});
        toast(at("settingsSaved"));
      },
    },
    { label: at("dlgCancel") },
    {
      label: at("dlgSave"),
      primary: true,
      run: async () => {
        await set(Object.fromEntries(fields.map((f) => [f.def.key, f.read()])));
        toast(at("settingsSaved"));
      },
    },
  ]);
}

function uninstallDialog(a: AddonInfo) {
  const keep = h("input", { type: "checkbox", id: "keep-data" });
  keep.checked = true;
  openDialog(
    at("uninstallTitle", { n: name(a) }),
    a.dataBytes ? [h("label.check-row", { for: "keep-data" }, keep, at("uninstallKeep"))] : [],
    [
      { label: at("dlgCancel") },
      {
        label: at("dlgUninstall"),
        danger: true,
        primary: true,
        run: async () => {
          if (a.id === currentSkin) await useSkin("mie", "Mie", true);
          if (a.id === currentTheme) await useTheme("", true);
          await addonsApi.uninstall(a.id, keep.checked);
          toast(at("uninstalled", { n: name(a) }));
          await load();
        },
      },
    ],
  );
}

const typeLabel = (t: AddonType) => at(({ skin: "typeSkin", theme: "typeTheme", app: "typeApp", gadget: "typeGadget" } as const)[t]);

/** Install confirmation for a zip that was opened or dropped. */
export function showInstall(p: InstallPreview) {
  const m = p.manifest;
  const info: (Node | string)[] = [
    h("div.install-head", {}, h("div.skin-name", {}, name({ name: m.name, id: p.id })), h("div.item-sub", {}, [m.version && `v${m.version}`, m.author && at("by", { a: m.author })].filter(Boolean).join(" · "))),
    h("p.item-sub", {}, localized(m.description, getLang())),
    h("div.item-sub", {}, `${at("installType")}: ${typeLabel(m.type)} · ${at("installFiles", { f: p.files, s: fmtBytes(p.unpacked) })}`),
  ];
  if (p.existingVersion !== null) info.push(h("p.form-note", {}, p.existingVersion ? at("installUpdate", { v: p.existingVersion }) : at("installSame")));
  if (p.permissions.length) {
    info.push(h("div.group", {}, at("permTitle", { n: name({ name: m.name, id: p.id }) })), h("ul.perm-list", {}, ...permissionBundles(p.permissions).map((x) => h("li", {}, x))));
  }
  let done = false;
  const dlg = openDialog(at("installTitle"), info, [
    { label: at("dlgCancel") },
    {
      label: p.existingVersion !== null ? at("dlgUpdate") : at("dlgInstall"),
      primary: true,
      run: async () => {
        await addonsApi.installConfirm(p.token, true);
        done = true;
        toast(at("installed", { n: name({ name: m.name, id: p.id }) }));
        tab = m.type;
        await load();
      },
    },
  ]);
  dlg.addEventListener("close", () => {
    if (!done) void addonsApi.installCancel(p.token);
  });
}

export function showInstallError(e: string) {
  toast(at("installFailed", { e }));
}

/** A zip path dropped on the launcher. */
export function installFromPath(path: string) {
  addonsApi.inspectZipPath(path).then(showInstall, (e) => showInstallError(String(e)));
}

function createDialog() {
  const type = h("select.field", { id: "new-type" }, h("option", { value: "skin" }, at("typeSkin")), h("option", { value: "theme" }, at("typeTheme")), h("option", { value: "app" }, at("typeApp")), h("option", { value: "gadget" }, at("typeGadget")));
  type.value = tab;
  const nameIn = h("input.field", { id: "new-name", placeholder: at("createNamePh"), maxlength: 60 });
  openDialog(
    at("createTitle"),
    [h("div.form-grid.one", {}, h("div.form-field", {}, h("label", { for: "new-type" }, at("createType")), type), h("div.form-field", {}, h("label", { for: "new-name" }, at("createName")), nameIn))],
    [
      { label: at("dlgCancel") },
      {
        label: at("dlgCreate"),
        primary: true,
        run: async () => {
          const kind = type.value as "skin" | "theme" | "app" | "gadget";
          const id = await addonsApi.create(kind, nameIn.value);
          toast(at("created", { n: nameIn.value || at("createNamePh") }));
          tab = kind;
          await load();
          await addonsApi.openDir(id);
        },
      },
    ],
  );
}

// ---------- Actions ----------

async function useSkin(id: string, label: string, silent = false) {
  const s = await settingsApi.get();
  await settingsApi.set({ ...s, catSkin: id });
  currentSkin = id;
  markCurrent();
  if (!silent) toast(at("skinChanged", { n: label }));
}

async function useTheme(id: string, silent = false) {
  const s = await settingsApi.get();
  await settingsApi.set({ ...s, theme: id });
  currentTheme = id;
  if (!silent) toast(at("themeChanged", { n: id ? name(addons.find((a) => a.id === id) ?? { name: id }) : at("themeDefault") }));
  render();
}

/** "Use" on an add-on: ask for missing permissions first (the add-on still runs without them). */
async function use(a: AddonInfo) {
  if (a.missingGrants.length) await askPermissions(a);
  if (a.type === "skin") await useSkin(a.id, name(a));
  else if (a.type === "theme") await useTheme(a.id);
  else if (a.type === "app") await addonsApi.openApp(a.id);
  else {
    await addonsApi.gadgetAdd(a.id);
    toast(at("gadgetAdded", { n: name(a) }));
  }
}

function moreMenu(a: AddonInfo): HTMLElement {
  const items: [string, () => unknown, boolean?][] = [[at("openOwnDir"), () => addonsApi.openDir(a.id)]];
  if (a.dataBytes > 0)
    items.push([
      at("clearData", { s: fmtBytes(a.dataBytes) }),
      async () => {
        await addonsApi.clearData(a.id);
        toast(at("cleared"));
        await load();
      },
    ]);
  items.push([at("uninstall"), () => uninstallDialog(a), true]);
  const details = h("details.more-menu");
  const menu = h(
      "div.menu",
      {},
      ...items.map(([label, run, danger]) =>
        h(`button.menu-item${danger ? ".danger" : ""}`, {
          type: "button",
          onclick: () => {
            details.open = false;
            Promise.resolve(run()).catch(fail);
          },
        }, label),
      ),
    );
  details.append(h("summary.btn", {}, at("more")), menu);
  details.addEventListener("toggle", () => {
    if (details.open) placeMenu(details, menu);
  });
  return details;
}

function closeMenus(except?: EventTarget | null): void {
  for (const d of document.querySelectorAll<HTMLDetailsElement>("details.more-menu[open]"))
    if (!(except instanceof Node && d.contains(except))) d.open = false;
}
document.addEventListener("pointerdown", (e) => closeMenus(e.target), true);
document.addEventListener("scroll", () => closeMenus(), true);
addEventListener("resize", () => closeMenus());

/** Đặt menu bằng position: fixed để không bị khung cuộn cắt; ưu tiên mở xuống, căn trái, lật khi thiếu chỗ. */
function placeMenu(details: HTMLElement, menu: HTMLElement): void {
  const btn = details.querySelector("summary")!.getBoundingClientRect();
  const m = menu.getBoundingClientRect();
  const gap = 4;
  const pad = 8;
  let left = btn.left;
  if (left + m.width > innerWidth - pad) left = Math.max(pad, btn.right - m.width);
  let top = btn.bottom + gap;
  if (top + m.height > innerHeight - pad) top = Math.max(pad, btn.top - gap - m.height);
  menu.style.left = `${left}px`;
  menu.style.top = `${top}px`;
}

/** Badges + manage buttons shared by every add-on card. */
function manageRow(a: AddonInfo): HTMLElement {
  const row = h("div.addon-manage");
  row.append(
    switchEl(a.enabled, at("enable"), (on) => {
      addonsApi
        .setEnabled(a.id, on)
        .then(async () => {
          if (!on && a.id === currentSkin) await useSkin("mie", "Mie", true);
          if (!on && a.id === currentTheme) await useTheme("", true);
          await load();
        })
        .catch(fail);
    }),
  );
  if (a.settings.length && !a.error && a.type !== "gadget") row.append(h("button.btn", { type: "button", onclick: () => settingsDialog(a).catch(fail) }, at("settings")));
  if (a.permissions.some((p) => p !== "storage" && p !== "notify")) row.append(h("button.btn", { type: "button", onclick: () => permissionsDialog(a) }, at("permissions")));
  row.append(moreMenu(a));
  return row;
}

function notes(a: AddonInfo): HTMLElement {
  const box = h("div.addon-notes");
  if (a.error) box.append(h("div.form-error", {}, at("broken", { e: a.error })));
  if (!a.enabled) box.append(h("span.badge", {}, at("disabled")));
  if (a.legacy) box.append(h("span.badge", {}, at("legacy")));
  if (a.missingGrants.length && a.enabled && !a.error) box.append(h("span.badge.warn", {}, at("needsGrant")));
  if (a.migration === "v1-to-v2" && !a.error) {
    box.append(
      h("div.upgrade", {}, h("span.item-sub", {}, at("upgradeHint")), h("button.btn.small", {
        type: "button",
        onclick: () =>
          addonsApi
            .migrate(a.id)
            .then(() => toast(at("upgraded", { n: name(a) })))
            .then(load)
            .catch(fail),
      }, at("upgrade"))),
    );
  }
  if (a.canUndoMigration && a.manifestVersion >= 2) {
    box.append(h("button.btn.small.link", {
      type: "button",
      onclick: () =>
        addonsApi
          .migrateUndo(a.id)
          .then(() => toast(at("undone", { n: name(a) })))
          .then(load)
          .catch(fail),
    }, at("undoUpgrade")));
  }
  return box;
}

function byline(a: { author: string; description: unknown; version?: string }): string {
  const desc = localized(a.description, getLang());
  return [a.version && `v${a.version}`, a.author && at("by", { a: a.author }), desc].filter(Boolean).join(" · ");
}

// ---------- Skins ----------

let actionsEl: HTMLElement;

function renderActions() {
  const cur = previews.find((p) => p.id === currentSkin);
  const list: CatAction[] = cur ? cur.view.actions() : [];
  actionsEl.replaceChildren(h("div.group", {}, at("skinActions")));
  if (!list.length) {
    actionsEl.append(h("div.item-sub.pad", {}, at("noActions")));
    return;
  }
  const row = h("div.inline.wrap");
  for (const a of list) {
    row.append(h("button.btn", {
      type: "button",
      onclick: () => {
        skinsApi.action(a.id);
        cur?.view.doAction(a.id);
      },
    }, a.label));
  }
  actionsEl.append(row);
}

function markCurrent() {
  for (const p of previews) {
    const inUse = p.id === currentSkin;
    p.tile.classList.toggle("current", inUse);
    const btn = p.tile.querySelector<HTMLButtonElement>(".use");
    if (btn) {
      btn.textContent = inUse ? at("inUse") : at("use");
      btn.disabled = inUse;
      btn.classList.toggle("primary", !inUse);
    }
  }
  renderActions();
}

function skinTile(id: string, label: string, sub: string, a?: AddonInfo): HTMLElement {
  const stage = h("div.cat-stage");
  const err = h("div.form-error");
  const runs = !a || (a.enabled && !a.error);
  const el = h(
    "div.skin-tile",
    {},
    h("div.skin-preview", {}, stage),
    h("div.skin-name", {}, label),
    h("div.item-sub", {}, sub),
    err,
  );
  if (a) el.append(notes(a));
  if (runs) {
    el.append(h("button.btn.use", { type: "button", onclick: () => (a ? use(a) : useSkin(id, label)).catch(fail) }, at("use")));
    const info: SkinInfo | undefined = a ? { id, name: a.name, author: a.author, version: a.version, description: a.description, width: a.width, height: a.height } : undefined;
    const view = createCat(stage, id, info, {
      lang: getLang(),
      onReady: () => id === currentSkin && markCurrent(),
      onError: (m) => (err.textContent = at("broken", { e: m })),
    });
    previews.push({ id, view, tile: el });
  } else {
    el.classList.add("off");
  }
  if (a) el.append(manageRow(a));
  return el;
}

function renderSkins() {
  const grid = h("div.skin-grid", { tabindex: "-1" });
  grid.append(skinTile("mie", "Mie", at("mieDesc")), skinTile("classic", at("classicName"), at("classicDesc") + " · " + at("by", { a: "Diane Picchiottino" })));
  for (const a of addons.filter((x) => x.type === "skin")) grid.append(skinTile(a.id, name(a), byline(a), a));
  actionsEl = h("div.skin-actions");
  bodyEl.append(actionsEl, grid, h("p.about.pad", {}, at("howTo")));
  markCurrent();
}

// ---------- Themes, apps, gadgets ----------

function card(a: AddonInfo, primary?: HTMLElement): HTMLElement {
  const icon = a.icon ? h("img.addon-icon", { src: `${SKIN_BASE}${a.icon}`, alt: "" }) : h("div.addon-icon.blank");
  return h(
    `div.addon-card${a.enabled && !a.error ? "" : ".off"}${a.type === "theme" && a.id === currentTheme ? ".current" : ""}`,
    {},
    h("div.addon-card-head", {}, icon, h("div.grow", {}, h("div.skin-name", {}, name(a)), h("div.item-sub", {}, byline(a))), primary ?? ""),
    notes(a),
    manageRow(a),
  );
}

function renderThemes() {
  const list = h("div.addon-list");
  const defUse = h("button.btn.use", { type: "button", onclick: () => useTheme("").catch(fail) }, currentTheme ? at("use") : at("inUse"));
  defUse.disabled = !currentTheme;
  list.append(h(`div.addon-card${currentTheme ? "" : ".current"}`, {}, h("div.addon-card-head", {}, h("div.addon-icon.blank"), h("div.grow", {}, h("div.skin-name", {}, at("themeDefault")), h("div.item-sub", {}, at("themeDefaultDesc"))), defUse)));
  for (const a of addons.filter((x) => x.type === "theme")) {
    const inUse = a.id === currentTheme;
    const btn = h(`button.btn.use${inUse ? "" : ".primary"}`, { type: "button", onclick: () => use(a).catch(fail) }, inUse ? at("inUse") : at("use"));
    btn.disabled = inUse || !a.enabled || !!a.error;
    list.append(card(a, btn));
  }
  bodyEl.append(list, h("p.about.pad", {}, at("howTo")));
}

function renderApps() {
  const mine = addons.filter((x) => x.type === "app");
  if (!mine.length) bodyEl.append(h("p.item-sub.pad", {}, at("emptyTab", { t: at("tabApp") })));
  else
    bodyEl.append(
      h(
        "div.addon-list",
        {},
        ...mine.map((a) => {
          const btn = h("button.btn.primary", { type: "button", onclick: () => use(a).catch(fail) }, at("open"));
          btn.disabled = !a.enabled || !!a.error;
          return card(a, btn);
        }),
      ),
    );
  bodyEl.append(h("p.about.pad", {}, at("appsHowTo")));
}

/** Copies of a gadget on the desktop: "#1 ⚙ ✕" chips. */
function copiesRow(a: AddonInfo): HTMLElement | "" {
  const mine = copies.filter((c) => c.id === a.id);
  if (!mine.length) return "";
  return h(
    "div.gadget-copies",
    {},
    h("span.item-sub", {}, at("onDesktop")),
    ...mine.map((c) => {
      const chip = h("span.copy-chip", {}, at("copyN", { n: c.n }));
      if (a.settings.length && a.enabled && !a.error) {
        const label = at("copySettings", { n: c.n });
        chip.append(h("button.copy-btn", { type: "button", title: label, "aria-label": label, onclick: () => settingsDialog(a, c.n).catch(fail) }, "⚙"));
      }
      const label = at("copyRemove", { n: c.n });
      chip.append(h("button.copy-btn", { type: "button", title: label, "aria-label": label, onclick: () => addonsApi.gadgetRemove(a.id, c.n).catch(fail) }, "✕"));
      return chip;
    }),
  );
}

function renderGadgets() {
  const mine = addons.filter((x) => x.type === "gadget");
  if (!mine.length) bodyEl.append(h("p.item-sub.pad", {}, at("emptyTab", { t: at("tabGadget") })));
  else
    bodyEl.append(
      h(
        "div.addon-list",
        {},
        ...mine.map((a) => {
          const btn = h("button.btn.primary", { type: "button", onclick: () => use(a).catch(fail) }, at("addToDesktop"));
          btn.disabled = !a.enabled || !!a.error;
          const c = card(a, btn);
          const row = copiesRow(a);
          if (row) c.insertBefore(row, c.querySelector(".addon-manage"));
          return c;
        }),
      ),
    );
  bodyEl.append(h("p.about.pad", {}, at("gadgetsHowTo")));
}

// ---------- Page ----------

function renderTabs() {
  tabsEl.replaceChildren(
    ...TABS.map((x) => {
      const n = addons.filter((a) => a.type === x.id).length + (x.id === "skin" ? 2 : x.id === "theme" ? 1 : 0);
      const b = h("button.tab", { type: "button", role: "tab", "aria-selected": String(x.id === tab), onclick: () => selectTab(x.id) }, at(x.key), h("span.count", {}, String(n)));
      return b;
    }),
  );
}

export function selectTab(t: Tab) {
  tab = t;
  render();
  onTab?.(t);
}

export const currentTab = () => tab;

let onTab: ((t: Tab) => void) | undefined;
/** The launcher highlights the Apps rail button while the Apps tab is open. */
export function onTabChange(fn: (t: Tab) => void) {
  onTab = fn;
}

export function render() {
  if (!bodyEl) return;
  for (const p of previews) p.view.destroy();
  previews = [];
  bodyEl.replaceChildren();
  subEl.textContent = at("sub", { n: addons.length });
  renderTabs();
  if (tab === "skin") renderSkins();
  else if (tab === "theme") renderThemes();
  else if (tab === "app") renderApps();
  else renderGadgets();
}

let loadAgain = false;

async function load(): Promise<void> {
  // Asked again while loading (e.g. a gadget was added mid-way): load once more afterwards.
  if (loading) {
    loadAgain = true;
    return loading;
  }
  loading = (async () => {
    try {
      const [list, s, g] = await Promise.all([addonsApi.list(), settingsApi.get(), addonsApi.gadgetList()]);
      addons = list;
      copies = g;
      currentSkin = s.catSkin || "mie";
      currentTheme = s.theme || "";
    } catch (e) {
      fail(e);
    }
    render();
  })().finally(() => {
    loading = null;
    if (loadAgain) {
      loadAgain = false;
      void load();
    }
  });
  return loading;
}

export function focus() {
  tabsEl.querySelector<HTMLElement>('[aria-selected="true"]')?.focus();
}

export function init(el: HTMLElement) {
  section = el;
  subEl = h("div.sub");
  tabsEl = h("div.tabs", { role: "tablist", "aria-label": at("title") });
  bodyEl = h("div.tool-scroll");
  fileInput = h("input", { type: "file", accept: ".zip", hidden: true });
  fileInput.addEventListener("change", () => {
    const f = fileInput.files?.[0];
    fileInput.value = "";
    if (f) addonsApi.inspectZip(f).then(showInstall, (e) => showInstallError(String(e?.message ?? e)));
  });
  section.append(
    h(
      "header.tool-head",
      {},
      h("div.tool-title", {}, h("h1", {}, at("title")), subEl),
      h("button.btn", { type: "button", onclick: () => load().then(() => toast(at("reloaded"))) }, at("reload")),
      h("button.btn", { type: "button", onclick: () => addonsApi.openDir() }, at("openDir")),
      h("button.btn", { type: "button", onclick: createDialog }, at("create")),
      h("button.btn.primary", { type: "button", onclick: () => fileInput.click() }, at("install")),
      fileInput,
    ),
    tabsEl,
    bodyEl,
  );
  void load();
  void addonsApi.onChanged((e) => {
    // Dev mode: only the list needs refreshing; previews reload because the page re-renders.
    if (!e.dev || e.ids.length === 0 || e.ids.some((id) => addons.some((a) => a.id === id))) void load();
  });
  void addonsApi.onGadgetsChanged(() => void load());
  // Right click on a gadget → Settings…
  void addonsApi.onGadgetSettingsOpen(async (e) => {
    await load();
    const a = addons.find((x) => x.id === e.id);
    if (!a) return;
    selectTab("gadget");
    await settingsDialog(a, e.n).catch(fail);
  });
  // The tray wants to open an add-on that still needs permissions: ask, then open it.
  void addonsApi.onUseRequest(async (e) => {
    await load();
    const a = addons.find((x) => x.id === e.id);
    if (!a) return;
    selectTab(a.type);
    await use(a).catch(fail);
  });
  // Previews follow the mouse too.
  section.addEventListener("mousemove", (e) => previews.forEach((p) => p.view.lookAt(e.clientX, e.clientY)));
}
