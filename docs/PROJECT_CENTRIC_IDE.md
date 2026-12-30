# Project-Centric IDE Upgrade

This document describes the project-centric architecture, `.plcproj` lifecycle,
persistence and the premium Light/Dark shell added to **PLC Ladder Simulator Pro**.

## 1. Project model

Each project has a stable `ProjectId` (`prj_…`) and independent data:

| Part | Model |
|------|-------|
| PLC Programs | Ordered units with one mandatory `Main` (`kind: "main"`) and any number of user programs (`kind: "program"`) |
| Watch / Force tables | Many tables per project (`WatchTable[]`), each with 1–10 columns (default 4), groups, palette and stable tag references |
| Modbus Register Map | Exactly one `ModbusMapSnapshot` per project |
| PLC Tags | `PlcSymbol[]` with stable tag ids |
| Memory Allocation | `MemoryConfig` |
| Layout | Theme / dock state / split / watch mode; runtime memory values are kept separate (`seeds` are configuration; live `MemorySnapshot` is runtime state) |

### Main and real user programs

`Main` is the non-removable entry point and is not callable from user programs.
Every unit carries an ordered `calls: string[]`; `Main` calls user programs such
as `Transport`, `Operator` and `Auxiliary` in order. A program executes its own
rungs and then its called programs.

Before the engine is loaded the graph is validated in
`src/shared/project/projectPrograms.ts`:

- missing `Main`;
- unknown call targets;
- calls into `Main`;
- duplicate calls;
- any cycle, including self-calls (`A → B → A`).

Valid graphs are flattened deterministically into one ladder program (the real
Rust engine runs the combined bytecode); rung source mapping lets compile
errors point back to the original network. Invalid graphs refuse RUN/DOWNLOAD
and are surfaced on `Main`, the program tree and the Program Calls dialog.

Starter projects (`src/shared/samples/sampleProjects.ts`) include **Transport 5
Stations** (`Main → Transport, Operator, Auxiliary`) and **Demo Start Stop**.
Projects migrated from v1 become `Main → original program`.

### Stable variable references

Watch items store an optional `tagId` next to the display address. The Watch /
Force view resolves the current tag address/name/comment through `tagId`, so a
renamed or moved tag keeps its reference. Existing address-only items still
work; legacy v1 project files are migrated on load.

## 2. Project navigator

- The navigator shows **only the open project**. Other projects are in **File → Opened before**, the one opened
  last on top; **All projects…** has the whole history with search, rename, duplicate and delete.
- **Active project tree** contains only: PLC Programs (`Main` + user programs),
  Watch / Force Tables, the single Modbus Register Map, PLC Tags, Process Image
  and Memory Allocation.
- `Online`, `Tools`, `Math Operations`, `Modbus TCP`, `MCP AI`, `Audit Trail`
  and `Logs` were removed from the tree. Their backend mechanics remain; the
  Diagnostics view and MCP AI are reachable from the menu/toolbar independently.
- No extra vertical navigation bar: navigator, editor tabs, docked Watch/Force
  and status bar form the shell.

## 3. Premium UI and themes

Central design tokens in `src/app/styles/base.css` define Light, Dark and System themes
(`data-theme` + `prefers-color-scheme`), system fonts, 4/8 px spacing, subtle
separators, consistent SVG icons (`src/shared/components/Icon.svelte`), tooltips
and keyboard shortcuts.

The icons before the menu are the quick access. Their tooltip gives the name, the state and the shortcut:

| Command | macOS | Windows | Linux |
|---|---|---|---|
| Start PLC / Stop PLC | `⌘R` / `⇧⌘R` | `F5` / `Shift+F5` | `F5` / `Shift+F5` |
| New, Open, Save, Save As | `⌘N`, `⌘O`, `⌘S`, `⇧⌘S` | `Ctrl+N`, `Ctrl+O`, `Ctrl+S`, `Ctrl+Shift+S` | as Windows |
| Undo / Redo | `⌘Z` / `⇧⌘Z` | `Ctrl+Z` / `Ctrl+Y` | `Ctrl+Z` / `Ctrl+Shift+Z` |
| Watch panel, Modbus TCP, MCP AI | `⇧⌘W`, `⇧⌘M`, `⇧⌘A` | `Ctrl+Shift+W`, `M`, `A` | as Windows |
| Register map, Diagnostics, Import / Export | `⇧⌘K`, `⇧⌘G`, `⇧⌘X` | `Ctrl+Shift+K`, `G`, `X` | as Windows |
| Help, Keyboard shortcuts | `F1`, `⌘,` | `F1`, `Ctrl+,` | as Windows |

**Tools → Keyboard shortcuts…** (also under the gear of the navigator) changes them, for each system apart. The choice is
kept on this computer. Keys that type text, belong to the system or to another command are refused.

Ladder editor (LAD), edit mode:

| Action | How |
|---|---|
| Select | Click; `Shift`+click for more; arrows walk; `⌘/Ctrl+A` all |
| Move | Drag to a green mark, also into a branch or another network; `⌥/Alt`+arrows |
| Clipboard | `⌘/Ctrl+X`, `C`, `V`, `D` (duplicate), `Delete`; elements and whole networks, also between programs |
| Properties | Double click or `Enter`; `F2` edits the address on the diagram |
| Insert | Toolbar click or drag, or its key; `O` adds a parallel branch, `N` a network |
| Menu | Right click on an element or network, or `⋯` in the network header |
| Type a network | `Tab` and `Shift+Tab` go between its addresses; text after an address (`I7 Krancowka`) creates the tag |
| Ready networks | `G`: built-in ones and your own, saved in the workspace file; addresses are chosen before inserting |
| Copies on the next addresses | `⇧⌘/Ctrl+D` |
| Replace an address | `⇧⌘/Ctrl+F`: shows every place first; the Modbus map is not changed |
| Watch | `A`, or drag the element onto a Watch group |
| Why is it off? | `?`: names what blocks the element, with links to the coils behind it; also in simulation |

