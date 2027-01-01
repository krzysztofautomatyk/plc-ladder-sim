# Known limitations

As of 2026-12-31. The list is here so that nobody finds out in class or at a machine. How each instruction behaves:
[COMPATIBILITY.md](COMPATIBILITY.md). Polish: [OGRANICZENIA.md](../OGRANICZENIA.md).

## What the application is not for

- Controlling anything real, and checking safety functions. Safety blocks are calculated as ordinary logic.
- Acceptance of a program. **The results have not been compared with PLCSIM or with an S7 controller.** A program for a machine is checked there.
- Measuring the cycle time of a controller. The time depends on this computer.

## Ordinary PLC

- Division by zero and a result out of range stop the program (FAULT). An S7-1500 would go on with `ENO` = 0. This is on purpose: a learner should see it.
- The cycle is 5 to 100 ms. The operating system is no real-time system: a single scan can be late, but timers go by the clock.
- After a restart, values begin at zero or at their start values. There is no retentive memory.

## S7 simulator

- *Retain* variables survive STOP and the next RUN, but not closing the application. There is no `GET_ERROR`, no OBs for hardware events, no communication between CPUs and no diagnostics of hardware.
- Cyclic OBs do not interrupt OB1 in the middle; they run between cycles.
- Temporary variables begin at zero; in a controller they have a random value until something is assigned. A program that does not set them works here, and may not work at the machine.
- Absolute addressing of a DB with optimized access goes through here; in a controller it is an error.
- An endless loop is stopped after a number of steps and not after a time, so that a test gives the same result on every computer.
- Drives and sensors are simplified.
- Test scenarios and recordings show how the simulator behaves. They have not been compared with a real controller.
- The application simulates one CPU at a time, also when the project has several.

## TIA Portal

- Windows only, TIA Portal V17–V20 with Openness, and a user in the group *Siemens TIA Openness*. Only V19 Update 3 has been tried; V21 does not work.
- Blocks with a password are not read. A safety program with a password is not read either.
- Nothing is downloaded to the controller.
- Changes of PLC tags stay in the application. They have to be typed into TIA Portal by hand.
- An instruction that no block of the CPU has yet is not sent, because its version is not known. Insert it once in TIA Portal.

## Modbus TCP and MCP

- Only the same computer. Modbus has no encryption and no sign-in: that is the protocol.
- At most 32 clients at a time; an idle connection ends after 15 minutes.

## Application

- One copy for each user account. No live work of several people in one project.
- Some messages of the core and those of the system are in English in the Polish window as well.
- The installers have no certificate of Apple or Microsoft, so the system warns at the first start.
- The audit log has no key. Whoever can write the file can also rewrite it. It helps to follow what happened; it is no proof.
- A screen reader names the elements of the ladder and their state. There has been no full check with VoiceOver or NVDA.
