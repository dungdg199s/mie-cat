# Making add-ons for Mie

An add-on is a folder with a `manifest.json` and any files you like (JavaScript modules, CSS, JSON,
images, sounds, fonts). No build step, no tools: edit the files, then press **Reload** on Mie's
**Add-ons** page (or turn on **Settings → Add-ons → Dev mode** and Mie reloads by itself when a file
changes).

| Type | What it is | Status |
|---|---|---|
| `skin` | How the desktop cat looks and moves | ✅ |
| `theme` | Colors of the launcher | ✅ |
| `app` | A small app in its own window (e.g. a 2048 game) | ✅ |
| `gadget` | A desktop widget (clock, CPU meter…) | coming in a later version |

Add-ons live in `%APPDATA%\com.miecat.app\addons\`. Open it from the launcher: **Add-ons** page →
**Open folder**. Mie installs two example skins the first time it runs: **Ginger** (a simple orange
tabby, the easiest to read) and **Mochi** (an anime-style chibi cat with many expressions, a `THEME`
colour table at the top and every event handled), plus the app **2048** (`game-2048`, a complete
game with saved scores that makes Mie cheer) and two themes, **Forest** (`theme-forest`) and
**Night** (`theme-night`, dark). **New add-on** on the Add-ons page creates a starter
folder for you.

`mie-sdk.d.ts` in the add-ons folder describes the whole SDK. Add
`/// <reference path="../mie-sdk.d.ts" />` at the top of your JS file to get autocomplete in VS Code.

## Folder layout

```
addons/
  my-cat/            ← folder name = add-on id: lowercase letters, digits, - and _
    manifest.json
    cat.js           ← the "entry" module
    lib.js           ← more modules: import "./lib.js"
    cat.css          ← styles: this.loadCss("cat.css") or import with { type: "css" }
    data.json        ← data: this.loadJson("data.json") or import with { type: "json" }
    img/ sounds/ fonts/ …
```

## manifest.json (version 2)

```json
{
  "manifestVersion": 2,
  "type": "skin",
  "id": "my-cat",
  "name": { "en": "My Cat", "vi": "Mèo của tôi" },
  "version": "1.0.0",
  "author": "You",
  "description": { "en": "A short description", "vi": "Mô tả ngắn" },
  "icon": "icon.svg",
  "entry": "cat.js",
  "width": 190,
  "height": 162,
  "minAppVersion": "0.1.0",
  "permissions": ["clipboard"],
  "settings": [
    { "key": "color", "type": "color", "label": { "en": "Fur color", "vi": "Màu lông" }, "default": "#e89a5a" },
    { "key": "sleepy", "type": "boolean", "label": "Sleepy", "default": false }
  ]
}
```

