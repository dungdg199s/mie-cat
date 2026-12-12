// Mie — the hand-drawn cat (original artwork for this project, see CREDITS.md).
// Plain SVG shapes animated with CSS (cat.css); this module only switches classes.
import "./cat.css";

export type Mood = "idle" | "happy" | "alert" | "sleep";

/**
 * Events the host sends to a cat (on top of moods):
 * - dragStart / dragEnd — the user drags the cat around
 * - hover {over}        — the mouse enters / leaves the cat
 * - doubleClick         — double click on the cat
 * - chat {state, tool?} — Claude: "thinking" | "talking" | "tool" | "done" | "error" | "stopped"
 * - taskAdded {text} / taskDone {text}
 * - reminder {kind, text} — kind: "task" | "event" | "schedule" (the mood also becomes "alert")
 * - break {minutes}     — stretch-break reminder
 * - time {period}       — "morning" | "noon" | "afternoon" | "evening" | "night" (at start and on change)
 * - launcher {open}     — the launcher window opened / closed
 */
export type CatEventName =
  | "dragStart"
  | "dragEnd"
  | "hover"
  | "doubleClick"
  | "chat"
  | "taskAdded"
  | "taskDone"
  | "reminder"
  | "break"
  | "time"
  | "launcher";

export const CAT_EVENTS: CatEventName[] = [
  "dragStart", "dragEnd", "hover", "doubleClick", "chat", "taskAdded", "taskDone", "reminder", "break", "time", "launcher",
];

/** A custom action a skin offers (e.g. "Stretch"). */
export interface CatAction {
  id: string;
  label: string;
}

/** Callbacks a skin may use (plugin skins ask the host to speak or play a sound). */
export interface CatHooks {
  lang?: string;
  say?: (text: string, ms: number) => void;
  sound?: (name: string) => void;
  onReady?: (actions: CatAction[]) => void;
  /** `fatal`: the skin could not start, the host should fall back to a built-in cat. */
  onError?: (message: string, fatal: boolean) => void;
}

/** What main.ts needs from a cat, whichever skin draws it. */
export interface CatView {
  /** Change mood; "happy" falls back to the previous mood after a moment. */
  setMood(mood: Mood): void;
  getMood(): Mood;
  /** Short happy reaction (petting). */
  pet(): void;
  /** Look towards a point given in the window's CSS pixels; null = look ahead. */
  lookAt(x: number | null, y?: number): void;
  /** Box (window CSS pixels) of the clickable cat body, for click-through. */
  hitBox(): DOMRect | null;
  /** Custom actions this skin offers (built-in cats have none). */
  actions(): CatAction[];
  doAction(id: string): void;
  /** Something happened (see CatEventName). */
  emit(name: CatEventName, data?: Record<string, unknown>): void;
  /** Remove the cat (stop timers / listeners). */
  destroy(): void;
}

