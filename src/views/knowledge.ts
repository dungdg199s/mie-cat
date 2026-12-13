// Trang "Kiến thức": xem, sửa, xoá trí nhớ của Mie (knowledge\*.md và skills\<tên>\...).
import { chatApi, memoryApi, type MemoryList } from "../api";
import { t } from "../i18n";
import { h, toast } from "../ui";

let data: MemoryList = { dir: "", knowledge: [], skills: [] };
let listEl: HTMLElement;
let subEl: HTMLElement;
let editorEl: HTMLElement;
let ready = false;

/** File đang mở và nội dung đã lưu trên đĩa. */
let sel: string | null = null;
let saved = "";
/** Bản nháp chưa lưu theo từng file (đổi file không mất chữ). */
const drafts = new Map<string, string>();
/** Mie sửa file đang mở trong lúc người dùng có bản nháp. */
let changedOutside = false;
let confirmDelete: string | null = null;
let confirmTimer: number | undefined;

const skillOf = (path: string) => (path.startsWith("skills/") ? path.split("/")[1] : null);

function fileRow(path: string, title: string, sub?: string): HTMLElement {
  const row = h(
    `button.item.mem-row${path === sel ? ".active" : ""}`,
    { type: "button", onclick: () => select(path) },
    h("div.item-body", {}, h("div.item-title", {}, title), sub ? h("div.item-sub", {}, sub) : null),
    drafts.has(path) ? h("span.mem-dirty", { title: t("kUnsaved"), "aria-label": t("kUnsaved") }) : null,
  );
  if (path === sel) row.setAttribute("aria-current", "true");
  return row;
}

function renderList() {
  listEl.replaceChildren(h("div.mem-intro", {}, t("kIntro")), h("div.group", {}, t("kKnowledge")));
  if (!data.knowledge.length) listEl.append(h("div.mem-empty", {}, t("kNoKnowledge")));
  for (const f of data.knowledge) listEl.append(fileRow(f.path, f.name));
  listEl.append(h("div.group", {}, t("kSkills")));
  if (!data.skills.length) listEl.append(h("div.mem-empty", {}, t("kNoSkills")));
  for (const s of data.skills) {
    const main = s.files.find((f) => f.endsWith("/SKILL.md")) ?? s.files[0];
    if (!main) continue;
    listEl.append(fileRow(main, s.name, s.description));
    // File phụ của skill (script, mẫu) hiện khi skill đang mở.
    if (skillOf(sel ?? "") === s.dir) {
      for (const f of s.files) if (f !== main) listEl.append(h("div.mem-sub", {}, fileRow(f, f.split("/").slice(2).join("/"))));
    }
  }
  subEl.textContent = t("kSub", { k: data.knowledge.length, s: data.skills.length });
}

