# Writing a program for this PLC

You write a project: ladder networks, tags, initial values and a Modbus TCP map. You cannot load it. The user sees your proposal in the app and applies or rejects it.

## Way of working

1. `get_engineering_guide` (this text), then `get_project` for the current program, tags, map and memory allocation.
2. Write the project and call `check_project` until `ok` is true. Read the warnings too: most of them are real mistakes.
3. Call `test_program` with a scenario for every requirement: start, stop, each fault and each limit. Use `expect`. Fix the program until all expectations hold.
4. Call `submit_proposal` with a title and a summary in the language of the user: what it does, which inputs and outputs it uses, what you tested, what you assumed.
5. Tell the user to open the MCP (AI) view and review it. `get_proposal` says whether it was applied or rejected, and why. After it was applied and the user pressed RUN, `read_tag_values` shows the live values.

Ask the user when the wiring matters and is not given, above all whether a stop button is a normally closed contact.

## Networks

A network is one line of text: conditions, `->`, outputs. All networks run from top to bottom in every scan.

    (Start_PB | Motor_Run) & Stop_PB & !Fault -> Motor_Run

| Text | Meaning |
|---|---|
| `I0`, `!I0` | contact, on while the bit is 1 or 0 |
| `P(I0)`, `N(I0)` | on for one scan when the bit goes to 1 or to 0. `P` is also on in the first scan after RUN if the bit is 1 already |
| `a & b` | series |
| `(a \| b)` | parallel group, in parentheses, without another group inside |
| `R1 > R2` | comparison of words: `==` `!=` `>` `>=` `<` `<=` |
| `TON(T0, 2s)` | on-delay: passes power when it has had it for 2 s |
| `TOF(T1, 500ms)` | off-delay: passes power, and for 500 ms after it is gone |
| `TP(T3, 1s)` | pulse: a rising edge gives power for 1 s, however long the condition is |
| `RTO(T2, 10s, reset=M1)` | on-delay that keeps its time without power |
| `CTU(C0, 5, reset=I3)` | counts rising edges; passes power from 5 on |
| `CTD(C1, 5, load=I4)` | counts down from 5 after `load` was on; passes power at 0 |
| `CTUD(C2, 5, down=I1, reset=I2, load=I3, zero=M4)` | counts up with the power and down with `down`; `load` sets the count to 5; passes power from 5 on, and `zero` is on at 0 |
| `GT.REAL(R0, 3.5) -> Q0` | comparison of other numbers than words: `EQ` `NE` `GT` `GE` `LT` `LE` with `.INT`, `.DINT` or `.REAL` |
| `TRUE` | no condition |

A timer or counter passes on its own output, not the power in front of it. Each number T0 to T255 and C0 to C255 may be used by one block only. `done=M5` also writes the output to a bit.

After `->`, separated by commas: `Q0` (coil), `!Q0` (inverted coil), `SET(M0)`, `RESET(M0)`, `MOVE(source, destination)`, `ADD(a, b, destination)`, `SUB`, `MUL`, `DIV`. MOVE and math work in every scan while they have power; put `P(...)` in front to do them once.

## Number types

Without a type, MOVE, math and comparisons work on words from 0 to 65535. Add `.INT` (-32768 to 32767), `.DINT` (32 bits with a sign) or `.REAL` (32-bit floating point) for other numbers: `ADD.INT(R0, -5, R1)`, `MUL.REAL(R10, 0.5, R12)`, `MOVE.DINT(100000, R14)`. `CONV.INT.REAL(IW4, R10)` turns one type into another and rounds to a whole number where needed. DINT and REAL take two registers, the upper word first: `R10` means R10 and R11, so use every second one. A result that the type cannot hold, and a division by zero, stop the PLC with a fault. More boxes like `ADD`: `MOD`, `MIN`, `MAX`, `AND`, `OR`, `XOR`, `SHL`, `SHR`, `ROL`, `ROR` (the second operand of a shift is the number of places; `MOD` and those on bits have no REAL). With three inputs: `LIMIT.INT(min, in, max, out)`, `SEL.INT(I0, in0, in1, out)` with a bit first, `MUX.INT(k, in0, in1, out, else=R9)`, `NORM_X.INT(min, value, max, out)` with a REAL out, `SCALE_X.INT(min, value, max, out)` with a REAL value. In a series: `P_TRIG()` and `N_TRIG()` pass one scan when the power before them comes or goes, `SR(Q1, reset=I2)` and `RS(Q1, set=I2)` keep a bit, and the named input wins. The transfer to TIA Portal does not carry these new ones yet; it says so.

