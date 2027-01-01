# Structure of the repository

Read this first when you are new here, person or AI agent. It says where things are, where a new thing goes and what
keeps the order. How the parts work together is in [ARCHITECTURE.md](ARCHITECTURE.md).

`npm run structure` checks this page: no source file over 600 lines, imports in one direction, every module on the
maps below, and no path in the documentation that does not exist. It is also one of the Vitest tests.

## The top level

| Folder | What is in it |
| --- | --- |
| `src/` | the window: Svelte 5 and TypeScript |
| `src-tauri/src/` | the application behind it: Rust |
| `src-tauri/tia-bridge/` | the C# worker that talks to TIA Portal ([README](../src-tauri/tia-bridge/README.md)) |
| `programs/` | ladder programs and maps that both sides read; `siec_pompowni.plcproj` is made by `scripts/pump_network/` |
| `scripts/` | checks, end-to-end test, licences, colours and icons of IBM Carbon, release |
| `docs/` | documentation; `docs/en/` has the English pages of documents that are Polish in `docs/` (`scripts/docs.test.ts` keeps both alike); `docs/release-notes/` has one file for each version, `docs/WINDOWS_HANDOFF.md` the work left for a Windows computer |
| `.github/` | instructions for Copilot; no checks run on GitHub |
| `.planning/` | plans and state of the GSD workflow |

## The window: `src/`

```
app  ──▶  features  ──▶  shared
```

`shared` knows nobody. A feature uses `shared` and only the features listed for it in `FEATURE_EDGES` of
`scripts/check-structure.mjs`. `app` puts everything together and nothing imports it.

| `src/app/` | |
| --- | --- |
| `App.svelte` | puts the parts of the window together |
| `shell/` | menu bar with the quick icons (`QuickAccess.svelte`), their commands (`commands.ts`), editor tabs, status bar, `ViewHost.svelte` (which view a tab shows), undo, the panel at the right side (`WatchDock.svelte`, `side.svelte.ts`: instructions and Watch) |
| `projects/` | project navigator and the window for a new project |
| `dialogs/` | About, Quit, unsaved changes, settings of the application (`SettingsDialog.svelte`) and of the shortcuts |
| `styles/` | global CSS in the look of IBM Carbon; variables in `base.css`, fonts in `fonts.css`, both themes in `carbon-themes.css` (generated), contrast settings of the system in `contrast.css`; `look.test.ts` checks colours, sizes and contrast |

| `src/features/` | |
| --- | --- |
| `audit/` | audit trail and its warnings |
| `diagnostics/` | logs and state of the engine |
| `docs/` | help for the instructions |
| `exercises/` | tasks with an automatic check; the tasks are in `exercises.json` |
| `export/` | the program as text for an AI chat |
| `github/` | the project on GitHub: signing in, versions, sending, fetching, history; `compare/`: two branches or versions side by side, also a block before and after a change (`ReviewDialog.svelte`) ([page](GITHUB.md)) |
| `hmi/` | 2D visualization: `drawing/` shows it, `editor/` changes it |
| `ladder/` | LAD editor: `components/` draws, `lib/editing/` is what the user does |
| `mcp/` | MCP server: clients, proposals, instructions for them |
| `memory/` | process image and memory allocation |
| `mirror/` | an imported TIA Portal project: `blocks/`, `data/`, `hardware/`, `printing/` |
| `modbus/` | Modbus settings and register map |
| `projects/` | actions on projects and files that menus and views share |
| `siemens/` | blocks, data blocks and tags of a ladder project for Siemens |
| `sim7/` | the simulated S7 CPU, its plant, signals and the bundled example; `trials.ts`: test scenarios, `recording.ts`: recordings, `why.svelte.ts`: why a coil is off, `watchList.ts`: watched variables in the project |
| `step7/` | editors of S7 blocks: LAD, FBD, STL, SCL, GRAPH and the interface; its parts are below |
| `symbols/` | PLC tags |
| `tia/` | transfer to TIA Portal and back |
| `updates/` | updates of the application |
| `plcopen/` | exchange with other tools over PLCopen XML |
| `watch/` | Watch / Force tables and the time chart |

### Paths of programming

Each kind of controller has a path of its own. Paths never import each other; what is common is in `shared/`.

| Path | Features | What it is |
| --- | --- | --- |
| A `ladder` | `ladder/`, `siemens/`, `watch/` | the simple ladder, the default one |
| B `step7` | `step7/`, `mirror/`, `sim7/`, `hmi/`, `tia/` | S7 blocks as in TIA Portal |

