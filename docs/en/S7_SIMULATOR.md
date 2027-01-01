# S7 simulator

Runs a program imported from TIA Portal inside the application: without TIA Portal, without PLCSIM and without a controller. It is for
learning and trying. It replaces neither a test on a controller nor the acceptance of a safety program.
Polish: [S7_SIMULATOR.md](../S7_SIMULATOR.md).

## How to use it

Without TIA Portal: **Help → S7 example: packing line** makes a project with a program in LAD, SCL and GRAPH, a plant and a
visualization. Click **Run** and then **Line start-up**. The example is made in `src-tauri/src/s7/example.rs`.

With a project of your own:

1. Open a project with an import from TIA Portal and click **Simulate program**, then **Run**.
2. Open any block. Wires and pins show values, in SCL and STL they stand beside the line, and in GRAPH the active step is lit.
   When a block is called in several places, choose the call in the list **View of the call**.
3. Values are changed in tag tables, data blocks, in the I/O list and beside the modules: a bit by a click, everything else by
   typing. The padlock forces a value.
   A click on a number in the view of a block, or on **AUTO** beside a value, chooses how it is written: decimal, hexadecimal or binary.
   In the LAD and FBD editor the right button on a constant, for example `16#047E`, writes it decimal, hexadecimal or binary; the value stays the same.
   The choice stays in the project, for each variable. The same works in the Watch table and on the blocks of the ladder.
   A click on an element or a variable gives a menu: set, force, **Add to Watch**, **Change the element…**. The S7 variables stand at the top
   of the Watch panel, numbers with a slider too.
4. The page **Simulation** in the tree has a list of watched variables with a curve of the last minute of the time of the CPU (every
   cycle draws it, so a pulse of one cycle can be seen as well), the events of the CPU, the forces, and the whole list of what the
   simulator does not do or does in another way.

An AI client can read the program and the values over MCP and test the program on a copy of its own; with the access "Full access" it
can also control the simulation and change start values ([INDUSTRIAL_MCP.md](../INDUSTRIAL_MCP.md)).

## What is executed

- Languages: LAD, FBD, SCL, STL and GRAPH; OB, FB and FC with multi-instances, DBs, PLC types, arrays, slices (`%X0`).
- Startup OBs, cyclic OBs and `ProgramCycle`. A cyclic OB starts after its period and phase offset. Without `CyclicTime` in the import, OB30-OB38 have the default period of their number.
- IEC timers and counters (`Q` and `ET` are also brought up to date by reading, not only by a call), S5 timers, edges, mathematics, conversions, texts, time, copying of blocks, Serialize.
- GRAPH: automatic, semi-automatic (TAP, TOP) and manual mode, events of actions, Interlock, Supervision and acknowledging.
- From Safety: ESTOP1, FDBACK, SFDOOR, EV1oo2DI, TWO_HAND and ACK_GL, simplified and as ordinary logic.
  `DIAG` says why a block does not release its output; which bits work is in [COMPATIBILITY.md](COMPATIBILITY.md).
- `DPRD_DAT` and `DPWR_DAT` move telegrams at the addresses of the modules in the configuration.
- Clock byte and system byte as the CPU is set.
- An assignment in SCL that loses range or a fraction (`Int := Real`) runs, but the compatibility report lists it:
  TIA Portal does not compile such a line.

## What is not there

- Hardware beyond the description of the plant (below). Inputs that the description does not know have the values that the user types.
- Communication and diagnostics (TCON, TSEND, RDREC, DeviceStates and the like). They end at once, without an error and without data.
- Hardware constants, except for addresses of modules: their value is 0.
- `GET_ERROR`, a cycle monitoring time in milliseconds, time-delay interrupts, memory that survives a loss of power, passivation of F-I/O.
- Other OBs for events (such as OB82, OB83, OB86): the hardware reports nothing. The compatibility report lists them.
- Blocks that TIA Portal did not give out. Of them only FCs without parameters are called that the cross-references know.

