/** The instruction for an MCP client in English. `polish.ts` says the same in Polish. */
import { claudeCommand, CLAUDE_REMOVE, mcpJson, programs, scopeText, SERVER_NAME, SET_TOKEN, TOKEN_VARIABLE, type ClientAccess } from "../clientFiles";

const ENGINEERING = [
  "- `get_engineering_guide`, `get_project`: description of the language and the current project",
  "- `check_project`: compiling and checking without loading",
  "- `test_program`: a trial in a separate simulator, in virtual time",
  "- `submit_proposal`, `get_proposal`: a proposal for your decision and its result",
  "- `s7_list_items`, `s7_read_item`, `s7_find`: blocks, variables and screens of the project from TIA Portal",
  "- `s7_get_status`, `s7_read_values`: state and values of the simulated S7 controller",
  "- `s7_test_program`: a trial of the S7 program on a separate copy, in virtual time",
  "- `s7_get_scene`: start signals, list of inputs and outputs, plant and visualization of the project, with the format described",
  "- `get_app_state`: ladder simulation, Modbus, audit log and warnings",
];

const OPERATING = [
  "- `s7_control`, `s7_write_values`, `s7_force_values`, `s7_plant`: control of the S7 simulation",
  "- `s7_save_scene`: start signals, operation of the line, its 2D visualization and the places of the signals (for your approval)",
  "- `s7_set_start_values`: start values in data blocks",
  "- `control_simulation`, `write_values`, `force_values`: control of the ladder simulation",
];

export function english(a: ClientAccess): string {
  const secret = `> This file holds no token. Whoever has the token can ${a.role === "operator" ? "control the simulation" : programs(a.role) ? "read the whole project" : "read tags"}, so do not save it in files of a project or in a repository. It is shown only once, when the client is created. If you do not have it, delete the client in the application and add it again.`;
  const tools =
    a.role === "health"
      ? "- `get_data_health`: whether the simulator runs and how old the data are"
      : [
          "- `list_assets`: the available asset and the number of tags",
          "- `describe_tags`: names, addresses and types of tags",
          "- `read_tag_values`: values of 1 to 100 tags from one scan",
          "- `get_data_health`: whether the simulator runs and how old the data are",
          ...(programs(a.role) ? ENGINEERING : []),
          ...(a.role === "operator" ? OPERATING : []),
        ].join("\n");
  const question =
    a.role === "health"
      ? "Check through plc-sim whether the PLC simulator is running."
      : a.role === "operator"
        ? "Check the open S7 project through plc-sim, start the simulation and tell me why the drive does not start. If changing a start value helps, change it and check again."
        : a.role === "engineer"
          ? "Write through plc-sim a program for two alternating pumps, test it, prepare a Modbus TCP map for SCADA and send me a proposal."
          : "Show the list of tags through plc-sim and read their current values.";
  return `# Connecting to PLC Ladder Simulator over MCP

Client: \`${a.id}\` · access: ${scopeText(a)} · valid until: ${a.expiresAt.slice(0, 10)}

${secret}

## Before you start

1. Start PLC Ladder Simulator Pro on the same computer.
2. Open **MCP (AI)** in the project tree and click **Start server**. The server is off after every start of the application.
3. Click **▶ RUN** to have current values.

## Token

Click **Copy token** in the application and keep it in the environment variable \`${TOKEN_VARIABLE}\`. The command asks for it, so it does not stay in the history of the shell.

Windows (PowerShell), for good and for your account:

\`\`\`powershell
${SET_TOKEN.windows}
\`\`\`

macOS and Linux, in the terminal in which you start the client:

\`\`\`bash
${SET_TOKEN.other}
\`\`\`

Then start the client again, on Windows in a new terminal window.

## Claude Code (also the Code tab of the Claude application)

Run once in a terminal:

\`\`\`
${claudeCommand(a)}
\`\`\`

Restart Claude Code and check the connection with the command \`/mcp\`.

If \`${SERVER_NAME}\` is already there, for example with an old token, remove it first: \`${CLAUDE_REMOVE}\`.

Instead of the command you can save this as \`.mcp.json\` in the project folder:

\`\`\`json
${mcpJson(a)}\`\`\`

## Codex CLI

Add to \`~/.codex/config.toml\`:

\`\`\`toml
[mcp_servers.${SERVER_NAME}]
url = "${a.url}"
bearer_token_env_var = "${TOKEN_VARIABLE}"
\`\`\`

## Another MCP client

- Transport: Streamable HTTP
- Address: \`${a.url}\`
- Header: \`Authorization: Bearer <token>\`

A client that runs in the cloud, for example a connector added on claude.ai, cannot see the address 127.0.0.1.

## The first question

> ${question}

## What the client can do

${tools}

${
    a.role === "operator"
      ? "The client controls the simulation itself. You take or refuse changes of the S7 project (start values, signals, visualization) in the bar at the top of the window. Every change has an entry in the audit log. It still only proposes a ladder program: you load it with **Apply** in the **MCP (AI)** view. It does not reach a real controller and does not change the project in TIA Portal."
      : a.role === "engineer"
        ? "The client does not load a program itself. The proposal appears in the **MCP (AI)** view of the application with its ladder, tags and Modbus map. Only **Apply** changes something, and you start the simulation with ▶ RUN. A note that you type when rejecting goes to the AI."
        : "The server only reads. It does not set an output, a register or a program."
  }

## When it does not work

| Symptom | Cause |
|---|---|
| No connection | The application is closed, the server is off or the port differs from the address |
| 401 | Wrong token, or the client was removed or has expired |
| 429 | Too many requests or connections at once |
| \`ACCESS_DENIED\` | The tag does not exist or the client has no access to it |
| \`freshness: unknown\` | The simulation is not running: click ▶ RUN |

**Test connection** in the MCP (AI) view of the application helps.
`;
}
