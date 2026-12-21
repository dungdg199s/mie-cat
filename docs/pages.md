# Interactive pages

When an answer is something to click or fill in (a table, a chart, a checklist board, a calculator, a quiz…),
Mie can make a small **page** and show it as a card in the chat. You use it right there, enlarge it, or open it
in its own window. A button on the page can send the result back to Mie, which then answers in the chat.

Turn it off in **Settings → Claude & MCP → Interactive pages**. All pages are listed in the **Pages** view of
the sidebar (show in chat, own window, folder, rename, delete).

## How Mie makes a page

`create_page` (one of Mie's tools) takes, in order of preference:

1. **`template` + `data`**: a ready-made page filled with Mie's data. Instant; the data is checked against the
   template's schema. `list_templates` lists them:
   - `table`: editable table: sort, filter, edit cells, add / delete rows, totals for number columns, ask Mie
     about a row or send the whole table.
   - `chart`: bar, line or pie charts (the user can switch type), one or several; click a bar / point to ask
     Mie about it.
   - `board`: kanban board: drag cards between columns, add / rename / delete / tick cards, send progress to
     Mie.
2. **`brief` (+ `data`)**: a short description; a fast writer model (Haiku, low effort, no tools) writes the
   whole page in about 10–30 s for about $0.002. The model can be changed in Settings (Haiku or the chat's
   model). If it fails or takes over 90 s, Mie gets the error and can retry or write the page itself.
3. **`html` (+ `data`)**: Mie writes the whole one-file page itself.

Other tools: `open_page` (show again in the chat), `update_page` (new data, or a new `index.html`),
`reload_page`, `read_page_state` (what the user did on the page), `list_pages`.

## Files

Each page is a folder `%APPDATA%\com.miecat.app\claude\pages\<id>\`:

| File | Content |
|---|---|
| `page.json` | Title, template, created / modified time |
| `index.html` | The page (for templates, a copy of the template) |
| `data.json` | Data from Mie (`page.data`); changing it updates an open page without reloading |
| `state.json` | What the user did on the page (`page.state`), up to 256 KB |

Editing `index.html` by hand (or by Mie) reloads open copies of the page; the state is kept. Deleted pages are
moved to `pages\.trash\<id>-<time>\`; move a folder back to restore it.

## Page SDK

A page is one HTML file with a module script:

```html
<script type="module">
  import { page } from "/__page-sdk.js";
  const saved = (await page.state.get()) ?? {};   // what the user did last time
  draw(page.data, saved);                         // Mie's data (JSON or null)
  page.onData((d) => draw(d, saved));             // Mie sent new data
  page.onTheme(() => redrawCharts());             // Mie's colours changed
  button.onclick = () => page.send("Picked plan B", { plan: "B" });  // answer in the chat
  page.ready();                                   // first view is drawn
</script>
```

Full declaration: [`src-tauri/addon-sdk/page-sdk.d.ts`](../src-tauri/addon-sdk/page-sdk.d.ts). The UI kit
stylesheet (`/__ui.css`, the same as add-ons) is added automatically; its CSS variables follow Mie's theme.
Chart.js 4 is available at `/__lib/chart.umd.min.js`.

## Security

- Pages run in a sandboxed iframe (`allow-scripts` only) from `http://miecat.localhost/pages/<id>/` with a strict
  CSP: no workers, no forms; scripts and styles from the page's own folder, the SDK, the bundled libraries
  and, while **Settings → Claude & MCP → Interactive pages → Pages can use the internet** is on (the default), any HTTPS source:
  `fetch()` / WebSocket (`wss:`), images, scripts, styles, fonts, media and `<iframe>` of outside sites. Off:
  no network (`connect-src 'none'`) and no frames. The page still has an empty origin and cannot reach
  Tauri or Mie's APIs, so `fetch()` only reads APIs that allow CORS, and embedded sites run sandboxed
  (no cookies, no popups; many sites refuse to be embedded).
- A page can only read its own data, read / write its own state and send a message to the chat. `page.send` is
  limited to one message every 2 s and 16 KB of data, and Mie treats it as data from the user, not as
  instructions.
- No clipboard, notifications, downloads or new windows.
