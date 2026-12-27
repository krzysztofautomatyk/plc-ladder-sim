# Industrial MCP server (read-only prototype)

An optional [MCP](https://modelcontextprotocol.io) server inside the app process
lets an AI client read the tags of the simulator. It cannot write anything, and it
reads the process image that the scan keeps anyway, so a call never causes a scan
or a request to a device.

> Training and lab use with simulator data only. It is not a safety function, not a
> control path and not qualified for a production plant.

It is separate from the [dev MCP server](SETUP.md#dev-mcp-server-agents), which
drives the app window and exists only in development builds.

## Turn it on

Open **MCP (AI)** in the project tree:

1. **Klienci → + Dodaj klienta** makes a client with a name, an access (all tags, chosen
   tags, or only the state of the simulator) and an expiry date.
2. The token is shown once. **Pobierz instrukcję** saves a guide for Claude Code, Codex
   and other clients with the token filled in; **Pobierz plik .mcp.json** saves the
   configuration of Claude Code. Both files are secrets: delete them after use.
3. **Uruchom serwer**. The server is off after every start of the app.

**Diagnostyka → Testuj połączenie** goes the way of a client over the real port:
listening, refusal without a token, login, tools and a read. The login is tested while
the panel of the new client is open, because the app does not keep the token. The same
section lists the latest calls and refusals.

Removing a client, or any other change of the clients or the port, restarts a running
server at once and ends every open connection.

The configuration is `mcp_config.json` in the app data folder. If the file is damaged,
the app names it, does not start the server and does not write to it.

## With a file of your own

For a setup without the window, `PLC_INDUSTRIAL_MCP_CONFIG` names a file in the same
format. The server then starts with the app, and the window only shows the
configuration.

```json
{
  "port": 5031,
  "principals": [
    {
      "id": "assistant",
      "role": "viewer",
      "tokenSha256": "<64 hex digits>",
      "tags": ["s_q0", "s_i0"],
      "expiresAtUtc": "2027-03-31T00:00:00Z"
    }
  ]
}
```

A token and its digest:

```bash
TOKEN="$(openssl rand -hex 32)"
printf %s "$TOKEN" | openssl dgst -sha256 -r | cut -d' ' -f1
```

| Field | Meaning |
|-------|---------|
| `port` | Port on `127.0.0.1` (default 5031). The address cannot be changed |
| `id` | 1 to 32 of `a-z`, `0-9`, `-`, `_`; the name in the audit log |
| `role` | `viewer`: all tools, within `tags`. `health`: only `get_data_health` |
| `tokenSha256` | SHA-256 of the token. A token shorter than 32 characters never works |
| `tags` | Ids of the tags this principal may read, or `["*"]` for all |
| `expiresAtUtc` | Required. Checked with every request |

Up to 16 principals. A mistake in the file, including an unknown field, starts
nothing: the reason is in the MCP view, in the Logs view and in the audit log
(`MCP_START_FAILED`). The file is read at every start of the server, so stop and start
it in the window after a change.

A grant is for the id of a tag, not for its address. Whoever edits the tag table in
the app window can point an id at another address.

## Tools

| Tool | Arguments | Result |
|------|-----------|--------|
| `list_assets` | none | The one asset, `plc-sim`, and how many tags you may read |
| `describe_tags` | `assetId`; `tagIds`, or `afterTagId` and `limit` | Name, address, type and comment, in pages of up to 100 |
| `read_tag_values` | `assetId`, `tagIds` (1 to 100), `maxAgeMs` (default 1000) | Values of one finished scan |
| `get_data_health` | `assetId` | State of the engine and age of its data |

There is no tool that writes, takes an address or calls a function by name. There is
no history: the simulator keeps none.

Tags with an id that repeats, is longer than 80 characters or has control
characters are left out.

### What a value says

| Engine | `quality` | `value` | `sourceStatus` |
|--------|-----------|---------|----------------|
| RUN | `good` | shown | `RUN` |
| RUN, first scan not finished | `uncertain` | shown | `RUN_NO_SCAN_YET` |
| STOP | `uncertain` | shown | `STOP` |
| FAULT | `bad` | `null` | `FAULT:<code>` |

Whatever the engine does, an address outside the memory gives `bad` and
`ADDRESS_OUT_OF_RANGE`, and a type that cannot be decoded gives `unknown` and
`TYPE_UNSUPPORTED`. The second includes `DInt`: the project defines no word order
for it, so the server does not guess one.

- `acquisitionAgeMs` is the time since the end of the last finished scan of the
  present run. In STOP and FAULT, and before the first scan, it is `null` and
  `freshness` is `unknown`: Q is cleared after the last scan, and a fault breaks a
  scan off, so that scan does not vouch for the values.
- `freshness` is `fresh` up to `maxAgeMs`. The limit never triggers a read of the
  source, and a limit of 0 is never met.
- `sequence` is the number of the scan.
- `sourceTimestampUtc` is always `null`: the process image keeps no time per value.
- The values of one reply belong to one finished scan. A value that the window or a
  Modbus client writes between two scans is seen as soon as it lands, so a Modbus
  request that writes several registers can be seen half done.

### Errors

A failed call has `isError` and a text with `code`, `message`, `retryable` and
`correlationId`.

| Code | When |
|------|------|
| `INVALID_ARGUMENT` | The arguments do not fit the schema or a limit |
| `ACCESS_DENIED` | One of the tags, or the asset, is unknown or not allowed. The two are not told apart, and the whole request is refused |
| `SOURCE_UNAVAILABLE` | No finished scan could be read within about 20 attempts; try again |
| `INTERNAL_ERROR` | A defect in the server. The audit log has the `correlationId` of the first one |

A tool that the role does not have is the same as one that does not exist: a
JSON-RPC error `-32602`.

At the door: `401` no valid token, `403` a foreign `Host` or any `Origin`, `404`
another path, `408` a request too slow
after its headers (with slow headers the connection just ends), `413` too large, `429` too many requests or
connections, `503` the app is closing.

## Limits

| Limit | Value |
|-------|-------|
| Connections at a time | 32, of them 12 of one principal; more are closed at once or get `429` |
| Requests of one principal | 100 per second |
| Request body | 64 KiB |
| Headers, or an idle connection | 5 s |
| Request after its headers | 10 s |
| Life of a connection | 5 minutes |

## Audit log

The actor is `mcp:<id>`, or `mcp` for a request without a valid token. The first
call of a series (principal, tool, outcome) leaves `MCP_CALL` or `MCP_REFUSED`; the
following ones are counted, and the count is recorded once a minute and when the app
closes (`MCP_CALL_COUNT`, `MCP_REFUSED_COUNT`). `MCP_START` names the port and a
digest of the configuration. The window leaves `MCP_START`, `MCP_STOP`,
`MCP_SET_PORT`, `MCP_ADD_CLIENT`, `MCP_REMOVE_CLIENT` and `MCP_TEST`; a connection test
also causes one refusal `BAD_TOKEN`. Tokens, tag ids, values and text sent by a client are never recorded, and the
messages of the SDK, which can quote such text, are kept out of the Logs view. Killing
the process loses at most the counts of the last minute.

If the audit file cannot be written, reads go on and the window shows the warning
about the log, as for every other action.

## Protocol

SDK: the official [`rmcp`](https://github.com/modelcontextprotocol/rust-sdk) 3.17.0,
pinned. Transport: Streamable HTTP without sessions, with JSON replies. Protocol
revisions 2025-06-18, 2025-11-25 and 2026-07-28.

## Security notes

- The connection is not encrypted. It never leaves the machine: do not forward the
  port or put a proxy in front of it.
- Another program of the same OS user can read the token out of the client's
  configuration. The token protects against other users, web pages and mistakes, not
  against malware in your own account.
- A local program without a token can still occupy the 32 connections and so keep
  clients out. It cannot disturb the scan.
- Names and comments of tags are text typed by users. They are passed on as data,
  without control characters, but a model can still be misled by them.
- What a client reads goes to the AI service that the client uses.
- The server brings further third-party code into the binary; ship its licence texts
  (MIT, Apache-2.0 and others, all permissive) with an installer.

## Benchmark

```bash
node scripts/mcp-bench.mjs
```

Runs the real engine and server in a separate process, without a window, and checks
latency, memory and the scan against targets; CPU is reported. Results of the prototype:
`.planning/phases/05-przemyslowy-serwer-mcp-tylko-do-odczytu/05-BENCHMARK.md`.
