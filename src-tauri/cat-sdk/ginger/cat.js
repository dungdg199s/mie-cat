// Ginger — an example Mie Cat skin. Copy this folder, rename it, and change anything you like.
// Docs: README.md in the skins folder (or docs/cat-skins.md in the repository).
import { MieCat } from "/__sdk.js";

const SVG = `
<svg viewBox="0 0 200 170" width="100%" height="100%">
  <ellipse class="shadow" cx="100" cy="163" rx="46" ry="6"/>
  <g class="body" data-hit>
    <g class="tail"><path d="M130 154 C158 156 172 136 164 116 C160 104 168 96 176 100"/>
      <path class="stripe-tail" d="M150 152 l6 -8 M162 136 l8 -3 M165 118 l8 2"/></g>
    <g class="torso">
      <path class="fur" d="M68 161 C58 126 70 100 100 96 C130 100 142 126 132 161 Z"/>
      <path class="stripes" d="M74 128 q8 2 12 -4 M72 142 q8 2 12 -3 M126 128 q-8 2 -12 -4 M128 142 q-8 2 -12 -3"/>
      <path class="cream" d="M86 161 C83 134 91 114 100 110 C109 114 117 134 114 161 Z"/>
      <ellipse class="cream paw paw-l" cx="86" cy="160" rx="10.5" ry="6"/>
      <ellipse class="cream paw paw-r" cx="114" cy="160" rx="10.5" ry="6"/>
      <path class="scarf" d="M76 101 Q100 114 124 101 L122 109 Q100 121 78 109 Z"/>
      <path class="scarf" d="M108 110 l10 18 l-8 2 l-6 -18 Z"/>
    </g>
    <g class="head">
      <g class="ear ear-l"><path class="fur" d="M66 68 L68 30 L93 52 Z"/><path class="ear-in" d="M71.5 61 L72.5 40 L87 52 Z"/></g>
      <g class="ear ear-r"><path class="fur" d="M134 68 L132 30 L107 52 Z"/><path class="ear-in" d="M128.5 61 L127.5 40 L113 52 Z"/></g>
      <ellipse class="fur" cx="100" cy="73" rx="38" ry="31"/>
      <path class="stripes" d="M100 44 v10 M90 46 l2 9 M110 46 l-2 9 M64 74 h10 M136 74 h-10"/>
      <ellipse class="cream" cx="100" cy="88" rx="16" ry="11"/>
      <g class="eyes">
        <g class="eye"><ellipse class="iris" cx="85" cy="71" rx="8" ry="9"/></g>
        <g class="eye"><ellipse class="iris" cx="115" cy="71" rx="8" ry="9"/></g>
        <g class="pupils">
          <g class="eye"><ellipse class="pupil" cx="85" cy="71" rx="3" ry="6.5"/><circle class="shine" cx="87.6" cy="67.2" r="2"/></g>
          <g class="eye"><ellipse class="pupil" cx="115" cy="71" rx="3" ry="6.5"/><circle class="shine" cx="117.6" cy="67.2" r="2"/></g>
        </g>
      </g>
      <g class="lids happy"><path d="M77 73 Q85 64 93 73"/><path d="M107 73 Q115 64 123 73"/></g>
      <g class="lids sleepy"><path d="M77 71 Q85 77 93 71"/><path d="M107 71 Q115 77 123 71"/></g>
      <path class="nose" d="M96.5 83 L103.5 83 L100 87 Z"/>
      <path class="mouth" d="M100 87 Q97.5 92 93.5 90 M100 87 Q102.5 92 106.5 90"/>
      <path class="whiskers" d="M84 88 L60 84 M84 91 L61 95 M116 88 L140 84 M116 91 L139 95"/>
    </g>
  </g>
  <g class="bang"><circle cx="150" cy="32" r="11"/><text x="150" y="38">!</text></g>
  <g class="think"><circle cx="134" cy="48" r="2.6"/><circle cx="143" cy="39" r="3.4"/><circle cx="154" cy="28" r="4.4"/></g>
  <g class="zzz"><text x="132" y="44">z</text><text x="142" y="32">z</text><text x="154" y="20">Z</text></g>
</svg>`;

