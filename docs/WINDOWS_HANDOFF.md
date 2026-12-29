# Work left for a Windows computer

**Status: OPEN** (written on 2026-12-29 on a Mac, for version 1.14.0; now for 1.15.0)

For the AI agent that works on Windows. The owner asked for this to be checked and finished **without supervision**: start
on your own, do the steps in order, repair what fails, and report in Polish at the end. On macOS and Linux there is nothing
to do here.

## What happened before

Version 1.14.0 is a large restructuring: small files instead of big ones, two languages, crash-safe saves, new
instructions, exercises and an S7 example. All checks passed on macOS. **None of it has run on Windows yet.** The Mac
published the release with its own installers only. It is not marked as the latest, because the signing key is on Windows.

Version 1.15.0 followed on the same day: block editors like TIA Portal (`src/features/step7`), value formats, the Carbon
look and shortcuts. It takes the place of 1.14.0 here; 1.14.0 needs no Windows installers any more.

## What you may do without asking

- Repair what fails on Windows, with a test, then commit and push to `main`.
- Finish release 1.15.0, or make 1.15.1 if a repair of the application was needed (step 5).

Everything else in [`AGENTS.md`](../AGENTS.md) still holds, above all the rules for TIA Portal and for plant data. No new
features. When a step needs the owner (a question of TIA Portal about access, a password, a missing key or licence),
do not work around it: write it in the table, go on with the other steps and name it in your report.

## Steps

| # | Step | Result |
| --- | --- | --- |
| 1 | Computer ready, `main` up to date | open |
| 2 | All checks | open |
| 3 | TIA bridge compiles | open |
| 4 | Application tried in its real window | open |
| 5 | Windows and Linux installers, release marked as latest | open |
| 6 | Tests with a running TIA Portal, comparison with PLCSIM | open, optional |

### 1. Prepare

```powershell
git switch main
git pull --ff-only
powershell -ExecutionPolicy Bypass -File scripts\setup-windows.ps1
```

If there are local changes that you did not make, leave them alone and tell the owner.

### 2. Checks

`pwsh scripts/ci.ps1` runs all of them. Look at these first when something fails, as they differ on Windows:

- `src-tauri/src/storage.rs`: replacing a file that exists or that another program holds open, and the backup beside it.
- `scripts/check-structure.mjs`: separators in paths.
- Line ends: `.gitattributes` keeps LF, also in `src-tauri/tia-bridge/`.
- Code behind `#[cfg(windows)]` in `src-tauri/src/tia/bridge.rs`, `src-tauri/src/tia/access.rs` and
  `src-tauri/src/desktop.rs`, which was never compiled after the split. Clippy sees it for the first time here.

Known on 2026-12-29: everything passes except the very last command, `cargo audit`. It names `zvariant`, `zvariant_derive`
and `zbus_names` (RUSTSEC-2026-0370 to 0372) as unmaintained. They are no vulnerabilities and come only into the Linux build,
through `rfd`. This does not stop the release. Look whether an update of `rfd` removes them; whether to accept them in
`src-tauri/.cargo/audit.toml` is for the owner to decide. Any other finding is new and has to be looked at.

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

Nothing in the application had to be changed: build from the tag, so that all installers have the same source.

```powershell
git fetch --tags
git checkout v1.15.0
pwsh scripts/release.ps1
node scripts/release.mjs publish
git switch main
```

The application had to be changed: raise the version to 1.15.1 as in [`RELEASES.md`](RELEASES.md), write
`v1.15.1.md` beside the other release notes, commit, push, run the same two scripts on `main`. Tell the owner that the Mac installers
of 1.15.1 are missing.

`-SkipLinux` leaves Linux out when WSL is not there. If `~/.tauri/plc-ladder-sim.key` is missing, stop this step:
never make a new key, installed applications would refuse every update.

Afterwards check that `gh release view` shows the new version as the latest and that its `latest.json` names
`windows-x86_64`. Then install it on this computer from the `-setup.exe` and start it.

### 6. Optional

- **Changed blocks back to TIA Portal, new in 1.15.0 and never tried with a real one.** On a copy of a project with blocks in
  LAD, FBD, STL, SCL and GRAPH: `tia_lab_blocks`, then once by hand in the window (*Więcej → Wyślij do TIA…*). Every block has to
  import, compile and come back equal. The worker was not changed for it, so TIA Portal does not ask for access again.
- `tia_lab_*` in `src-tauri/src/tia/tests/lab.rs`, only on a copy of a project and only when the owner is there to answer
  the question of TIA Portal.
- A comparison with PLCSIM as described at the end of [`COMPATIBILITY.md`](COMPATIBILITY.md).

## When you are done

Write each result in the table (date, what was checked, what is still open). When steps 1 to 5 are finished, set the status
at the top to **DONE**, commit and push. Agents skip this page from then on.
