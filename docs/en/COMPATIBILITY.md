# Compatibility with a real controller

The simulator is for learning and for trying logic. **No result on this page has been compared with PLCSIM or with an S7 controller.**
The behaviour was taken from IEC 61131-3 and from the help of STEP 7, and tests see to it that it does not change. A program for a
machine is checked in PLCSIM or on the controller. Polish: [COMPATIBILITY.md](../COMPATIBILITY.md).

What the column "Basis" means:

- **test**: there is a test in Rust that describes the expected behaviour,
- **described**: the difference is known and described, and nobody removes it,
- **none**: the simulator does not do this.

## Ordinary LAD editor

| Element | Behaviour | Basis |
| --- | --- | --- |
| Order of the scan | inputs once at the beginning, networks from the top, outputs at the end; forces at inputs and outputs | test |
| Bit in a word (`R0.3`) | only this bit changes, also when the word is forced or a Modbus client writes it | test |
| TON, TOF, RTO | in the scan with the edge `ET` = 0, the time counts from the next scan | test |
| `ET` in a register | one word without a sign: at most 65,535 ms; longer times are measured exactly, but show 65,535 | described |
| Resolution of time | one scan; a timer ends in the first scan after `PT` | described |
| TP | a pulse always has the length `PT`; a new one begins only after the end of the last one and a new edge | test |
| CTUD | edges of `CU` and `CD` in one scan cancel each other; `R` goes before `LD` | test |
| INT, DINT, REAL | DINT and REAL take two registers, the high word first; REAL → INT rounds to even | test |
| CTU, CTD | `Q` is compared in every scan: CTU `CV >= PV`, CTD `CV <= 0`, also before the first `LD` | test |
| Range of counters | like INT in S7: from −32,768 to 32,767, also below zero; with `PV` over 32,767 from 0 to 65,535. The register `CV` has the same 16 bits, so −1 read as WORD is 65,535 | test |
| Changing the program in RUN | the new program first runs 20 scans on a copy of the memory; if it would stop the PLC, the old one stays | test |
| MIN, MAX, MOD, AND, OR, XOR | as in STEP 7; MOD and the operations on bits have no type REAL | test |
| SHL, SHR, ROL, ROR | `IN2` is the number of places; SHR on INT and DINT keeps the sign; a negative number of places is a FAULT | test |
| LIMIT | with `MN` > `MX` the result is `IN` | test |
| SEL, MUX | MUX has two inputs and `ELSE`; without `ELSE` another number leaves the result as it is | test |
| NORM_X, SCALE_X | with `MIN` >= `MAX`, NORM_X writes nothing; a result of SCALE_X outside the type is a FAULT | test |
| SR, RS | the input with the digit 1 wins: `R1` in SR, `S1` in RS; the state of the bit goes on | test |
| P_TRIG, N_TRIG | edge of the power flow of the network, for one scan; the element has the memory, not an address | test |
| Division by zero, result out of range | the CPU goes to FAULT and turns the outputs off; an S7-1500 goes on with `ENO` = 0 | test |

## S7 simulator (copy of a TIA project)

| Element | Behaviour | Basis |
| --- | --- | --- |
| Whole numbers | going over the range wraps around as in an S7-1500 | test |
| Rounding | to even (`ROUND`, conversion REAL → INT) | test |
| IEC timers and counters | time from the clock of the CPU, not from the number of cycles | test |
| `PT` of an IEC timer | taken at the edge of `IN`, as in the help of TIA Portal V20; a running pulse of TP keeps its length | test |
| TONR whose call is skipped | goes on when the last `IN` was 1 and somebody reads `Q` or `ET`; the help of TIA Portal does not settle this | not checked |
| Step mode | the command **Step** does one cycle and does not hold up the window | test |
| GRAPH: steps, events, modes | qualifiers, events and the order of the actions as in the help of TIA Portal V21 | test |
| GRAPH: learning mode, `T_PREV`, `T_NEXT`, `EN_SSKIP`, `DISP_*`, default times of steps | not there | none |
| Changing the program in RUN | values come over by name and type, and the program is tried on a copy first. A real CPU makes no trial, and a changed structure can give a whole data block its start values there; the message names such blocks | test |
| OB121 | an error of the program calls OB121 and the CPU goes on | test |
| OBs for events of the hardware | they do not run; the compatibility report lists them | test |
| OB80 | a cycle that is too long calls OB80 and gets its time once more; a second time in the same cycle, or without OB80, the CPU goes to STOP. The measure is a number of steps, not milliseconds | test |
| Priorities of OBs | cyclic OBs run between cycles; they do not interrupt OB1 in the middle | described |
| Cycle time | depends on the computer, not on the CPU in the project | described |
| Safety | simplified ordinary logic; no safety program | described |
| `DIAG` of safety blocks | ESTOP1: bits 0, 6, 7; FDBACK: 0, 1, 6, 7; SFDOOR: 1, 2, 3, 6, 7; EV1oo2DI: 0, 1, 2, 6, 7; TWO_H_EN: 0, 1, 4, 5, 7, as in the help of STEP 7 Safety V20. The bits "ACK always 1" (5), bit 4 of ESTOP1 and bit 2 of FDBACK stay 0: the help does not say when they come | test |
| Passivation of F-I/O | not there; the compatibility report lists the modules whose data blocks the program reads | none |
| Communication, diagnostics, `GET_ERROR`, retentive memory | not there | none |

## How to add a result of a comparison

A comparison needs Windows, TIA Portal and PLCSIM with a licence. The same program and the same inputs run in both, and the table gets
the version of PLCSIM, the date and the difference. Only a program written for the test goes into the repository, never data of a plant.
