---
last_mapped_commit: 64820c2a0f8fbc287048d51513832e4fdd7bb257
last_mapped_at: 2026-12-24
---
# Technology Stack

**Analysis Date:** 2026-12-24

## Languages

**Primary:**
- Rust (edition 2021, `rust-version = "1.88"`) - backend core: scan engine, bytecode compiler, process image, Modbus TCP slave, audit chain. Sources in `src-tauri/src/` and `src-tauri/src/plc/`. Crate `plc-ladder-sim` (lib `plc_ladder_sim_lib`) defined in `src-tauri/Cargo.toml`.
- TypeScript (`typescript` 5.9.3 in lockfile) - frontend logic. Sources in `src/`, config `tsconfig.json` (`strict: true`, `checkJs: true`, `types: ["vite/client", "node"]`).
- Svelte 5 (runes, `compilerOptions.runes: true`) - UI components in `src/` (entry `src/main.ts`, root `src/app/App.svelte`).

**Secondary:**
- HTML/CSS - `index.html` (Vite entry), `src/app/app.css`.
- JSON - program export/import (`export_program_json` / `import_program_json` in `src-tauri/src/commands.rs`), audit trail stored as JSON Lines.
- PLC program/bytecode artifacts under `programs/` (repo-local ladder program files; see `programs/` directory).

## Runtime

**Environments:**
- Desktop application via Tauri v2 (WebView host + Rust process). Frontend runs in the system WebView (WebKit on macOS/Linux, WebView2 on Windows).
- Frontend-only dev mode in a browser at `http://localhost:1500` with mock backend (`npm run dev`).
- Node.js: local toolchain observed v26.15.1; CI uses Node `20` in `.github/workflows/ci.yml` (`actions/setup-node@v4`) and `lts/*` in `.github/workflows/copilot-setup-steps.yml`. Docs require Node 20+ LTS (`docs/SETUP.md`).
- Rust: local toolchain observed cargo/rustc 1.97.1. CI uses `dtolnay/rust-toolchain@stable`. Minimum declared `rust-version` is 1.88. No `rust-toolchain` pin file present.

**Package Managers:**
- npm - `package-lock.json` present (lockfileVersion 3). Install with `npm ci`.
- Cargo - `src-tauri/Cargo.lock` present. Crate is in `src-tauri/`, not at repo root.
- Lockfiles: present for both ecosystems.

## Frameworks

**Core:**
- Tauri 2 (`tauri` 2.11.5 in `src-tauri/Cargo.lock`; `@tauri-apps/api` 2.11.1 and `@tauri-apps/cli` 2.11.4 in `package-lock.json`) - desktop shell, IPC commands, window management. Config: `src-tauri/tauri.conf.json` (identifier `com.plc-ladder-sim.pro`, window 1440x900, min 1024x700).
- Svelte 5.56.6 with `@sveltejs/vite-plugin-svelte` ^5.0.3 - frontend UI. Config: `svelte.config.js` (`vitePreprocess`).
- tokio 1.53.0 (`features = ["full"]`) - async runtime for the Modbus server and the scan task.

**Testing:**
- Vitest 4.1.10 - frontend unit tests, `src/**/*.{test,spec}.ts`, environment `node`. Config: `vitest.config.ts`. Coverage via `@vitest/coverage-v8` ^4.1.10 (scope: `src/features/ladder/lib/**`, `src/shared/lib/demoProgram.ts`).
- Rust built-in test harness (`cargo test --all-features`), coverage via `cargo llvm-cov` in CI. Test module example: `src-tauri/src/plc/water_tank_compile_test.rs`.
- svelte-check (`svelte-check` ^4.1.4) - type/a11y checking via `npm run check`.

**Build/Dev:**
- Vite 6.4.3 - frontend bundler and dev server. Config: `vite.config.ts` (dev port `1500`, `strictPort: true`, build targets `safari14` / `chrome105` for Windows, `envPrefix: ["VITE_", "TAURI_"]`).
- tauri-build 2 (build-dependency) - `src-tauri/build.rs`.
- esbuild (through Vite) for minification in production.
- TypeScript 5.9.3 - `tsconfig.json` extends `@tsconfig/svelte` ^5.0.4.
- `tokio-modbus` is the server-side Modbus library (see Key Dependencies).

## Key Dependencies

**Critical (Rust, `src-tauri/Cargo.toml`):**
- `tauri` 2.x - desktop framework and IPC (`#[tauri::command]` handlers in `src-tauri/src/commands.rs`, registered in `src-tauri/src/lib.rs`).
- `tokio-modbus` 0.16.1 (`default-features = false`, feature `tcp-server`) - Modbus TCP slave, used in `src-tauri/src/plc/modbus.rs` and `src-tauri/src/plc/modbus_map.rs`.
- `tokio` 1.53.0 - async runtime, `oneshot` channels and TCP listener.
- `serde` 1 / `serde_json` 1 - serialization for IPC payloads and program JSON.
- `sha2` 0.10.9 + `hex` 0.4 - SHA-256 hash chain for the audit trail (`src-tauri/src/audit.rs`).
- `parking_lot` 0.12, `dashmap` 6, `once_cell` 1 - shared state and locks.
- `thread-priority` 1 - scan thread priority control.
- `bincode` 1, `byteorder` 1 - bytecode serialization (`export_program_bytecode` / `import_program_bytecode`).
- `chrono` 0.4 (serde), `uuid` 1 (v4, serde) - timestamps and IDs in audit entries and symbols.
- `thiserror` 2, `anyhow` 1 - error types (typed `ScanError` for scan faults).
- `tracing` 0.1, `tracing-subscriber` 0.3 (env-filter, json, fmt), `tracing-appender` 0.2 - logging; in-app log buffer in `src-tauri/src/logbuf.rs`.
- `futures` 0.3.

