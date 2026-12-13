// CPU & RAM gadget: needs the "system" permission. Shows CPU and memory use with a history graph,
// and asks Mie to look worried when the CPU stays above 90% for a while.
import { MieGadget } from "/__sdk.js";

const HISTORY = 40;
const T = {
  denied: { en: "Allow “System info” for this gadget on the Add-ons page.", vi: "Cho phép “Thông tin hệ thống” cho gadget này ở trang Addon.", zh: "请在扩展页面允许此小组件读取“系统信息”。", ja: "アドオンページでこのガジェットに「システム情報」を許可してください。" },
  busy: { en: "The CPU has been busy for a while…", vi: "CPU bận lâu rồi đó…", zh: "CPU 已经忙了好一阵了…", ja: "CPU がしばらく忙しいみたい…" },
};

const gb = (b) => (b / 1024 ** 3).toFixed(b >= 10 * 1024 ** 3 ? 0 : 1);

export default class SystemMonitor extends MieGadget {
  mount() {
    this.history = [];
    this.busySince = 0;
    this.root.innerHTML = `
      <div class="mie-gadget-card sm" data-drag>
        <div class="sm-row"><b>CPU</b><span class="sm-cpu">–</span></div>
        <div class="sm-bar"><i class="sm-cpu-bar"></i></div>
        <svg class="sm-graph" viewBox="0 0 ${HISTORY - 1} 30" preserveAspectRatio="none"><polyline class="sm-line" points=""/></svg>
        <div class="sm-row"><b>RAM</b><span class="sm-ram">–</span></div>
        <div class="sm-bar"><i class="sm-ram-bar"></i></div>
        <div class="sm-msg" hidden></div>
      </div>
      <style>
        .sm { padding: 10px 14px; display: flex; flex-direction: column; gap: 3px; cursor: grab; font-size: 12px; }
        .sm-row { display: flex; justify-content: space-between; color: var(--muted); }
        .sm-row b { color: var(--fg); font-weight: 700; letter-spacing: 0.3px; }
        .sm-row span { font-variant-numeric: tabular-nums; color: var(--fg2); }
        .sm-bar { height: 6px; border-radius: 3px; background: var(--line); overflow: hidden; }
        .sm-bar i { display: block; height: 100%; width: 0; border-radius: 3px; background: var(--accent); transition: width 0.4s ease; }
        .sm-bar i.hot { background: var(--err); }
        .sm-graph { width: 100%; height: 22px; margin: 2px 0 4px; }
        .sm-line { fill: none; stroke: var(--accent); stroke-width: 1.4; vector-effect: non-scaling-stroke; }
        .sm-msg { position: absolute; inset: 0; display: grid; place-items: center; padding: 12px; text-align: center; background: var(--bg); color: var(--fg2); }
        .sm-msg[hidden] { display: none; }
      </style>`;
    this.$ = (s) => this.root.querySelector(s);
    this.start();
    this.onSettings(() => this.start());
  }

  start() {
    this.stop?.();
    const ms = (Number(this.settings.every) || 2) * 1000;
    this.stop = this.system.subscribe(["cpu", "ram"], ms, (r) => this.draw(r));
    // Show a hint instead of empty bars when the permission is missing.
    this.system.read(["ram"]).catch((e) => {
      if (String(e.message).startsWith("PermissionDenied")) {
        this.stop();
        const msg = this.$(".sm-msg");
        msg.textContent = this.text(T.denied);
        msg.hidden = false;
      }
    });
  }

  draw(r) {
    if (r.cpu) {
      const cpu = Math.round(r.cpu.usage);
      this.$(".sm-cpu").textContent = `${cpu}%`;
      const bar = this.$(".sm-cpu-bar");
      bar.style.width = `${cpu}%`;
      bar.classList.toggle("hot", cpu >= 90);
      this.history.push(cpu);
      if (this.history.length > HISTORY) this.history.shift();
      const pts = this.history.map((v, i) => `${i + HISTORY - this.history.length},${30 - (v / 100) * 28 - 1}`).join(" ");
      this.$(".sm-line").setAttribute("points", pts);
      this.watchBusy(cpu);
    }
    if (r.ram) {
      const pct = Math.round((r.ram.used / r.ram.total) * 100);
      this.$(".sm-ram").textContent = `${gb(r.ram.used)} / ${gb(r.ram.total)} GB · ${pct}%`;
      const bar = this.$(".sm-ram-bar");
      bar.style.width = `${pct}%`;
      bar.classList.toggle("hot", pct >= 90);
    }
  }

  /** CPU ≥ 90% for a minute: Mie looks alert and says so (at most every 10 minutes). */
  watchBusy(cpu) {
    if (!this.settings.warn) return;
    const now = Date.now();
    if (cpu < 90) {
      this.busySince = 0;
      return;
    }
    this.busySince ||= now;
    if (now - this.busySince > 60_000 && now - (this.warnedAt ?? 0) > 600_000) {
      this.warnedAt = now;
      this.cat.mood("alert", 4000).catch(() => {});
      this.cat.say(this.text(T.busy)).catch(() => {});
    }
  }
}