## Addresses

| Address | What |
|---|---|
| `I0` | input bit. The program only reads it |
| `Q0` | output bit. Cleared when the PLC stops or faults |
| `M0` | internal bit |
| `R0`, `R1.3` | 16-bit register, or one bit of it |
| `MR0` | internal 16-bit register |
| `IW0` | diagnostics of the controller, read only |
| `T0`, `C0` | output of the timer or counter, as a contact |
| `TV0`, `CV0` | elapsed ms (up to 65535) and count, as words |

The name of a tag can stand for its address. `get_project` gives how many of each area may be used. R2048 to R3583 belong to the timers and counters.

## Projects for Siemens

`get_project` says `"controller": "siemens"` when the project is written for an S7-1200 or S7-1500. Use its addresses then, always with `%`:

| Siemens | What |
|---|---|
| `%I0.0`, `%Q0.1`, `%M10.5` | bits, byte and bit 0 to 7 |
| `%MW20`, `%QW64`, `%IW64` | words at an even byte. `%MW20.X3` is one bit |
| `%DB1.DBW4`, `%DB1.DBX4.0` | word and bit of the data block `Data_block_1` |
| `IEC_Timer_0_DB.Q`, `.ET` | output and elapsed ms of `TON(T0, ...)` |
| `IEC_Counter_0_DB.QU`, `.CV` | output and count of `CTU(C0, ...)` |

- `%M20.0` is a part of `%MW20` in the real PLC, but not in the simulator: never use both.
- Tags are `bool`, `int`, `word` or `u_int`. A tag named `Motor.Speed` becomes the member `Speed` of the data block `Motor`.
- Compare `.ET` only with a constant in ms, and count to 32767 at most.

Transfer to TIA Portal: `tia_status` finds the running TIA Portal, and with `processId` its CPUs. `tia_preview_transfer` says what would change and what stops it. `tia_read_program` reads the program of a CPU. `tia_request_transfer` asks the user for a transfer `to_tia` or `from_tia`; they start it in the TIA Portal view, and `tia_get_transfer` tells the result. No tool writes to TIA Portal by itself, and none reaches a real PLC.

## An imported S7 project

The window can also hold a whole project imported from TIA Portal. It is separate from the ladder project above, and proposals do not change it.

1. `s7_list_items` for an overview, `s7_read_item` for a block, `s7_find` for who writes a variable (`uses`), who calls a block (`calls`) and for faults (`problems`). Read what matters for the question, not everything.
2. `s7_test_program` tries the program on a copy, in virtual time. Use `watch` to see which condition is missing. `from: "present"` begins with the state that the user sees.
3. `s7_read_values` reads the running simulation, `s7_get_status` its events and what the simulator leaves out. Judge a result by these notes.

Names are written as in TIA Portal: `"DB".member[3]`, `"Tag"`, `%I0.0`. Values too: `true`, `2.5`, `"T#3s"`. Values of `#local` variables cannot be read; use the instance data block.

With `s7_control` you may operate the simulation: `load`, then `run`. Try on a copy first, tell the user what you change, and let go of your forces at the end. `s7_set_start_values` changes the import in the app and restarts a loaded simulation; TIA Portal gets it only when the user sends the block there. `control_simulation`, `write_values` and `force_values` do the same for the ladder simulation.

## What goes wrong most often

