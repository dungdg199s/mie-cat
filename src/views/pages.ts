// Trang "Trang": các trang tương tác Mie đã tạo. Mở lại trong chat / cửa sổ riêng, đổi tên, xoá.
import { pagesApi, type PageInfo } from "../api";
import { t } from "../i18n";
import { ago, h, ICON, toast } from "../ui";

let pages: PageInfo[] = [];
let listEl: HTMLElement;
let subEl: HTMLElement;
/** Trang đang đổi tên (ô nhập thay tiêu đề). */
let renaming: string | null = null;
/** Trang đang chờ bấm "Xoá" lần hai. */
let confirmDelete: string | null = null;
let confirmTimer: number | undefined;

const fail = (e: unknown) => toast(String(e));
const timeOf = (s: string | null | undefined) => (s ? new Date(s).getTime() : NaN);

function templateLabel(p: PageInfo): string {
  if (!p.template) return t("pagesCustom");
  const k = { table: "pagesTplTable", chart: "pagesTplChart", board: "pagesTplBoard" }[p.template] as Parameters<typeof t>[0] | undefined;
  return k ? t(k) : p.template;
}

function titleEl(p: PageInfo): HTMLElement {
  if (renaming !== p.id) return h("div.item-title", { title: p.id }, p.title);
  const input = h("input.field.page-rename", { value: p.title, maxlength: 80, "aria-label": t("pagesRename") }) as HTMLInputElement;
  let done = false;
  const finish = async (save: boolean) => {
    if (done) return;
    done = true;
    renaming = null;
    const title = input.value.trim();
    if (save && title && title !== p.title) await pagesApi.rename(p.id, title).catch(fail);
    await load();
  };
  input.addEventListener("keydown", (e) => {
    if (e.key === "Enter") void finish(true);
    else if (e.key === "Escape") {
      e.stopPropagation();
      void finish(false);
    }
  });
  input.addEventListener("blur", () => void finish(true));
  queueMicrotask(() => {
    input.focus();
    input.select();
  });
  return input;
}

function row(p: PageInfo): HTMLElement {
  const changed = timeOf(p.modified ?? p.created);
  const sub = [templateLabel(p), Number.isFinite(changed) ? t("pagesEdited", { a: ago(changed) }) : ""].filter(Boolean).join(" · ");
  const armed = confirmDelete === p.id;
  const del = h(
    `button.mini${armed ? ".armed" : ""}`,
    { type: "button", title: armed ? t("kConfirmDelete") : t("pagesDelete"), "aria-label": `${t("pagesDelete")}: ${p.title}`, html: ICON.trash },
    armed ? h("span", {}, t("kConfirmDelete")) : null,
  );
  del.addEventListener("click", async () => {
    window.clearTimeout(confirmTimer);
    if (confirmDelete !== p.id) {
      confirmDelete = p.id;
      confirmTimer = window.setTimeout(() => {
        confirmDelete = null;
        render();
      }, 3500);
      render();
      return;
    }
    confirmDelete = null;
    try {
      await pagesApi.remove(p.id);
      toast(t("pagesDeleted", { t: p.title }));
    } catch (e) {
      fail(e);
    }
    await load();
  });
  const btn = (key: Parameters<typeof t>[0], icon: string, fn: () => unknown) =>
    h("button.mini", { type: "button", title: t(key), "aria-label": `${t(key)}: ${p.title}`, html: icon, onclick: fn });
  return h(
    `div.item.page-row${armed ? ".armed" : ""}`,
    { "data-page": p.id },
    h("span.ico-box", { html: ICON.page }),
    h("div.item-body", {}, titleEl(p), h("div.item-sub", {}, sub)),
    h(
      "div.item-actions",
      {},
      btn("pagesRename", ICON.edit, () => {
        renaming = p.id;
        render();
      }),
      btn("pageWindow", ICON.window, () => pagesApi.openWindow(p.id).catch(fail)),
      btn("pageFolder", ICON.folder, () => pagesApi.reveal(p.id).catch(fail)),
      del,
    ),
    h("button.btn.small", { type: "button", onclick: () => pagesApi.open(p.id).catch(fail) }, t("pagesOpen")),
  );
}

export function render() {
  if (!listEl) return;
  subEl.textContent = t("pagesSub", { n: pages.length });
  if (!pages.length) {
    listEl.replaceChildren(h("div.empty", { html: t("pagesEmpty") }));
    return;
  }
  listEl.replaceChildren(...pages.map(row));
}

async function load() {
  pages = await pagesApi.list().catch(() => pages);
  render();
}

export function focus() {
  listEl.querySelector<HTMLElement>(".page-row .btn")?.focus();
}

export function init(section: HTMLElement) {
  subEl = h("div.sub");
  listEl = h("div.tool-list", { tabindex: "-1" });
  section.append(
    h("header.tool-head", {}, h("div.tool-title", {}, h("h1", {}, t("pagesTitle")), subEl)),
    h("div.tool-scroll", {}, listEl),
  );
  let timer: number | undefined;
  const later = () => {
    window.clearTimeout(timer);
    timer = window.setTimeout(() => {
      if (!renaming) void load();
    }, 300);
  };
  pagesApi.onChanged(later);
  pagesApi.onMeta(later);
  pagesApi.onDeleted(later);
  void load();
}
