/**
 * Built-in starter projects for the workspace catalog. They are real,
 * project-centric PLC documents (Main → Transport/Operator/Auxiliary) and run
 * through the same flattening/compile/scan path as user edits.
 */
import type {
  LadderElement,
  LadderProgram,
  PlcProgramUnit,
  PlcSymbol,
  ProjectFile,
  Rung,
  Seed,
  WatchTable,
} from "../types";
import {
  createMainProgram,
  createUserProgram,
  stableProjectId,
} from "../project/projectPrograms";
import { createWatchTable, DEFAULT_MEMORY_CONFIG } from "../project/watchTables";
import { createDemoProgram } from "./demoProgram";

const addr = (area: PlcSymbol["area"], index: number) => ({ area, index });

function tag(
  id: string,
  name: string,
  area: PlcSymbol["area"],
  index: number,
  comment: string,
  data_type: PlcSymbol["data_type"] = area === "holding" || area === "memory_word" || area === "input_reg" ? "word" : "bool",
): PlcSymbol {
  const prefix =
    area === "discrete"
      ? "I"
      : area === "coil"
        ? "Q"
        : area === "holding"
          ? "R"
          : area === "input_reg"
            ? "IW"
            : area === "memory_bit"
              ? "M"
              : "MR";
  return {
    id,
    name,
    area,
    index,
    data_type,
    comment,
    address_display: `${prefix}${index}`,
  };
}