| Field | |
|---|---|
| `manifestVersion` | `2`. A manifest without it is a **version 1** skin (see [Version 1 skins](#version-1-skins)) |
| `type` | `skin`, `app`, `theme` (`gadget` later) |
| `id` | Optional; must equal the folder name. Used as the folder name when installing from a zip |
| `name`, `description` | A string, or one string per language (`en`, `vi`, `zh`, `ja`) |
| `entry` | Default: `cat.js` (skin), `index.js` (app, gadget), `theme.css` (theme) |
| `icon` | Optional `.svg`, `.png`, `.webp` or `.ico` in your folder |
| `width` / `height` | Skin drawing area in CSS px (max 220 × 200) |
| `window` | Apps: `{ "width", "height", "minWidth", "minHeight", "resizable" }` (see [Apps](#apps)) |
| `minAppVersion` | Oldest Mie version your add-on works with |
| `permissions` | Extra abilities; the user is asked once (see [Permissions](#permissions)) |
| `settings` | Options the user can change on the Add-ons page (see [Settings](#settings)) |

## Skins

A skin replaces how Mie looks and moves.

`width` / `height` is the drawing area in CSS pixels (max 220 × 200). The cat should stand on the bottom
edge; the space above is shared with the speech bubble.

The user can scale the cat with **Settings → Cat → Cat size** (60 %–160 %). Mie zooms the whole cat
window, but your skin never has to care: sizes, `onLook` coordinates and the hit box all stay in the
manifest's CSS pixels at every scale. Draw with vector graphics (SVG, CSS) or high-resolution images
so it stays sharp when scaled up.

```js
/// <reference path="../mie-sdk.d.ts" />
import { MieCat } from "/__sdk.js";
import { drawFace } from "./face.js";

export default class MyCat extends MieCat {
  // Custom actions: shown as buttons on the Add-ons page and played at random when Mie is idle.
  static actions = {
    spin: { en: "Spin", vi: "Xoay vòng" },
  };

  async mount() {
    await this.loadCss("cat.css");
    this.root.append(await this.loadSvg("img/cat.svg"));
    drawFace(this.root);
    this.pets = await this.storage.get("pets", 0);
  }

  onMood(mood, previous) {
    // "idle" | "happy" | "alert" | "sleep"
  }

  async onPet() {
    super.onPet();
    await this.storage.set("pets", ++this.pets);
  }

  spin() {
    this.say("Wheee!");
  }
}
```

### What Mie calls

| Method | When |
|---|---|
| `mount()` | Once, to draw the cat into `this.root`. May be `async` |
| `onMood(mood, previous)` | Mood changes. **idle**: nothing special. **happy**: after petting. **alert**: a task, event or schedule is due (until the user clicks). **sleep**: nobody around for 10 minutes |
| `onPet()` | The user left-clicked the cat. Default: `this.flash("happy", 1500)` |
| `onLook(x, y)` | The mouse moved (use it to make the eyes follow the cursor) |
| `onAction(id)` | A custom action was requested. Default: calls the method named `id` |
| `hitBox()` | Every 500 ms: the clickable area in frame pixels. Default: the element with a `data-hit` attribute, else the first child of `root`. Outside it, clicks go through to the desktop |

### Events

All optional: override the ones you want, or listen with `this.on(name, fn)`. `onEvent(name, data)` is
called first for every event.

| Method | `on(…)` name | When | Default |
|---|---|---|---|
| `onDragStart()` / `onDragEnd()` | `dragStart` / `dragEnd` | The user drags the cat / drops it | |
| `onHover(over)` | `hover` | The mouse enters (`true`) or leaves (`false`) the cat | |
| `onDoubleClick()` | `doubleClick` | Double click on the cat (after the first click's `onPet`) | Plays a random custom action |
| `onChat(state, tool)` | `chat` | Claude chat: `"thinking"`, `"talking"`, `"tool"` (`tool` is e.g. `"create_task"`), `"done"`, `"error"`, `"stopped"` | |
| `onTaskAdded(text)` | `taskAdded` | A task was added | |
| `onTaskDone(text)` | `taskDone` | A task was marked as done | `flash("happy", 1500)` |
| `onReminder(kind, text)` | `reminder` | Something is due: `"task"`, `"event"`, `"schedule"` (mood becomes `alert`) | |
| `onBreak(minutes)` | `break` | Stretch-break reminder | |
| `onTime(period)` | `time` | `"morning"` (5–11), `"noon"` (11–13), `"afternoon"` (13–18), `"evening"` (18–22), `"night"`. Also in `this.period` | |
| `onLauncher(open)` | `launcher` | The launcher opened / closed | |

At night Mie falls asleep after 5 minutes without activity instead of 10. Chat events never include the
text of messages.

## Apps

An app opens in its own window with Mie's title bar (icon, name, minimize, maximize, close). Users open
it from the Add-ons page (**Apps** tab → **Open**), the **Apps** button in the launcher or the tray menu
→ **Apps**. Mie remembers the window's size and position.

```json
{
  "manifestVersion": 2,
  "type": "app",
  "name": "2048",
  "icon": "icon.svg",
  "entry": "index.js",
  "permissions": ["storage"],
  "window": { "width": 400, "height": 540, "minWidth": 320, "minHeight": 440, "resizable": true }
}
```

`width` × `height` is the size of the area under the title bar (240–1600 × 200–1200, default 420 × 520).

```js
import { MieApp } from "/__sdk.js";

export default class MyApp extends MieApp {
  async mount() {
    await this.loadCss("app.css");
    this.root.innerHTML = `<div class="mie-pad"><button class="mie-btn primary">Hi</button></div>`;
    this.root.querySelector("button").onclick = () => this.cat.say("Hi from my app!");
  }
  onShow() {}            // window restored
  onHide() {}            // window minimized
  onClose() {            // the user closes the window: return false to keep it open
    return true;
  }
}
```

| | |
|---|---|
| `this.setTitle(text)` | Text after the app's name in the title bar |
| `this.close()` | Close the window (without calling `onClose`) |
| `this.cat.say(text, ms?)` | Speech bubble above the cat (once every 2 s) |
| `this.cat.mood(mood, ms?)` | `"happy"`, `"alert"`, `"sleep"` or `"idle"` for a while (once a second) |
| `this.cat.action(id)` | One of the current skin's actions, if it has it (once every 3 s) |

`this.root` fills the window below the title bar. Keyboard focus goes to the app when it opens.

### UI kit

Apps get Mie's UI kit (`ui.css`) and theme colors automatically, so they match the launcher and follow
the user's theme. Use the CSS variables (`--bg`, `--fg`, `--muted`, `--accent`, `--line`, …) in your own
CSS, and these classes:

| Class | |
|---|---|
| `mie-btn` (+ `primary`, `danger`, `small`, `icon`) | Buttons |
| `mie-input`, `mie-select`, `mie-textarea`, `mie-label`, `mie-check` | Form fields |
| `mie-card`, `mie-list`, `mie-badge` | Boxes, lists, badges |
| `mie-tabs` + `mie-tab` (`aria-selected="true"`) | Tabs |
| `<dialog class="mie-dialog">` | A simple dialog |
| `mie-row`, `mie-stack`, `mie-grow`, `mie-pad`, `mie-scroll`, `muted`, `mono` | Layout helpers |

## The SDK (every add-on type)

| Helper | |
|---|---|
| `this.root`, `this.ctx` | The element to draw in; `{ lang, width, height, base, type, settings, theme }` |
| `this.text(value)`, `this.lang` | Pick the user's language from `"text"` or `{ en, vi, zh, ja }` |
| `this.asset(path)` | Absolute URL of a file in your folder |
| `this.loadCss(path)` | Add a stylesheet from your folder |
| `this.loadJson(path)`, `this.loadText(path)` | Read a file from your folder |
| `this.loadSvg(path)` | An SVG file as an inline `<svg>` element (scripts removed), so CSS can style it |
| `this.storage` | Saved data, see [Storage](#storage) |
| `this.settings`, `this.onSettings(fn)` | The user's settings, see [Settings](#settings) |
| `this.theme`, `this.onTheme(fn)` | Mie's theme: `{ id, vars: { "--bg": …, "--accent": … } }` |
| `this.on(event, fn)` | Listen to Mie's events (table above). Returns a function that stops listening |
| `this.say(text, ms = 3000)` | Speech bubble above the cat (max 120 characters) |
| `this.notify(text)` | System notification titled with your add-on's name (max one every 5 s) |
| `this.clipboard.write(text)` | Needs the `clipboard` permission |
| `this.sound(name, { volume })` | A Mie sound (`"mew"`, `"meow"`, `"done"`, `"reminder"`, `"event"`) or a file from your folder, e.g. `"sounds/purr.wav"` |
| `this.preload(...files)` | Load sound files early so the first play starts instantly |
| `this.volume` | The app's volume for your sounds (0–1; 0 when sound is off) |

Skins also have `this.mood`, `this.period` and `this.flash(mood, ms)`.

### Modules, CSS and JSON

Everything in your folder can be loaded with relative paths:

```js
import { helper } from "./lib/helper.js";
import sheet from "./cat.css" with { type: "css" };
import frames from "./frames.json" with { type: "json" };

document.adoptedStyleSheets = [sheet];
```

`this.loadCss()` / `this.loadJson()` do the same without import attributes. `fetch()` works for files in
your own folder only.

### Storage

```js
const best = await this.storage.get("best", 0);   // 0 when nothing is saved
await this.storage.set("best", 4096);              // any JSON value
await this.storage.remove("best");
await this.storage.keys();
await this.storage.clear();
this.storage.onChange((key, value) => {});         // another window of your add-on changed it
```

Data is kept in `%APPDATA%\com.miecat.app\addon-data\<id>\`, separate from your folder, so updating or
reinstalling the add-on keeps it. Limits: 5 MB per add-on, 1 MB per value. The user can see the size and
clear it on the Add-ons page; uninstalling asks whether to keep it.

### Settings

Declare options in `manifest.json` → `settings`; Mie draws the form on the Add-ons page (**Settings**
button) and your add-on reads them:

```js
mount() {
  this.apply(this.settings);
  this.onSettings((s) => this.apply(s));
}
```

| `type` | Value | Extra fields |
|---|---|---|
| `string` | text (max 500 characters) | |
| `number` | number | `min`, `max`, `step` |
| `boolean` | true / false | |
| `select` | one of `options` | `options`: `["a", "b"]` or `[{ "value": "a", "label": { "en": "A" } }]` |
| `color` | `#rgb` / `#rrggbb` | |

Each item has `key` (letters, digits, `_`), `label` (string or per language) and `default`.

### Permissions

Storage and notifications work without asking. Anything else must be listed in `permissions`; Mie shows
the list when the add-on is installed or first used, and the user can revoke it on the Add-ons page.
Calling an API without permission fails with `PermissionDenied`.

| Permission | Allows | Status |
|---|---|---|
| `clipboard` | `this.clipboard.write()` | ✅ |
| `system`, `battery` | CPU, memory, disk, network, battery | gadgets, later |
| `network:<domain>` | Requests to that domain (HTTPS) | gadgets, later |
| `mie:tasks`, `mie:events` | Read Mie's to-dos and events | later |

## Themes

A theme is a CSS file that only sets color variables inside `:root`. Anything else is ignored.

```json
{ "manifestVersion": 2, "type": "theme", "name": "Forest", "entry": "theme.css" }
```

```css
:root {
  --bg: #f4f7f5;  --rail: #e3ebe6;  --side: #edf3ef;
  --fg: #1f2a24;  --fg2: #3a4a41;   --muted: #5d6e64;
  --line: #d5e0d9; --line2: #c6d4cb; --hover: #e6efe9;
  --accent: #2f7a5a; --accent-soft: #d6efe3;
  --ok: #2f7a46; --ok-soft: #e3f1e7; --err: #a8231a; --err-soft: #fde4e1;
  --surface: #ffffff;   /* buttons, inputs, cards drawn on top of --bg */
  --on-accent: #ffffff; /* text on --accent (primary buttons) */
}
```

For a dark theme, set `--surface` slightly lighter than `--bg` and `--on-accent` dark if the accent
is bright (see the `theme-night` example). Values must be plain colors (`#hex`, `rgb()`, `hsl()`, names). Choose a theme on the Add-ons page →
**Themes** → **Use**.

## Sounds

Put `.wav`, `.mp3` or `.ogg` files in your folder (for example in `sounds/`) and play them with a path
relative to the folder:

```js
mount() {
  this.preload("sounds/purr.wav", "sounds/pop.wav");
}

onPet() {
  super.onPet();
  this.sound("sounds/pop.wav", { volume: 0.6 }); // 60 % of the app's volume
}
```

- Sounds follow Mie's **Sound** switch and **Volume** in Settings.
- Paths must stay inside your folder (no `..`, no absolute paths or URLs).
- At most 4 sounds play at the same time; extra ones are skipped.
- Keep them short (under ~2 s) and quiet: the cat lives on someone's desktop all day.

## Rules of the sandbox

Add-ons run in a sandboxed frame so that an add-on from someone else can't harm your computer:

- No access to Mie's data, Tauri, Claude or the file system; only the SDK above.
- **No network**: scripts, styles, images, fonts, sounds and `fetch()` can only reach the add-on's own
  folder. Remote URLs are blocked.
- `alert()`, popups, forms and navigation are blocked.
- Errors are shown on the Add-ons page, and Mie falls back to the default cat if a skin can't load.

## Sharing and installing

Zip the folder (the zip may contain the folder itself or just its files). To install: Add-ons page →
**Install from zip**, or drop the `.zip` file on the cat. Mie checks the manifest, shows the
permissions and asks before installing. Copying a folder into the add-ons folder and pressing
**Reload** works too.

## Version 1 skins

Skins made for older Mie (a manifest without `manifestVersion`) keep working unchanged. The Add-ons
page offers **Upgrade to v2**: Mie saves the old file as `manifest.v1.json` and adds
`"manifestVersion": 2, "type": "skin"`; your JavaScript is not touched, and **Undo** restores the
old manifest. Skins from the old `cats` folder are copied to `addons` automatically.

## Tips

- Draw with SVG + CSS animations for crisp results at any scale, or use a sprite sheet with
  `background-position` steps.
- In CSS, `transform-box: view-box` lets you use `transform-origin` in SVG coordinates.
- Respect `prefers-reduced-motion` if your animations are intense.
