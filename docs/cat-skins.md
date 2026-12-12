# Making a cat skin for Mie

A skin replaces how Mie looks and moves. It is a folder with a small JavaScript class — no build step,
no tools: edit the file, then press **Reload** in Mie's cat picker.

Skins live in `%APPDATA%\com.miecat.app\cats\`. Open it from the launcher: click the **cat logo** at the
top of the sidebar → **Open skins folder**. Mie installs an example skin, **Ginger**, the first time it
runs — copying it is the fastest way to start.

## Folder layout

```
cats/
  my-cat/            ← folder name = skin id: lowercase letters, digits, - and _
    manifest.json
    cat.js           ← your class (the "entry")
    ...              ← any images, CSS, fonts you use (loaded from this folder only)
```

`manifest.json`:

```json
{
  "name": "My Cat",
  "author": "You",
  "version": "1.0.0",
  "description": { "en": "A short description", "vi": "Mô tả ngắn" },
  "entry": "cat.js",
  "width": 190,
  "height": 162
}
```

`width` / `height` is the drawing area in CSS pixels (max 220 × 200). The cat should stand on the bottom
edge; the space above is shared with the speech bubble.

## The class

```js
import { MieCat } from "/__sdk.js";

export default class MyCat extends MieCat {
  // Custom actions: shown as buttons in the cat picker and played at random when Mie is idle.
  static actions = {
    spin: { en: "Spin", vi: "Xoay vòng" },
  };

  mount() {
    // Draw into this.root (DOM, SVG, CSS, <img src="./sprite.png">...)
    this.root.innerHTML = `<style>...</style><svg>...</svg>`;
  }

  onMood(mood, previous) {
    // "idle" | "happy" | "alert" | "sleep"
  }

  onLook(x, y) {
    // Mouse position in this frame's pixels (often outside it), or null.
  }

  spin() {
    // A custom action: same name as the key in `static actions`.
    this.say("Wheee!");
  }
}
```

### What Mie calls

| Method | When |
|---|---|
| `mount()` | Once, to draw the cat into `this.root` |
| `onMood(mood, previous)` | Mood changes. **idle** — nothing special. **happy** — after petting. **alert** — a task, event or schedule is due (until the user clicks). **sleep** — nobody around for 10 minutes |
| `onPet()` | The user left-clicked the cat. Default: `this.flash("happy", 1500)` |
| `onLook(x, y)` | The mouse moved (use it to make the eyes follow the cursor) |
| `onAction(id)` | A custom action was requested. Default: calls the method named `id` |
| `hitBox()` | Every 500 ms: the clickable area in frame pixels. Default: the element with a `data-hit` attribute, else the first child of `root`. Outside it, clicks go through to the desktop |

### Events

All optional — override the ones you want. `onEvent(name, data)` is called first for every event.

| Method | When | Default |
|---|---|---|
| `onDragStart()` / `onDragEnd()` | The user drags the cat / drops it | — |
| `onHover(over)` | The mouse enters (`true`) or leaves (`false`) the cat | — |
| `onDoubleClick()` | Double click on the cat (after the first click's `onPet`) | Plays a random custom action |
| `onChat(state, tool)` | Claude chat: `"thinking"` (message sent), `"talking"` (reply streaming), `"tool"` (using a tool; `tool` is e.g. `"create_task"`), `"done"`, `"error"`, `"stopped"` | — |
| `onTaskAdded(text)` | A task was added (launcher, chat or schedule) | — |
| `onTaskDone(text)` | A task was marked as done | `flash("happy", 1500)` |
| `onReminder(kind, text)` | Something is due — `kind`: `"task"`, `"event"`, `"schedule"` (the mood also becomes `alert`) | — |
| `onBreak(minutes)` | Stretch-break reminder | — |
| `onTime(period)` | Time of day: `"morning"` (5–11), `"noon"` (11–13), `"afternoon"` (13–18), `"evening"` (18–22), `"night"`. Sent at start and when it changes; also in `this.period` | — |
| `onLauncher(open)` | The launcher opened / closed | — |

At night Mie falls asleep after 5 minutes without activity instead of 10. Chat events never include the
text of messages.

### Helpers you can use

| Helper | |
|---|---|
| `this.say(text, ms = 3000)` | Speech bubble above the cat (max 120 characters) |
| `this.sound(name)` | Play a Mie sound: `"mew"`, `"meow"`, `"done"`, `"reminder"`, `"event"` |
| `this.flash(mood, ms)` | Switch mood for a while, then go back |
| `this.text(value)` | Pick the user's language from `"text"` or `{ en, vi, zh, ja }` |
| `this.lang` | `"en"`, `"vi"`, `"zh"` or `"ja"` |
| `this.mood` | Current mood |
| `this.period` | Current time of day (see `onTime`) |
| `this.root`, `this.ctx` | The element to draw in; `{ lang, width, height }` |

## Rules of the sandbox

Skins run in a sandboxed frame so that a skin from someone else can't harm your computer:

- No access to Mie's data, Tauri, Claude or the file system.
- **No network**: scripts, styles, images, fonts and sounds can only come from the skin's own folder
  (relative URLs like `./sprite.png`). Remote URLs are blocked.
- `alert()`, popups, forms and navigation are blocked.
- Errors are shown in the cat picker, and Mie falls back to the default cat if a skin can't load.

## Tips

- Draw with SVG + CSS animations (like Mie and Ginger) for crisp results at any scale, or use a sprite
  sheet with `background-position` steps.
- In CSS, `transform-box: view-box` lets you use `transform-origin` in SVG coordinates.
- Respect `prefers-reduced-motion` if your animations are intense.
- Share a skin by zipping its folder. To install one, unzip it into the skins folder and press Reload.
