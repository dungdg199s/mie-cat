import { defineConfig } from "vite";
// @ts-expect-error type error without @types/node package
import process from "node:process";
// @ts-expect-error type error without @types/node package
import { readFileSync } from "node:fs";
const host = process.env.TAURI_DEV_HOST;

// Dev only (cat-lab.html, app-lab.html): add-ons import "/__sdk.js" and use "/__sdk/ui.css", which the
// app serves from its miecat:// protocol.
const catSdk = {
  name: "mie-addon-sdk",
  apply: "serve" as const,
  resolveId(id: string) {
    return id === "/__sdk.js" ? `${process.cwd()}/src-tauri/addon-sdk/mie-sdk.js` : null;
  },
  configureServer(server: { middlewares: { use: (path: string, fn: (req: unknown, res: { setHeader: (k: string, v: string) => void; end: (b: string) => void }) => void) => void } }) {
    server.middlewares.use("/__sdk/ui.css", (_req, res) => {
      res.setHeader("Content-Type", "text/css; charset=utf-8");
      res.end(readFileSync(`${process.cwd()}/src-tauri/addon-sdk/ui.css`, "utf-8"));
    });
  },
};

// https://vite.dev/config/
export default defineConfig(() => ({
  plugins: [catSdk],

  // Vite options tailored for Tauri development and only applied in `tauri dev` or `tauri build`
  //
  // 1. prevent Vite from obscuring rust errors
  clearScreen: false,
  // Các trang: con mèo (index.html), launcher (launcher.html), cửa sổ app của addon (addon-app.html)
  build: {
    rollupOptions: {
      input: {
        main: "index.html",
        launcher: "launcher.html",
        "addon-app": "addon-app.html",
        "addon-gadget": "addon-gadget.html",
        "page-window": "page-window.html",
      },
    },
  },
  // 2. tauri expects a fixed port, fail if that port is not available
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host
      ? {
          protocol: "ws",
          host,
          port: 1421,
        }
      : undefined,
    watch: {
      // 3. tell Vite to ignore watching `src-tauri`
      // (except the add-on SDK, examples and templates, so cat-lab.html reloads when they change)
      ignored: (path: string) => /[\\/]src-tauri[\\/]/.test(path) && !/[\\/]addon-sdk([\\/]|$)/.test(path),
    },
  },
}));
