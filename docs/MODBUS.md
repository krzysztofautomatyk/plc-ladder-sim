# Modbus TCP

Lab-oriented Modbus TCP **slave** for SCADA / HMI integration, with an enterprise
**Translation Matrix** between PLC process image and Modbus tables.

## Defaults

| Parameter | Value |
|-----------|--------|
| Host | `127.0.0.1` |
| Port | **5020** (non-root alternative to 502) |
| Unit ID | any / default |
| Bind | `127.0.0.1:5020` by default |
| Server | **stopped by default**; start it with **Enable Modbus** in the Modbus view |
| Writes | **disabled by default**; enable explicitly in the Modbus view |
| Write-protect mode | **Strict** (exception `0x02`) when a rule is write-protected |

## Start, stop and port change

Enable/port may be configured from the app UI (Modbus view).

- **Enable Modbus** reports success only when the server listens. If the port is
  taken, the app shows the error, the server stays stopped, and nothing starts
  later by itself.
- **Disable Modbus** closes the port and disconnects every connected client. A
  client may lose the reply to a request that was already executed.
- **Apply port** on a running server disconnects every client and starts on the
  new port. If that port is taken, the server stays stopped. On a stopped server
  it only changes the number.
- After a stop, a start on the same port may wait up to about 4 s for the system
  to release it (seen on Windows).
- If the running server cannot accept a new connection, for example because too
  many are open, it tries again every second. Connected clients are still served,
  and the Modbus view shows the reason until accepting works again.
- None of these changes **Allow SCADA writes**; it stays as the user set it.

## Function codes

Typical support via `tokio-modbus` server path: **FC 01–06, 15, 16** (coils, discrete, holding, write single/multi).

### Malformed frames

Every frame is checked before it is decoded. A malformed one closes the
connection it came on, with no Modbus exception in reply and no change in PLC
memory; the reason goes to the log. The server and the other clients go on, and
the same client may connect again. This holds with **Allow SCADA writes** on or
off. A frame is malformed when:

- its MBAP length field is not 2–254,
- the byte count of a write does not match its quantity: one byte per started
  group of 8 coils (FC15), two bytes per register (FC16 and FC23),
- it is too short or too long for its function code; a function the server does
  not know is not checked for this and gets exception `0x01`,
- it has a wrong protocol identifier, a single coil value (FC05) other than
  `0xFF00` or `0x0000`, or a function code above `0x7F`.

Valid frames received ahead of the malformed one are still executed and answered;
anything after it is ignored.

## Translation Matrix

```
+--------------------------+      Bidirectional      +--------------------------+
|   PLC process image      | <---------------------> |   Modbus tables          |
|  (I, Q, M, R, MR, IW)    |     Mapping Engine      | (0x, 1x, 3x, 4x)         |
+--------------------------+                         +--------------------------+
             |                                                    |
             +----------> [ Write Protect Policy Check ] <--------+
```

Rules are compiled into an O(1) index on save. Overlapping Modbus addresses are
rejected. **Internal markers (M) and memory registers (MR) are never exposed by
identity fallback** — only by an explicit enabled rule.

Modbus uses the **saved** map, not unsaved rules in the view. A saved map lives
only until the app is closed. Loading the Water Tank map asks before it drops
unsaved rules.

### Mapping types

| Type | PLC side | Modbus side | Notes |
|------|----------|-------------|-------|
| **Direct** | 1 bit or 1 word | 1 coil/DI or 1 register | Optional `length` for contiguous ranges |
| **Bit→Register** | 16 consecutive bits (e.g. M0–M15) | 1 holding/input register | LSB = `plc_start` |
| **Register→Bit** | 1 word (e.g. R10) | 16 coils/DI | Bit *i* → `modbus_start + i` |

### Write protection

Defense in depth:

1. **Global** “Allow SCADA writes” must be on (`allow_modbus_write`), or **all**
   writes return exception `ServerDeviceFailure` (`0x04`).
2. **Per-rule** `is_write_protected`:
   - **Strict** (default): write → `IllegalDataAddress` (`0x02`), PLC unchanged.
   - **Silent drop**: write is ACKed, PLC unchanged (use with care — SCADA may
     show success while the process image did not change).

