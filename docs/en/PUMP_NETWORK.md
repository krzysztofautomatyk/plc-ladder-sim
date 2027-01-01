# Network of eight pumping stations

`programs/siec_pompowni.plcproj` is a finished project: eight pumping stations that each work on their own, and the sewage of one flows to the next.
When a pump starts, its receiver has a higher inflow some seconds later. All names and numbers are made up.

Open it with **File → Open project**, press **RUN** and choose the Watch table "Sieć: kto do kogo tłoczy". The comments in the project are Polish.

## Who pumps to whom

| Station | Pumps to | After | Tank | Stop / start / join, mm | High / overflow, mm | One / two pumps | Registers |
| --- | --- | --- | --- | --- | --- | --- | --- |
| PS-01 Lipowa | PS-03 Młyńska | 4 s | 1200 x 3000 mm | 600 / 1200 / 1500 | 2000 / 2400 | 9 / 15 l/s | R100-R199 |
| PS-02 Ogrodowa | PS-03 Młyńska | 6 s | 1200 x 2800 mm | 500 / 1000 / 1300 | 1800 / 2200 | 7 / 12 l/s | R200-R299 |
| PS-03 Młyńska | PS-05 Rynek | 5 s | 1800 x 3500 mm | 600 / 1300 / 1700 | 2300 / 2800 | 17 / 29 l/s | R300-R399 |
| PS-04 Polna | PS-05 Rynek | 7 s | 1500 x 3200 mm | 600 / 1200 / 1600 | 2100 / 2600 | 11 / 19 l/s | R400-R499 |
| PS-05 Rynek | PS-08 Nadrzeczna | 6 s | 2200 x 4200 mm | 700 / 1500 / 2000 | 2700 / 3400 | 28 / 48 l/s | R500-R599 |
| PS-06 Leśna | PS-07 Kolejowa | 5 s | 1500 x 3400 mm | 550 / 1250 / 1650 | 2200 / 2700 | 13 / 22 l/s | R600-R699 |
| PS-07 Kolejowa | PS-08 Nadrzeczna | 8 s | 1800 x 3800 mm | 650 / 1350 / 1800 | 2400 / 3000 | 18 / 31 l/s | R700-R799 |
| PS-08 Nadrzeczna | Treatment plant | 5 s | 3000 x 5000 mm | 800 / 1900 / 2600 | 3400 / 4200 | 45 / 78 l/s | R800-R899 |

## Programs

- **Main** counts the second. The result does not depend on the scan time and does not fall behind.
- **PS01_Lipowa** to **PS08_Nadrzeczna** are alike, only with other numbers. First comes the plant (inflow, tank, overflow, current and power),
  then sensors, setpoints, control, warnings and alarms.
- **SIEC** has four networks for each pipe: P1 pumps, P2 pumps, sewage on its way, sewage reaches the receiver.

The balance is exact: the numbers are whole, in tenths of a litre per second, and no rounding loses anything.

## Modbus

- Station number n has the registers R(100n) to R(100n + 99), at the same holding address.
- Addresses 0 to 7 are IW0 to IW7: state of the PLC, scan counter and scan time.
- Only setpoints and commands can be written: 40 to 49, 70 to 77 and 80 to 86. Other addresses answer with exception 0x02.
- Wrong thresholds do not stop the PLC. There is the alarm "Złe nastawy", and the floats control the pumps.
- A command is active while its register is 1. Any other number means the same as 0.

The contract with the SCADA system is in `scripts/pump_network/contract.json`.

## Faults that Modbus does not have

Loss of a phase, a contactor that does not confirm and moisture in a pump are the inputs I10 to I14 (PS-01), I20 to I24 (PS-02) and so on. They are
switched in the Watch table of the station.

## Start without a user

By default nothing starts by itself: the Modbus server is off and writes are not allowed. An environment variable switches this on for one start:

```powershell
$env:PLC_SIM_AUTOSTART = "D:\plc\siec_pompowni.plcproj"
$env:PLC_SIM_AUTOSTART_CYCLE_MS = "100"
Start-Process .\plc-ladder-sim.exe
```

| Variable | Meaning |
| --- | --- |
| `PLC_SIM_AUTOSTART` | path of the `.plcproj` file; without it nothing happens |
| `PLC_SIM_AUTOSTART_PORT` | Modbus port; 5020 without it |
| `PLC_SIM_AUTOSTART_CYCLE_MS` | cycle time from 5 to 100 ms; 20 ms without it |
| `PLC_SIM_AUTOSTART_RETAIN` | file of the retained memory, for example `D:\plc\retained.json`; without it every start begins with the values of the project |

The window opens as usual. The application loads the project from the file, goes to RUN, allows writes and starts the Modbus server, still only on
`127.0.0.1`. While the file is missing or the port is busy it tries every 5 s. The start is in the audit trail. What the administrator forbids
(`policy.json`) stays forbidden.

The project always comes from the file. Save changes of the program made in the window to this file.

### Retained memory

With `PLC_SIM_AUTOSTART_RETAIN` the PLC goes on after a restart with what it had:

- **Kept:** setpoints, counters, volumes in tanks and pipes, automatic or manual mode, withdrawn pumps, mute and latched faults.
- **Not kept:** one-shot commands, pumps switched on by hand, simulated faults and the heartbeat.

It is saved every 10 s and when the application closes, so a sudden loss of power can set values back by 10 s at most. The previous file stays as
`.bak` and is used when the main one is damaged. Without a good file, or with one of another project, the start is from the values of the project,
and the reason is in the log and in the audit trail. Another program that is loaded in the window does not overwrite the file.

Pumps start 5 s after the start at the earliest, and each start counts once. An alarm that is still there waits for acknowledgement again.

The project says what is kept: the entry `retain` in the metadata of its program Main, made by `scripts/pump_network/build.py`. To begin anew,
close the application and delete both files.

A separate copy of the application, with a data folder of its own and without updates, is made like this:

```bash
npx tauri build --no-bundle --config src-tauri/tauri.evo.conf.json
```

## Changing the project

A script makes the project. Change `scripts/pump_network/` and run:

```bash
python scripts/pump_network/build.py
python scripts/pump_network/modbus_check.py --minutes 15
```

The second script checks a running simulator over Modbus TCP. It changes setpoints and switches faults on, and puts everything back at the end. With `--watch` it only reads.
