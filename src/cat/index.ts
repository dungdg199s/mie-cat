// Cat skins: "mie" (hand-drawn, default), "classic" (original Lottie animation), or the id of a plugin
// skin installed in %APPDATA%\com.miecat.app\cats\<id>\ (see docs/cat-skins.md).
import { createDrawnCat, type CatHooks, type CatView } from "./cat";
import { createClassicCat } from "./classic";
import { createPluginCat, type SkinInfo } from "./plugin";

export type { CatAction, CatEventName, CatHooks, CatView, Mood } from "./cat";
export { CAT_EVENTS } from "./cat";
export type { SkinInfo } from "./plugin";

export const BUILT_IN_SKINS = ["mie", "classic"] as const;
export const isBuiltIn = (id: string) => (BUILT_IN_SKINS as readonly string[]).includes(id);
const VALID_ID = /^[a-z0-9_-]{1,40}$/;

/** Last skin used, so the window can draw immediately before settings arrive. */
export function cachedSkin(): string {
  const v = typeof localStorage !== "undefined" && typeof localStorage.getItem === "function" ? localStorage.getItem("mie.skin") : null;
  return v && VALID_ID.test(v) ? v : "mie";
}

const SKIN_CLASSES = ["skin-mie", "skin-classic", "skin-plugin"];

/**
 * Create a cat in `container`. For a plugin skin pass its `SkinInfo` (from `list_cat_skins`);
 * an unknown id falls back to the drawn cat.
 */
export function createCat(container: HTMLElement, skin: string, plugin?: SkinInfo, hooks: CatHooks = {}): CatView {
  container.classList.remove(...SKIN_CLASSES);
  container.style.width = "";
  container.style.height = "";
  if (skin === "classic") {
    container.classList.add("skin-classic");
    return createClassicCat(container);
  }
  if (skin !== "mie" && plugin && plugin.id === skin) {
    container.classList.add("skin-plugin");
    return createPluginCat(container, plugin, hooks);
  }
  container.classList.add("skin-mie");
  return createDrawnCat(container);
}