const CSS = `
svg { overflow: visible; display: block; }
svg * { transform-box: view-box; }
.fur { fill: #e8954a; }
.cream { fill: #fdf3e3; }
.stripes, .stripe-tail { fill: none; stroke: #c4682a; stroke-width: 3.2; stroke-linecap: round; }
.tail path:first-child { fill: none; stroke: #e8954a; stroke-width: 12; stroke-linecap: round; }
.ear-in { fill: #f3b4a6; }
.iris { fill: #8fd16a; }
.pupil { fill: #1d2a1a; transition: rx .2s, ry .2s; }
.shine { fill: #fff; }
.nose { fill: #e5838f; }
.mouth { fill: none; stroke: #7a4320; stroke-width: 1.6; stroke-linecap: round; }
.whiskers { fill: none; stroke: #fff3e0; stroke-width: 1.1; stroke-linecap: round; }
.scarf { fill: #4f8fd6; }
.shadow { fill: rgba(0,0,0,.2); }
.lids path { fill: none; stroke: #3a2414; stroke-width: 2.6; stroke-linecap: round; }
.lids, .bang, .zzz { display: none; }
.bang circle { fill: #4f8fd6; }
.bang text { fill: #fff; font: 800 17px "Segoe UI", sans-serif; text-anchor: middle; }
.zzz text { fill: #8c9ad6; font: 700 15px "Segoe UI", sans-serif; animation: z 3s ease-in-out infinite; opacity: 0; }
.zzz text:nth-child(2) { animation-delay: 1s; } .zzz text:nth-child(3) { animation-delay: 2s; }

.torso { transform-origin: 100px 160px; animation: breathe 3.2s ease-in-out infinite; }
.head { transform-origin: 100px 104px; transition: transform .5s; }
.tail { transform-origin: 130px 154px; animation: sway 2.8s ease-in-out infinite alternate; }
.ear-l { transform-origin: 78px 64px; transition: transform .2s; }
.ear-r { transform-origin: 122px 64px; transition: transform .2s; }
.body { transform-origin: 100px 162px; }
.eye { transform-box: fill-box; transform-origin: center; transition: transform .07s; }
.pupils { transition: transform .25s ease-out; }
.paw-r { transform-origin: 114px 160px; }
.blink .eye { transform: scaleY(.08); }

.happy-mood .eyes, .sleep-mood .eyes { display: none; }
.happy-mood .lids.happy, .sleep-mood .lids.sleepy, .sleep-mood .zzz, .alert-mood .bang { display: inline; }
.happy-mood .tail { animation-duration: .4s; }
.happy-mood .body { animation: hop .5s ease-out 2; }
.alert-mood .body { animation: hop .6s ease-in-out infinite; }
.alert-mood .ear-l, .alert-mood .ear-r { transform: scaleY(1.15); }
.alert-mood .pupil { rx: 4.2; ry: 5.2; }
.alert-mood .tail { animation-duration: .3s; }
.sleep-mood .head { transform: translateY(8px) rotate(6deg); }
.sleep-mood .tail { animation: none; transform: rotate(36deg); }
.sleep-mood .torso { animation-duration: 5s; }

/* Events */
.dragging .ear-l { transform: rotate(-18deg); } .dragging .ear-r { transform: rotate(18deg); }
.dragging .pupil { rx: 4.4; ry: 4.8; }
.dragging .tail { animation-duration: .3s; }
.hover.idle-mood .head { transform: rotate(5deg); }
.night .pupil { rx: 4; ry: 7; }
.alert-mood .pupil { rx: 4.2; ry: 5.2; }
.think { display: none; } .thinking .think { display: inline; }
.think circle { fill: #fff; stroke: #e0c9ae; animation: blinkdot 1.2s ease-in-out infinite; }
.think circle:nth-child(2) { animation-delay: .2s; } .think circle:nth-child(3) { animation-delay: .4s; }
.nod .head { animation: nod .8s ease-in-out; }
.sad .ear-l { transform: rotate(-24deg); } .sad .ear-r { transform: rotate(24deg); }
@keyframes blinkdot { 50% { opacity: .3; } }
@keyframes nod { 40% { transform: translateY(4px) rotate(-3deg); } }

/* Custom actions */
.act-stretch .body { animation: stretch 1.4s ease-in-out; }
.act-chase .body { animation: chase 1.8s ease-in-out; }
.act-chase .tail { animation-duration: .25s; }
.act-wave .paw-r { animation: wave .5s ease-in-out 3; }

@keyframes breathe { 50% { transform: scaleY(1.03); } }
@keyframes sway { from { transform: rotate(-12deg); } to { transform: rotate(10deg); } }
@keyframes hop { 35% { transform: translateY(-10px); } 65% { transform: translateY(0) scaleY(.95); } }
@keyframes stretch { 30%, 60% { transform: scale(1.14, .82); } }
@keyframes chase { 20% { transform: translateX(-14px) rotate(-8deg); } 50% { transform: translateX(14px) rotate(8deg); }
  80% { transform: translateX(-8px) rotate(-4deg); } }
@keyframes wave { 50% { transform: translate(6px, -34px) rotate(-30deg); } }
@keyframes z { 0% { transform: translate(0, 6px); opacity: 0; } 30% { opacity: 1; } 100% { transform: translate(10px, -14px); opacity: 0; } }
`;