An error of the program, such as an index outside an array, stops an S7-1500 and turns the outputs off. When the project has OB121, the CPU
goes on and the error is in the list of events. An S7-1200 (`6ES7 21…`) has no OB121 and always goes on, as the help of STEP 7 says. An
endless loop first calls OB80, if the project has it, and the cycle gets its time once more; after that it stops the CPU.

What of this was checked, and with what, is in [COMPATIBILITY.md](COMPATIBILITY.md).

## Plant

The page **Plant** connects the outputs of the program to its inputs, so the line answers as if it stood beside you. **Edit description**
shows tables with drives, tracks, carriers, links, pulses and start values; the tab **JSON** has the whole description as text. It
can also be loaded from a file (**Load description…**). It is saved with the project and has these parts:

| Part | What it does |
| --- | --- |
| `initial` | values of inputs from the beginning, such as closed guards |
| `start` | buttons that **Line start-up** presses one after the other (`at` and `hold` in ms) |
| `links` | the signal `to` follows the expression `when` in the syntax of SCL, with the delays `onMs` and `offMs` |
| `drives` | SINAMICS G120 drives: the words of the telegram given in the description, control word, states, ramps, braking, STO |
| `pulses` | pulses that depend on the way of a drive |
| `controls` | signals for operating the line: `switch`, `button` or `value`; `inverted` is a break contact |
| `ready` | conditions for the start in the order of the search; with `withinMs` only that long after the start-up |
| `tracks`, `carriers` | tracks with stops, sensors and exits, and carriers that queue up |

A drive can be put into a fault, and a carrier onto another track. The description is a model: it shows the logic of the program, not the
mechanics or the times of the real machine.

## Signals

The page **Signals** shows the same description from the side of operation, and **Edit** changes it without writing a file:

- **Why the line does not start**: the conditions for the start, and for one that is not fulfilled the names of the signals that are
  missing. **What sets this?** leads from such a signal to the network that sets it, with its condition and the next missing signals. The
  button with the name of the block opens that network. When nothing in the program sets the signal, or a block without code does, it can
  be added to the start values from here as an assumption.
- **Operation**: switches, buttons and values. A button works as long as it is held, at least for two cycles.
- **Must be on from the beginning**: values written at every start of the controller, their origin and the mark "assumption" when the
  program does not confirm them. **Save the current one** makes a start value of the current value.
- **Sets of variables**: many values that one button of the visualization writes.
- **Start-up**: the buttons that **Line start-up** presses one after the other.

The search does not cover pointers, absolute addresses and `IF` conditions around assignments in SCL. In a block that is called several
times, local variables keep their own name, because it is not known which call is meant.

⌘Z on the pages Signals, Visualization and Plant takes back changes of the description, not of the LAD program. A file that is loaded is
first checked as a whole: with an unknown field or a wrong value it changes nothing. The import goes into the audit log
(`S7_SCENE_IMPORT`) with the number of assumptions, those of safety signals counted separately.

## Visualization

The page **Visualization** shows the line on 2D screens. **Preview** lives with the simulation, **Edit** changes the drawing:

- Elements: an SVG symbol, a text, the value of a variable, and a track, on which carriers, stops and sensors draw themselves.
- Every symbol has parameters (such as `on`), and an element puts a bit or an SCL condition into them. A drive from the description of
  the plant gives the conditions `@run`, `@ready`, `@fault`, `@dead` and the value `@speed`.
- **Edit symbol** shows the layers of the drawing and the rules: when a condition is fulfilled, a layer changes its colour, blinks,
  disappears, moves or turns. Of several rules that fit, the last one wins. An `.svg` file of your own can be loaded.
- A click on an element can press a button, turn a bit over, write a value or a whole set of values, open another screen or do the
  start-up.
- Grey hatching means that the program does not have the variable of the condition. That is not the same as FALSE.