A path C is one more line in `PATHS` of `scripts/check-structure.mjs` and a feature with its editors. `npm run structure`
fails when one path imports another.

| `src/features/step7/` | |
| --- | --- |
| `BlockEditor.svelte`, `NetworkFrame.svelte` | the page of a block and the frame of one network |
| `model/` | instructions, operands and changes of a network without a window; `calls.ts`: calls after a new interface, `tags.ts`: tables of tags |
| `ladfbd/` | LAD and FBD: tree of a rung, edits, layout, drawing, conversion between the two |
| `sequence/` | GRAPH: chart, steps, actions, checks |
| `text/` | editor of STL and SCL: colours, hints, checks of syntax (`lint`) and types (`types`), folding (`fold`), values of the simulation, find and replace |
| `interface/` | table of the interface, of a data block, a data type and PLC tags |
| `desk/` | what is chosen, dragged and typed on the page; instructions and favorites |
| `session/` | drafts of the open blocks, their undo and the way into the project; `recovery.svelte.ts`: their copy on the disk, `review.svelte.ts`: before and after, `ask.ts`: questions before work is lost, `callers.ts`: calls in other blocks |

| `src/shared/` | |
| --- | --- |
| `components/` | `Button`, `FileButton`, `Tabs`, `Field`, `ModeSwitch` (edit or simulation), dialog, menu, icon, number field; `icons/` is generated from IBM Carbon |
| `i18n/` | Polish and English ([README](../src/shared/i18n/README.md)) |
| `ipc/` | `api.ts` has one function for each command, `events.ts` the events, `mock.ts` the stand-in for the browser, `mockTia.ts` the S7 example in it, `mockGithub.ts` a repository in it |
| `ladder/` | rules of LAD without a window: `elements/`, `address/`, editing, checks ([README](../src/shared/ladder/README.md)) |
| `lib/` | small helpers without a subject of their own |
| `project/` | programs, blocks and Watch tables as data |
| `samples/` | projects that the application brings along |
| `stores/` | state of the window; `settings.svelte.ts` has the settings of the application, `mainMeta.ts` what a project keeps beside its programs, `plc.svelte.ts` is the big one ([README](../src/shared/stores/plc/README.md)) |
| `types/` | types that mirror Rust, one file for each subject; import from `index.ts` |

## The application: `src-tauri/src/`

`foo.rs` is the entry of a module and says what it is for. Its parts are in `foo/`, its tests in `foo/tests.rs` and
`foo/tests/`.

| Module | What it does |
| --- | --- |
| `lib.rs`, `main.rs` | start; every Tauri command is registered in `lib.rs` |
| `commands.rs` | commands of the ladder simulator, one file for each subject in `commands/` |
| `fault.rs` | errors as a code with values; their words are in `src/shared/ipc/faults.ts` |
| `plcopen.rs` | projects as PLCopen XML; `plcopen/ways.rs` finds series and branches in a diagram |
| `plc/` | the ladder PLC: compiler, scan engine, memory, Modbus ([README](../src-tauri/src/plc/README.md)) |
| `s7/` | the simulated CPU of Siemens ([README](../src-tauri/src/s7/README.md)) |
| `tia/` | SimaticML and TIA Portal; `write/` makes files of changed S7 blocks ([README](../src-tauri/src/tia/README.md)) |
| `industrial_mcp/` | MCP server for AI clients ([README](../src-tauri/src/industrial_mcp/README.md)) |
| `github.rs` | projects on GitHub; the parts are listed in [GITHUB.md](GITHUB.md) |
| `audit.rs` | hash chain of actions |
| `keychain.rs` | secrets in the keychain of the system |
| `stamp.rs` | moments of time and their texts in files |
| `autostart.rs` | a project that runs without a user, asked for by the environment ([page](en/PUMP_NETWORK.md)) |
| `retain.rs` | values that such a project keeps over a restart |
| `policy.rs` | what the administrator of the computer has switched off |
| `storage.rs` | files that survive a crash: every save goes through it |
| `files.rs` | project files and the list of recent ones; `files/trust.rs` asks about paths that the user has not chosen, `files/exports.rs` writes workbooks, archives and old versions |
| `windows.rs` | folders and switches of Windows from the registry, not from the environment |
| `desktop.rs` | facts about the build, links, exports |
| `close_guard.rs` | closing with unsaved edits |
| `one_instance.rs` | one application for one data folder |
| `support.rs` | log files, records of crashes, the diagnostics package |
| `updates.rs` | updates from GitHub releases |
| `logbuf.rs` | log of the window |
| `xlsx.rs` | Excel workbooks |
| `dev_mcp.rs` | drives the real window in development, never in a release |

