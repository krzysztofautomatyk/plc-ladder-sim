# Water Tank — Modbus register map (HR 100…150)

**Slave:** `127.0.0.1:5020`  
**FC03** reads holding registers · **FC06/16** writes, only HR marked **R/W** (with *Allow SCADA writes*)  
**Application:** toolbar → **Register map** · tree → *Device config → Register map*  
**Code:** `src/shared/samples/waterTankModbusMap.ts` · JSON: `programs/water_tank_modbus_map.json`  
**Polish:** [WATER_TANK_MODBUS_MAP.md](../WATER_TANK_MODBUS_MAP.md)

The whole image of the station for SCADA is in **holding 100–121** (bits in HR100–103); the rest of the block, HR122–150, is a reserve.

### Writing from SCADA (important)

| Problem | Reason | Solution |
|---------|--------|----------|
| **Exception 0x04 ServerDeviceFailure** | The global gate for writes is closed | **Register map** → ☑ *Allow SCADA writes* or *Apply the map + turn writes on* · or **Modbus TCP** → Allow SCADA writes |
| **Exception 0x02 Illegal Data Address** | A rule only for reading, or an address outside the map. FC15/16 refuses the whole request if only one address in it cannot be written | Write only HR with **R/W** (104–106, 108–110) |
| No connection | Slave OFF | Start Modbus in the application |

The button **Water tank** and the start of the application load the program and its seed. They load the map HR100–150 only while writes are off (a message says that the Modbus map was replaced). With writes on, or when the state of Modbus cannot be read, the map stays as it is. Loading does not change the server and the gate for writes: it starts nothing and turns nothing on, and what is on stays on. You turn them on in **Modbus TCP** (*Enable Modbus* and *Allow SCADA writes*), or with the button *Apply the map + turn writes on* in **Register map**, which does both.

**Mind the addresses:** **HR109 = SP_P1_ON (PLC R106, seed 700)** — this is not PLC R109 (the constant C0).  
To change the threshold of P1 from 700 to 650: **FC06 HR109 = 650** (with writes ON).

---

## Table HR 100–150

| HR | Symbol | PLC | R/W | Content |
|----|--------|-----|-----|---------|
| **100** | DI_PACK | I0…I15 | R | Inputs packed (bit0=I0 … bit9=I9) |
| **101** | DO_PACK | Q0…Q15 | R | Outputs packed (bit0=Q0 … bit4=Q4) |
| **102** | M_LO | M0…M15 | R | Markers of the control |
| **103** | M_HI | M16…M31 | R | Markers of the simulation (ONE/BOTH/ANY/DRAIN) |
| **104** | LEVEL_cm | R100 | R/W\* | Level 0…1000 cm |
| **105** | K_x100 | R101 | R/W | Inflow ×100 |
| **106** | FILL_STEP | R102 | R/W | cm / tick of 200 ms |
| **107** | PUMP_STEP | R103 | R | Output of 1 pump / tick |
| **108** | SP_STOP | R105 | R/W | Stop 200 cm |
| **109** | SP_P1_ON | R106 | R/W | Start P1 700 cm |
| **110** | SP_P2_ON | R107 | R/W | P2 800 cm |
| **111** | CAP | R112 | R | Sum of the output of the pumps |
| **112** | DRAIN | R113 | R | CAP−FILL |
| **113** | FILL_NET | R114 | R | FILL−CAP |
| **114** | P1_HH | R120 | R | Time of P1, h |
| **115** | P1_MM | R121 | R | Time of P1, min |
| **116** | P1_SS | R122 | R | Time of P1, s |
| **117** | P2_HH | R123 | R | Time of P2, h |
| **118** | P2_MM | R124 | R | Time of P2, min |
| **119** | P2_SS | R125 | R | Time of P2, s |
| **120** | P1_STARTS | R126 | R | Starts of P1 |
| **121** | P2_STARTS | R127 | R | Starts of P2 |
| **122…150** | RES_* | — | — | Reserve (not mapped): reading and writing give 0x02 |

\* In RUN with SIM_EN (I0) the program overwrites the level.

### Outside the holding block (only reading)

| Modbus | Content |
|--------|---------|
| Coils 0–15 (FC01) | Q0–Q15 |
| Discrete inputs 0–15 (FC02) | I0–I15 |
| IR0–IR7 (FC04) | Diagnostics, see [MODBUS.md](../MODBUS.md#diagnostic-input-registers) |

Every other address gives 0x02, for reading and for writing.

**Forcing Q:** with this map it is not possible over Modbus, also not in STOP and FAULT. With writes on, the client gets 0x02 (with writes off 0x04 from the global gate), and Q does not change. Q can be forced in the view Process image in STOP or FAULT, or over Modbus after a change of the map: [MODBUS.md](../MODBUS.md#forcing-q-after-stop-or-fault).

### Bits of HR100 (DI_PACK)

| Bit | Tag | Meaning |
|-----|-----|---------|
| 0 | I0 | SIM_EN |
| 1 | I1 | FLT_LO |
| 2 | I2 | FLT_HI |
| 3 | I3 | P1_FAULT |
| 4 | I4 | P2_FAULT |
| 5 | I5 | P1_LOCK |
| 6 | I6 | P2_LOCK |
| 7 | I7 | RST_STAT |
| 8 | I8 | MAN_P1 |
| 9 | I9 | MAN_P2 |
| 10–15 | — | reserve |

### Bits of HR101 (DO_PACK)

| Bit | Tag | Meaning |
|-----|-----|---------|
| 0 | Q0 | P1_RUN |
| 1 | Q1 | P2_RUN |
| 2 | Q2 | ALM_HI |
| 3 | Q3 | ALM_FLT |
| 4 | Q4 | ALM_FAIL |

### Bits of HR102 (M_LO)

| Bit | Tag | Meaning |
|-----|-----|---------|
| 0 | M0 | TICK |
| 2 | M2 | DEMAND |
| 3 | M3 | JOIN_P2 |
| 4 | M4 | P1_OK |
| 5 | M5 | P2_OK |
| 6 | M6 | P1_CMD |
| 7 | M7 | P2_LEAD |
| 8 | M8 | P2_CMD |
| 10 | M10 | V_FLT_LO |
| 11 | M11 | V_FLT_HI |

### Bits of HR103 (M_HI)

| Bit | Tag | Meaning |
|-----|-----|---------|
| 4 | M20 | ONE_P |
| 5 | M21 | BOTH |
| 6 | M22 | ANY_P |
| 9 | M25 | DRAIN_REGIME |

---

## SCADA — one reading

```text
FC03 start=100 quantity=22   → HR100…HR121 (the whole station)
```

A block read from HR100 can have at most 22 registers (from HR122 on it is 0x02). A write with FC16 has to be split into 104–106 and 108–110, because HR107 can only be read.

```python
from pymodbus.client import ModbusTcpClient
c = ModbusTcpClient("127.0.0.1", port=5020)
c.connect()
r = c.read_holding_registers(100, 22)
level, k = r.registers[4], r.registers[5]   # HR104, HR105
di, do = r.registers[0], r.registers[1]     # packs
demand = bool(r.registers[2] & (1 << 2))    # M2 in HR102
print(level, k, di, do, demand)
c.close()
```

---

## Loading

1. Toolbar **Water tank** — program + seed; this map is loaded by itself only while writes are off.  
2. Loading the map on purpose: **Register map** → *Apply the map + turn writes on* (also turns writes on and starts the server).  
3. **Modbus TCP** → *Enable Modbus*, then *Allow SCADA writes* (only HR R/W).