- The library has symbols of machines and conveying (conveyors, Power & Free, stops, lifts, robots, sensors, signalling), Siemens iX icons
  and some ISO 7010 signs. The icons are under the MIT licence, the signs in the public domain or under CC0; the window **About** shows
  the texts. A sign in the drawing does not replace the marking of a machine.

### The button "Set variables"

While editing, **Button "Set variables"** puts in a button together with an empty set. Every other element can write a set as well: choose
it in the field **Click**. A project holds 20 sets, and a set 100 variables.

- **More** beside the button shows all variables of the set: the value now and after the click, where it comes from and why it is so. The
  list says what will change and what is in the way. The name of a variable leads to what sets it.
- A set is written as a whole or not at all. When one variable is not in the program, is forced, or its value does not fit the type,
  nothing changes.
- The values are written once, between cycles, and are not forced. What the program or a link of the plant writes comes back in the next
  cycle; the list then shows that the variable already has another value.
- **Restore previous** writes the values from before the click. It does not take back what the program has done in the meantime. It also asks about safety signals when the set was changed or removed after the click.
- The button works in RUN and in a pause. Short signals that the program waits for with an edge belong to the start-up and to operation.
- With safety signals the application asks each time and names them. It knows them by the module, by the origin and by the name, so it may
  miss one.
- A set from an AI or from a file is a proposal: the button works only after **Approve set**.

The audit log gets the entries `S7_SET_APPLY` and `S7_SET_BACK` with the values before and after, and `S7_SET_APPROVED`.
Sets exist since version 1.13. An older version cannot read a description of a plant that has a set.

### Signals in the drawing

**Map of all signals** makes a screen with every input and output that is used: beside the devices that the screens of the panels show,
and the others next to them, by cabinet and station. The application does not guess places, so the layout is a scheme. New groups are
proposals (dashed frame) to correct and approve. The bar above the drawing counts how many signals have a place and turns layers on.
While editing, the others wait in the list **Without a place**, from where they are dragged.

- A circle is an input, a square an output, a diamond a network. A full sign is 1, an empty one 0, a hatched one has no data.
- An octagon with **F** is a safety signal: with a solid line when the module is a safety module in the hardware configuration, with a dashed
  one when only the name or a comment says so. A person confirms such a signal in the panel; the record has the date and the address and
  goes into the audit log (`S7_SAFETY_SIGNAL`). After a change of the address the confirmation is no longer valid.
- Two channels of one device are one sign. **≠** shows that the channels have different values.

A click on a sign opens a panel and does not switch the signal: description, module, value, places in the program and what sets the
signal. On the page Signals the button **Show on the line** leads to the sign. ⌘ (Ctrl) with the mouse wheel zooms.

### Zones and effects of safety

**Calculate effects** opens every contact of the circuit from the description of the plant, one after the other, on a copy of the
controller, and writes down which drives lose their torque. Contacts with the same effect are one zone. **Predict what stops** is an
exercise on these results.

This is a model, not a proof of safety. The circuit comes from the description of the plant; F-blocks without code in the export are not
executed, and acknowledging and reaction times are not checked. The result is for the state at the moment of the test and for single
contacts, and a drive that had no torque then is not judged. A contact that is tied to a signal only by its name is marked as such.

Drawings go through a list of allowed elements and attributes (`src/features/hmi/svgAllowed.json`). Scripts, pictures, links and
addresses from outside are removed.

The description and the visualization are saved in the project, so the file `.plcproj` is enough for somebody else to use them.
**Export…** saves only the signals, the plant and the visualization (`.plcscene.json`) for a person who has the same program.
Both pages have an **Undo** of their own. An [AI connected over MCP](../INDUSTRIAL_MCP.md) can prepare them as well.

## Test scenarios

