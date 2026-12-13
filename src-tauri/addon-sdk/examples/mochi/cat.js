// Mochi — an anime-style chibi cat skin for Mie Cat.
// Change the colours in THEME, the size in manifest.json (width / height), or copy this folder to make
// your own (a cat girl, another animal…). Docs: README.md in the skins folder (docs/cat-skins.md in the repo).
import { MieCat } from "/__sdk.js";

/** Colours — edit freely. */
const THEME = {
  fur: "#fff6ee", // body
  belly: "#ffffff",
  line: "#5b4150", // line art
  inner: "#ffa9c0", // inside the ears, nose
  irisTop: "#3e2a7a",
  irisBottom: "#b58cff",
  ribbon: "#ff7aa8", // bow and collar
  blush: "#ff9fb8",
  bell: "#ffd36b",
};

/**
 * Sounds — files in ./sounds (or one of Mie's: "mew", "meow", "done", "reminder", "event").
 * Swap in your own .wav / .mp3 / .ogg, or set an entry to null to keep that moment silent.
 * They follow Mie's sound setting and volume.
 */
const SOUNDS = {
  pet: "sounds/pop.wav",
  purr: "sounds/purr.wav", // petted a few times in a row
  shy: "sounds/boing.wav",
  drag: "sounds/whoosh.wav",
  drop: "sounds/pop.wav",
  yay: "sounds/sparkle.wav", // task done
  wink: "sounds/sparkle.wav",
  wave: "sounds/pop.wav",
  nya: "mew",
  spin: "sounds/whoosh.wav",
  dizzy: "sounds/boing.wav",
};

// Eye shapes for one eye centred on (cx, 98). `dir` is -1 for the left eye, 1 for the right one.
const eye = (side, cx, dir) => `
  <g class="eye eye-${side}">
    <g class="eye-open" style="transform-origin:${cx}px 98px">
      <ellipse class="sclera" cx="${cx}" cy="98" rx="12.5" ry="15"/>
      <g clip-path="url(#mochi-clip-${side})">
        <g class="look">
          <ellipse class="iris" cx="${cx}" cy="100" rx="10.5" ry="13.5"/>
          <ellipse class="pupil" cx="${cx}" cy="101" rx="4.8" ry="7"/>
          <circle class="hl hl1" cx="${cx + 4}" cy="93" r="5"/>
          <circle class="hl hl2" cx="${cx - 4}" cy="106" r="2"/>
        </g>
      </g>
      <path class="lash" d="M${cx - 12.5 * dir} 95 A12.5 15 0 0 ${dir > 0 ? 1 : 0} ${cx + 12.5 * dir} 97"/>
      <path class="lash" d="M${cx + 12 * dir} 92 l${5 * dir} -3.5 M${cx + 12.5 * dir} 97 l${5 * dir} 0.5"/>
      <path class="lash thin" d="M${cx - 9 * dir} 112 Q${cx} 115.5 ${cx + 9 * dir} 111"/>
      <path class="lid" d="M${cx - 15} 82 L${cx + 15} 82 L${cx + 15} 97 Q${cx} 91 ${cx - 15} 97 Z"/>
    </g>
    <path class="eye-alt eye-happy" d="M${cx - 11} 101 Q${cx} 87 ${cx + 11} 101"/>
    <path class="eye-alt eye-closed" d="M${cx - 11} 97 Q${cx} 106 ${cx + 11} 97"/>
    <path class="eye-alt eye-xx" d="M${cx - 9 * dir} 90 L${cx + 8 * dir} 98 L${cx - 9 * dir} 106"/>
    <path class="eye-alt eye-star" d="M${cx} 85 L${cx + 3.5} 94.5 L${cx + 13} 98 L${cx + 3.5} 101.5 L${cx} 111 L${cx - 3.5} 101.5 L${cx - 13} 98 L${cx - 3.5} 94.5 Z"/>
    <g class="eye-alt eye-tear">
      <path d="M${cx - 11} 99 Q${cx} 92 ${cx + 11} 99"/>
      <path class="tear" d="M${cx + 4 * dir} 103 q-3 6 0 8 q3 -2 0 -8 Z"/>
    </g>
  </g>`;

