// 2048: sample app add-on for Mie. Arrow keys / WASD or swipe; best score and the current game are
// saved with this.storage; Mie cheers when you reach 2048.
import { MieApp } from "/__sdk.js";

const SIZE = 4;
const T = {
  score: { en: "Score", vi: "Điểm", zh: "分数", ja: "スコア" },
  best: { en: "Best", vi: "Cao nhất", zh: "最高", ja: "ベスト" },
  newGame: { en: "New game", vi: "Ván mới", zh: "新游戏", ja: "新しいゲーム" },
  help: {
    en: "Arrow keys, WASD or swipe. Join equal tiles to reach 2048!",
    vi: "Phím mũi tên, WASD hoặc vuốt. Gộp các ô giống nhau để đạt 2048!",
    zh: "方向键、WASD 或滑动。合并相同的方块,达到 2048!",
    ja: "矢印キー、WASD、スワイプで操作。同じタイルを合わせて 2048 へ!",
  },
  won: { en: "2048! You did it!", vi: "2048! Bạn làm được rồi!", zh: "2048!你做到了!", ja: "2048!やったね!" },
  keepGoing: { en: "Keep going", vi: "Chơi tiếp", zh: "继续", ja: "続ける" },
  over: { en: "No more moves", vi: "Hết nước đi", zh: "无法移动了", ja: "もう動けません" },
  tryAgain: { en: "Try again", vi: "Chơi lại", zh: "再来一次", ja: "もう一度" },
  catWin: { en: "2048!! You're amazing! 🎉", vi: "2048!! Giỏi quá đi! 🎉", zh: "2048!!太厉害了!🎉", ja: "2048!!すごい!🎉" },
  catBest: { en: "New best: {n}! 🐾", vi: "Kỷ lục mới: {n}! 🐾", zh: "新纪录:{n}!🐾", ja: "新記録:{n}!🐾" },
};

const DIRS = {
  ArrowLeft: [0, -1], a: [0, -1], A: [0, -1],
  ArrowRight: [0, 1], d: [0, 1], D: [0, 1],
  ArrowUp: [-1, 0], w: [-1, 0], W: [-1, 0],
  ArrowDown: [1, 0], s: [1, 0], S: [1, 0],
};

export default class Game2048 extends MieApp {
  async mount() {
    await this.loadCss("game.css");
    this.nextId = 1;
    this.tiles = []; // { id, v, r, c, el }
    this.score = 0;
    this.best = Number(await this.storage.get("best", 0)) || 0;
    this.won = false;
    this.keepPlaying = false;
    this.buildUi();
    const saved = await this.storage.get("game", null);
    if (!this.restore(saved)) this.newGame();
    this.board.focus();
  }

  t(key, vars = {}) {
    return this.text(T[key]).replace(/\{(\w+)\}/g, (_, k) => vars[k] ?? "");
  }

  buildUi() {
    const el = (tag, cls, text) => {
      const e = document.createElement(tag);
      if (cls) e.className = cls;
      if (text !== undefined) e.textContent = text;
      return e;
    };
    const app = el("div", "g-app");
    const head = el("div", "g-head");
    const score = el("div", "g-score");
    this.scoreEl = el("b", "", "0");
    score.append(el("span", "", this.t("score")), this.scoreEl);
    const best = el("div", "g-score");
    this.bestEl = el("b", "", String(this.best));
    best.append(el("span", "", this.t("best")), this.bestEl);
    const again = el("button", "mie-btn primary", this.t("newGame"));
    again.addEventListener("click", () => this.newGame());
    head.append(el("div", "g-title", "2048"), score, best);

    const bar = el("div", "mie-row");
    bar.append(el("div", "g-help mie-grow", this.t("help")), again);

    const wrap = el("div", "g-wrap");
    this.board = el("div", "g-board");
    this.board.tabIndex = 0;
    this.board.setAttribute("role", "application");
    this.board.setAttribute("aria-label", "2048");
    const cells = el("div", "g-cells");
    for (let i = 0; i < SIZE * SIZE; i++) cells.append(el("div"));
    this.layer = el("div", "g-tiles");
    this.over = el("div", "g-over");
    this.over.hidden = true;
    this.board.append(cells, this.layer, this.over);
    wrap.append(this.board);
    app.append(head, bar, wrap);
    this.root.append(app);

    window.addEventListener("keydown", (e) => {
      const d = DIRS[e.key];
      if (!d || !this.over.hidden) return;
      e.preventDefault();
      this.move(d[0], d[1]);
    });
    let start = null;
    this.board.addEventListener("pointerdown", (e) => {
      start = { x: e.clientX, y: e.clientY };
      this.board.setPointerCapture(e.pointerId);
    });
    this.board.addEventListener("pointerup", (e) => {
      if (!start || !this.over.hidden) return (start = null);
      const dx = e.clientX - start.x;
      const dy = e.clientY - start.y;
      start = null;
      if (Math.max(Math.abs(dx), Math.abs(dy)) < 24) return;
      if (Math.abs(dx) > Math.abs(dy)) this.move(0, dx > 0 ? 1 : -1);
      else this.move(dy > 0 ? 1 : -1, 0);
    });
  }

  // ---------- State ----------

  at(r, c) {
    return this.tiles.find((t) => t.r === r && t.c === c);
  }

  addTile(v, r, c, cls = "new") {
    const t = { id: this.nextId++, v, r, c, el: document.createElement("div") };
    t.el.className = `g-tile ${cls}`;
    this.tiles.push(t);
    this.layer.append(t.el);
    this.paint(t);
    return t;
  }