Multiple writes (FC15 and FC16) are **all-or-nothing**. Every address in the
request is resolved and checked before the first value is written, so a request
that ends in an exception leaves PLC memory unchanged:

- In **Strict** mode one write-protected target rejects the whole request.
- **Silent drop** skips only the write-protected targets and writes the others. An
  unmapped or out-of-range address still rejects the whole request (`0x02`).

A request is also **one step between two scans**, for reads and writes alike. A
value over several registers is therefore never half old and half new, neither for
the client nor for the program, and all addresses of a request use the same map.
Two requests are two steps: a scan can run between them.

Reads always succeed for mapped (or identity-fallback) addresses. A request that
runs past address 65535 gets `0x02`. A write of no values, or of more than 1968
coils or 123 registers, gets `0x03`.

### Clients

The server takes 32 clients at the same time and closes the connection of one more
at once (it is named in the **Logs** view). A client that sends nothing for
15 minutes is disconnected, so that a lost network does not hold a place for good.

### Forcing Q after STOP or FAULT

Leaving RUN clears every output Q (see
[Outputs on STOP and FAULT](ARCHITECTURE.md#outputs-on-stop-and-fault)). A client
can then force an output only when **both** conditions hold:

1. **Allow SCADA writes** is on. Otherwise every write returns `0x04` and Q does
   not change.
2. The active map lets the client write that output: the address resolves to Q and
   its rule is not write-protected. A write-protected rule, or an unmapped address
   with identity fallback off, returns `0x02`. In **Silent drop** mode a
   write-protected target is acknowledged instead, although Q does not change.

The write does not depend on the engine state: it is accepted in STOP, FAULT and
RUN (in RUN the program overwrites the outputs it writes). A client that writes
cyclically therefore switches an output on again right after STOP, and an FC15
write that coincides with STOP can leave some of its outputs on. STOP is no
protection against a client with write access.

The app starts with the Water Tank map, where Q is read-only (coils 0–15 and
HR101), and the Modbus view has no button that restores the default map. To make
Q writable, clear **WProt** on the coil rule `wt_coil0_q` in the Modbus view (the
table shows no rule id: symbol `DO_BITS`, PLC area Q, start 0), **Save map**, turn
on **Allow SCADA writes** and **Enable Modbus**. Loading Water Tank again while
writes are off, or restarting the app, brings the protection back; loading it with
writes on keeps your map.

### Seed defaults (selected)

| Rule | Type | PLC | Modbus | WProt |
|------|------|-----|--------|-------|
| I0–I15 | Direct | Discrete *i* | 1x *i* | yes (RO) |
| Q0–Q15 | Direct | Coil *i* | 0x *i* | no |
| M0–M15 | Bit→Reg | MemoryBit 0 | HR 100 | no |
| R10 bits | Reg→Bit | Holding 10 | Coil 101–116 | yes |
| R500 | Direct | Holding 500 | HR 500 | yes |
| M100 | Direct | MemoryBit 100 | Coil 200 | no |
| IW0–7 | Direct | InputReg | 3x | yes |

Plus identity fallback (on by default): unmapped coil/DI/HR/IR addresses map to
the same PLC index in the matching process-image area.

The app installs the **Water Tank** map at start, which turns identity fallback
off. With that map only its six R/W registers are writable, and the timer and
counter banks below are not reachable over Modbus. See
[WATER_TANK_MODBUS_MAP.md](WATER_TANK_MODBUS_MAP.md).

## Writes in the audit log

Write requests of clients go to the [audit log](ARCHITECTURE.md#audit-log) with
the actor `modbus`: FC05, FC06, FC15 and FC16, and also FC21, FC22 and FC23, which
the server refuses.

**The first one is recorded at once.** The first accepted write leaves
`MODBUS_WRITE` with the function, the Modbus address, the PLC address and the
value, for example `FC06 addr=104 R100=888`. A request with several values also
names their number and lists at most eight of them:
`FC16 addr=104 qty=3 R100=1 R101=2 R102=3`. The first refusal for a reason leaves
`MODBUS_WRITE_REFUSED`, for example `reason=write_disabled FC06 addr=0 qty=1`.

**The following ones are only counted,** for the whole server and not for each
connection, so a client that reconnects for every write adds no entries. The
accepted writes are one series, and each reason of refusal is another. A count is
recorded as `MODBUS_WRITE_COUNT` (`requests=118`) or `MODBUS_WRITE_REFUSED_COUNT`
(`reason=write_disabled requests=240`). It does not include the request that has an
entry of its own. A count is recorded:

- every 60 s, if something was added;
- before the entry of a server stop (`MODBUS_STOP`), a port change
  (`MODBUS_SET_PORT`) and a switch of **Allow SCADA writes**
  (`MODBUS_SET_WRITE_ENABLED`);
- when the app is closed.

A server stop, a port change of a running server and the switch end every series,
so the next write or refusal is a first one again. A series also ends when 60 s
have passed since its last entry with nothing to count.

| Reason | The request was refused because | The client gets |
|--------|---------------------------------|-----------------|
| `write_disabled` | **Allow SCADA writes** is off | exception `0x04` |
| `protected` | the rule is write-protected, **Strict** mode | exception `0x02` |
| `unmapped` | the address has no rule, or is outside the PLC memory | exception `0x02` |
| `quantity` | it has no values, or more than one request may have | exception `0x03` |
| `unsupported` | FC21, FC22 or FC23 | exception `0x01` |
| `silent_drop` | the rule is write-protected, **Silent drop** mode | no exception |

The counts are numbers of requests, except for `silent_drop`, where they are the
numbers of values left out (`values=3`). A request that is accepted in part counts
both as a write and as `silent_drop`.

**What is not recorded:**

- reads;
- other functions that the server does not support, such as diagnostics;
- a [malformed frame](#malformed-frames), which the server cannot decode: the
  connection closes and the reason goes to the **Logs** view only.

A killed process, a crash or a power loss loses the numbers counted since the last
entry of each series, so at most those of about the last minute.

## Address map sizes (process image)

| Modbus area | PLC meaning | Physical size |
|-------------|-------------|---------------|
| Coils (0x) | Q (and mapped M, etc.) | 4096 |
| Discrete inputs (1x) | I | 4096 |
| Holding registers (4x) | R (+ packed bits) | 4096 |
| Input registers (3x) | Diagnostics / IW | 1024 |

### Timer / counter holding layout (engine)

Disjoint banks so user R0… and T/C status never collide:

- Timer `timer_index = n` → `HR[2048 + 2n]` = ET (ms), `HR[2048 + 2n + 1]` = Q (0/1)
- Counter `counter_index = n` → `HR[3072 + 2n]` = CV, `HR[3072 + 2n + 1]` = Q (0/1)

Live UI compact snapshots include the first **256** bits and **128** holding/MR words
plus **32** input registers (same image from scan events and `get_memory_snapshot`).

### Diagnostic input registers

| Addr | Meaning |
|------|---------|
| IR0 | Run state (0=STOP, 1=RUN, 2=FAULT) |
| IR1 | Cycle time (ms) |
| IR2–IR3 | Scan count (low/high 16 bits) |
| IR4 | Last scan duration (µs, capped) |
| IR5 | Fault code |

## SCADA notes

- Masters can write **coils** and **holding registers** only after **Allow SCADA writes** is enabled **and** the resolved rule is not write-protected (or silent-drop applies).
- Discrete inputs and input registers are **read-only** from the master function-code set; force **I** bits from the UI process image for simulation.
- Example tools: Fuxa, Ignition, SCADA-BR on the same machine — device host `127.0.0.1`, port `5020`.

## Port conflict

```bash
lsof -i :5020   # macOS / Linux
```

Free the port, or choose another one in the Modbus view.

## Security

Modbus is bound to localhost and read-only by default. Per-rule write protection
and the global write gate are lab convenience layers — do not treat this stack as
a hardened field PLC. See [SECURITY.md](../SECURITY.md).
