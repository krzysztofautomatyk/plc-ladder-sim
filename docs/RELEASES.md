# Releases & installers

Prebuilt installers for **Windows**, **macOS**, and **Linux** are produced by GitHub Actions and attached to [GitHub Releases](https://github.com/krzysztofautomatyk/plc-ladder-sim/releases).

## Download matrix (v1)

| Platform | Installer types |
|----------|-----------------|
| **Windows** | `.msi`, `.exe` (NSIS) |
| **macOS** | `.dmg` |
| **Linux** | `.deb`, `.rpm`, `.AppImage` |

Exact file names include the version, e.g. `PLC Ladder Simulator Pro_1.0.0_…`.

## How they are built

Workflow: [`.github/workflows/release.yml`](../.github/workflows/release.yml)

| Trigger | Effect |
|---------|--------|
| Run by hand (`workflow_dispatch`) | Installers in a **draft** release, which you check and publish |
| Pushed tag `v*` | Everything is built on GitHub and **published at once** |

The version comes from `package.json`, `src-tauri/tauri.conf.json` and `src-tauri/Cargo.toml`, which must agree. The text of the release is `docs/release-notes/v<version>.md`. The last job adds `SHA256SUMS.txt`.

macOS (Apple silicon and Intel) and Linux are built on GitHub. Windows is built on GitHub or on your own computer.

## Create a release (maintainers)

1. Raise the version in the three files above and in both lock files, write the release notes, and merge to `main`.
2. Start the workflow:

   ```bash
   gh workflow run release.yml -f windows_runner=plc-release   # Windows on this computer
   gh workflow run release.yml                                 # everything on GitHub
   ```

3. With `plc-release`, lend this computer for the Windows job:

   ```powershell
   pwsh scripts/local-runner.ps1 -Source C:\actions-runner
   ```

   `-Source` is a folder with the [GitHub runner](https://github.com/actions/runner/releases) and is needed only the first time. The script registers a runner for one job and removes it again. Do not leave a runner registered: the repository is public, and a pull request of a stranger could run its code on your computer.
4. Check the draft under [Releases](https://github.com/krzysztofautomatyk/plc-ladder-sim/releases) and press **Publish**. This creates the tag. The workflow sees that the release is there and builds nothing again.

## Unsigned builds (v1)

v1 installers are **not** Apple-notarized and **not** Windows Authenticode-signed unless maintainers add certificates later.

| OS | What you may see |
|----|------------------|
| macOS | Gatekeeper: “app can’t be opened” / unidentified developer → right-click → Open, or System Settings → Privacy |
| Windows | SmartScreen: “Windows protected your PC” → More info → Run anyway |
| Linux | Usually fine; mark AppImage executable: `chmod +x *.AppImage` |

## Local production build

```bash
npm install
npm run tauri:build
```

Output under `src-tauri/target/release/bundle/` (platform-specific subfolders: `dmg`, `msi`, `deb`, …).

## Auto-updater

Not enabled in v1.0. Future work may add Tauri updater + signed artifacts.