## Where does it go?

| You add | Put it here | And also |
| --- | --- | --- |
| a ladder instruction | `src/shared/ladder/elements/<name>/`, `src-tauri/src/plc/compiler/`, `src-tauri/src/plc/engine/` | [the recipe](#recipe-a-ladder-instruction) |
| a command of the backend | `src-tauri/src/commands/<subject>.rs`, or `commands` of `s7` or `tia` | [the recipe](#recipe-a-command) |
| a view | `src/features/<area>/` | `AppView` in `src/shared/types/`, `src/app/shell/ViewHost.svelte`, `src/app/shell/tabs.svelte.ts`, `src/app/shell/menus.ts` |
| an entry of a menu | `src/app/shell/menus.ts` | |
| a command with a shortcut or a quick icon | `src/app/shell/commands.ts` | its default keys for each system in `src/shared/lib/keymap.ts`; the settings show it by themselves |
| a button, tabs, a form field | `Button`, `Tabs`, `Field` in `src/shared/components/` | |
| a context menu | items as data, see `src/shared/components/menu.ts` | `ContextMenu.svelte` draws all of them |
| a colour or an icon | the lists in `scripts/carbon.mjs`, then `npm run carbon` | a colour of the application is a variable in `src/app/styles/base.css` |
| a text | `t("…")` in place | `src/shared/i18n/dictionary/<area>.ts` |
| state that several views need | a layer in `src/shared/stores/plc/`, or a store of the feature | |
| an exercise | `src/features/exercises/exercises.json` | the count and a wrong program in `src-tauri/src/plc/exercise/tests.rs` |
| an instruction of STEP 7 | `src-tauri/src/s7/lib/` | a test in `src-tauri/src/s7/tests/` |
| a tool for AI clients | `src-tauri/src/industrial_mcp/tools/` | `src-tauri/src/industrial_mcp/guide.md` and `docs/INDUSTRIAL_MCP.md` |
| a feature folder or Rust module | on the maps above | `FEATURE_EDGES` if it uses another feature |

### Recipe: a ladder instruction

1. Rust: a variant of `LadderElement` in `src-tauri/src/plc/compiler/program.rs` and its lowering in `compiler/lower.rs`.
   A new bytecode instruction goes to the **end** of the enum in `compiler/bytecode.rs`: exported bytecode counts by position.
2. Rust: what it does, in `src-tauri/src/plc/engine/`. Every fault is a `ScanError`, nothing panics. Tests for both.
3. Rust: its text in `src-tauri/src/plc/notation/`, so that AI clients can write it.
4. Window: the type in `src/shared/types/ladder.ts`, the folder with `definition.ts`, `glyph.svelte` and `index.ts`, one
   line in `src/shared/ladder/elements/_shared/registry.ts`.
5. Window: its fields in `src/shared/ladder/elementFields.ts`, addresses in `address/addressUsage.ts` and
   `address/addressMap.ts`, a key in `src/features/ladder/lib/shortcuts.ts`, a button in
   `src/features/ladder/components/LadderInsertToolbar.svelte`.
6. TIA Portal: `src-tauri/src/tia/export.rs` and `import.rs`, or a clear refusal.

The compiler of Rust and `npm run check` point at most of the places that are still missing.

### Recipe: a command

1. The function in Rust with `#[tauri::command]`. It returns `CommandResult<T>` and records changes in the audit trail.
2. Its name in `src-tauri/src/lib.rs` and in `src-tauri/src/commands/tests/registry.rs`, where it says whether it changes
   anything. A test fails while it is missing.
3. A function in `src/shared/ipc/api.ts`, and an answer in `mock.ts` if the browser needs one.

## Rules that keep it so

- **No god files.** Over 600 lines a file is split by responsibility, not cut in half: each part gets a name that says
  what it does. A class that grew is built in layers, as in `src/shared/stores/plc/`.
- Logic without a window goes into a `.ts` file with a test beside it (`x.ts`, `x.test.ts`). Components draw.
- A file begins with one sentence that says what it is for.
- No folder `utils`, no `misc`, no `helpers2`. If a thing has no place, the map is missing one: add it here.
- Generated files are not edited: `src/assets/third-party-licenses.json` (`npm run licenses`), `src-tauri/gen/`.
