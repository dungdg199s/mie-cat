// Clock gadget: one copy per time zone. Settings (per copy): zone, caption, 24-hour, seconds.
import { MieGadget } from "/__sdk.js";

export default class Clock extends MieGadget {
  async mount() {
    // City names for captions come from the manifest's option labels.
    const m = await this.loadJson("manifest.json").catch(() => null);
    this.zones = m?.settings?.find((s) => s.key === "zone")?.options ?? [];
    this.root.innerHTML = `
      <div class="mie-gadget-card clock" data-drag>
        <div class="c-time"></div>
        <div class="c-line"><span class="c-cap"></span><span class="c-date"></span></div>
      </div>
      <style>
        .clock { display: flex; flex-direction: column; justify-content: center; padding: 8px 16px; cursor: grab; }
        .c-time { font-size: 38px; font-weight: 700; line-height: 1.05; letter-spacing: -0.5px; font-variant-numeric: tabular-nums; color: var(--fg); }
        .c-time small { font-size: 16px; font-weight: 600; color: var(--fg2); margin-left: 4px; }
        .c-line { display: flex; gap: 8px; align-items: baseline; margin-top: 4px; font-size: 12.5px; font-weight: 600; color: var(--fg2); white-space: nowrap; }
        .c-cap { font-weight: 600; color: var(--accent); overflow: hidden; text-overflow: ellipsis; }
      </style>`;
    this.timeEl = this.root.querySelector(".c-time");
    this.capEl = this.root.querySelector(".c-cap");
    this.dateEl = this.root.querySelector(".c-date");
    this.setup();
    this.onSettings(() => this.setup());
  }

  /** Build the formatters from the settings, then tick. */
  setup() {
    const s = this.settings;
    const zone = s.zone && s.zone !== "local" ? s.zone : undefined;
    const locale = { en: "en-US", vi: "vi-VN", zh: "zh-CN", ja: "ja-JP" }[this.lang] ?? "en-US";
    try {
      this.timeFmt = new Intl.DateTimeFormat(locale, { timeZone: zone, hour: "2-digit", minute: "2-digit", second: s.seconds ? "2-digit" : undefined, hour12: !s.h24 });
      this.dateFmt = new Intl.DateTimeFormat(locale, { timeZone: zone, weekday: "short", day: "numeric", month: "short" });
    } catch {
      // Unknown zone: fall back to this computer's time.
      this.timeFmt = new Intl.DateTimeFormat(locale, { hour: "2-digit", minute: "2-digit", hour12: !s.h24 });
      this.dateFmt = new Intl.DateTimeFormat(locale, { weekday: "short", day: "numeric", month: "short" });
    }
    this.capEl.textContent = String(s.caption ?? "").trim() || this.cityName(s.zone);
    clearTimeout(this.timer);
    this.tick();
  }

  cityName(zone) {
    if (!zone || zone === "local") return "";
    const opt = this.zones.find((o) => o.value === zone);
    return opt ? this.text(opt.label) : zone.split("/").pop().replace(/_/g, " ");
  }

  tick() {
    const now = new Date();
    const parts = this.timeFmt.formatToParts(now);
    const period = parts.find((p) => p.type === "dayPeriod")?.value;
    const main = parts.filter((p) => p.type !== "dayPeriod").map((p) => p.value).join("").trim();
    this.timeEl.innerHTML = "";
    this.timeEl.append(main);
    if (period) {
      const small = document.createElement("small");
      small.textContent = period;
      this.timeEl.append(small);
    }
    this.dateEl.textContent = this.dateFmt.format(now);
    // Next tick on the next second (or minute when seconds are hidden).
    const step = this.settings.seconds ? 1000 : 60000;
    this.timer = setTimeout(() => this.tick(), step - (now.getTime() % step) + 20);
  }
}

