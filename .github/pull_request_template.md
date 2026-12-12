## What does this change?

<!-- A short description, and the issue it fixes if any (e.g. "Fixes #12"). -->

## How was it tested?

<!-- Steps you followed, screenshots for UI changes. -->

## Checklist

- [ ] `npm test` and `npm run typecheck` pass
- [ ] `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` pass (in `src-tauri`)
- [ ] New UI text is added to **all** languages in `src/i18n.ts` (and `tr!` in Rust)
- [ ] No untrusted text inserted with `innerHTML`; capabilities / CSP unchanged, or the change is explained
- [ ] New assets are credited in `CREDITS.md` with a license that allows redistribution