**Critical (frontend, `package.json`):**
- `@tauri-apps/api` ^2.2.0 (runtime dependency) - `invoke` from `@tauri-apps/api/core` and `listen` from `@tauri-apps/api/event`, wrapped in `src/shared/lib/api.ts`.
- `svelte` ^5.19.0, `vite` ^6.0.7, `vitest` ^4.1.10, `svelte-check` ^4.1.4, `typescript` ^5.7.3.
- `@types/node` ^26.1.1 (dev).

**Infrastructure:**
- `@tauri-apps/cli` ^2.2.0 (dev) - `tauri dev` / `tauri build` (`package.json` scripts `tauri:dev`, `tauri:build`).
- `tauri-build` 2 - build script.
- No Tauri plugins are declared (`tauri-plugin-*` absent from `src-tauri/Cargo.toml`); `src-tauri/tauri.conf.json` has `"plugins": {}`.

**Security tooling:**
- `cargo-audit` (CI job `supply-chain` in `.github/workflows/ci.yml`).
- `cargo-llvm-cov` (CI job `coverage`).
- Dependabot - `.github/dependabot.yml`.

## Configuration

**Environment:**
- No runtime secrets or required `.env` file detected. `.gitignore` excludes `.env`, `.env.*` (except `.env.example`), `*.pem`, `*.key`, `secrets/`.
- Optional environment variables (`docs/SETUP.md`):
  - `RUST_LOG` - tracing filter, e.g. `info,plc_ladder_sim_lib=debug`. Read by `tracing-subscriber` `EnvFilter` in `src-tauri/src/lib.rs`.
  - `TAURI_DEV_HOST` - Vite HMR host; read in `vite.config.ts` (enables HMR on port 1421).
  - `TAURI_ENV_PLATFORM`, `TAURI_ENV_DEBUG` - read by `vite.config.ts` during Tauri builds.
- Audit trail location is resolved at runtime from Tauri `app_data_dir()` (`src-tauri/src/lib.rs`), file `audit_trail.jsonl`.

**Build:**
- `vite.config.ts` - frontend build and dev server.
- `svelte.config.js` - Svelte preprocessing and runes.
- `tsconfig.json` - strict TypeScript.
- `vitest.config.ts` - unit tests and coverage scope.
- `src-tauri/tauri.conf.json` - app identity, window, bundle (targets `all`, category `DeveloperTool`), CSP.
- `src-tauri/build.rs` - Tauri build hook.
- `src-tauri/Cargo.toml` - release profile: `lto = true`, `codegen-units = 1`, `opt-level = 3`, `strip = true`, `panic = "abort"`; dev profile `opt-level = 1`.
- `.editorconfig`, `.gitattributes`, `.vscode/` - editor and line-ending settings.
- Content Security Policy (`src-tauri/tauri.conf.json`): `default-src 'self'`; `connect-src 'self' ipc: http://ipc.localhost`; `script-src 'self'`; `style-src 'self' 'unsafe-inline'`.
- Tauri capabilities: `src-tauri/capabilities/` (identifier `default`, window `main`, permissions `core:default`, `core:event:default`, `core:window:default`).
- Safety/security posture: `#![forbid(unsafe_code)]` in `src-tauri/src/lib.rs` and `src-tauri/src/main.rs`.

## Platform Requirements

**Development:**
- Rust toolchain (rustup, >= 1.88 per `docs/SETUP.md`).
- Node.js 20+ LTS with npm.
- Tauri system dependencies:
  - macOS: Xcode Command Line Tools.
  - Linux (Debian/Ubuntu): `libwebkit2gtk-4.1-dev`, `librsvg2-dev`, `patchelf`, `libgtk-3-dev`, `libayatana-appindicator3-dev`, `libssl-dev`, `libxdo-dev` (see `docs/SETUP.md` and `.github/workflows/ci.yml`).
  - Windows: Visual Studio Build Tools (C++ workload), WebView2.
- Default Modbus port `5020` on `127.0.0.1` (non-privileged; see `docs/MODBUS.md`).

**Production / Distribution:**
- Desktop installers built by Tauri bundler: macOS (`aarch64-apple-darwin`, `x86_64-apple-darwin`), Ubuntu 22.04, Windows (`.github/workflows/release.yml`, matrix at lines 23-29).
- Artifacts: `src-tauri/target/release/bundle/` locally; release process in `docs/RELEASES.md`.
- Builds are unsigned open-source builds (see `docs/SETUP.md` troubleshooting).

---

*Stack analysis: 2026-12-24*
