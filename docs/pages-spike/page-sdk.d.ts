/** Mie page SDK: `import { page } from "/__page-sdk.js";` (module script). */
export declare const page: {
  /** Data Mie gave the page (JSON), or null. Ready as soon as the import finishes. */
  data: any;
  /** Called when Mie sends new data while the page is open. Update the page in place, keep user edits. */
  onData(fn: (data: any) => void): void;
  /** The page's own saved state (what the user did), survives reloads. Up to 256 KB of JSON. */
  state: { get(): Promise<any>; set(value: any): Promise<void> };
  /** Send a message (and optional JSON data) to Mie in the chat. Call only from a user click. */
  send(text: string, data?: any): Promise<void>;
  /** Call once the page has drawn its first view. */
  ready(): void;
};
