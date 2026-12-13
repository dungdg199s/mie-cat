// A starter Mie app. Docs: README.md in the add-ons folder. Types: ../mie-sdk.d.ts
// Mie's UI kit is already loaded: use classes like mie-btn, mie-input, mie-card, mie-row, mie-stack.
import { MieApp } from "/__sdk.js";

export default class StarterApp extends MieApp {
  async mount() {
    await this.loadCss("app.css");
    const clicks = Number(await this.storage.get("clicks", 0)) || 0;

    this.root.innerHTML = `
      <div class="starter mie-pad mie-stack">
        <h1>Hello from your Mie app!</h1>
        <p class="muted">Edit index.js and app.css, then press Reload in the Add-ons page (or turn on Dev mode).</p>
        <div class="mie-card mie-row">
          <span class="mie-grow">Clicks: <b class="count">${clicks}</b></span>
          <button class="mie-btn primary" type="button">Click me</button>
        </div>
      </div>`;
    const count = this.root.querySelector(".count");
    this.root.querySelector("button").addEventListener("click", async () => {
      const n = Number(count.textContent) + 1;
      count.textContent = String(n);
      await this.storage.set("clicks", n);
      this.setTitle(`${n} clicks`);
      if (n % 10 === 0) this.cat.say(`${n} clicks!`).catch(() => {});
    });
  }
}