const SVG = `
<svg viewBox="0 0 200 200" width="100%" height="100%" aria-hidden="true">
  <defs>
    <linearGradient id="mochi-iris" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="var(--iris-top)"/><stop offset="1" stop-color="var(--iris-bottom)"/>
    </linearGradient>
    <clipPath id="mochi-clip-l"><ellipse cx="78" cy="98" rx="12.5" ry="15"/></clipPath>
    <clipPath id="mochi-clip-r"><ellipse cx="122" cy="98" rx="12.5" ry="15"/></clipPath>
  </defs>
  <ellipse class="shadow" cx="100" cy="195" rx="50" ry="6"/>
  <g class="body" data-hit>
    <g class="tail">
      <path class="tail-line" d="M128 186 C160 190 176 166 168 140 C164 126 172 116 180 120"/>
      <path class="tail-fur" d="M128 186 C160 190 176 166 168 140 C164 126 172 116 180 120"/>
    </g>
    <g class="torso">
      <path class="fur" d="M68 194 C62 168 72 146 100 142 C128 146 138 168 132 194 Z"/>
      <path class="belly" d="M86 194 C84 176 90 160 100 158 C110 160 116 176 114 194 Z"/>
      <path class="collar" d="M70 140 Q100 152 130 140 L128 148 Q100 160 72 148 Z"/>
      <g class="bell"><circle cx="100" cy="156" r="6"/><path d="M96 157 h8 M100 157 v3"/></g>
    </g>
    <g class="head-turn">
      <g class="head">
        <g class="ear ear-l">
          <path class="fur" d="M54 76 C49 54 51 36 58 24 C70 30 84 42 93 53 Z"/>
          <path class="ear-in" d="M60 67 C58 53 59 41 62 34 C70 40 78 47 84 54 Z"/>
        </g>
        <g class="ear ear-r">
          <path class="fur" d="M146 76 C151 54 149 36 142 24 C130 30 116 42 107 53 Z"/>
          <path class="ear-in" d="M140 67 C142 53 141 41 138 34 C130 40 122 47 116 54 Z"/>
          <g class="bow">
            <path d="M140 44 C130 31 121 46 136 50 Z"/><path d="M140 44 C152 29 161 46 144 50 Z"/>
            <path d="M138 49 l-5 10 l6 -2 Z"/><path d="M142 49 l5 10 l-6 -2 Z"/>
            <circle cx="140" cy="46.5" r="4"/>
          </g>
        </g>
        <path class="fur" d="M100 46 C134 46 156 68 154 98 C153 112 148 122 140 128 L148 132 C136 140 118 144 100 144 C82 144 64 140 52 132 L60 128 C52 122 47 112 46 98 C44 68 66 46 100 46 Z"/>
        <path class="tuft" d="M92 47 Q96 56 100 47 Q104 56 108 47"/>
        <g class="blush">
          <ellipse cx="61" cy="117" rx="9" ry="5"/><ellipse cx="139" cy="117" rx="9" ry="5"/>
          <path d="M56 116 l3 -4 M61 116 l3 -4 M66 116 l3 -4 M134 116 l3 -4 M139 116 l3 -4 M144 116 l3 -4"/>
        </g>
        ${eye("l", 78, -1)}
        ${eye("r", 122, 1)}
        <path class="nose" d="M97.4 111.5 h5.2 l-2.6 3 Z"/>
        <path class="mouth mouth-w" d="M92 116.5 Q96 121.5 100 116.5 Q104 121.5 108 116.5"/>
        <g class="mouth mouth-open"><path d="M93.5 117 Q100 129 106.5 117 Z"/><ellipse class="tongue" cx="100" cy="122.5" rx="3" ry="2"/></g>
        <ellipse class="mouth mouth-o" cx="100" cy="120" rx="3" ry="3.6"/>
        <ellipse class="mouth mouth-yawn" cx="100" cy="122" rx="6" ry="7.5"/>
        <path class="whiskers" d="M57 108 l-14 -3 M57 113 l-15 1 M143 108 l14 -3 M143 113 l15 1"/>
      </g>
    </g>
    <g class="paw paw-l"><ellipse cx="84" cy="191" rx="12" ry="7.5"/><path d="M80 188 v4 M88 188 v4"/></g>
    <g class="paw paw-r"><ellipse cx="116" cy="191" rx="12" ry="7.5"/><path d="M112 188 v4 M120 188 v4"/></g>
  </g>
  <g class="fx hearts">
    <path d="M150 52 c-4 -6 -12 -1 -7 5 l7 6 l7 -6 c5 -6 -3 -11 -7 -5 Z"/>
    <path d="M166 74 c-3 -4.5 -9 -1 -5.2 3.8 l5.2 4.4 l5.2 -4.4 c3.8 -4.8 -2.2 -8.3 -5.2 -3.8 Z"/>
    <path d="M42 66 c-3 -4.5 -9 -1 -5.2 3.8 l5.2 4.4 l5.2 -4.4 c3.8 -4.8 -2.2 -8.3 -5.2 -3.8 Z"/>
  </g>
  <g class="fx sparkles">
    <path d="M160 32 l2.5 7 7 2.5 -7 2.5 -2.5 7 -2.5 -7 -7 -2.5 7 -2.5 Z"/>
    <path d="M38 40 l2 5.5 5.5 2 -5.5 2 -2 5.5 -2 -5.5 -5.5 -2 5.5 -2 Z"/>
    <path d="M172 104 l1.8 5 5 1.8 -5 1.8 -1.8 5 -1.8 -5 -5 -1.8 5 -1.8 Z"/>
    <path d="M30 120 l1.8 5 5 1.8 -5 1.8 -1.8 5 -1.8 -5 -5 -1.8 5 -1.8 Z"/>
  </g>
  <g class="fx bang"><circle cx="160" cy="36" r="11"/><text x="160" y="42">!</text></g>
  <g class="fx question"><circle cx="158" cy="40" r="12"/><text x="158" y="46">?</text></g>
  <path class="fx sweat" d="M152 64 q-6 9 0 13 q6 -4 0 -13 Z"/>
  <g class="fx notes"><text x="156" y="54">♪</text><text x="36" y="70">♫</text><text x="168" y="90">♪</text></g>
  <g class="fx zzz"><text x="140" y="46">z</text><text x="152" y="34">z</text><text x="165" y="20">Z</text></g>
  <g class="fx steam"><path d="M58 52 l-6 -8 M66 46 l-3 -10 M142 46 l3 -10 M150 52 l6 -8"/></g>
</svg>`;

