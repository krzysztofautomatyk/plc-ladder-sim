# Security Policy

## Supported versions

| Version | Supported |
|---------|-----------|
| 1.x     | Yes       |

## Reporting a vulnerability

Please **do not** open a public GitHub issue for security-sensitive reports.

Prefer one of:

1. GitHub **private security advisory** on this repository (if enabled)
2. Contact the maintainers via the email listed in the repository profile / About section

Include:

- Affected version / commit
- Reproduction steps
- Impact assessment (e.g. local file access, network exposure)

We aim to acknowledge reports within a reasonable time and coordinate disclosure.

## Scope & known characteristics

This application is a **desktop ladder-logic simulator** with an optional **Modbus TCP slave** for lab / training / SCADA integration demos.

- Default Modbus bind is **127.0.0.1:5020** (non-privileged) and Modbus writes are disabled until explicitly enabled. Treat it as a **lab service**, not a hardened field device.
- The audit log hash chain has no key: whoever can write to the file can rewrite it with new hashes, and the app will not notice. See [Audit log](./docs/ARCHITECTURE.md#audit-log) for what the check finds.
- The optional [industrial MCP server](./docs/INDUSTRIAL_MCP.md) is off until the user starts it in the window, needs a client with a token, listens on `127.0.0.1` only and by default changes nothing by itself: a program from an AI client is loaded only when the user applies it. Only a client with the separate access `operator` changes the simulation and start values in the app without asking; each change has an audit entry, and none reaches a real PLC or TIA Portal. The connection is not encrypted, so do not forward its port.
- [Projects on GitHub](./docs/GITHUB.md): nothing is sent without a click of the user. The token is kept in the keychain of the system, never in a file or a log, is not handed to the window after signing in, and goes only to `https://github.com` and `https://api.github.com`. A new repository is private unless the user chooses otherwise. Whoever has access to a repository sees the whole project, also an import from TIA Portal in it.
- Import/export uses browser file APIs; the default Tauri capability profile does **not** grant broad native filesystem read/write permissions.
- Prebuilt installers from GitHub Releases are **unsigned** in v1.0 (no Apple notarization / Windows Authenticode unless maintainers add certificates later). Operating systems may show trust warnings.

## Dependency advisories

Dependency vulnerabilities are fixed by updating the dependency. Accepted Rust warnings are listed in `src-tauri/.cargo/audit.toml`, each with `Fix`, `Reason` and `Review` notes. The list is reviewed on every Tauri update and before a release, and an entry is removed once its crate is gone from `Cargo.lock`.

CI runs `cargo audit --deny warnings`, so a new advisory or a yanked crate version can fail an unrelated pull request. This is intentional.

CI also runs `npm audit`, which fails on any npm vulnerability.

## Safety disclaimer

**This software is not a certified PLC, safety controller, or medical device.**  
It is **not** certified under IEC 61508, IEC 62304, ISO 13485, or similar standards.  
Do **not** use it as the sole control path for machinery, process safety, clinical, or other life-critical systems.
