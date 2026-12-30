# Work left for a Windows computer

**Status: OPEN** (written on 2026-12-29 on a Mac, for version 1.14.0; now for the state after 1.15.0)

For the AI agent that works on Windows. The owner asked for this to be checked and finished **without supervision**: start
on your own, do the steps in order, repair what fails, and report in Polish at the end. On macOS and Linux there is nothing
to do here.

## What happened before

Version 1.14.0 is a large restructuring: small files instead of big ones, two languages, crash-safe saves, new
instructions, exercises and an S7 example. All checks passed on macOS. **None of it has run on Windows yet.** The Mac
published the release with its own installers only. It is not marked as the latest, because the signing key is on Windows.

Version 1.15.0 followed on the same day: block editors like TIA Portal (`src/features/step7`), value formats, the Carbon
look and shortcuts. It takes the place of 1.14.0 here; 1.14.0 needs no Windows installers any more.

After 1.15.0 the defects of an expert review were repaired on the Mac (`raporty/` on that computer, not in the repository; the list of
changes is in `.planning/quick/261229-ocena-10/SUMMARY.md`). They were to be version 1.16.0.
Its code and tests compile for Windows from the Mac without a warning (`cargo xwin clippy`), but **has never run there**.

**Decision of the owner on 2026-12-30: 1.16.0 is not published.** Its draft stays on GitHub, but it lacks the repairs of the 360 audit. The next
release is **1.17.0**, after steps 1, 2 and 4 of the plan in `.planning/quick/261230-wspolna-weryfikacja/PLAN.md`, which is done together with the owner.

## What you may do without asking

- Repair what fails on Windows, with a test, then commit and push to `main`.

Everything else in [`AGENTS.md`](../AGENTS.md) still holds, above all the rules for TIA Portal and for plant data. No new
features. When a step needs the owner (a question of TIA Portal about access, a password, a missing key or licence),
do not work around it: write it in the table, go on with the other steps and name it in your report.

## Steps

| # | Step | Result |
| --- | --- | --- |
| 1 | Computer ready, `main` up to date | **done 2026-12-29**: tools, signing key, WSL Ubuntu 22.04, TIA Portal V17 and V19 with Openness |
| 2 | All checks | **done 2026-12-30**: all ten pass. Repaired: the Rust test program did not link (`tauri-build` 2.8 links the resources itself). Long run of 3600 s: 215 958 of 216 000 scans, 1 931 200 answers, private memory 3.3 to 3.4 MB from start to end. All ten pass again on 2026-12-30 with the changes after 1.16.0 (commit `40bb4f6`), without a second long run |
| 3 | TIA bridge compiles | **done 2026-12-29**: V17, V18, V19, each with and without `HMI`, no warning |
| 4 | Application tried in its real window | **done 2026-12-29** at a scale of 175 % (not 125 or 150 %), WebView2 159: every point of the list. The first exercise was passed with its built-in solution, not drawn by hand |
| 5 | Windows and Linux installers, release marked as latest | **Windows done 2026-12-30**, draft v1.16.0 of commit `b123610`: `-setup.exe` and `.msi` with `.sig`, offline installer (292 MB, not 130), parts list. In a Windows Sandbox without network and WebView2 the offline installer works; 1.16.0 over 1.10.0 keeps projects, settings and all 29 audit entries. **Open:** Linux (WSL needs `scripts/setup-linux.sh` with the password of the owner, and Node.js 22.12), the files of the Mac, publishing, and the update offered by an older version afterwards |
| 6 | What is new since 1.15.0 and differs on Windows | **checked 2026-12-29**, zoom at 175 %. Open: links to web pages, and the GitHub token after an update (needs the sign-in of the owner) |
| 7 | Tests with a running TIA Portal | open, needs the owner |
| 8 | Comparison with PLCSIM | open, needs a licence |
| 9 | Certificate for the installers | open, needs the owner |
| 10 | Accessibility with NVDA | open, NVDA is not installed on this computer |

### 1. Prepare

```powershell
git switch main
git pull --ff-only
powershell -ExecutionPolicy Bypass -File scripts\setup-windows.ps1
```

If there are local changes that you did not make, leave them alone and tell the owner.

### 2. Checks

`pwsh scripts/ci.ps1` runs all of them (the list is in `scripts/checks.mjs`). Look at these first when something fails, as they differ on Windows:

- `src-tauri/src/storage.rs`: replacing a file that exists or that another program holds open, and the backup beside it.
- `scripts/check-structure.mjs`: separators in paths.
- Line ends: `.gitattributes` keeps LF, also in `src-tauri/tia-bridge/`.
- Code behind `#[cfg(windows)]` in `src-tauri/src/tia/bridge.rs`, `src-tauri/src/tia/access.rs` and
  `src-tauri/src/desktop.rs`, which was never compiled after the split. Clippy sees it for the first time here.