function transportProject(): ProjectFile {
  const id = stableProjectId("Transport 5 Stations", "starter");
  const tags: PlcSymbol[] = [
    tag("tr_t_start", "Start_PB", "discrete", 0, "Start push button"),
    tag("tr_t_stop", "Stop_PB", "discrete", 1, "Stop push button"),
    tag("tr_t_reset", "Reset_PB", "discrete", 2, "Reset push button"),
    tag("tr_t_safety", "Safety_OK", "discrete", 3, "Safety relay healthy"),
    tag("tr_t_safety_t1", "Safety_T1", "discrete", 6, "Safety circuit station 1"),
    tag("tr_t_estop", "E_Stop", "discrete", 7, "Emergency stop"),
    tag("tr_t_s1p", "S1_Presence", "discrete", 16, "Station 1 part presence sensor"),
    tag("tr_t_s1b", "S1_Block", "discrete", 17, "Station 1 conveyor block sensor"),
    tag("tr_t_s2p", "S2_Presence", "discrete", 18, "Station 2 part presence sensor"),
    tag("tr_t_s3p", "S3_Presence", "discrete", 19, "Station 3 part presence sensor"),
    tag("tr_t_s4p", "S4_Presence", "discrete", 20, "Station 4 part presence sensor"),
    tag("tr_t_s5p", "S5_Presence", "discrete", 21, "Station 5 part presence sensor"),
    tag("tr_t_line", "Line_Run", "memory_bit", 1, "Line running latch"),
    tag("tr_t_fault", "Fault", "memory_bit", 2, "Line fault"),
    tag("tr_t_ack", "Ack", "memory_bit", 3, "Operator acknowledgement"),
    tag("tr_t_m1", "Motor_T1", "coil", 0, "Conveyor motor 1"),
    tag("tr_t_m2", "Motor_T2", "coil", 1, "Conveyor motor 2"),
    tag("tr_t_m3", "Motor_T3", "coil", 2, "Conveyor motor 3"),
    tag("tr_t_m4", "Motor_T4", "coil", 3, "Conveyor motor 4"),
    tag("tr_t_m5", "Motor_T5", "coil", 4, "Conveyor motor 5"),
    tag("tr_t_lamp", "Aux_Lamp", "coil", 5, "Auxiliary status lamp"),
  ];

  const transportRungs: Rung[] = [
    {
      id: "tr_n1",
      comment: "Start / Stop / Reset",
      enabled: true,
      or_branches: [
        [{ type: "contact_no", id: "tr_c_start", address: addr("discrete", 0) }],
        [{ type: "contact_no", id: "tr_c_line_seal", address: addr("memory_bit", 1) }],
      ],
      elements: [
        { type: "contact_nc", id: "tr_c_stop", address: addr("discrete", 1) },
        { type: "contact_nc", id: "tr_c_reset", address: addr("discrete", 2) },
        { type: "contact_no", id: "tr_c_safety", address: addr("discrete", 3) },
        { type: "coil", id: "tr_q_line", address: addr("memory_bit", 1) },
      ],
    },
    {
      id: "tr_n2",
      comment: "Station 1 — Conveyor Control",
      enabled: true,
      or_branches: [],
      elements: [
        { type: "contact_no", id: "tr_c_n2_line", address: addr("memory_bit", 1) },
        { type: "contact_no", id: "tr_c_s1p", address: addr("discrete", 16) },
        { type: "contact_nc", id: "tr_c_s1b", address: addr("discrete", 17) },
        {
          type: "ton",
          id: "tr_ton_1",
          preset_ms: 2000,
          timer_index: 0,
          done_address: addr("coil", 0),
        },
      ],
    },
    {
      id: "tr_n31",
      comment: "Station Sequencing — Motor T2",
      enabled: true,
      or_branches: [],
      elements: [
        { type: "contact_no", id: "tr_c_n31_line", address: addr("memory_bit", 1) },
        { type: "contact_no", id: "tr_c_n31_m1", address: addr("coil", 0) },
        { type: "contact_no", id: "tr_c_s2p", address: addr("discrete", 18) },
        { type: "coil", id: "tr_q_m2", address: addr("coil", 1) },
      ],
    },
    {
      id: "tr_n32",
      comment: "Station Sequencing — Motor T3",
      enabled: true,
      or_branches: [],
      elements: [
        { type: "contact_no", id: "tr_c_n32_line", address: addr("memory_bit", 1) },
        { type: "contact_no", id: "tr_c_n32_m2", address: addr("coil", 1) },
        { type: "contact_no", id: "tr_c_s3p", address: addr("discrete", 19) },
        { type: "coil", id: "tr_q_m3", address: addr("coil", 2) },
      ],
    },
    {
      id: "tr_n33",
      comment: "Station Sequencing — Motor T4",
      enabled: true,
      or_branches: [],
      elements: [
        { type: "contact_no", id: "tr_c_n33_line", address: addr("memory_bit", 1) },
        { type: "contact_no", id: "tr_c_n33_m3", address: addr("coil", 2) },
        { type: "contact_no", id: "tr_c_s4p", address: addr("discrete", 20) },
        { type: "coil", id: "tr_q_m4", address: addr("coil", 3) },
      ],
    },
    {
      id: "tr_n34",
      comment: "Station Sequencing — Motor T5",
      enabled: true,
      or_branches: [],
      elements: [
        { type: "contact_no", id: "tr_c_n34_line", address: addr("memory_bit", 1) },
        { type: "contact_no", id: "tr_c_n34_m4", address: addr("coil", 3) },
        { type: "contact_no", id: "tr_c_s5p", address: addr("discrete", 21) },
        { type: "coil", id: "tr_q_m5", address: addr("coil", 4) },
      ],
    },
    {
      id: "tr_n4",
      comment: "Emergency Stop / Safety Monitoring",
      enabled: true,
      or_branches: [],
      elements: [
        { type: "contact_nc", id: "tr_c_estop", address: addr("discrete", 7) },
        { type: "contact_nc", id: "tr_c_safety_t1", address: addr("discrete", 6) },
        { type: "coil", id: "tr_q_fault", address: addr("memory_bit", 2) },
      ],
    },
  ];

  const operatorRungs: Rung[] = [
    {
      id: "op_n1",
      comment: "Operator — acknowledge line fault with Reset_PB",
      enabled: true,
      or_branches: [],
      elements: [
        { type: "contact_no", id: "op_c_reset", address: addr("discrete", 2) },
        { type: "contact_no", id: "op_c_fault", address: addr("memory_bit", 2) },
        { type: "coil", id: "op_q_ack", address: addr("memory_bit", 3) },
      ],
    },
    {
      id: "op_n2",
      comment: "Operator — reset Fault latch when safety circuit is healthy",
      enabled: true,
      or_branches: [],
      elements: [
        { type: "contact_no", id: "op_c_reset2", address: addr("discrete", 2) },
        { type: "contact_no", id: "op_c_safety", address: addr("discrete", 3) },
        { type: "coil_reset", id: "op_q_reset_fault", address: addr("memory_bit", 2) },
      ],
    },
  ];

  const auxiliaryRungs: Rung[] = [
    {
      id: "aux_n1",
      comment: "Auxiliary — status lamp follows line run",
      enabled: true,
      or_branches: [],
      elements: [
        { type: "contact_no", id: "aux_c_line", address: addr("memory_bit", 1) },
        { type: "coil", id: "aux_q_lamp", address: addr("coil", 5) },
      ],
    },
  ];

  const transport = createUserProgram("Transport", transportRungs, {
    id: "tr_prog_transport",
    description: "Five-station conveyor line control",
    version: "1.0.0",
  });
  const operator = createUserProgram("Operator", operatorRungs, {
    id: "tr_prog_operator",
    description: "Operator acknowledge and fault reset",
    version: "1.0.0",
  });
  const auxiliary = createUserProgram("Auxiliary", auxiliaryRungs, {
    id: "tr_prog_auxiliary",
    description: "Status and auxiliary outputs",
    version: "1.0.0",
  });
  const main = createMainProgram([transport.id, operator.id, auxiliary.id]);
  const programs: PlcProgramUnit[] = [main, transport, operator, auxiliary];

  const watchItem = (id: string, symbol: PlcSymbol, access: "ro" | "rw" = "ro") => ({
    id,
    address: symbol.address_display,
    tagId: symbol.id,
    access,
  });
  const s = (tagId: string) => tags.find((t) => t.id === tagId)!;
  const lineTable: WatchTable = {
    ...createWatchTable("Line — Full", 2, [
      {
        id: "tr_ws_start",
        name: "Start / Stop",
        items: [
          watchItem("tr_wi_start", s("tr_t_start"), "rw"),
          watchItem("tr_wi_stop", s("tr_t_stop"), "rw"),
          watchItem("tr_wi_reset", s("tr_t_reset"), "rw"),
          watchItem("tr_wi_line", s("tr_t_line")),
        ],
      },
      {
        id: "tr_ws_s1",
        name: "Station 1",
        items: [
          watchItem("tr_wi_safety", s("tr_t_safety"), "rw"),
          watchItem("tr_wi_s1p", s("tr_t_s1p"), "rw"),
          watchItem("tr_wi_s1b", s("tr_t_s1b"), "rw"),
          watchItem("tr_wi_m1", s("tr_t_m1")),
        ],
      },
      {
        id: "tr_ws_s2",
        name: "Station 2",
        items: [
          watchItem("tr_wi_s2p", s("tr_t_s2p"), "rw"),
          watchItem("tr_wi_m2", s("tr_t_m2")),
          watchItem("tr_wi_fault", s("tr_t_fault")),
        ],
      },
    ]),
  };
  lineTable.id = "tr_wt_line";
  lineTable.columns = 2;
  lineTable.columnWidths = [215, 215];
  const opTable: WatchTable = {
    ...createWatchTable("Operator — Quick View", 2, [
      {
        id: "tr_ws_operator",
        name: "Operator",
        items: [
          watchItem("tr_wi_op_start", s("tr_t_start"), "rw"),
          watchItem("tr_wi_op_line", s("tr_t_line")),
          watchItem("tr_wi_op_ack", s("tr_t_ack")),
          watchItem("tr_wi_op_lamp", s("tr_t_lamp")),
        ],
      },
    ]),
  };
  opTable.id = "tr_wt_operator";
  opTable.columns = 2;
  opTable.columnWidths = [215, 215];

  const seeds: Seed[] = [
    { area: "discrete", index: 0, value: 0 },
    { area: "discrete", index: 3, value: 1 },
    { area: "discrete", index: 6, value: 1 },
    { area: "discrete", index: 16, value: 1 },
    { area: "discrete", index: 18, value: 1 },
    { area: "discrete", index: 19, value: 1 },
    { area: "discrete", index: 20, value: 1 },
    { area: "discrete", index: 21, value: 1 },
    { area: "memory_bit", index: 1, value: 1 },
  ];

  return {
    schema: "plc-ladder-sim-project",
    version: 2,
    id,
    format: "plcproj",
    savedAt: "2026-12-27T10:00:00.000Z",
    name: "Transport 5 Stations",
    programs,
    mainProgramId: main.id,
    program: transport.program,
    tags,
    modbusMap: { entries: [], identity_fallback: true, write_protect_mode: "strict" },
    memoryConfig: { ...DEFAULT_MEMORY_CONFIG },
    seeds,
    watchTables: [lineTable, opTable],
    activeWatchTableId: lineTable.id,
    layout: {
      splitView: true,
      splitRatio: 0.55,
      watchMode: "work",
      watchDock: "docked",
      watchWidth: 470,
    },
  };
}

