# Contributing to Mie Cat

Thanks for helping! Bug reports, translations, new tools and UI polish are all welcome.

## Development setup

1. Install [Node.js](https://nodejs.org/) 20+, [Rust](https://rustup.rs/) (stable, MSVC) and the
   [Tauri prerequisites for Windows](https://tauri.app/start/prerequisites/).
2. Optional: install [Claude Code](https://claude.com/claude-code) to test the chat.
3. Run:

   ```powershell
   npm install
   npm run tauri dev
   ```

   Frontend logs and JS errors from the cat window are printed to this terminal with a `[web]` prefix.

To work on the cat's look, open `http://localhost:1420/cat-lab.html` while `npm run dev` (or
`npm run tauri dev`) is running: it shows the drawn cat in every mood, with buttons and mouse tracking.
Shapes are in `src/cat/cat.ts`, colors and animations in `src/cat/cat.css`.

You can also preview the launcher UI in a normal browser at `http://localhost:1420/launcher.html` while
`npm run dev` is running — `src/api.ts` switches to mock data when Tauri is not available.

## Before opening a pull request

```powershell
npm test                 # Vitest: time-parser tests
npm run typecheck        # tsc
cd src-tauri
cargo fmt --check
cargo clippy --all-targets -- -D warnings
```

CI runs the same checks on Windows.

## Guidelines

- **Keep changes focused.** One feature or fix per pull request.
- **Translations.** UI strings live in `src/i18n.ts` (every language must have every key — TypeScript
  enforces this). Rust-side strings use the `tr!(en: …, vi: …, zh: …, ja: …)` macro
  (`src-tauri/src/i18n.rs`). Mie's system prompts are in `src-tauri/prompts/<lang>.md`.
- **Time parsing.** If you change `src/time/*.ts`, add cases to `src/time/timeparse.test.ts`.
- **Tools for Claude.** New tools go in `src-tauri/src/tools.rs` (definition + implementation). Anything
  that can change the system or run code must go through `approval::ask`. Describe tools in English.
- **Security.** Never insert untrusted text with `innerHTML`; use text nodes or `esc()`. Don't widen the
  Tauri capabilities or the CSP without a good reason. See [SECURITY.md](SECURITY.md).
- **Assets.** Only add assets with a license that allows redistribution, and credit them in
  [CREDITS.md](CREDITS.md).

## Cat skins

Skins are documented in [docs/addons.md](docs/addons.md). The SDK lives in
`src-tauri/addon-sdk/mie-sdk.js` and the example in `src-tauri/addon-sdk/examples/ginger/`; both are embedded
in the app and the example is copied to the skins folder on first run. If you change the message
protocol, update the SDK, `src/cat/plugin.ts` and the docs together.

## Adding a language

1. Add the language code to `Lang` / `LANGS` in `src/i18n.ts` and a full dictionary.
2. Add a parser in `src/time/<lang>.ts`, register it in `src/timeparse.ts`, and add test cases.
3. Add the variant to `Lang`, `normalize`, `set`, `lang` and the formatting helpers in
   `src-tauri/src/i18n.rs`, and a branch to every `tr!` call (the compiler will point them out).
4. Add `src-tauri/prompts/<lang>.md`.

## Reporting bugs

Please include your Windows version, Mie version / commit, what you did, what you expected and what
happened. For security issues see [SECURITY.md](SECURITY.md) instead.
