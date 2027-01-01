# Security Policy

## Supported versions

Only the newest 1.x release gets fixes. An update is the fix.

## Reporting a vulnerability

Please **do not** open a public issue. Use **Report a vulnerability** on the
[Security page](https://github.com/krzysztofautomatyk/plc-ladder-sim/security) of the repository, or the contact of the profile
if the button is not there. Say which version, how to repeat it and what it leads to. Never send data of a real plant.

## What happens with a report

These are targets of a small project, not a contract.

| Step | Target |
|------|--------|
| Answer that somebody has read it | 3 working days |
| Assessment: affected versions, severity (CVSS), a way around it | 10 working days |
| Fix for a critical or high one | 30 days |
| Fix for the others | 90 days |
| Security advisory with credit to the finder | together with the fix |

Order of the work: repeat it in a test, fix it, look for the same mistake elsewhere, `npm run verify`, release, publish the advisory, tell
the finder. If a vulnerability is **actively exploited**, the advisory with a way around it comes at once, before the fix.

**EU Cyber Resilience Act.** Since 11 September 2026 a manufacturer that sells a product with digital elements has to report an actively
exploited vulnerability to its CSIRT and ENISA: an early warning within 24 hours, a notification within 72 hours, a final report within
14 days after a fix is there. Whether and in which role this applies to this project has to be decided by its owner with a lawyer before it is sold.

## Scope & known characteristics

This application is a **desktop ladder-logic simulator** with an optional **Modbus TCP slave** for lab / training / SCADA integration demos.

- `PLC_SIM_AUTOSTART` is an opt-in for a start without a user: it loads one project, goes to RUN and enables Modbus with writes for that start, on the same address. Without the variable nothing starts by itself ([page](docs/en/PUMP_NETWORK.md#start-without-a-user)).
- Default Modbus bind is **127.0.0.1:5020** (non-privileged) and Modbus writes are disabled until explicitly enabled. Treat it as a **lab service**, not a hardened field device.
- The audit log hash chain has no key: whoever can write to the file can rewrite it with new hashes. On Windows a seal of its end, with a key from the Credential Manager, shows that at the next start, except for a program of the same user. See [Audit log](./docs/ARCHITECTURE.md#audit-log) for what the check finds.
- The optional [industrial MCP server](./docs/INDUSTRIAL_MCP.md) is off until the user starts it in the window, needs a client with a token, listens on `127.0.0.1` only and by default changes nothing by itself: a program from an AI client is loaded only when the user applies it. Only a client with the separate access `operator` changes the simulation without asking; what it changes in the project of the window waits for the user; each change has an audit entry, and none reaches a real PLC or TIA Portal. The connection is not encrypted, so do not forward its port.
- [Projects on GitHub](./docs/en/GITHUB.md): nothing is sent without a click of the user. The token is kept in the keychain of the system, never in a file or a log, is not handed to the window after signing in, and goes only to `https://github.com` and `https://api.github.com`. A new repository is private unless the user chooses otherwise. Whoever has access to a repository sees the whole project, also an import from TIA Portal in it.
- The window has no right to files, programs or the network of its own. Rust opens and saves files that the user chooses in a window of the system.
- An update is installed only when its signature fits the built-in key **and** was made for the version that is announced.
- An administrator can switch updates, MCP, GitHub, Modbus and TIA Portal off for a computer: [policy](./docs/DEPLOYMENT.md#switching-things-off-for-everyone).
- The worker for TIA Portal is compiled into the data folder of the user. Whoever can write there as this user can replace it, as with every program of that user. A worker that changes while the application runs, or gets other files beside it, is made again.
- Installers have no Apple notarization and no Windows Authenticode signature. Compare them with `SHA256SUMS.txt`. Each release has a list of its parts (SBOM); from the release after 1.15.0 on both files are signed with the key of the updates, and the SBOM says why an accepted advisory does not matter (VEX).

## Dependency advisories

Dependency vulnerabilities are fixed by updating the dependency. Accepted Rust warnings are listed in `src-tauri/.cargo/audit.toml`, each with `Fix`, `Reason` and `Review` notes. The list is reviewed on every Tauri update and before a release, and an entry is removed once its crate is gone from `Cargo.lock`.

`npm run verify` runs `cargo audit --deny warnings` and `npm audit`, so a new advisory stops an unrelated change and every release. This is intentional. `npm run advisories` asks the same about the versions that are published already.

## Safety disclaimer

**This software is not a certified PLC, safety controller, or medical device.**  
It is **not** certified under IEC 61508, IEC 62304, ISO 13485, or similar standards.  
Do **not** use it as the sole control path for machinery, process safety, clinical, or other life-critical systems.