function demoProject(): ProjectFile {
  const id = stableProjectId("Demo Start Stop", "starter");
  const ladder: LadderProgram = createDemoProgram();
  const user = createUserProgram(ladder.name, ladder.rungs, {
    id: "demo_prog_start_stop",
    description: ladder.description,
    version: ladder.version,
  });
  user.program.metadata = { ...ladder.metadata };
  const main = createMainProgram([user.id]);
  const tags: PlcSymbol[] = [
    tag("demo_i0", "Start", "discrete", 0, "Start push button"),
    tag("demo_i1", "Stop", "discrete", 1, "Stop push button"),
    tag("demo_i2", "Count_Pulse", "discrete", 2, "Counter pulse"),
    tag("demo_i3", "Count_Reset", "discrete", 3, "Counter reset"),
    tag("demo_q0", "Motor_Run", "coil", 0, "Motor run output"),
    tag("demo_q1", "Delay_Done", "coil", 1, "TON done"),
    tag("demo_q2", "Count_Done", "coil", 2, "Counter done"),
    tag("demo_q3", "Cmp_Ok", "coil", 3, "Compare result"),
    tag("demo_r40", "Setpoint", "holding", 40, "Compare A"),
    tag("demo_r41", "Actual", "holding", 41, "Compare B"),
    tag("demo_r42", "Result", "holding", 42, "MOVE destination"),
  ];
  const table = createWatchTable("Demo Watch", 2, [
    {
      id: "demo_ws_io",
      name: "Inputs & Outputs",
      items: [
        { id: "demo_wi_i0", address: "I0", tagId: "demo_i0", access: "rw" },
        { id: "demo_wi_i1", address: "I1", tagId: "demo_i1", access: "rw" },
        { id: "demo_wi_q0", address: "Q0", tagId: "demo_q0", access: "ro" },
        { id: "demo_wi_q1", address: "Q1", tagId: "demo_q1", access: "ro" },
      ],
    },
    {
      id: "demo_ws_reg",
      name: "Registers",
      items: [
        { id: "demo_wi_r40", address: "R40", tagId: "demo_r40", access: "rw" },
        { id: "demo_wi_r42", address: "R42", tagId: "demo_r42", access: "ro" },
      ],
    },
  ]);
  table.columns = 2;
  table.columnWidths = [170, 170];
  return {
    schema: "plc-ladder-sim-project",
    version: 2,
    id,
    format: "plcproj",
    savedAt: "2026-12-27T10:00:00.000Z",
    name: "Demo Start Stop",
    programs: [main, user],
    mainProgramId: main.id,
    program: user.program,
    tags,
    modbusMap: { entries: [], identity_fallback: true, write_protect_mode: "strict" },
    memoryConfig: { ...DEFAULT_MEMORY_CONFIG },
    seeds: [],
    watchTables: [table],
    activeWatchTableId: table.id,
    layout: { splitView: true, splitRatio: 0.55, watchMode: "work" },
  };
}

export function createStarterProjects(): ProjectFile[] {
  return [transportProject(), demoProject()];
}

/** Transport program template alone (used by project templates / tests). */
export function createTransportPrograms(): PlcProgramUnit[] {
  return transportProject().programs ?? [];
}

export type { LadderElement };