On the Mac all of them pass, `cargo audit --deny warnings` too. Then the long run, in a second terminal while nothing else works:

```powershell
$env:PLC_SOAK_SECONDS = 3600
cargo test --release --manifest-path src-tauri/Cargo.toml --lib soak -- --ignored --nocapture
```

It fails when the clock of the scan is off by more than 5 %. The test also reads the memory of its process.

### 3. TIA bridge

`TiaBridge.cs` was split into the parts in `src-tauri/tia-bridge/`. Joined, they are byte for byte the source of before
the split, but the compiler has not seen them. Join them in the order of `SOURCE` in `src-tauri/src/tia/bridge.rs` into a
file outside the repository and compile it the way `worker` does there, once for each library that is installed (V17, V18,
V19, all three come with V19), each with and without `HMI`. This opens no TIA Portal and asks for no access. Without an
installed TIA Portal, write "not possible here" in the table.

### 4. The real window

`npm run tauri:dev`, then: a new project saved, closed and opened again; both languages; menus at 1024×700 and at a
Windows display scale of 125 % or 150 %; *Pomoc* → the S7 example runs; the first exercise can be solved and passes. In the S7 example
also: a LAD, FBD, STL and GRAPH block opened and edited, an instruction dragged into a network, live values switched
between decimal, hexadecimal and binary, F5 and Shift+F5.

### 5. Release

Raise the version to 1.17.0 as in [`RELEASES.md`](RELEASES.md), write its notes in `docs/release-notes/`, commit and push. Then:

```powershell
pwsh scripts/release.ps1
```

It builds from the commit, runs all checks first and leaves a draft. Look at these, as they are new and were never run on Windows:

- `tauri build --no-bundle` followed by `tauri bundle` with the key: every `.exe` and `.msi` has a `.sig` beside it.
- `…-offline-setup.exe` is there, about 130 MB larger, and installs on a computer without WebView2 and without a network (a Windows Sandbox).
- `sbom_1.17.0.cdx.json` and `SHA256SUMS.txt` are in the draft, each with its `.sig`.
- Linux in WSL needs `scripts/setup-linux.sh` first: on 30 December this computer had no Rust and no WebKit there, so the tests of Rust have not run on Linux.

If `~/.tauri/plc-ladder-sim.key` is missing, stop this step: never make a new key, installed applications would refuse every update.
`-SkipLinux` leaves Linux out when WSL is not there. The release becomes the latest only when the Mac has added its files; tell the owner.

Before publishing: install 1.10.0 (the latest release on GitHub on 29 December), install the new `-setup.exe` over it, and check that projects, settings and the audit trail are
still there. After publishing: an installed older version has to offer the new one and install it.

### 6. New since 1.15.0

| What | How to check it on Windows |
| --- | --- |
| One copy at a time | start the application twice: the second one says so and ends |
| Log and crashes | `%LOCALAPPDATA%\com.plc-ladder-sim.pro\logs\simulator.log` grows; end the application in the Task Manager and look whether the last lines are there |
| **Pomoc → Zapisz diagnostykę…** | the ZIP opens in Explorer and does not contain the name of the user (search in all its files) |
| Policy | `%ProgramData%\PLC Ladder Simulator Pro\policy.json` with `{"updates": false}`: the check says that the administrator has switched it off. Remove it afterwards |
| Policy in the registry | as an administrator `updates` = 0 (`REG_DWORD`) in `HKLM\SOFTWARE\Policies\PLC Ladder Simulator Pro`: the same answer. Remove the key afterwards |
| Paths of TIA Portal | open a `.plcproj` of somebody else and read its import again with TIA Portal closed: a window asks before the project file is opened |
| Worker for TIA Portal | put an empty `TiaBridge.exe.config` beside `TiaBridge.exe`: the worker is made again and TIA Portal asks for access. End of a reading after 15 minutes without an answer leaves no `Siemens.Automation.Portal.exe` |
| Second start | with the window minimized: it comes to the front, and no message is shown. While the first one hangs, the message is shown after 2 seconds |
| Closing | with a running simulation, Modbus and MCP: the process is gone within about 3 seconds, and the last lines of `audit_trail.jsonl` are of this session |
| Seal of the audit log | `audit_trail.seal.json` is there after the first start. With the application closed, delete the last line of `audit_trail.jsonl`: the next start leaves an `AUDIT_END_WARNING` |
| Zoom of the window | Ctrl `+`, Ctrl `-`, Ctrl `0`, also at a Windows scale of 150 %, and after a restart |
| Files and folders | “Pokaż w folderze” and links open: `explorer.exe` and `rundll32.exe` are now started by their whole path |
| GitHub token | signed in before the update means signed in after it: the library for the Credential Manager is used directly now |
| Narrow window | at 1024 px Watch / Force is a strip at the right edge and opens over the editor |