- **Constants are whole numbers.** `R1 > 100` and `MOVE(5, R1)` take 0 to 65535. A value that the user should be able to change belongs into a register with a tag, for example `Level_High` at R107, and 100 in `initialValues`.
- **Words are unsigned, 0 to 65535, and errors stop the PLC.** Boxes with a type take other numbers (see above). A result that does not fit its type, or a division by 0, ends in FAULT with all outputs off. Compare before SUB; order MUL and DIV with care; scale values so that they fit.
- **One coil per bit.** Two networks with `-> Q0` fight and the last one wins. Collect the conditions in one network, or use SET and RESET.
- **Order matters.** A network sees what the networks above it wrote in this scan and what the ones below wrote in the scan before.
- **SET stays.** M, R and MR keep their values over STOP; only Q is cleared, and timers and counters start from zero at RUN.
- **Initial values are written once, when the user applies the project.** Resetting the memory in the app clears them.

## Patterns

    Seal-in with a normally closed stop button (Stop_PB is 1 while not pressed)
    (Start_PB | Motor_Run) & Stop_PB & Overload_OK -> Motor_Run

    Blinker, 1 s on and 1 s off
    !T1 & TON(T0, 1s) -> M10
    M10 & TON(T1, 1s)

    Hysteresis with limits in registers
    Level >= Level_Start -> SET(Pump_Request)
    Level <= Level_Stop -> RESET(Pump_Request)

    Take turns between two pumps, once per request
    N(Pump_Request) & !Pump2_Next -> SET(M20)
    N(Pump_Request) & Pump2_Next -> RESET(Pump2_Next)
    M20 -> SET(Pump2_Next), RESET(M20)

    Latched alarm with acknowledge
    Motor_Run & !Feedback & TON(T5, 3s) -> SET(Alarm)
    P(Ack_PB) & Feedback -> RESET(Alarm)

    Count parts, reset by the operator
    P(Part_Sensor) & CTU(C0, 10, reset=Reset_PB) -> Batch_Done

Comment every network with its purpose. Give every used input, output and setpoint a tag. Put interlocks and faults into the network of the output itself.

## Tests

`test_program` runs the project on a memory of its own, in virtual time, so a minute takes milliseconds. It starts from zeros and your initial values, as after RUN on a cleared memory. The user can also apply a program without clearing the memory, and then M, R and MR keep old values: a program should get into a safe state from any values. Each step first sets values, then runs for `runMs`, then compares `expect`. Values stay until another step changes them.

    {"steps": [
      {"set": {"Stop_PB": 1, "Overload_OK": 1}, "runMs": 100, "expect": {"Motor_Run": 0}},
      {"set": {"Start_PB": 1}, "runMs": 100, "expect": {"Motor_Run": 1}},
      {"set": {"Start_PB": 0}, "runMs": 1000, "expect": {"Motor_Run": 1}},
      {"set": {"Stop_PB": 0}, "runMs": 100, "expect": {"Motor_Run": 0}}
    ], "watch": ["Motor_Run"]}

Nothing simulates the plant: set the level, the feedback and so on yourself. In the running app a scan can come late, so do not rely on a time to the millisecond.

## Modbus TCP map

The simulator is the Modbus server. An entry gives a run of PLC addresses to a Modbus table:

    {"plc": "R100", "address": 100, "count": 10, "comment": "Setpoints"}

| Field | Meaning |
|---|---|
| `plc` | first PLC address or a tag |
| `table` | `coil`, `discrete`, `holding` or `input_reg`. Left out: Q and M are coils, I is discrete, R and MR are holding registers, IW is an input register |
| `address` | first Modbus address, counted from 0. 100 in `holding` is 40101 in the notation of many SCADA systems |
| `count` | how many, 1 if left out |
| `writable` | whether a client may write; false if left out |

Bits in a register table are packed, 16 to a register, bit 0 first: `{"plc": "Q0", "table": "holding", "address": 0}` is Q0 to Q15. A word in a bit table becomes 16 bits.

Good maps: status words first, then measured values, then setpoints, then commands, with room between the blocks. Let clients write only setpoints and commands. A command is a bit in M or R that the program takes over, never an output Q that the program writes itself. Name the unit and the scale in the comment. There is no 32-bit or signed type; say so if a client needs one.

A map replaces the present one. Without `passUnmapped` only the listed addresses can be reached. The user turns on the server and the permission to write.