const CSS = `
svg { overflow: visible; display: block; }
svg * { transform-box: view-box; }
.fur, .paw ellipse { fill: var(--fur); stroke: var(--line); stroke-width: 2.4; stroke-linejoin: round; }
.belly { fill: var(--belly); }
.ear-in { fill: var(--inner); stroke: var(--line); stroke-width: 1; stroke-opacity: .25; }
.tuft, .paw path { fill: none; stroke: var(--line); stroke-width: 2; stroke-linecap: round; }
.tail-line { fill: none; stroke: var(--line); stroke-width: 15; stroke-linecap: round; }
.tail-fur { fill: none; stroke: var(--fur); stroke-width: 10.2; stroke-linecap: round; }
.collar { fill: var(--ribbon); stroke: var(--line); stroke-width: 1.6; }
.bell circle { fill: var(--bell); stroke: var(--line); stroke-width: 1.6; }
.bell path { stroke: var(--line); stroke-width: 1.4; stroke-linecap: round; }
.bow path, .bow circle { fill: var(--ribbon); stroke: var(--line); stroke-width: 1.6; stroke-linejoin: round; }
.blush ellipse { fill: var(--blush); opacity: .55; }
.blush path { stroke: #f27a9b; stroke-width: 1.3; stroke-linecap: round; opacity: .7; }
.sclera { fill: #fff; stroke: var(--line); stroke-width: 1.4; }
.iris { fill: url(#mochi-iris); }
.pupil { fill: #1f1533; transition: rx .2s, ry .2s; }
.hl { fill: #fff; }
.lash { fill: none; stroke: var(--line); stroke-width: 3; stroke-linecap: round; }
.lash.thin { stroke-width: 1.6; opacity: .7; }
.lid { fill: var(--fur); display: none; }
.eye-alt { fill: none; stroke: var(--line); stroke-width: 3.4; stroke-linecap: round; stroke-linejoin: round; display: none; }
.eye-star { fill: #ffd84d; stroke: var(--line); stroke-width: 1.6; }
.tear { fill: #8fd3ff; stroke: none; }
.nose { fill: var(--inner); stroke: var(--line); stroke-width: 1; stroke-linejoin: round; }
.mouth { display: none; }
.mouth-w { fill: none; stroke: var(--line); stroke-width: 2; stroke-linecap: round; stroke-linejoin: round; }
.mouth-open path, .mouth-o, .mouth-yawn { fill: #a8445f; stroke: var(--line); stroke-width: 1.6; stroke-linejoin: round; }
.tongue { fill: #ff9db4; }
.whiskers { fill: none; stroke: var(--line); stroke-width: 1.2; stroke-linecap: round; opacity: .55; }
.shadow { fill: rgba(0,0,0,.18); }

/* FX */
.fx { display: none; }
.hearts path { fill: #ff6f9c; stroke: #fff; stroke-width: 1.2; }
.sparkles path { fill: #ffe066; stroke: #fff; stroke-width: 1; }
.bang circle, .question circle { fill: var(--ribbon); stroke: #fff; stroke-width: 2; }
.bang text, .question text { fill: #fff; font: 800 17px "Segoe UI", sans-serif; text-anchor: middle; }
.sweat { fill: #9ad8ff; stroke: #fff; stroke-width: 1.2; }
.notes text { fill: var(--ribbon); font: 700 18px "Segoe UI Symbol", "Segoe UI", sans-serif; }
.zzz text { fill: #9aa6e6; font: 700 15px "Segoe UI", sans-serif; opacity: 0; animation: z 3s ease-in-out infinite; }
.zzz text:nth-child(2) { animation-delay: 1s; } .zzz text:nth-child(3) { animation-delay: 2s; }
.steam path { stroke: #f27a9b; stroke-width: 2.4; stroke-linecap: round; }
.hearts path { transform-origin: 150px 60px; animation: float 1.6s ease-out infinite; opacity: 0; }
.hearts path:nth-child(2) { animation-delay: .5s; } .hearts path:nth-child(3) { animation-delay: 1s; }
.sparkles path { transform-box: fill-box; transform-origin: center; animation: twinkle 1s ease-in-out infinite; }
.sparkles path:nth-child(2) { animation-delay: .25s; } .sparkles path:nth-child(3) { animation-delay: .5s; }
.sparkles path:nth-child(4) { animation-delay: .75s; }
.notes text { animation: float 1.4s ease-out infinite; opacity: 0; }
.notes text:nth-child(2) { animation-delay: .45s; } .notes text:nth-child(3) { animation-delay: .9s; }
.bang, .question { transform-origin: 160px 48px; animation: pop .35s ease-out; }
.sweat { animation: drip 1.2s ease-in infinite; }

/* Eyes and mouth (data-eyes / data-mouth set by the class) */
[data-eyes="open"] .eye-open, [data-eyes="wink"] .eye-l .eye-open { display: inline; }
.eye-open { display: none; transition: transform .07s; }
[data-eyes="happy"] .eye-happy, [data-eyes="wink"] .eye-r .eye-happy,
[data-eyes="closed"] .eye-closed, [data-eyes="xx"] .eye-xx, [data-eyes="star"] .eye-star,
[data-eyes="tear"] .eye-tear { display: inline; }
[data-mouth="w"] .mouth-w, [data-mouth="open"] .mouth-open, [data-mouth="o"] .mouth-o,
[data-mouth="yawn"] .mouth-yawn { display: inline; }
.chat-talking[data-mouth="w"] .mouth-w { display: none; }
.chat-talking[data-mouth="w"] .mouth-open { display: inline; transform-origin: 100px 117px; animation: talk .3s ease-in-out infinite alternate; }
.blink .eye-open { transform: scaleY(.1); }
.look { transition: transform .25s ease-out; }

/* Idle life */
.torso { transform-origin: 100px 192px; animation: breathe 3.2s ease-in-out infinite; }
.head { transform-origin: 100px 140px; animation: bob 4.5s ease-in-out infinite; }
.head-turn { transform-origin: 100px 140px; transition: transform .4s ease-out; }
.tail { transform-origin: 128px 186px; animation: sway 2.6s ease-in-out infinite alternate; }
.ear-l { transform-origin: 72px 66px; transition: transform .2s; }
.ear-r { transform-origin: 128px 66px; transition: transform .2s; }
.body { transform-origin: 100px 194px; }
.paw-l { transform-origin: 84px 191px; } .paw-r { transform-origin: 116px 191px; }
.twitch-l .ear-l { animation: twitch .35s ease; } .twitch-r .ear-r { animation: twitch-r .35s ease; }
.flick .tail { animation: sway .25s ease-in-out 4 alternate; }

/* Moods */
.m-happy .hearts { display: inline; }
.m-happy .tail { animation-duration: .4s; }
.m-happy .body { animation: hop .5s ease-out 2; }
.m-happy .blush ellipse { opacity: .8; }
.m-alert .bang, .m-alert .sweat { display: inline; }
.m-alert .body { animation: hop .6s ease-in-out infinite; }
.m-alert .ear-l, .m-alert .ear-r { transform: scaleY(1.12); }
.m-alert .pupil { rx: 3.4; ry: 5; }
.m-alert .bell { transform-origin: 100px 150px; animation: ring .25s ease-in-out infinite alternate; }
.m-sleep .zzz { display: inline; }
.m-sleep .head { animation: none; transform: translateY(6px) rotate(5deg); }
.m-sleep .ear-l { transform: rotate(-10deg); } .m-sleep .ear-r { transform: rotate(10deg); }
.m-sleep .tail { animation: none; transform: rotate(40deg); }
.m-sleep .torso { animation-duration: 5s; }
.night.m-idle .lid { display: inline; }

/* Events */
.hover .ear-l, .hover .ear-r { transform: scaleY(1.08); }
.hover .hl1 { r: 6; }
.hover .tail { animation-duration: .8s; }
.dragging .body { transform-origin: 100px 60px; animation: dangle .5s ease-in-out infinite alternate; }
.dragging .paw { transform: translateY(5px); }
.dragging .ear-l { transform: rotate(-22deg); } .dragging .ear-r { transform: rotate(22deg); }
.dragging .sweat { display: inline; }
.landed .body { animation: land .45s ease-out; }
.chat-thinking .question { display: inline; }
.chat-thinking .head-turn { transform: rotate(-6deg); }
.chat-tool .sparkles { display: inline; }
.sad .ear-l { transform: rotate(-28deg) translateY(4px); } .sad .ear-r { transform: rotate(28deg) translateY(4px); }
.sad .head { animation: none; transform: translateY(3px); }
.shy .steam, .shy .sparkles { display: inline; }
.shy .blush ellipse { opacity: 1; rx: 12; }
.shy .head { animation: shake .12s linear 6; }
.yay .sparkles { display: inline; }
.yay .body { animation: jump .7s ease-out; }
.nod .head { animation: nod .9s ease-in-out; }
.perk .ear-l, .perk .ear-r { transform: scaleY(1.14); }
.perk .look { transform: translate(0, -3px) !important; }
.ring .bell { transform-origin: 100px 150px; animation: ring .2s ease-in-out 8 alternate; }

/* Actions */
.a-wave .paw-r { animation: wave 1.6s ease-in-out; }
.a-nya .paw-l { animation: nya-l 1.6s ease-in-out; } .a-nya .paw-r { animation: nya-r 1.6s ease-in-out; }
.a-nya .head-turn { transform: rotate(-8deg); }
.a-nya .notes { display: inline; }
.a-wink .hearts { display: inline; }
.a-wink .head-turn { transform: rotate(6deg); }
.a-dance .body { animation: dance 2.4s ease-in-out; }
.a-dance .notes { display: inline; }
.a-dance .tail { animation-duration: .3s; }
.a-spin .body { transform-origin: 100px 194px; animation: spin .9s ease-in-out; }
.a-yawn .body { animation: stretch 1.8s ease-in-out; }
.a-yawn .paw-l { animation: up-l 1.8s ease-in-out; } .a-yawn .paw-r { animation: up-r 1.8s ease-in-out; }

@keyframes breathe { 50% { transform: scaleY(1.035); } }
@keyframes bob { 50% { transform: rotate(2deg) translateY(1px); } }
@keyframes sway { from { transform: rotate(-12deg); } to { transform: rotate(10deg); } }
@keyframes twitch { 50% { transform: rotate(-14deg); } }
@keyframes twitch-r { 50% { transform: rotate(14deg); } }
@keyframes hop { 35% { transform: translateY(-10px); } 65% { transform: translateY(0) scaleY(.95); } }
@keyframes jump { 30% { transform: translateY(-26px) scale(1.04); } 60% { transform: translateY(0) scaleY(.92); } }
@keyframes land { 40% { transform: scaleY(.9) scaleX(1.05); } }
@keyframes float { 0% { transform: translateY(6px) scale(.6); opacity: 0; } 25% { opacity: 1; }
  100% { transform: translateY(-26px) scale(1); opacity: 0; } }
@keyframes twinkle { 0%, 100% { transform: scale(.4) rotate(0); opacity: .3; } 50% { transform: scale(1.1) rotate(20deg); opacity: 1; } }
@keyframes pop { 0% { transform: scale(0); } 70% { transform: scale(1.2); } }
@keyframes drip { 0% { transform: translateY(-3px); opacity: 0; } 30% { opacity: 1; } 100% { transform: translateY(8px); opacity: 0; } }
@keyframes z { 0% { transform: translate(0, 6px); opacity: 0; } 30% { opacity: 1; } 100% { transform: translate(10px, -14px); opacity: 0; } }
@keyframes talk { from { transform: scaleY(.35); } to { transform: scaleY(1); } }
@keyframes ring { from { transform: rotate(-16deg); } to { transform: rotate(16deg); } }
@keyframes dangle { from { transform: rotate(-6deg); } to { transform: rotate(6deg); } }
@keyframes shake { 25% { transform: translateX(-2px); } 75% { transform: translateX(2px); } }
@keyframes nod { 30% { transform: translateY(4px) rotate(3deg); } 60% { transform: translateY(0); } }
@keyframes wave { 15%, 85% { transform: translate(14px, -62px) rotate(-18deg); }
  35%, 65% { transform: translate(20px, -66px) rotate(16deg); } 50% { transform: translate(14px, -62px) rotate(-18deg); } }
@keyframes nya-l { 20%, 80% { transform: translate(-6px, -66px) rotate(18deg); } }
@keyframes nya-r { 20%, 80% { transform: translate(6px, -66px) rotate(-18deg); } }
@keyframes up-l { 30%, 70% { transform: translate(-56px, -74px) rotate(35deg); } }
@keyframes up-r { 30%, 70% { transform: translate(56px, -74px) rotate(-35deg); } }
@keyframes stretch { 30%, 70% { transform: scaleY(1.08) scaleX(.96); } }
@keyframes dance { 0%, 100% { transform: none; } 12.5%, 62.5% { transform: translateX(-8px) rotate(-7deg); }
  37.5%, 87.5% { transform: translateX(8px) rotate(7deg); } 25%, 75% { transform: translateY(-8px); } }
@keyframes spin { 0%, 100% { transform: none; } 25% { transform: translateY(-16px) scaleX(.15); }
  50% { transform: translateY(-20px) scaleX(-1); } 75% { transform: translateY(-16px) scaleX(-.15); } }

@media (prefers-reduced-motion: reduce) {
  .torso, .head, .tail, .hearts path, .sparkles path, .notes text, .zzz text, .sweat { animation: none !important; }
  .hearts path, .notes text, .zzz text { opacity: 1; }
}
`;

