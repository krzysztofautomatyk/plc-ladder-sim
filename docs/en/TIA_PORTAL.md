# Siemens projects and the transfer to TIA Portal

A project can be written for **PLC Sim** or for **Siemens S7-1200 / S7-1500**. This is chosen when the project is made. A Siemens project
uses addresses, tags and blocks as in TIA Portal, and its program can be moved to TIA Portal and fetched back.
Polish: [TIA_PORTAL.md](../TIA_PORTAL.md).

> The transfer changes only the engineering project. The application connects to a controller only in "Compare with the controller", only
> for reading, and downloads nothing to it. Compiling without errors does not replace the acceptance of the program at the plant.

## Requirements

1. Windows and TIA Portal **V17–V20** with STEP 7 and the component **TIA Portal Openness**.
2. A Windows account in the group `Siemens TIA Openness`. The button **Check access** in the view TIA Portal checks this, adds the account
   (Windows asks for the approval of an administrator) and offers to restart the computer. Signing out is enough as well: Windows takes a
   new group into account only when you sign in. By hand, in PowerShell started as administrator:

   ```powershell
   net localgroup 'Siemens TIA Openness' $env:USERNAME /add
   ```

At the first connection TIA Portal shows the window **Openness access** and asks about access for `TiaBridge.exe`. Choose **Yes to all**, so
that it does not ask each time. The window can be hidden behind others; look at the task bar. After an update of the application the
question may come back.

## What do you want to do?

The view **TIA Portal** in the tree of the project begins with this question:

- **Create a project in TIA Portal:** a new project with the chosen CPU and the program of the application. A name that is taken gets a
  number, such as `Line_2`.
- **Send to TIA Portal:** the program goes into the project that is open there. First a plan: what will be made, what replaced, what stays.
  Blocks that are already the same are not touched. Replacing needs your approval, and copies of the old blocks stay on the disk.