The page **Test scenarios** checks the program in the same way every time. A scenario has steps: what to set, what to force, how much time
passes and which values are expected at the end. Each begins with the start values on a copy of the CPU, in virtual time, so the
simulation in the window goes on unchanged. **Save the report** gives the result as a file. Scenarios are saved in the project. The
saved blocks are checked: a scenario does not see a change that is not applied.

## Recording

The page **Recorder** keeps up to 16 variables scan by scan, 10,000 samples at most, around a chosen moment. The trigger is a
variable that reaches a level or falls below it; without a trigger the recording begins at once. Some of the samples can be from before
the trigger. A recording can be saved to a file.

## Editors

A block that is clicked opens ready for changes, and shows values during the simulation; **Edit** and **Simulation** go from one to
the other. In the simulation a click changes a variable: a bit at once, a number after its value is typed; the right button
forces, releases, adds to Watch and shows the uses. A variable that the program writes in every cycle (a coil, an output of a box) is forced by the click and released by the next one; **F** stands beside it in the drawing. A click on a parameter of a block changes the variable that the calling block has wired to it. Contacts, coils and frames are lit as in TIA Portal: a green solid line is fulfilled, a blue dashed one is not, and grey is a network that the program did not run. A value stands in a coloured field just above the name of its variable: green (TRUE), blue (FALSE) or purple (a number); a name has no field. A force also holds between networks and statements of SCL; a real S7-1500 forces only inputs and outputs. When something else overwrites a value, the application says so. Nothing opens by itself. **New block** in the tree makes an FB, FC, OB, DB or a data type.

- **Networks:** the button **Add new network** below the last one; beside it LAD, FBD, STL and SCL. A network is moved by its name.
- **The panel at the right side** has the tabs **Instructions** and **Watch / Force**. Its width is changed with the mouse. To see both at once, undock Watch
  as a window of its own.
- **LAD and FBD:** instructions are dragged from the list on the right, and blocks also from the tree of the project. Green squares show
  where something can be dropped. Elements are moved between networks, with Ctrl copied. A timer, a counter and an FB get their instance by
  themselves. A network changes its language between LAD and FBD.
- **STL and SCL:** suggestions, the call of a block with its parameters, errors while you type, find and replace (Ctrl+F).
- **Suggestions in SCL:** from the first letter templates (`IF`, `CASE`, `FOR`…), words, functions and variables. Tab or Enter takes the marked one;
  after a whole word Enter begins a new line, and Tab takes the template. Inside brackets the parameters of the function or block are shown. Ctrl+Space opens the list.
- **Errors in SCL:** a function that does not exist (with the one that was probably meant), a missing parameter, semicolon or value, a name without `#` or quotes.
  A function that only TIA Portal knows is a warning.
- **SCL as well:** a warning when a value does not fit the type of a variable or of a parameter; `REGION`, `IF`, `CASE` and loops fold with
  the arrow beside the line or with Ctrl+Shift+[ and ]; during the simulation the variable under the mouse or the caret shows its value.
- **GRAPH:** a chart with alternative and simultaneous branches, jumps and an end; beside a step the table of its actions, Interlock and
  Supervision. A step is moved with the mouse.
- **Interface, DB and data type:** a table with types and start values; the order is changed with the mouse.

| Key | What it does in LAD and FBD |
| --- | --- |
| F9, F10, Shift+F7 | make contact, break contact, coil (in FBD: gates & and >=1) |
| F8 | empty block, type its name |
| Shift+F8, Shift+F9, Shift+F10 | open a branch, close a branch, contact in parallel |
| Alt+F9 | negation |
| Enter or typing | the variable of the chosen element; Enter leads to the next empty place |
| Ctrl+F | search in the whole project (also **Edit → Search in the whole project**; beside it **Search in the networks** of the open block), and in a text of STL or SCL find and replace |
| Ctrl+R | new network after this one |

On a Mac it is ⌘ in place of Ctrl.

**Apply** (Ctrl+S) saves the block in the application and loads the program into the simulator.

