// Types for /__page-sdk.js (Mie interactive pages).
export type Json = null | boolean | number | string | Json[] | { [k: string]: Json };

export interface Page {
  /** Contents of data.json when the page opened (null if none). */
  data: Json;
  /** Page title. */
  title: string;
  /** Mie's language: "en", "vi", "zh" or "ja". */
  lang: string;
  /** Mie's colors changed (CSS variables already updated): redraw what reads them (canvas charts...). */
  onTheme(fn: () => void): void;
  /** Mie pushed new data (the page is not reloaded): redraw from it. */
  onData(fn: (data: Json) => void): void;
  state: {
    /** Saved state (null if none). */
    get(): Promise<Json>;
    /** Save state (JSON, at most 256 KB). Keep it small: what the user did, not derived values. */
    set(value: Json): Promise<void>;
  };
  /** Send a message to Mie in the chat. At most once every 2 s, data up to 16 KB. */
  send(text: string, data?: Json): Promise<void>;
  /** Call once the page has drawn itself (within 10 s). */
  ready(): void;
}

export declare const page: Page;