function renderEditor() {
  editorEl.replaceChildren();
  if (!sel) {
    editorEl.append(h("div.empty", {}, t("kPick")));
    return;
  }
  const path = sel;
  const dirty = () => drafts.has(path);
  const area = h("textarea.mem-text", { spellcheck: false, "aria-label": path });
  area.value = drafts.get(path) ?? saved;
  const mark = h("span.mem-unsaved", {}, t("kUnsaved"));
  mark.hidden = !dirty();
  const saveBtn = h("button.btn.primary", { type: "button" }, t("kSave"));
  saveBtn.disabled = !dirty();
  area.addEventListener("input", () => {
    if (area.value === saved) drafts.delete(path);
    else drafts.set(path, area.value);
    mark.hidden = saveBtn.disabled = !dirty();
    renderList();
  });
  const save = async () => {
    try {
      await memoryApi.write(path, area.value);
      saved = area.value;
      drafts.delete(path);
      changedOutside = false;
      toast(t("kSaved", { p: path }));
      await load();
    } catch (e) {
      toast(String(e));
    }
  };
  saveBtn.addEventListener("click", save);
  area.addEventListener("keydown", (e) => {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "s") {
      e.preventDefault();
      save();
    }
  });

  // Xoá: SKILL.md thì xoá cả skill; bấm hai lần để chắc chắn.
  const skill = skillOf(path);
  const target = skill && path.endsWith("/SKILL.md") ? `skills/${skill}` : path;
  const armed = confirmDelete === target;
  const delBtn = h(
    `button.btn${armed ? ".primary.danger" : ".danger"}`,
    { type: "button" },
    armed ? t("kConfirmDelete") : target === path ? t("kDeleteFile") : t("kDeleteSkill"),
  );
  delBtn.addEventListener("click", async () => {
    window.clearTimeout(confirmTimer);
    if (confirmDelete !== target) {
      confirmDelete = target;
      confirmTimer = window.setTimeout(() => {
        confirmDelete = null;
        renderEditor();
      }, 3500);
      renderEditor();
      return;
    }
    confirmDelete = null;
    try {
      await memoryApi.remove(target);
      for (const k of [...drafts.keys()]) if (k === target || k.startsWith(target + "/")) drafts.delete(k);
      sel = null;
      toast(t("kDeleted", { p: target }));
      await load();
    } catch (e) {
      toast(String(e));
    }
  });

  editorEl.append(h("div.mem-path", {}, h("span.mono", {}, path), mark));
  if (changedOutside) {
    editorEl.append(
      h(
        "div.mem-banner",
        {},
        t("kChangedOutside"),
        h(
          "button.btn.small",
          {
            type: "button",
            onclick: async () => {
              drafts.delete(path);
              changedOutside = false;
              await openFile(path);
            },
          },
          t("kReload"),
        ),
      ),
    );
  }
  editorEl.append(area, h("div.mem-actions", {}, delBtn, h("span.grow"), saveBtn));
}

async function openFile(path: string) {
  sel = path;
  changedOutside = false;
  try {
    saved = await memoryApi.read(path);
  } catch (e) {
    saved = "";
    toast(String(e));
  }
  renderList();
  renderEditor();
}

function select(path: string) {
  if (path === sel) return;
  confirmDelete = null;
  void openFile(path);
}

async function load() {
  data = await memoryApi.list();
  const all = [...data.knowledge.map((f) => f.path), ...data.skills.flatMap((s) => s.files)];
  if (sel && !all.includes(sel)) sel = null;
  for (const k of [...drafts.keys()]) if (!all.includes(k)) drafts.delete(k);
  renderList();
  renderEditor();
}

/** Mie (hoặc người dùng) vừa ghi trí nhớ: nạp lại danh sách và file đang mở. */
async function onChanged() {
  if (!ready) return;
  await load();
  if (!sel) return;
  const disk = await memoryApi.read(sel).catch(() => saved);
  if (disk === saved) return;
  if (drafts.has(sel)) {
    changedOutside = true;
    renderEditor();
  } else {
    saved = disk;
    renderEditor();
  }
}

export function render() {
  if (!listEl) return;
  void load();
}

export function focus() {
  listEl.querySelector<HTMLElement>(".mem-row")?.focus();
}

/** Mở thẳng một skill (từ chip "Đã thêm skill" trong chat). */
export function openSkill(dir: string) {
  void openFile(`skills/${dir}/SKILL.md`);
}

export function init(section: HTMLElement) {
  subEl = h("div.sub");
  listEl = h("div.mem-list");
  editorEl = h("div.mem-editor");
  section.append(
    h(
      "header.tool-head",
      {},
      h("div.tool-title", {}, h("h1", {}, t("kTitle")), subEl),
      h("button.btn", { type: "button", onclick: () => chatApi.openDir() }, t("kOpenFolder")),
    ),
    h("div.mem-body", {}, listEl, editorEl),
  );
  ready = true;
  memoryApi.onChanged(() => void onChanged());
  void load();
}