### 6b. New on 30 December

| What | How to check it |
| --- | --- |
| PLCopen XML | **Plik** → export a project with SR, LIMIT, CTUD and a branch, open the file in CODESYS and in the OpenPLC Editor, and read it back here. Only the schema and the way back were tried |
| Type warnings and values in SCL | run the S7 example, open *Statistics* for editing, put the mouse on a variable: the value moves with the simulation |
| Plant in tables | S7 example → Instalacja → **Edytuj opis**: rename a track, apply, and run the line |
| Exercises | the machine moves with the running PLC; the progress is still there after a restart; the CSV opens in Excel with Polish letters |

### 7. TIA Portal

Only on a copy of a project, and only when the owner is there to answer the question of TIA Portal about access.

- **Sending blocks back** (new in 1.15.0, never tried): on a project with blocks in LAD, FBD, STL, SCL and GRAPH run `tia_lab_blocks`, then once by hand
  (*Więcej → Wyślij do TIA…*). Every block has to import, compile and come back equal.
- **The export after the repair of 29 December:** a program of the simple editor and an S7 example, both exported, imported and compiled without an error.
- **Numbers of 32 bits, CTUD and CONVERT** (new on 30 December; the files pass the schemas of V19, but no TIA Portal has imported them): a program with
  `MATH`, `MOVE` and `CMP` of DINT and REAL in `%MW` and `%DB1.DBW`, a `CONV` and a `CTUD` with `zero=`. Export, compile, import back, compare.
- **The first `LIMIT` of a block** whose version comes from another block: send it with `tia_lab_blocks` or by hand and compile.
- **A project of several people (Multiuser):** import into a local session and see that it is saved.
- An import with an error of the compiler: one Undo in TIA Portal takes all of it back.
- The other `tia_lab_*` tests in `src-tauri/src/tia/tests/lab.rs`.
- V17, V18 and V20 have never been tried. With one of them installed, repeat the first point and add the result to [`TIA_PORTAL.md`](TIA_PORTAL.md).

### 8. PLCSIM

This decides whether anybody may be told that the simulator behaves like an S7-1500. Write one small program for each line, run it with the same inputs in both,
and put version, date and result into [`COMPATIBILITY.md`](COMPATIBILITY.md):

1. TON, TOF, TP, TONR: `ET` and `Q` when `Q` is read several times in one cycle, `PT` changed while it runs, `IN` for one cycle only.
   TP: `IN` off and a new `PT` in the middle of the pulse. TONR: its call skipped (in an `IF`) for a second while `IN` was 1, with `ET` read every cycle.
2. CTU, CTD, CTUD at −32 768 and 32 767, `R` together with `LD`.
3. INT, DINT: overflow, division by zero with and without `ENO`, `Int := Real` with 2.5, 3.5 and 40 000.0.
4. Edges: `R_TRIG` in the first cycle with the input already on.
5. A cyclic OB of 100 ms with a phase offset of 30 ms, next to an OB1 of 10 ms: number of starts in 10 s.
6. A wrong array index with and without OB121, on an S7-1200 and an S7-1500.
7. GRAPH: a branch, `Interlock`, `Supervision`, the actions N, S, R, D, L and the three modes.
8. STL: `SLW`, `SRW` with counts over 16, `L`/`T` with a pointer, `RLO` after `=`.

### 9. Certificate

With a certificate for signing code (the owner buys it; Azure Trusted Signing or an OV certificate), set the variable
`PLC_SIGN_COMMAND` (see [`RELEASES.md`](RELEASES.md#once)), build, and check the installers and the installed `.exe` with `Get-AuthenticodeSignature`. Never put a password or a certificate into the repository.

### 10. NVDA

With NVDA and without a mouse: start the first exercise, add a network, put in two contacts and a coil, start the PLC, change an input in Watch, hear the state of
the contact, open and close the messages, change the width of the Watch panel with the arrow keys. Write down where one gets stuck.

Since 30 December the drawings speak through one region in `App.svelte`. Listen that each of them says one sentence for one key, and none twice:

- a block of S7 in LAD and in FBD: the arrows, Shift+F9 (connect to…), the menu key;
- a sequence of GRAPH: the arrows, Enter, Alt with an arrow;
- the visualization while it is edited: Page Down, the arrows, Alt with an arrow; and while it is used: a group of signals with the arrows;
- the plant: a carrier with Enter, then the track and the place;
- the chart of Watch: ← and →; a button that writes while it is held, with Space.

Change the language in the menu with the reader on: the focus stays. Then the scale of Windows at 125 % and 150 %: the messages and the clock stay in the window.

## When you are done

Write each result in the table (date, what was checked, what is still open). When steps 1 to 6 are finished, set the status
at the top to **DONE**, commit and push. Agents skip this page from then on.
