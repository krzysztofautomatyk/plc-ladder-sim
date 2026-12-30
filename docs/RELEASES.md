# Releases & installers

Prebuilt installers for **Windows**, **macOS**, and **Linux** are built on the maintainer's computers and attached to [GitHub Releases](https://github.com/krzysztofautomatyk/plc-ladder-sim/releases).

## Download matrix (v1)

| Platform | Installer types |
|----------|-----------------|
| **Windows** | `.msi`, `.exe` (NSIS) |
| **macOS** | `.dmg` |
| **Linux** | `.deb`, `.rpm`, `.AppImage` |

Exact file names include the version, e.g. `PLC Ladder Simulator Pro_1.0.0_…`.

## How they are built

On the maintainer's own computers. Nothing runs on GitHub: there is no release or CI workflow.

| Script | Does |
|--------|------|
| `npm run verify` | The checks of every change (`scripts/checks.mjs`; `scripts/ci.ps1` installs what they need first) |
| `pwsh scripts/release.ps1` | Windows here, Linux in WSL, into a **draft** release |
| `node scripts/release.mjs build` / `upload` / `publish` | The single steps, also used on a Mac |

`build` refuses a commit that is changed or not on GitHub, runs all checks, compiles **without** the signing key in its environment and
gives the key only to the packing. It also writes `sbom_<version>.cdx.json`, the list of parts, with a VEX statement for every accepted advisory of
`src-tauri/.cargo/audit.toml`. The list and `SHA256SUMS.txt` have a signature of the update key beside them (`.sig`, minisign). On Windows it makes one more installer with WebView2 inside
(`-offline-setup.exe`). `upload` refuses a signature that was made for another version, and never replaces an installer of a published release. It reads
`latest.json` again before each change and looks at the end whether all packages of this computer are in it, so two computers can upload together.
In WSL the tests of Rust run again before the installers are made.
The compiler is fixed in `rust-toolchain.toml`.

The version comes from `package.json`, `src-tauri/tauri.conf.json` and `src-tauri/Cargo.toml`, which must agree. The text of the release is `docs/release-notes/v<version>.md`.

### Once

- **Signing key** `~/.tauri/plc-ladder-sim.key`. Its public half is in `tauri.conf.json`. Keep a copy in a safe place: without it, installed applications accept no further update. Never commit it. If it has a password, pass that in `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`.
- **Certificate for Windows** (when there is one): `PLC_SIGN_COMMAND` with the whole command and `%1` for the file, for example of `signtool` or
  Azure Trusted Signing. Then the application and its installers get an Authenticode signature. The variable stays on the computer: it names the account.
- **Linux (WSL)**: `wsl -d Ubuntu-22.04 -- bash scripts/setup-linux.sh`
- **Mac**: Node.js, Rust (`rustup target add aarch64-apple-darwin x86_64-apple-darwin`), `gh auth login`, and a copy of the signing key at the same place.

### A release

1. Raise the version in the three files and both lock files, write the release notes, merge to `main` and push.
2. On Windows: `pwsh scripts/release.ps1` (`-SkipLinux` for Windows only).
3. Check the draft, then `node scripts/release.mjs publish`. This creates the tag. It becomes the latest release when Windows, Linux and both Macs are in it;
   before that, installed applications of a missing system would show an error. `--incomplete` marks it anyway.
4. For macOS, whenever the Mac is on: check out the tag, then

   ```bash
   node scripts/release.mjs build
   node scripts/release.mjs upload
   node scripts/release.mjs publish
   ```

   This adds the Mac installers to the same release and to its `latest.json`.

### Advisories for versions that people have

`npm run advisories` asks osv.dev about the parts of every published release and tells what the VEX statement does not explain. `npm run verify` looks
only at the present code. Once a day, by a task of Windows:

```powershell
schtasks /Create /SC DAILY /ST 09:00 /TN "PLC advisories" /TR "cmd /c cd /d <repository> && npm run advisories > %TEMP%\plc-advisories.txt 2>&1"
```

### Checking a signature

The public key is `plugins.updater.pubkey` in `src-tauri/tauri.conf.json` (base64 of a minisign key). With [minisign](https://jedisct1.github.io/minisign/), after decoding
the key and the `.sig` from base64: `minisign -Vm SHA256SUMS.txt -x SHA256SUMS.txt.minisig -p plc.pub`.

### Starting on a computer without the signing key

`build --unsigned` and `upload --unsigned` make installers only. `publish` then does not mark the release as the latest
one, because installed applications would find no `latest.json` there. The computer with the key checks out the tag, runs
`pwsh scripts/release.ps1` and then `node scripts/release.mjs publish`, which makes it the latest once every system is there.

## Updates in the application

The application reads `latest.json` of the latest release at start and every six hours (Help → *Sprawdź aktualizacje…*; the user may switch the automatic check off). It tells about a newer version; the user downloads and installs it. A package whose signature does not match the built-in public key, or was made for another version than the announced one, is refused. An administrator can switch updates off: [DEPLOYMENT.md](DEPLOYMENT.md). Installing stops the simulation and is refused while there are unsaved edits. Versions up to 1.3.0 have no updater: the next version has to be installed by hand once.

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