  paint(t) {
    t.el.textContent = String(t.v);
    t.el.dataset.v = String(t.v);
    t.el.classList.toggle("big", t.v > 2048);
    t.el.style.setProperty("--r", t.r);
    t.el.style.setProperty("--c", t.c);
  }

  addRandom() {
    const empty = [];
    for (let r = 0; r < SIZE; r++) for (let c = 0; c < SIZE; c++) if (!this.at(r, c)) empty.push([r, c]);
    if (!empty.length) return;
    const [r, c] = empty[Math.floor(Math.random() * empty.length)];
    this.addTile(Math.random() < 0.9 ? 2 : 4, r, c);
  }

  newGame() {
    for (const t of this.tiles) t.el.remove();
    this.tiles = [];
    this.score = 0;
    this.won = false;
    this.keepPlaying = false;
    this.over.hidden = true;
    this.startBest = this.best;
    this.addRandom();
    this.addRandom();
    this.update();
    this.board.focus();
  }

  restore(g) {
    if (!g || !Array.isArray(g.cells) || g.cells.length !== SIZE * SIZE) return false;
    for (const t of this.tiles) t.el.remove();
    this.tiles = [];
    g.cells.forEach((v, i) => {
      if (Number.isInteger(v) && v > 0) this.addTile(v, Math.floor(i / SIZE), i % SIZE, "");
    });
    if (!this.tiles.length) return false;
    this.score = Number(g.score) || 0;
    this.won = !!g.won;
    this.keepPlaying = !!g.keepPlaying;
    this.startBest = this.best;
    this.update(false);
    if (!this.canMove()) this.showOver(this.t("over"), this.t("tryAgain"), () => this.newGame());
    return true;
  }

  save() {
    const cells = Array(SIZE * SIZE).fill(0);
    for (const t of this.tiles) cells[t.r * SIZE + t.c] = t.v;
    this.storage.set("game", { cells, score: this.score, won: this.won, keepPlaying: this.keepPlaying }).catch(() => {});
  }

  // ---------- Moves ----------

  move(dr, dc) {
    const order = [...Array(SIZE).keys()];
    const rows = dr > 0 ? [...order].reverse() : order;
    const cols = dc > 0 ? [...order].reverse() : order;
    const merged = new Set();
    let moved = false;
    let gained = 0;
    const gone = [];

    for (const r of rows) {
      for (const c of cols) {
        const t = this.at(r, c);
        if (!t) continue;
        let nr = r;
        let nc = c;
        while (true) {
          const tr = nr + dr;
          const tc = nc + dc;
          if (tr < 0 || tr >= SIZE || tc < 0 || tc >= SIZE) break;
          const other = this.at(tr, tc);
          if (!other) {
            nr = tr;
            nc = tc;
            continue;
          }
          if (other.v === t.v && !merged.has(other.id)) {
            // Slide onto the other tile, then it doubles.
            other.v *= 2;
            gained += other.v;
            merged.add(other.id);
            this.tiles = this.tiles.filter((x) => x !== t);
            t.r = tr;
            t.c = tc;
            gone.push(t);
            moved = true;
          }
          break;
        }
        if (!gone.includes(t) && (nr !== r || nc !== c)) {
          t.r = nr;
          t.c = nc;
          moved = true;
        }
      }
    }
    if (!moved) return;

    for (const t of gone) {
      t.el.style.setProperty("--r", t.r);
      t.el.style.setProperty("--c", t.c);
      t.el.style.zIndex = "0";
      setTimeout(() => t.el.remove(), 110);
    }
    for (const t of this.tiles) {
      t.el.classList.remove("new", "merged");
      this.paint(t);
      if (merged.has(t.id)) {
        void t.el.offsetWidth;
        t.el.classList.add("merged");
      }
    }
    this.score += gained;
    setTimeout(() => {
      this.addRandom();
      this.update();
    }, 110);
  }

  canMove() {
    if (this.tiles.length < SIZE * SIZE) return true;
    return this.tiles.some((t) => {
      const right = this.at(t.r, t.c + 1);
      const down = this.at(t.r + 1, t.c);
      return (right && right.v === t.v) || (down && down.v === t.v);
    });
  }

  update(react = true) {
    this.scoreEl.textContent = String(this.score);
    if (this.score > this.best) {
      this.best = this.score;
      this.bestEl.textContent = String(this.best);
      this.storage.set("best", this.best).catch(() => {});
    }
    this.setTitle(`${this.t("score")} ${this.score}`);
    this.save();
    if (!react) return;

    if (!this.won && this.tiles.some((t) => t.v >= 2048)) {
      this.won = true;
      this.save();
      this.cat.mood("happy", 4000).catch(() => {});
      this.cat.say(this.t("catWin"), 5000).catch(() => {});
      this.sound("done");
      this.showOver(this.t("won"), this.t("keepGoing"), () => {
        this.keepPlaying = true;
        this.save();
      });
      return;
    }
    if (!this.canMove()) {
      if (this.score > 0 && this.score > this.startBest) {
        this.cat.say(this.t("catBest", { n: this.best }), 4000).catch(() => {});
      }
      this.showOver(this.t("over"), this.t("tryAgain"), () => this.newGame());
    }
  }

  showOver(title, button, then) {
    this.over.replaceChildren();
    const h = document.createElement("div");
    h.textContent = title;
    const b = document.createElement("button");
    b.className = "mie-btn primary";
    b.textContent = button;
    b.addEventListener("click", () => {
      this.over.hidden = true;
      then();
      this.board.focus();
    });
    this.over.append(h, b);
    this.over.hidden = false;
    b.focus();
  }

  onTheme() {
    // Colors come from CSS variables, which the SDK already updated.
  }
}