const T = {
  hi: { en: "Hi hi~! ♪", vi: "Chào chào~! ♪", zh: "嗨嗨~！♪", ja: "やっほー～！♪" },
  nya: { en: "Nya~n ♡", vi: "Meo~ ♡", zh: "喵~ ♡", ja: "にゃ～ん ♡" },
  purr: { en: "Purr~ ♡", vi: "Grừ grừ~ ♡", zh: "呼噜~ ♡", ja: "ゴロゴロ～ ♡" },
  shy: { en: "Nya-!? Too much~ (〃>_<〃)", vi: "Meo-!? Ngại quá~ (〃>_<〃)", zh: "喵-！？太害羞了~ (〃>_<〃)", ja: "にゃっ！？はずかしい～ (〃>_<〃)" },
  drag: { en: "Nyaa~! Put me down! ><", vi: "Meo~! Thả mình xuống! ><", zh: "喵~！放我下来！><", ja: "にゃ～！おろして～！><" },
  dizzy: { en: "@_@ the world is spinning…", vi: "@_@ chóng mặt quá…", zh: "@_@ 好晕…", ja: "@_@ くらくら…" },
  hmm: { en: "Hmm… 🤔", vi: "Hmm… 🤔", zh: "嗯… 🤔", ja: "うーん… 🤔" },
  done: { en: "Done! ✨", vi: "Xong rồi! ✨", zh: "完成！✨", ja: "できた！✨" },
  oops: { en: "Uu… something went wrong (T_T)", vi: "Huhu… có lỗi rồi (T_T)", zh: "呜呜…出错了 (T_T)", ja: "うぅ…エラーだよ (T_T)" },
  noted: { en: "Noted~ ♪", vi: "Ghi nhớ rồi~ ♪", zh: "记下了~ ♪", ja: "メモしたよ～ ♪" },
  yatta: { en: "Yatta! Great job! ✨", vi: "Yeah! Giỏi quá! ✨", zh: "太棒了！做得好！✨", ja: "やったー！えらいね！✨" },
  stretch: { en: "Break time~ stretch with me! 🙆", vi: "Nghỉ chút nào~ duỗi người với mình nhé! 🙆", zh: "休息一下~ 一起伸个懒腰吧！🙆", ja: "休憩だよ～ いっしょにのびー！🙆" },
  morning: { en: "Fuwaa~ good morning! ☀️", vi: "Oáp~ chào buổi sáng! ☀️", zh: "哈啊~ 早上好！☀️", ja: "ふわぁ～ おはよう！☀️" },
  night: { en: "It's late… don't stay up too long~ 🌙", vi: "Khuya rồi… đừng thức khuya quá nhé~ 🌙", zh: "很晚了…别熬夜哦~ 🌙", ja: "もう夜だよ…夜ふかししないでね～ 🌙" },
  yawn: { en: "Fuwaa~ 😪", vi: "Oáp~ 😪", zh: "哈啊~ 😪", ja: "ふわぁ～ 😪" },
  wink: { en: "☆ ⌒(ゝ。∂)", vi: "☆ ⌒(ゝ。∂)", zh: "☆ ⌒(ゝ。∂)", ja: "☆ ⌒(ゝ。∂)" },
  wheee: { en: "Wheee~!", vi: "Vèo~!", zh: "呼~！", ja: "くるりん～！" },
};

