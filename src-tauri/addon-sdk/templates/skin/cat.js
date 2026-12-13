// A starter skin (manifest v2). Edit freely: split code into more modules (import "./lib.js"),
// add images / sounds / fonts in this folder, then press Reload in Mie (or turn on dev mode in
// Settings so the cat reloads by itself). Docs: README.md and mie-sdk.d.ts in the addons folder.
/// <reference path="../mie-sdk.d.ts" />
import { MieCat } from "/__sdk.js";

export default class StarterCat extends MieCat {
  static actions = { wave: { en: "Wave", vi: "Vẫy tay" } };

  async mount() {
    await this.loadCss("cat.css");
    this.root.innerHTML = `
      <svg class="cat" data-hit viewBox="0 0 160 150" aria-hidden="true">
        <path class="fur" d="M30 40 L45 10 L65 35 H95 L115 10 L130 40 V95 A50 45 0 0 1 30 95 Z"/>
        <circle class="eye" cx="62" cy="70" r="7"/><circle class="eye" cx="98" cy="70" r="7"/>
        <path class="mouth" d="M72 92 Q80 100 88 92"/>
      </svg>`;
    this.cat = this.root.querySelector(".cat");
    this.applySettings(this.settings);
    this.onSettings((s) => this.applySettings(s));
    this.pets = await this.storage.get("pets", 0);
  }

  applySettings(s) {
    this.root.style.setProperty("--fur", s.color ?? "#e89a5a");
  }

  onMood(mood) {
    this.cat.dataset.mood = mood;
  }

  async onPet() {
    super.onPet();
    this.pets += 1;
    await this.storage.set("pets", this.pets);
    if (this.pets % 10 === 0) this.say(this.text({ en: `${this.pets} pets!`, vi: `${this.pets} lần vuốt ve!` }));
  }

  wave() {
    this.cat.classList.remove("wave");
    void this.cat.offsetWidth;
    this.cat.classList.add("wave");
  }
}
