# Installing in a company or a classroom

For the people who look after the computers. Users read the [manual](MANUAL.md).

## Before you install

| Question | Answer |
| --- | --- |
| Rights | the `-setup.exe` installs for the current user without administrator rights; the `.msi` for the computer, with them |
| Needs | Windows 10/11 x64 with WebView2, macOS on Apple Silicon or Intel, or Linux with WebKitGTK 4.1 |
| Without a network | `…-offline-setup.exe` brings WebView2 along (from the release after 1.15.0) |
| Is the file genuine | compare it with `SHA256SUMS.txt` of the release; the installers have no Microsoft or Apple certificate yet |
| What is inside | `sbom_<version>.cdx.json` of the release, CycloneDX 1.5 |

Silent: `msiexec /i "PLC.Ladder.Simulator.Pro_<version>_x64_en-US.msi" /qn` or `…-setup.exe /S`.

## Network

The application works without any network. With one it goes to:

| Where | When | Switch |
| --- | --- | --- |
| `github.com`, `*.githubusercontent.com` | check for a new version, at the start and every 6 hours; download after a click | `updates` |
| `github.com`, `api.github.com` | projects on GitHub, only after the user has signed in | `github` |

It listens on `127.0.0.1` only: Modbus TCP (5020) and the MCP server for AI clients, each only after the user starts it. Neither needs
an exception in the firewall.

## Switching things off for everyone

An administrator puts a file `policy.json` here:

| System | Path |
| --- | --- |
| Windows | `%ProgramData%\PLC Ladder Simulator Pro\policy.json` |
| macOS | `/Library/Application Support/PLC Ladder Simulator Pro/policy.json` |
| Linux | `/etc/plc-ladder-simulator-pro/policy.json` |

```json
{ "updates": false, "mcp": false, "github": false }
```

| Name | Switches |
| --- | --- |
| `updates` | check for, download and installation of new versions |
| `github` | projects on GitHub |
| `mcp` | the MCP server for AI clients |
| `mcp_operator` | AI clients that operate the simulation; without it they become engineers, who only propose |
| `modbus` | the Modbus TCP server |
| `modbus_writes` | writes of Modbus clients |
| `tia` | everything that talks to TIA Portal |

What is not named stays on. It is read at the start. A mistake in it switches everything off. On Windows use the registry (group policy) rather than the file:
values of the type `REG_DWORD` with the same names in `HKEY_LOCAL_MACHINE\SOFTWARE\Policies\PLC Ladder Simulator Pro`, 0 for off. Only an administrator can
write there, while every user may create a folder in ProgramData. What the file or the registry switches off is off. If you use the file, make the folder first and give it rights so that users cannot
write to it. This keeps ordinary users within the rules; it does not stop somebody who runs a program of their own.

## Where the data is

| What | Windows | macOS |
| --- | --- | --- |
| Projects of the window, audit trail, settings | `%APPDATA%\com.plc-ladder-sim.pro` | `~/Library/Application Support/com.plc-ladder-sim.pro` |
| Log and crashes, at most about 30 MB | `%LOCALAPPDATA%\com.plc-ladder-sim.pro\logs` | `~/Library/Logs/com.plc-ladder-sim.pro` |
| GitHub token | Credential Manager | Keychain |
| Key for the seal of the audit trail | Credential Manager (`audit-log`) | none |

Uninstalling leaves these folders. Back up the first one. `.plcproj` files are wherever the user saved them.

## New versions

Try a release with one group first. To go back, install the older version over it; keep a copy of the first folder from before, because an older version may
not read newer files. With `updates` off, watch the [releases](https://github.com/krzysztofautomatyk/plc-ladder-sim/releases) yourself.
