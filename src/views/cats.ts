// Cat picker (opened by clicking the logo): built-in cats + plugin skins from the skins folder,
// each with a live preview; actions of the current skin can be played on the desktop cat.
import { settingsApi, skinsApi } from "../api";
import { createCat, type CatAction, type CatView, type SkinInfo } from "../cat";
import { getLang, t } from "../i18n";
import { h, toast } from "../ui";

let gridEl: HTMLElement;
let actionsEl: HTMLElement;
let subEl: HTMLElement;
let current = "mie";
let previews: { id: string; view: CatView; tile: HTMLElement }[] = [];
let currentActions: CatAction[] = [];

const describe = (d: unknown): string => {
  if (typeof d === "string") return d;
  if (d && typeof d === "object") {
    const o = d as Record<string, string>;
    return o[getLang()] ?? o.en ?? Object.values(o)[0] ?? "";
  }
  return "";
};

function renderActions() {
  actionsEl.replaceChildren(h("div.group", {}, t("skinActions")));
  if (!currentActions.length) {
    actionsEl.append(h("div.item-sub.pad", {}, t("noActions")));
    return;
  }
  const row = h("div.inline.wrap");
  for (const a of currentActions) {
    row.append(
      h(
        "button.btn",
        {
          type: "button",
          onclick: () => {
            skinsApi.action(a.id);
            previews.find((p) => p.id === current)?.view.doAction(a.id);
          },
        },
        a.label,
      ),
    );
  }
  actionsEl.append(row);
}

function markCurrent() {
  for (const p of previews) {
    const inUse = p.id === current;
    p.tile.classList.toggle("current", inUse);
    const btn = p.tile.querySelector<HTMLButtonElement>(".use");
    if (btn) {
      btn.textContent = inUse ? t("inUse") : t("useSkin");
      btn.disabled = inUse;
      btn.classList.toggle("primary", !inUse);
    }
  }
  const cur = previews.find((p) => p.id === current);
  currentActions = cur ? cur.view.actions() : [];
  renderActions();
}

function tile(id: string, name: string, desc: string, author: string, info?: SkinInfo): HTMLElement {
  const stage = h("div.cat-stage");
  const err = h("div.form-error");
  const el = h(
    "div.skin-tile",
    {},
    h("div.skin-preview", {}, stage),
    h("div.skin-name", {}, name),
    h("div.item-sub", {}, author ? `${t("byAuthor", { a: author })} · ${desc}` : desc),
    err,
    h(
      "button.btn.use",
      {
        type: "button",
        onclick: async () => {
          const s = await settingsApi.get();
          await settingsApi.set({ ...s, catSkin: id });
          current = id;
          markCurrent();
          toast(t("tSkinChanged", { n: name }));
        },
      },
      t("useSkin"),
    ),
  );
  const view = createCat(stage, id, info, {
    lang: getLang(),
    onReady: () => id === current && markCurrent(),
    onError: (m) => (err.textContent = t("skinError", { e: m })),
  });
  previews.push({ id, view, tile: el });
  return el;
}

async function load() {
  for (const p of previews) p.view.destroy();
  previews = [];
  gridEl.replaceChildren();
  const [skins, s] = await Promise.all([skinsApi.list(), settingsApi.get()]);
  current = s.catSkin || "mie";
  gridEl.append(
    tile("mie", "Mie", t("skinMieDesc"), "", undefined),
    tile("classic", t("skinClassic"), t("skinClassicDesc"), "Diane Picchiottino", undefined),
    ...skins.map((k) => tile(k.id, k.name, describe(k.description), k.author, k)),
  );
  subEl.textContent = t("catsSub", { n: skins.length });
  markCurrent();
}

export function render() {}

export function focus() {
  gridEl.focus();
}

export function init(section: HTMLElement) {
  subEl = h("div.sub");
  gridEl = h("div.skin-grid", { tabindex: "-1" });
  actionsEl = h("div.skin-actions");
  section.append(
    h(
      "header.tool-head",
      {},
      h("div.tool-title", {}, h("h1", {}, t("catsTitle")), subEl),
      h("button.btn", { type: "button", onclick: () => load().then(() => toast(t("tReloaded"))) }, t("reloadSkins")),
      h("button.btn.primary", { type: "button", onclick: () => skinsApi.openDir() }, t("openSkinsDir")),
    ),
    h("div.tool-scroll", {}, actionsEl, h("div.group", {}, t("catsAll")), gridEl, h("p.about.pad", {}, t("howToSkin"))),
  );
  load();
  // Previews follow the mouse too.
  section.addEventListener("mousemove", (e) => previews.forEach((p) => p.view.lookAt(e.clientX, e.clientY)));
}
