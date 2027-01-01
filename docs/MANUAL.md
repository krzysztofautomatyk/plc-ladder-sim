# User manual

Polski: [PODRECZNIK.md](PODRECZNIK.md)

The application is for learning and trying out PLC logic on an ordinary computer. It controls no machine and is **not a certified
controller or safety tool**. What it leaves out or does differently from hardware: [Known limitations](en/LIMITATIONS.md).

## 1. The first five minutes

1. After the first start click **Start with the first exercise**. A task and an empty program open.
2. **Add network** (key `N`), then insert contacts and a coil from the bar above it or with the keys `1`–`8`. Click an address to change it.
3. Start the PLC with ▶ (F5, on a Mac ⌘R). Outputs are worked out only in RUN.
4. Click the inputs in the **Watch / Force** panel. A thick line in the ladder is where the signal flows.
5. **Check** tries the program on a separate copy of the PLC and says in which step it failed. The hint helps when you are stuck.

All tasks: **Help → Exercises…**. Ready projects stand in the navigator on the left.

## 2. The window

| Place | What is there |
| --- | --- |
| Bar at the top | new, open, save, undo, start, stop and the views; every icon has a name when you point at it |
| Navigator on the left | projects, programs, Watch tables, tags |
| Middle | tabs with programs and views |
| Watch / Force on the right | live values; in a window narrower than 1200 px it is folded into a strip at the edge |
| Status bar | state of the PLC, cycle time, Modbus, MCP, saving and **Messages** |

What worked is announced for a few seconds. **A problem stays on the screen until you close it**, and then waits under **Messages**.
**View → Zoom** changes the size of the whole window (Ctrl `+`, Ctrl `-`, Ctrl `0`; ⌘ on a Mac). The default language
and theme, Auto Save, the recovery copy of blocks and the shortcuts are in the **application settings** (Ctrl `,`; ⌘ `,` on a Mac).

## 3. A ladder program

- **Addresses:** `I` inputs, `Q` outputs, `M` bits, `R` registers, `R0.3` a bit of a register. A Siemens project has `%I0.0`, `%Q0.0`, `%MW10`.
- **A normally closed button on the machine** (Stop, for example) gives 1 while nobody presses it. Use a normally open contact in the program then.
- **Parallel branch** and another order: drag the element. Ctrl+Z takes everything back.
- **A change in RUN** works at once if the program compiles. If it does not, the previous one goes on and the application says why.
- **Why Is It Off?** (key `?`) shows which contact interrupts the signal.
- **Slider:** in the edit mode of a Watch table tick **Slider** at a register and give **Min** and **Max**. The slider and the buttons ±1, ±10, ±100
  write the value at once. The same buttons are in the window **Force…**. The range counts in this table only.
- **Forcing** holds a value whatever the program does. Release it before you look for a mistake. STOP and FAULT release the
  forces of outputs `Q`, so that all outputs are off.

When a program does something the PLC cannot work out (division by zero, an address outside the memory), the PLC goes to **FAULT**
and switches the outputs off. The status bar says what happened. Correct the program and start it again.

## 4. Projects and files

- A project is one `.plcproj` file (Ctrl+S). **File → Export a copy of the project** makes a file for somebody else, and **Import a
  project as a separate one** replaces no project.
- Each saving keeps the version before it beside the file as `.bak`. When a file is damaged, the application reads that copy and tells you.
- Versions and a comparison of changes: [GitHub](en/GITHUB.md). Nothing is sent without your click.

## 5. Modbus TCP

The server is off until you start it, listens only on this computer (`127.0.0.1:5020`), and writing from outside needs a separate
consent. Functions, addresses and errors: [MODBUS.md](MODBUS.md).

For a computer without a user there is a [start from the environment](en/PUMP_NETWORK.md#start-without-a-user), shown on the example
of eight pumping stations that pump to one another.

## 6. TIA Portal and the S7 simulator

The transfer needs Windows with TIA Portal and Openness: [TIA_PORTAL.md](en/TIA_PORTAL.md). Always work on a copy of the project. A project
that was read runs on every computer: [S7_SIMULATOR.md](en/S7_SIMULATOR.md). Without TIA Portal begin with the packing line in **Help**.

## 7. When something does not work

| What you see | What to do |
| --- | --- |
| An output does not switch on | is the PLC in RUN; then `?` on the network; then forced values |
| A second copy does not open | one runs per user; look for its window |
| A Modbus client does not connect | is the server running and on which port (status bar); another computer cannot connect |
| A Modbus client gets an error when writing | allow writing; the address may be protected in the map |
| “This view stopped working” | the program and the simulation go on; **Open the view again** |
| The application crashed | at the next start it says where the description is |

**Help → Save diagnostics…** puts the log and the crashes into one ZIP file, without programs and without your user name. It stays with
you; whom to send it to: [SUPPORT.md](en/SUPPORT.md).