- **In RUN and in a pause** the CPU does not stop. The program is built first and tried on a copy with the present values (one second of the CPU).
  If it is in order, variables, timers, counters, sequences, forces and the plant come over by their names between two cycles.
  Only variables that are new or have another type get their start value; the message names them. The startup OB does not run again.
- **When the program is wrong**, nothing changes: the CPU and the project stay with the old version, the draft stays in the editor, and the
  reasons stand above the block with the number of the network. A reason is a new place that is not understood, an error that would stop the
  CPU, or a forced variable that is gone. **Save and load anew** saves the block anyway, and the program begins with the start values.
- **The trial is no proof.** An error in a branch that the program has not entered yet comes later. An output that nobody writes any more
  keeps its last value. The saved state and the way back of a set of variables are lost, because they know the old layout of the memory.
- **In STOP** the program begins with the start values.
- **Several blocks at once:** when more of them are changed, **All** saves them as one change. If one is wrong, none is saved.
- **A changed interface:** **More → Update calls…** makes the boxes of the calls in other LAD, FBD and GRAPH blocks fit and names the pins that
  have lost their variable. Calls in STL and SCL are corrected by hand.
- **More → Show changes…** puts the block before and after the change side by side. The same is shown before a block goes back and before it is sent to TIA Portal.
- **Where does this value come from?** in the menu of a variable, such as a coil, says during the simulation what sets it and which conditions are missing.
- **Recovery copy:** changes that are not applied are copied to the disk every few seconds. After a crash the application asks whether to bring them
  back. Auto Save neither saves them in the project nor loads them into the CPU. The interval is in the **application settings**.
- **PLC tags:** **Edit** in a table of tags changes names, types, addresses and comments. A new name does not change the blocks, and tags have to be typed into TIA Portal by hand.
- **Several CPUs in a project:** the choice in the simulation bar says which one is simulated.

Places that the simulator does not understand are listed above the block. **Back to TIA** brings back the block of the import, after a question. A later
import does not remove changes that were made here.

**More → Send to TIA…** writes a changed block in LAD, FBD, STL, SCL, GRAPH or a DB into the project that is open in TIA Portal:
[how it works and what it does not send](TIA_PORTAL.md#sending-changed-blocks-back). SCL blocks, DBs and data types can also be moved by a
file (**Source for TIA…**, in TIA Portal *External source files*).

What the GRAPH editor does not have compared with TIA Portal: learning mode, permanent processing of interlocks, default times of steps,
the parameters `EN_SSKIP` and `DISP_*`, the step variables `T_PREV`, `T_NEXT` and `T_NO`, and the ready element `CMP>T_MAX`
(write an ordinary comparison with the time of the step).

## How it works

The code is in `src-tauri/src/s7/`. `scl`, `graph`, `stl` and `seq` read the languages, `lower` and `lib` settle what names and
instructions mean, the result is one intermediate code (`ir`), and `exec` executes it. The memory has the layout in bytes of a block with
standard access. The time of the simulation goes in steps of the length of a cycle, so the same program with the same inputs always gives
the same result.

A block is executed in two ways. The one that is watched goes instruction by instruction and remembers the values for the view. The others
have their code flattened into small steps with one bit at hand (`lean`, `fast`). The tests calculate every cycle in both ways and compare
the whole memory, so a change in one of them that the other does not have ends in an error.

What the editors make is in `src/features/step7/model/edited.blocks.json`: a test of the window writes it, and a test of the simulator
executes it.

The behaviour is based on the manuals of Siemens: STEP 7 (help for the instructions of LAD, FBD, SCL, STL and GRAPH), *SIMATIC Safety –
Configuring and Programming* and SINAMICS G120 (entries 109757227 and 109817921). The results were not compared with PLCSIM or with a
controller.

The test `s7_lab` checks a project of your own: `S7_PROJECT=<unpacked import .json> cargo test --lib s7_lab -- --ignored --nocapture`.