const SVG = `
<svg class="mie-cat" viewBox="0 0 200 170" role="img" aria-label="Mie">
  <ellipse class="shadow" cx="100" cy="163" rx="46" ry="6"/>
  <g class="body">
    <g class="hit">
      <g class="tail"><path d="M128 154 C154 158 170 142 166 120 C163 106 170 96 178 99"/></g>
      <g class="torso">
        <path class="fur" d="M68 161 C60 128 70 102 100 98 C130 102 140 128 132 161 Z"/>
        <path class="cream" d="M88 161 C85 136 92 116 100 112 C108 116 115 136 112 161 Z"/>
        <ellipse class="cream" cx="87" cy="160" rx="10.5" ry="6"/>
        <ellipse class="cream" cx="113" cy="160" rx="10.5" ry="6"/>
        <path class="collar" d="M79 103 Q100 113 121 103"/>
        <circle class="bell" cx="100" cy="110" r="4"/>
      </g>
      <g class="head">
        <g class="ear ear-l"><path class="fur" d="M68 66 L71 29 L94 52 Z"/><path class="ear-in" d="M73.5 59 L75.5 39 L88 52 Z"/></g>
        <g class="ear ear-r"><path class="fur" d="M132 66 L129 29 L106 52 Z"/><path class="ear-in" d="M126.5 59 L124.5 39 L112 52 Z"/></g>
        <ellipse class="fur" cx="100" cy="72" rx="36" ry="30"/>
        <ellipse class="cream" cx="100" cy="86" rx="15" ry="10"/>
        <g class="eyes-open">
          <g class="eye"><ellipse class="iris" cx="86" cy="70" rx="7.5" ry="8.5"/></g>
          <g class="eye"><ellipse class="iris" cx="114" cy="70" rx="7.5" ry="8.5"/></g>
          <g class="pupils">
            <g class="eye"><ellipse class="pupil" cx="86" cy="70" rx="2.8" ry="6.2"/><circle class="shine" cx="88.4" cy="66.4" r="1.8"/></g>
            <g class="eye"><ellipse class="pupil" cx="114" cy="70" rx="2.8" ry="6.2"/><circle class="shine" cx="116.4" cy="66.4" r="1.8"/></g>
          </g>
        </g>
        <g class="lids lids-happy"><path d="M79 72 Q86 63 93 72"/><path d="M107 72 Q114 63 121 72"/></g>
        <g class="lids lids-sleep"><path d="M79 70 Q86 76 93 70"/><path d="M107 70 Q114 76 121 70"/></g>
        <ellipse class="blush" cx="75" cy="83" rx="5.5" ry="3.2"/>
        <ellipse class="blush" cx="125" cy="83" rx="5.5" ry="3.2"/>
        <path class="nose" d="M96.5 81 L103.5 81 L100 85 Z"/>
        <path class="mouth" d="M100 85 Q97.5 90 93.5 88 M100 85 Q102.5 90 106.5 88"/>
        <ellipse class="mouth-open" cx="100" cy="89.5" rx="3.2" ry="2.4"/>
        <g class="whiskers"><path d="M85 86 L63 82 M85 89 L64 92 M115 86 L137 82 M115 89 L136 92"/></g>
      </g>
    </g>
  </g>
  <g class="fx">
    <g class="hearts">
      <g transform="translate(138 52)"><path class="heart h1" d="M0 3C0 0 4-1 5 2 6-1 10 0 10 3 10 6 5 9 5 9S0 6 0 3Z"/></g>
      <g transform="translate(150 66)"><path class="heart h2" d="M0 3C0 0 4-1 5 2 6-1 10 0 10 3 10 6 5 9 5 9S0 6 0 3Z"/></g>
      <g transform="translate(52 58)"><path class="heart h3" d="M0 3C0 0 4-1 5 2 6-1 10 0 10 3 10 6 5 9 5 9S0 6 0 3Z"/></g>
    </g>
    <g class="bang"><circle cx="150" cy="34" r="11"/><text x="150" y="40">!</text></g>
    <g class="think"><circle cx="133" cy="48" r="2.6"/><circle cx="142" cy="39" r="3.4"/><circle cx="153" cy="28" r="4.4"/></g>
    <g class="spark"><path d="M150 18 l2.4 7 7 2.4 -7 2.4 -2.4 7 -2.4 -7 -7 -2.4 7 -2.4z"/></g>
    <g class="zzz"><text class="z1" x="130" y="44">z</text><text class="z2" x="140" y="32">z</text><text class="z3" x="152" y="20">Z</text></g>
  </g>
</svg>`;

/** Random integer milliseconds in [min, max). */
const rand = (min: number, max: number) => min + Math.random() * (max - min);

