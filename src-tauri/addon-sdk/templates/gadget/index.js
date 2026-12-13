// A starter gadget: a sticky note. Each copy on the desktop has its own text and color (right click →
// Settings) and remembers how many times it was clicked (this.instance.storage).
// Drag it by the top strip (data-drag). See README.md in the add-ons folder for the whole API.
import { MieGadget } from "/__sdk.js";

export default class StarterGadget extends MieGadget {
  async mount() {
    this.root.innerHTML = `
      <div class="mie-gadget-card note">
        <div class="note-bar" data-drag></div>
        <div class="note-text"></div>
        <button class="mie-btn small note-btn" type="button"></button>
      </div>
      <style>
        .note { display: flex; flex-direction: column; }
        .note-bar { height: 14px; background: var(--note); cursor: grab; }
        .note-text { flex: 1; padding: 8px 12px 0; font-size: 14px; font-weight: 600; overflow: hidden; }
        .note-btn { align-self: flex-end; margin: 0 10px 8px; }
      </style>`;
    this.clicks = await this.instance.storage.get("clicks", 0);
    this.root.querySelector(".note-btn").onclick = () => this.click();
    this.draw();
    this.onSettings(() => this.draw());
  }

  async click() {
    this.clicks++;
    await this.instance.storage.set("clicks", this.clicks);
    this.draw();
    if (this.clicks % 10 === 0) this.cat.say(`${this.clicks}!`).catch(() => {});
  }

  draw() {
    this.root.style.setProperty("--note", this.settings.color);
    this.root.querySelector(".note-text").textContent = this.settings.text;
    this.root.querySelector(".note-btn").textContent = `♥ ${this.clicks}`;
  }
}
