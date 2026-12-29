# TIA bridge

`TiaBridge.exe` is the only program that talks to TIA Portal. The application joins the parts below in
the order of their numbers into one `TiaBridge.cs` (`SOURCE` in `src-tauri/src/tia/bridge.rs`) and
compiles it on the computer of the user. A part alone is therefore not a complete C# file.

| Part | What is in it |
| --- | --- |
| `10-program.cs` | `Main`, errors, windows of the system, start of the class `Worker` and the list of commands |
| `20-sessions.cs` | Running TIA Portals, their windows, projects and CPUs |
| `30-inventory.cs` | Blocks, tag tables and types; export of one of them |
| `40-whole-project.cs` | Export of a whole project |
| `50-devices.cs` | Panels, devices, networks, drives, compiling |
| `60-tools.cs` | Cross references, fingerprints, facts about safety, write back |
| `70-online.cs` | Ways to the PLC and the comparison, read only |
| `80-import.cs` | Files into an open project |
| `90-new-project.cs` | A new project |

Rules: C# 5 only; it compiles against V17, V18 and V19 (`#if V18`, `#if V19`, `#if HMI`); every change
of a byte makes TIA Portal ask the user for access again; nothing is ever downloaded to a PLC.