const MOOD_FACE = {
  idle: ["open", "w"],
  happy: ["happy", "open"],
  alert: ["open", "o"],
  sleep: ["closed", "w"],
};

export default class Mochi extends MieCat {
  static actions = {
    wave: { en: "Wave", vi: "Vẫy tay", zh: "挥手", ja: "手をふる" },
    nya: { en: "Nya pose", vi: "Tạo dáng meo", zh: "喵喵姿势", ja: "にゃんポーズ" },
    wink: { en: "Wink", vi: "Nháy mắt", zh: "眨眼", ja: "ウインク" },
    dance: { en: "Dance", vi: "Nhảy múa", zh: "跳舞", ja: "ダンス" },
    spin: { en: "Spin", vi: "Xoay vòng", zh: "转圈", ja: "くるりん" },
    yawn: { en: "Yawn & stretch", vi: "Ngáp & vươn vai", zh: "打哈欠伸懒腰", ja: "あくび＆のび" },
  };

  mount() {
    const vars = Object.entries(THEME)
      .map(([k, v]) => `--${k.replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`)}:${v}`)
      .join(";");
    this.root.innerHTML = `<style>${CSS}</style>${SVG}`;
    this.svg = this.root.querySelector("svg");
    this.svg.setAttribute("style", vars);
    this.looks = [...this.svg.querySelectorAll(".look")];
    this.headTurn = this.svg.querySelector(".head-turn");
    this.face = null; // temporary expression: [eyes, mouth]
    this.timers = {};
    this.pets = 0;
    this.lastPet = 0;
    this.preload(...Object.values(SOUNDS).filter((f) => f && f.includes(".")));
    this.onMood("idle");
    this.loop("blink", 2200, 4500, () => {
      if (this.svg.dataset.eyes !== "open") return;
      const double = Math.random() < 0.2;
      this.play("blink", 120);
      if (double) setTimeout(() => this.play("blink", 120), 260);
    });
    this.loop("twitch", 3500, 6000, () => {
      if (this.mood === "idle") this.play(Math.random() < 0.5 ? "twitch-l" : "twitch-r", 350);
    });
    this.loop("flick", 7000, 9000, () => {
      if (this.mood === "idle") this.play("flick", 1000);
    });
  }

  // ---------- Helpers ----------
  loop(name, min, spread, fn) {
    const tick = () => {
      fn();
      this.timers[name] = setTimeout(tick, min + Math.random() * spread);
    };
    this.timers[name] = setTimeout(tick, min + Math.random() * spread);
  }

  /** Play the sound for a moment from SOUNDS (if any). */
  sfx(key, volume = 1) {
    if (SOUNDS[key]) this.sound(SOUNDS[key], { volume });
  }

  /** Add a class to the SVG for `ms` milliseconds. */
  play(cls, ms) {
    clearTimeout(this.timers[`c-${cls}`]);
    this.svg.classList.add(cls);
    this.timers[`c-${cls}`] = setTimeout(() => this.svg.classList.remove(cls), ms);
  }

  /** Temporary face (eyes: open|happy|closed|xx|star|tear|wink, mouth: w|open|o|yawn); null keeps the mood's. */
  express(eyes, mouth, ms) {
    clearTimeout(this.timers.face);
    const [e, m] = MOOD_FACE[this.mood];
    this.face = [eyes ?? e, mouth ?? m];
    this.render();
    this.timers.face = setTimeout(() => {
      this.face = null;
      this.render();
    }, ms);
  }

  render() {
    const [eyes, mouth] = this.face ?? MOOD_FACE[this.mood];
    this.svg.dataset.eyes = eyes;
    this.svg.dataset.mouth = mouth;
  }

  // ---------- Mie calls these ----------
  onMood(mood) {
    this.svg.classList.remove("m-idle", "m-happy", "m-alert", "m-sleep");
    this.svg.classList.add(`m-${mood}`);
    if (mood === "sleep" || mood === "alert") this.face = null;
    if (mood !== "idle") this.lookAt(0, 0, 0);
    this.render();
  }

  onPet() {
    const now = Date.now();
    this.pets = now - this.lastPet < 2500 ? this.pets + 1 : 1;
    this.lastPet = now;
    if (this.mood === "alert") return;
    if (this.pets >= 5) {
      // Petted too much: shy and flustered.
      this.pets = 0;
      this._setMood("idle");
      this.express("xx", "open", 2000);
      this.play("shy", 2000);
      this.say(this.text(T.shy), 2200);
      this.sfx("shy");
      return;
    }
    this.flash("happy", 1500);
    if (this.pets === 3) this.sfx("purr", 0.8);
    else if (this.pets < 3) this.sfx("pet", 0.6);
    if (this.pets === 1 && Math.random() < 0.35) this.say(this.text(Math.random() < 0.5 ? T.purr : T.nya), 1600);
  }

  onLook(x, y) {
    if (x === null || this.mood !== "idle" || this.svg.classList.contains("dragging")) return this.lookAt(0, 0, 0);
    const pt = new DOMPoint(100, 98).matrixTransform(this.svg.getScreenCTM());
    const clamp = (v) => Math.max(-1, Math.min(1, v));
    const dx = clamp((x - pt.x) / 160);
    const dy = clamp((y - pt.y) / 160);
    this.lookAt(dx * 3, dy * 3.2, dx * 5);
  }

  lookAt(px, py, deg) {
    for (const g of this.looks) g.style.transform = px || py ? `translate(${px}px, ${py}px)` : "";
    this.headTurn.style.transform = deg ? `rotate(${deg}deg)` : "";
  }

  // ---------- Events ----------
  onHover(over) {
    this.svg.classList.toggle("hover", over);
  }

  onDragStart() {
    this.svg.classList.add("dragging");
    this.lookAt(0, 0, 0);
    this.express("xx", "open", 60_000);
    this.say(this.text(T.drag), 1600);
    this.sfx("drag", 0.7);
  }

  onDragEnd() {
    this.svg.classList.remove("dragging");
    this.play("landed", 450);
    this.sfx("drop", 0.6);
    this.express("closed", "w", 500);
  }

  onChat(state) {
    this.svg.classList.remove("chat-thinking", "chat-talking", "chat-tool");
    if (state === "thinking" || state === "talking" || state === "tool") this.svg.classList.add(`chat-${state}`);
    if (state === "thinking" && this.mood === "idle") this.lookAt(-2, -3, 0);
    if (state === "talking") this.lookAt(0, 0, 0);
    if (state === "done") {
      this.flash("happy", 1500);
      this.play("yay", 1500);
    }
    if (state === "error") {
      this.express("tear", "o", 2600);
      this.play("sad", 2600);
      this.say(this.text(T.oops), 2400);
    }
  }

  onTaskAdded() {
    this.play("nod", 900);
    this.express("happy", "w", 900);
    if (Math.random() < 0.5) this.say(this.text(T.noted), 1400);
  }

  onTaskDone() {
    if (this.mood === "alert") return;
    this.express("star", "open", 1800);
    this.play("yay", 1800);
    this.say(this.text(T.yatta), 2000);
    this.sfx("yay");
  }

  onReminder() {
    this.play("ring", 1600);
  }

  onBreak() {
    this.yawn();
    this.say(this.text(T.stretch), 3000);
  }

  onTime(period) {
    this.svg.classList.toggle("night", period === "night");
    if (period === "morning" && this.mood === "idle") {
      setTimeout(() => this.yawn(true), 800);
      this.say(this.text(T.morning), 2600);
    }
    if (period === "night" && this.mood === "idle" && Math.random() < 0.5) this.say(this.text(T.night), 3000);
  }

  onLauncher(open) {
    if (open && this.mood === "idle") this.play("perk", 1500);
  }

  // ---------- Custom actions ----------
  wave() {
    this.play("a-wave", 1600);
    this.express("happy", "open", 1600);
    this.say(this.text(T.hi), 1800);
    this.sfx("wave", 0.6);
  }

  nya() {
    this.play("a-nya", 1600);
    this.express("happy", "open", 1600);
    this.say(this.text(T.nya), 1800);
    this.sfx("nya");
  }

  wink() {
    this.play("a-wink", 1400);
    this.express("wink", "w", 1400);
    this.say(this.text(T.wink), 1500);
    this.sfx("wink", 0.5);
  }

  dance() {
    this.play("a-dance", 2400);
    this.express("happy", "open", 2400);
  }

  spin() {
    this.play("a-spin", 900);
    this.say(this.text(T.wheee), 1000);
    this.sfx("spin", 0.8);
    setTimeout(() => {
      this.express("xx", "o", 1100);
      this.play("sad", 600);
      this.say(this.text(T.dizzy), 1200);
      this.sfx("dizzy", 0.6);
    }, 900);
  }

  yawn(quiet) {
    this.play("a-yawn", 1800);
    this.express("closed", "yawn", 1800);
    if (!quiet) this.say(this.text(T.yawn), 1600);
  }
}