- **Send changed blocks:** blocks of the import of a whole project that you changed or added in the S7 editors, back into the project in
  TIA Portal ([details](#sending-changed-blocks-back)).
- **Fetch the program for editing:** the whole program of a CPU as a new project or in place of the open one. The state before stays in the
  list of projects.
- **Synchronize:** a comparison block by block and tag by tag. Where both sides have changed, you choose the version; what is only on one side
  appears on the other. Nothing is deleted. When both sides have added a timer with the same name, the one of the application gets a new
  number. If TIA Portal changes after the comparison, the synchronization refuses and asks for a new comparison.

Writing to TIA Portal is one transaction: with an error nothing changes. Then TIA Portal compiles the program, and the application reads it
back and compares the networks. Changes in the open project are saved only if you tick saving.

At the end the windows of the application and TIA Portal stand side by side, and **History** shows every step with its time, every block and
the messages of the compiler. The log can be copied or saved.

## Example: sewage pumping station

In the window of a new project (Siemens → sewage pumping station) or with the button in the view TIA Portal. Two pumps take turns between
the levels; the second one helps with a large inflow and takes over after a fault. The program calculates the tank itself, so it works at
once after **Start PLC**, also in PLCSIM. At a plant set `Symulacja` = 0: the level then comes from the probe `%IW64`, and the state of the
pumps from the contactors.

## What corresponds to what

| Application | TIA Portal |
|---|---|
| Main | OB1 |
| program | FC in LAD |
| `%I0.0`, `%Q0.0`, `%M0.0`, `%IW64`, `%QW64`, `%MW10` | PLC tags (without a name: `Tag_I0_0`) |
| `%DB1.DBW4` | variable in `Data_block_1` with standard access |
| tag `Motor.Speed` | variable `Speed` in the DB `Motor` |
| TON, TOF, RTO, TP, CTU, CTD | TON, TOF, TONR, TP, CTU, CTD with instance DBs `IEC_Timer_0_DB` and so on |
| MATH, MOVE and CMP of the types INT, DINT and REAL | the same instructions of the types Int, DInt and Real |
| CONV | CONVERT with the types of source and target |
| CTUD | CTUD with an instance DB; `zero=` becomes a coil after `QD` |
| 32-bit number in `%MW20` | tag `%MD20` of the type DInt or Real (without a name: `Tag_MD20`) |
| 32-bit number in `%DB1.DBW4` | variable DInt or Real in `Data_block_1`, takes two registers |
| edge contact | P/N with a memory in `PLC_Sim_Edges` |
| SR, RS, P_TRIG, N_TRIG, MIN to ROR, LIMIT, SEL, MUX, NORM_X, SCALE_X | do not go over yet: the transfer says in which network they are |

## A whole project to look through

**TIA Portal → Import the whole project** reads the project as it looks in TIA Portal:

- **Devices & networks:** subnets, devices, modules, IP and I/Q addresses, PROFINET names.
- **Topology:** cables between ports, from the controller to the right.
- **Program blocks:** all groups and blocks: LAD and FBD as a drawing, SCL and STL as text, GRAPH as steps and transitions. A click on the name
  of a block or a DB in a network opens it. The search works in the tree and in the networks of a block.
- **PLC data types, PLC tags, Watch tables** and the list of system blocks.

The source is the project that is open in TIA Portal, or a file `.apNN` that you choose in the window of the system or in the list of the
last ones. TIA Portal opens it in the background and closes it without saving.

- **Variable:** a click marks it in the whole program and lists the places that read and write it. A double click opens its DB, `Esc` takes
  the mark away.
- **Data blocks** unfold to the end, also through PLC types, arrays and multi-instances. The path above the table and **Parent** lead up; on
  the keyboard the arrows do it. `Alt+←` and `Alt+→` go back to earlier places.
- **Hierarchy:** a click on the name of an FB or FC goes into the block. The marked variable becomes the parameter there that it is
  connected to. At the top are the path from the OB, **Up**, **Called by** and **Calls**; **Call structure** shows all of it.
- **Pictures of devices** are read from TIA Portal on this computer and from the GSD files of the project. The program does not distribute
  them.
- **GSD files:** the GSD files of the devices in use, saved with the import. They can be exported.
- **Search in the whole project** (`Ctrl+F`): variables, blocks, comments in all languages, addresses, devices, IP and elements of screens.
  Several words narrow the result.
- **Addresses:** `%I12.3` stands before the name of the tag in a network. After a click on a variable, the device, slot, module and channel are at
  the bottom, and **Show module** opens the station.
- **Comments:** the language is chosen above the block when the project has several.
- **I/O list** and **Report of problems** can be saved for Excel. The report shows: a bit that is assigned (`=`) in several networks, blocks, DBs
  and tags that nothing uses, and inputs and outputs without a module. These are hints: the report does not see indirect addressing.
- **Station** is shown as on the rail, with slots and addresses. A clicked module shows its parameters and the settings of its channels, and a
  drive its data, if they were read.
- **HMI panels** (WinCC Comfort and Advanced): the layout of the screens, tags with a way to the DB, text lists and connections. A screen
  shows places, colours and texts; there are no graphics and no insides of faceplates.
- **HMI alarms:** Openness does not give them out. Export *HMI alarms* to Excel in TIA Portal, and here click **Load alarms from Excel…** at any
  object of the panel. Every alarm gets its bit in the controller.
- **Print / PDF…** prints a block, a folder or the whole program with its networks. A large program is split into parts of 120 blocks.

### Sending changed blocks back

Changes from the [S7 editors](S7_SIMULATOR.md#editors) are sent by **TIA Portal → Send changed blocks**, or in a block by
**More → Send to TIA…**. Work on a copy of the project.

1. Choose the project that is open in TIA Portal and tick the blocks. A block that another sent block uses goes first.
2. **Show plan of changes** reads TIA Portal again and says what will be made and which networks change. If somebody has changed the block in
   TIA Portal after the import, the plan warns that this change will be replaced.
3. After your approval the block is written on the basis of what TIA Portal has at that moment, so networks that did not change, and settings
   that the editor does not show, stay. The old version goes into a copy on the disk.
4. TIA Portal compiles, and the application reads the blocks back and compares them. Only then are they no longer "changed in the
   application".

What it does not send, and says so in the plan before it writes anything: data types (use **Source for TIA…**), protected blocks and
Safety, a new GRAPH block (make an empty one in TIA Portal and refresh the import), new OBs other than cyclic ones, and instructions whose
version only TIA Portal knows and no block of this CPU has yet (such as the first `LIMIT` or `INT_TO_REAL` in SCL: put it in once in TIA
Portal). A pattern of an instruction with a type, such as `LIMIT`, fits only variables of the same type.

The files were checked with the XSD schemas of Openness V19 and by reading them back in tests. **The import into a running TIA Portal
has not been checked yet**; the test `tia_lab_blocks` does that.

### TIA tools

**TIA tools** in the tree of the import use the project that is open in TIA Portal, or its file. Tick several things at once: TIA Portal
then opens only once. The results are tables in the tree, with a filter and saving for Excel, and they stay in the project.

- **Cross-references** (from V18 on): every use as TIA Portal sees it, and a list of objects that are not used.
- **Checksums** and **Safety**: **Set as acceptance** remembers the state, and the next reading shows what has changed since then. Signatures of
  F-blocks and settings of Safety are read without a password, so sometimes not all of them.
- **Technology objects** with their parameters.
- **Alarms of the controller** and text lists (from V18 on).
- **Into files:** AML for EPLAN, the texts of the project for Excel (one file for each language), an archive `.zapNN`. The names of the files have
  the date and the time, so they overwrite nothing. An archive is made only of a saved project.
- **Into the project in TIA:** translated texts, and devices from AML, only into an open project and without saving. Devices that exist are
  not overwritten: new ones go to the parking lot.
- **Compare with the controller:** the only place where the application connects to a controller. It reads the program, shows the
  differences and disconnects. It takes no password and no certificate: in that case connect in TIA Portal yourself and compare again.

During the import you see the progress, about how long the step still takes, and **Abort**. **Refresh the changed ones** fetches only blocks with a
new date of change and lists what is new, changed and deleted. Panels have no such date, so they are refreshed as a whole, when you ask
for it.

- The import is a copy. The [S7 simulator](S7_SIMULATOR.md) runs it, and changes go back only by [sending them](#sending-changed-blocks-back).
  An S7 project has one PLC in the tree. A ladder that was drawn beside it stands at the bottom as **Extra ladder**, and an empty one is hidden.
  The Watch / Force tables and the Modbus map have a memory of their own and do not show the variables of the S7 program.
- TIA Portal does not give out blocks that are not compiled, or protected ones. They are in the tree with a padlock and the reason. A safety
  program with a password can only be compiled in TIA Portal.
- The drawing is laid out anew, because TIA Portal does not save the places of elements. Connections, operands and the order are the
  same.
- WinCC Unified panels and screens of Runtime Professional are not imported; the devices are in the list.
- The import is a part of the project file `.plcproj`, so it works on another computer as well.

### A program for ChatGPT, Claude or Gemini

**File → Export for AI (Markdown)…** saves the hardware, tags, types, blocks with their code and start values in one text file. A large
project does not fit into one conversation: use **For AI…** in an open block then. The file has the program of the plant in it, and when it is
sent to an AI service it leaves the computer.

## Blocks, groups and attributes

The tree of a Siemens project is laid out as in TIA Portal:

- **Program blocks:** OB1, FCs and DBs with their numbers, in groups. **+** or the menu of the right mouse button adds a group or a block; a block
  is moved into a group with the mouse. The number is automatic or set by hand.
- **System blocks:** instance DBs of timers and counters with live values. They come together with the block in the program.
- **PLC tags:** all tags, or one tag table. **+** adds new tables.

A data block has the columns of TIA Portal: type, start value, monitor value, Retain, access, writing and visibility for HMI/OPC UA/Web API,
Setpoint and comment. PLC tags have the same columns for access.

- **Data types:** all elementary types of TIA Portal, `Array[0..9] of Real`, `String[20]` and PLC types of the project (name in quotation
  marks). The simulator calculates Bool, Int, UInt and Word. The other types are only declared: they go to TIA Portal with their start
  value and come back, but cannot be used in the program here.
- Values of elements of arrays and of fields of timers are set in TIA Portal. Later transfers do not change them.
- In `Data_block_1` such variables (there also Bool) stand behind the registers, so that the addresses `%DB1.DBW` do not move.
- Retain inside a structure (`Group.Time`) is for the whole structure, as in TIA Portal.
- In the program a variable of a DB is written by its name, such as `Recipe.Time`. Blocks have optimized access; only `Data_block_1`
  has fixed addresses `%DB1.DBW`, and there Retain is for the whole block.
- **Write the start values** copies them into the memory of the simulator, like downloading the block to a controller.
- Retain, access and Setpoint are transferred, but the simulator does not act on them.
- Retain of markers (`%M`) is set in TIA Portal as a range of the memory, not at a tag.
- A block that is already in TIA Portal stays in its group. The group of the application is for new blocks.

## What the editor does not know

Nothing disappears silently; every such element is in the list after fetching.

- **Networks** with parameters of the block, the types Real, DInt and Time, arrays, or instructions that are not in the palette are kept as
  XML: they do not work in the simulation, and go back to TIA Portal unchanged.
- **FBs, SCL/STL/FBD/GRAPH blocks, other OBs, protected blocks, UDTs** stay in TIA Portal untouched. For a transfer into *another* project they
  have to be copied in TIA Portal.
- **Variables of a DB with a dot in the name** are shown grey and go back unchanged.

## Differences between the simulator and S7

- Words have no sign here (0–65535) until you choose the type INT in a block. A word without a tag therefore gets the type `UInt` in TIA
  Portal, and `Int` only when it meets an `Int` number in a block. The plan warns when this changes a result above 32767.
- `%M20.0` and `%MW20` are separate memory here, and shared in S7. The plan warns when the program uses both.
- An overflow and a division by 0 stop the simulator, but not an S7.
- CTD: in S7 the output Q is on already before the first LD.

## How it is built

`src-tauri/src/tia/` has the model, writing and reading of SimaticML, and the plan. A separate process, `TiaBridge.exe`, talks to TIA Portal.
Its source (parts in `src-tauri/tia-bridge/`) is part of the application, and the compiler of the .NET Framework on the computer of the
user compiles it against the installed Openness, so the application does not distribute libraries of Siemens. The process takes one command
on its standard input, opens no port and ends after the answer.

An MCP client with the access "Programming" can look at TIA Portal and **ask for** a transfer. Only the user starts it, in the view TIA
Portal ([INDUSTRIAL_MCP.md](../INDUSTRIAL_MCP.md)).

## Tests with the real TIA Portal

They do not run in an ordinary `cargo test`, because they need TIA Portal:

```bash
# new project; TIA_ORDER chooses the CPU
TIA_LAB=<empty folder> TIA_NAME=Lab cargo test --lib tia_lab_new -- --ignored --nocapture
# the whole way through a running TIA Portal whose project is in TIA_LAB
TIA_LAB=<folder> cargo test --lib tia_lab_transfer -- --ignored --nocapture
# changes on both sides and joining them
TIA_LAB=<folder> cargo test --lib tia_lab_sync -- --ignored --nocapture
# changed blocks of every language back into the project
TIA_LAB=<folder> cargo test --lib tia_lab_blocks -- --ignored --nocapture
```

Tried: **V19 Update 3**. V17, V18 and V20 use the same API, but were not tried. V21 has other libraries and is not supported; the application
says so plainly when it finds only this version.

A project of several people (Multiuser) is saved through the local session. When an import ends with errors of the compiler, the project is not
saved, and one **Undo** in TIA Portal takes all of it back.
