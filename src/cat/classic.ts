// The original Lottie cat ("Loader cat" by Diane Picchiottino, see CREDITS.md), wrapped in the
// same CatView interface as the drawn cat. It has a single animation, so moods only change its speed.
import lottie from "lottie-web/build/player/lottie_light";
import blackCat from "../assets/cats/black-cat.json";
import type { CatView, Mood } from "./cat";

const SPEED: Record<Mood, number> = { idle: 1, happy: 2, alert: 2.5, sleep: 0.35 };

export function createClassicCat(container: HTMLElement): CatView {
  const anim = lottie.loadAnimation({
    container,
    renderer: "svg",
    loop: true,
    autoplay: true,
    animationData: blackCat,
  });
  let mood: Mood = "idle";
  let rest: Mood = "idle";
  let timer: number | undefined;

  const apply = () => {
    anim.setSpeed(SPEED[mood]);
    container.classList.toggle("alert", mood === "alert");
  };

  return {
    setMood(next) {
      window.clearTimeout(timer);
      if (next !== "happy") rest = next;
      mood = next;
      apply();
    },
    getMood: () => mood,
    pet() {
      if (mood === "alert") return;
      window.clearTimeout(timer);
      if (mood !== "happy") rest = mood === "sleep" ? "idle" : mood;
      mood = "happy";
      apply();
      timer = window.setTimeout(() => {
        mood = rest;
        apply();
      }, 1500);
    },
    lookAt() {},
    hitBox() {
      // Bounding box of the shapes actually drawn (the Lottie canvas is mostly transparent).
      let l = Infinity, t = Infinity, r = -Infinity, b = -Infinity;
      for (const p of container.querySelectorAll("svg path")) {
        if (p.closest("defs")) continue;
        const box = p.getBoundingClientRect();
        if (box.width === 0 && box.height === 0) continue;
        l = Math.min(l, box.left);
        t = Math.min(t, box.top);
        r = Math.max(r, box.right);
        b = Math.max(b, box.bottom);
      }
      return l === Infinity ? null : new DOMRect(l, t, r - l, b - t);
    },
    actions: () => [],
    doAction() {},
    emit(name) {
      // A single animation: only speed up while being dragged.
      if (name === "dragStart") anim.setSpeed(3);
      else if (name === "dragEnd") apply();
    },
    destroy() {
      window.clearTimeout(timer);
      anim.destroy();
      container.replaceChildren();
    },
  };
}