export function createDrawnCat(container: HTMLElement): CatView {
  container.innerHTML = SVG;
  const svg = container.querySelector<SVGSVGElement>("svg")!;
  const pupils = svg.querySelector<SVGGElement>(".pupils")!;
  const hit = svg.querySelector<SVGGElement>(".hit")!;
  let mood: Mood = "idle";
  let restMood: Mood = "idle";
  let happyTimer: number | undefined;
  let alive = true;

  const apply = () => {
    svg.classList.remove("mood-idle", "mood-happy", "mood-alert", "mood-sleep");
    svg.classList.add(`mood-${mood}`);
    if (mood !== "idle") pupils.style.transform = "";
  };
  apply();

  const pulse = (cls: string, ms: number) => {
    svg.classList.add(cls);
    window.setTimeout(() => svg.classList.remove(cls), ms);
  };

  // Blink every few seconds (sometimes twice); twitch an ear now and then.
  const blinkLoop = () => {
    if (mood === "idle" || mood === "alert") {
      pulse("blink", 130);
      if (Math.random() < 0.25) window.setTimeout(() => pulse("blink", 120), 260);
    }
    if (alive) window.setTimeout(blinkLoop, rand(2500, 6500));
  };
  const twitchLoop = () => {
    if (mood === "idle") pulse(Math.random() < 0.5 ? "twitch-l" : "twitch-r", 380);
    if (alive) window.setTimeout(twitchLoop, rand(7000, 16000));
  };
  window.setTimeout(blinkLoop, rand(1500, 3000));
  window.setTimeout(twitchLoop, rand(5000, 9000));

  const view: CatView = {
    setMood(next) {
      window.clearTimeout(happyTimer);
      if (next !== "happy") restMood = next;
      mood = next;
      apply();
    },
    getMood: () => mood,
    pet() {
      if (mood === "alert") return;
      window.clearTimeout(happyTimer);
      if (mood !== "happy") restMood = mood === "sleep" ? "idle" : mood;
      mood = "happy";
      apply();
      happyTimer = window.setTimeout(() => {
        mood = restMood;
        apply();
      }, 1600);
    },
    lookAt(x, y) {
      if (mood !== "idle" || x === null || y === undefined) {
        pupils.style.transform = "";
        return;
      }
      // Eye centre (viewBox 100,70) in window pixels.
      const ctm = svg.getScreenCTM();
      if (!ctm) return;
      const pt = new DOMPoint(100, 70).matrixTransform(ctm);
      const clamp = (v: number) => Math.max(-1, Math.min(1, v));
      const dx = clamp((x - pt.x) / 120) * 2.6;
      const dy = clamp((y - pt.y) / 120) * 2.2;
      pupils.style.transform = `translate(${dx.toFixed(2)}px, ${dy.toFixed(2)}px)`;
    },
    hitBox() {
      const r = hit.getBoundingClientRect();
      return r.width && r.height ? r : null;
    },
    actions: () => [],
    doAction() {},
    emit(name, data = {}) {
      switch (name) {
        case "dragStart":
          svg.classList.add("dragging");
          break;
        case "dragEnd":
          svg.classList.remove("dragging");
          pulse("landed", 450);
          break;
        case "hover":
          svg.classList.toggle("hover", !!data.over);
          break;
        case "doubleClick":
          pulse("jump", 750);
          break;
        case "chat": {
          svg.classList.remove("chat-thinking", "chat-talking", "chat-tool");
          const state = String(data.state ?? "");
          if (state === "thinking" || state === "talking" || state === "tool") svg.classList.add(`chat-${state}`);
          else if (state === "done") view.pet();
          else if (state === "error") pulse("sad", 2500);
          break;
        }
        case "taskAdded":
          pulse("nod", 900);
          break;
        case "taskDone":
          view.pet();
          break;
        case "break":
          pulse("stretch", 1600);
          break;
        case "time":
          svg.dataset.period = String(data.period ?? "");
          break;
        case "launcher":
          if (data.open) pulse("attentive", 1500);
          break;
      }
    },
    destroy() {
      alive = false;
      window.clearTimeout(happyTimer);
      container.replaceChildren();
    },
  };
  return view;
}