Pasted timers and counters get free numbers. Faults that the compiler would
refuse are marked on the element while editing; **Błędy** jumps to the next one.

Layout: quick icons (New, Open, Save, Undo/Redo, Start/Stop PLC, Watch/Force, Modbus TCP,
MCP AI, Modbus Map, Diagnostics, Import/Export, Demo, Help) and menu (File, Edit, View, Project, Tools,
Communication, Help) in one bar · Project Navigator · editor tabs · docked/floating Watch/Force ·
status bar with the cycle time. Light and Dark screenshots are in
[`docs/screenshots/ide-light.png`](screenshots/ide-light.png) and
[`docs/screenshots/ide-dark.png`](screenshots/ide-dark.png).

### Watch / Force panel

The existing compact grid layout is preserved and recoloured with the new
tokens. It supports many tables, groups, editable **Edycja / Praca** modes,
**1–10 columns** (`WatchColumns = 1…10`, `WATCH_COLUMN_CHOICES`), resizable
columns, palette, RO/RW access and bit write modes. Every section header has a
`⋯` menu with **Pokaż / Ukryj** (plus move/delete in edit mode). The panel can
be docked, undocked as a draggable/resizable floating window, hidden and
restored from the toolbar or View menu; state is persisted in the project
layout.

**Wykres** shows up to 16 signals over the last 2 to 60 seconds. The engine
records them on every scan, so a one-scan pulse is not lost. It keeps 12,000
scans: 4 minutes at 20 ms, 1 minute at 5 ms. The choice of signals is not saved
in the project, and the browser preview has no samples.

> Per explicit user direction, the Monitor/Force Mode switcher is not shown in
> the Watch/Force UI; the classic Edycja/Praca modes and direct controls are
> kept. The backend process-image force primitives added for typed overrides
> remain tested in Rust code but are not exposed in the frontend or as a UI mode.

### Ladder editor and engine

Existing ladder editing and the Rust scan engine are unchanged in semantics.
Symbol geometry, network/spacing tokens, function-block styling and TON/contact/
coil power-flow colours were adapted to the theme tokens; the program toolbar
adds 50–200% zoom controls with reset, and the ladder canvas scrolls independently
of the fixed toolbars. Power flow still comes from the backend runtime
(`active_elements` / process image). No OB1/FC/FB visible labels remain.

## 4. Persistence and lifecycle

`.plcproj` is JSON with `schema: "plc-ladder-sim-project"`, `version: 2` and
`format: "plcproj"`; `version: 1` files migrate on parse (`parseProjectFile`,
`projectPrograms.ts`). Current save/export writes v2 with `id`, `programs`,
`mainProgramId`, Watch tables (including `tagId`), the single Modbus map, tags,
memory config, seeds and layout. A project with a higher `version` is refused, because saving
it would drop what this version does not know; in the workspace it is kept unread.

| Action | Entry points | Notes |
|--------|--------------|-------|
| New | menu / toolbar / navigator | adds a new independent blank project (`Main → Program_1`) without destroying the current one |
| Open | File menu / Open / navigator | `.plcproj` / JSON file input |
| Save | toolbar / `⌘S` | commits drafts, writes app-data project + workspace |
| Save As | File menu / `⇧⌘S` / Import-Export | downloads `.plcproj` |
| Close | File menu | closes active project view; it stays in the workspace and in the history of the File menu |
| Duplicate | project context menu / menu | copies all programs/tags/tables/map with a new ProjectId |
| Import / Export | File menu / Import-Export | project `.plcproj` and program JSON/bytecode |
| Auto Save | 15 s timer (toggle in settings/View) | commits dirty drafts and saves when dirty |
| Backup / crash recovery | backend `desktop.rs` | atomic temp-write+rename; previous file copied to `.bak`; damaged/missing primary falls back to valid backup |

Workspace catalog (`workspace.json` in app data, browser fallback
`localStorage`) stores all projects, when each was opened last, the last project and the theme, written
atomically with the same backup mechanism.

## 5. Backend additions

- `PlcMemory` typed force registry (`set_force`, `release_force`,
  `release_all_forces`, `forces`): bounds/value validation, whole-word and
  bit-level overrides, coherent snapshot overlay, no scan-path panics. Commands
  `set_force_value`, `release_force_value`, `release_all_forces`, `get_forces`
  are registered and audited.
- `desktop.rs`: `save_atomic` / `load_with_recovery` with one-generation `.bak`;
  `save_workspace_file` / `load_workspace_file` commands.
- Security defaults untouched: localhost-bound Modbus, writes disabled until
  enabled, CSP and minimal Tauri capabilities, SHA-256 audit chain format and
  startup verification, `#![forbid(unsafe_code)]`, clippy denies unwrap/expect/
  indexing in backend modules.

## 6. Verification

- Unit/integration: `npm run test`, `npm run check`, Rust `cargo test/clippy/fmt`.
- Automated E2E: `npm run test:e2e` (Playwright Core + system Chrome/Chromium,
  builds and serves the production bundle): project switching/isolation/persist,
  Main entry point, cycle detection/refusal/fix, Watch/Force Edycja–Praca,
  1–10 columns, section `⋯` Pokaż/Ukryj menu, dock/float/hide, Light/Dark/System
  themes.

See [`docs/QUALITY_REPORT.md`](QUALITY_REPORT.md) for commands, test counts,
security/performance measurements, browser screenshots and the before/after
score.
