# MCP server for AI clients

What clients can do and how the user allows it is in `docs/INDUSTRIAL_MCP.md`.

| Modules | What they do |
| --- | --- |
| `http.rs`, `config.rs`, `control.rs` | the door: loopback only, tokens, roles, start and stop |
| `contract.rs`, `tools.rs` | tools, their arguments and results |
| `service.rs` | authorization, then the tool |
| `project.rs` | a ladder project written by a client: checked, tried on a copy, proposed to the user |
| `desk.rs` | reading the imported S7 project and the simulated CPU |
| `operate.rs` | the only file that changes the simulation, for the role `operator` |
| `call_log.rs` | audit entries |
| `guide.md`, `scene.md` | what a client reads about writing programs and scenes |
| `bench.rs` | host of `scripts/mcp-bench.mjs` |

Off until the user starts it. Without `operate.rs` nothing here writes to the simulation: a program of a client is loaded
only when the user applies it in the window.