export default class Ginger extends MieCat {
  // id → label (one string, or one per language). Each id is a method below.
  static actions = {
    stretch: { en: "Stretch", vi: "Duỗi người", zh: "伸懒腰", ja: "のびをする" },
    chaseTail: { en: "Chase tail", vi: "Đuổi đuôi", zh: "追尾巴", ja: "しっぽを追う" },
    wave: { en: "Wave", vi: "Vẫy tay", zh: "挥手", ja: "手をふる" },
  };

  mount() {
    this.root.innerHTML = `<style>${CSS}</style>${SVG}`;
    this.svg = this.root.querySelector("svg");
    this.pupils = this.root.querySelector(".pupils");
    this.onMood("idle");
    // Blink every few seconds.
    const blink = () => {
      if (this.mood === "idle" || this.mood === "alert") {
        this.svg.classList.add("blink");
        setTimeout(() => this.svg.classList.remove("blink"), 130);
      }
      setTimeout(blink, 2500 + Math.random() * 4000);
    };
    setTimeout(blink, 2000);
  }

  onMood(mood) {
    this.svg.classList.remove("idle-mood", "happy-mood", "alert-mood", "sleep-mood");
    this.svg.classList.add(`${mood}-mood`);
    if (mood !== "idle") this.pupils.style.transform = "";
  }

  onPet() {
    super.onPet();
    if (Math.random() < 0.3) this.say(this.text({ en: "Prrrr~", vi: "Grừ grừ~", zh: "呼噜~", ja: "ゴロゴロ~" }), 1500);
  }

  onLook(x, y) {
    if (this.mood !== "idle" || x === null) {
      this.pupils.style.transform = "";
      return;
    }
    const pt = new DOMPoint(100, 71).matrixTransform(this.svg.getScreenCTM());
    const clamp = (v) => Math.max(-1, Math.min(1, v));
    this.pupils.style.transform = `translate(${clamp((x - pt.x) / 120) * 2.8}px, ${clamp((y - pt.y) / 120) * 2.3}px)`;
  }

  // ---------- Events ----------
  onDragStart() {
    this.svg.classList.add("dragging");
    this.say(this.text({ en: "Wheee!", vi: "Ớ ớ!", zh: "哇!", ja: "わー!" }), 1200);
  }

  onDragEnd() {
    this.svg.classList.remove("dragging");
  }

  onHover(over) {
    this.svg.classList.toggle("hover", over);
  }

  onChat(state) {
    this.svg.classList.toggle("thinking", state === "thinking" || state === "tool");
    if (state === "done") this.flash("happy", 1200);
    if (state === "error") this.play("sad", 2500);
  }

  onTaskAdded() {
    this.play("nod", 800);
  }

  onBreak() {
    this.stretch();
  }

  onTime(period) {
    this.svg.classList.toggle("night", period === "night");
    if (period === "morning") this.say(this.text({ en: "Good morning! ☀️", vi: "Chào buổi sáng! ☀️", zh: "早上好!☀️", ja: "おはよう!☀️" }));
  }

  // ---------- Custom actions ----------
  play(cls, ms) {
    this.svg.classList.add(cls);
    setTimeout(() => this.svg.classList.remove(cls), ms);
  }

  stretch() {
    this.play("act-stretch", 1400);
    this.say(this.text({ en: "Mmmh~ 😌", vi: "Ưm~ 😌", zh: "嗯~ 😌", ja: "んー~ 😌" }), 1600);
  }

  chaseTail() {
    this.play("act-chase", 1800);
    this.sound("mew");
  }

  wave() {
    this.play("act-wave", 1500);
    this.say(this.text({ en: "Hi there! 👋", vi: "Chào bạn! 👋", zh: "你好! 👋", ja: "やあ! 👋" }), 2000);
  }
}
