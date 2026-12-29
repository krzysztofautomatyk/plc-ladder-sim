---
mode: agent
description: "Scaffold a new IEC ladder instruction package (definition + glyph + registry)."
---

# Add a new ladder instruction

Add a new IEC ladder instruction named `${input:name:e.g. shift_left}`.

Follow the recipe "a ladder instruction" in [`docs/STRUCTURE.md`](../../docs/STRUCTURE.md) step by step, and mirror the
closest existing instruction in `src/shared/ladder/elements/`. The glyph is only a picture: no store, no clicks.
Give its texts entries in `src/shared/i18n/dictionary/ladder.ts`.

Then run the full quality gates and report results:
`npm run check && npm run test && npm run structure && npm run build`, and in `src-tauri/`:
`cargo fmt --all -- --check && cargo clippy --all-targets --all-features -- -D warnings && cargo test --all-features`.

Keep the change surgical and consistent with the surrounding code.
