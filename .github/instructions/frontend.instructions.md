---
applyTo: "src/**/*.ts,src/**/*.svelte"
---

# Frontend (Svelte 5 + TypeScript) instructions

## Structure

Where things go: [`docs/STRUCTURE.md`](../../docs/STRUCTURE.md). `shared` imports no feature; a feature imports only
those listed in `scripts/check-structure.mjs`; no file over 600 lines. Every text goes through `t("…")`
(`src/shared/i18n/README.md`).

## Framework

- **Svelte 5 runes** only (`$state`, `$derived`, `$effect`, `$props`). The app store
  is a class with `$state` fields (`src/shared/stores/plc.svelte.ts`). Use reactive
  collections from `svelte/reactivity` (e.g. `SvelteSet`) or reassign whole values —
  don't mutate a plain `$state` object and expect deep reactivity for external libs.
- Keep `npm run check` (svelte-check) at **0 errors and 0 warnings**.

## Instruction packages

Each IEC ladder instruction is a folder under `src/shared/ladder/elements/<name>/`:

- `definition.ts` — factory (`create`), category, labels, help. Pure data/functions.
- `glyph.svelte` — pure SVG graphic. **No store access, no click logic.**
- `index.ts` — re-exports.

Register the package with **one line** in `src/shared/ladder/elements/_shared/registry.ts`. NO and NC
are separate packages. `ElementType` (registry keys) excludes the `"parallel"` node.

## Rung model

- `Rung.elements` is `RungNode[]` = `LadderElement | { type: "parallel", branches }`.
  `Rung.or_branches` is the leading OR block (seal-in). Do series/parallel edits
  through the **pure, tested** helpers in `src/shared/ladder/ladderEdit.ts` rather
  than mutating arrays inline in the store.
- Coils belong on the output rail only — the store routes them there and blocks them
  from OR/parallel branches. Keep it that way.

## Labels & IPC

- Per-element symbolic labels (max 10 chars) live in `program.metadata["lbl:<id>"]`
  (display-only, round-trips through the backend). Use `plc.labelFor` / `plc.setElementLabel`.
- All backend calls go through `src/shared/ipc/api.ts`, which falls back to a mock when not
  running under Tauri (browser dev via `npm run dev`).

## Testing (Vitest)

Unit-test **pure logic** modules under `src/shared/` and beside each feature
(addresses, layout, edits, shortcuts). A Svelte component can be rendered to HTML
in the Node environment with `render` from `svelte/server` (see
`src/features/memory/MemoryView.test.ts`); such a test checks neither clicks nor
appearance, so those are left to type-checking and manual checks. The store can be
tested in the Node environment with `src/shared/ipc/api.ts` mocked; see
`src/shared/stores/plc.svelte.test.ts`.

```bash
npm run check   # svelte-check (0/0)
npm run test    # vitest
npm run build   # production build must succeed
```
