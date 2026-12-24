---
phase: quick-261224-alu
plan: 01
type: execute
wave: 1
depends_on: []
files_modified:
  - src-tauri/Cargo.toml
  - src-tauri/src/lib.rs
  - src-tauri/src/dev_mcp.rs
  - docs/SETUP.md
autonomous: true
requirements: [QUICK-261224-alu]

estimate:
  tokens: 45000
  raw_tokens: 45000
  tasks: 2
  confidence: low

must_haves:
  truths:
    - "With the feature on and PLC_MCP_TOKEN set, an agent can run JS in the real app window over http://127.0.0.1:5030/mcp and get its JSON result back"
    - "Without the feature, without PLC_MCP_TOKEN, or with a token shorter than 32 characters, nothing listens"
    - "A release build does not contain the module, even with --all-features"
    - "A request with a missing or wrong token, any Origin header, or a non-loopback Host never reaches the webview"
    - "A malformed request, a JS exception, a syntax error or a script that never answers gives an error response; the app keeps running"
  artifacts:
    - path: "src-tauri/src/dev_mcp.rs"
      provides: "Token-protected MCP server, ui_eval tool, unit tests"
    - path: "src-tauri/Cargo.toml"
      provides: "Feature dev-mcp, empty and off by default"
    - path: "docs/SETUP.md"
      provides: "How to run it, plus the security caveat"
  key_links:
    - from: "src-tauri/src/lib.rs"
      to: "src-tauri/src/dev_mcp.rs"
      via: "cfg-gated mod and a start call at the end of setup"
    - from: "src-tauri/src/dev_mcp.rs"
      to: "main webview"
      via: "get_webview_window(\"main\") and eval_with_callback"
---

<objective>
Add a dev-only MCP server inside the Tauri process, with one tool `ui_eval`.

Purpose: an agent can click and read the real app window, and so run the manual UAT of phase 1. The user asked for this explicitly.
Output: `src-tauri/src/dev_mcp.rs`, its feature flag and wiring, and a doc note.
</objective>

<execution_context>
@~/.claude/gsd-core/workflows/execute-plan.md
@~/.claude/gsd-core/templates/summary.md
</execution_context>

<context>
@.planning/STATE.md
@AGENTS.md
@src-tauri/src/lib.rs
@src-tauri/Cargo.toml
@docs/SETUP.md

Facts checked in the locked sources (tauri 2.11.5, wry 0.55.1). Do not research them again:

- `WebviewWindow::eval_with_callback(&self, js: impl Into<String>, callback: impl Fn(String) + Send + 'static) -> tauri::Result<()>`. The callback is `Fn`, not `FnOnce`, and runs on the main thread, so it must not block.
- The callback gets the script result as JSON text. A JS exception or syntax error arrives as an empty string with no reason given.
- On macOS wry serializes the result natively and unwraps. A value it cannot serialize can take the app down, so the script handed to the webview must always return a string.
- If the page has not loaded yet, wry queues the script and drops the callback without calling it.
- The page CSP has no `unsafe-eval`, so page code must not evaluate strings. Splice the caller's JS into the script source instead.
- `tauri::async_runtime::spawn` already runs tokio TCP and timers in this app (`src-tauri/src/plc/modbus.rs`). `tokio::net::TcpListener::bind` must run inside the spawned task, not directly in `setup`.
- tokio feature `full` does not include `test-util`, so tests cannot pause time.
</context>

<tasks>

<task type="tracer" tdd="true">
  <name>Task 1: ui_eval end to end, from HTTP request to the main webview</name>
  <files>src-tauri/Cargo.toml, src-tauri/src/lib.rs, src-tauri/src/dev_mcp.rs</files>
  <behavior>
    Drive the connection handler over `tokio::io::duplex` with an injected eval function that counts its calls. No window, no real port.
    - Missing token, wrong token, or a scheme other than Bearer: 401, eval not called
    - Any Origin header, even with a valid token: 403, eval not called
    - Host missing, `evil.example`, or `127.0.0.1.evil.example`: 403. Host `127.0.0.1:5030` and `localhost:5030`: accepted
    - Garbage request line, non-UTF-8 header bytes, bad, duplicate or missing Content-Length, Transfer-Encoding, early EOF, oversized header block, oversized declared body: 4xx or a clean close, never a panic
    - Other path: 404. GET or DELETE on /mcp: 405
    - initialize, ping and tools/list return the expected results; notifications/initialized returns 202 with an empty body
    - tools/call without an id returns 202 and does not call eval
    - Invalid JSON: -32700. Batch array or wrong jsonrpc: -32600. Unknown method: -32601. Unknown tool or missing or non-string js: -32602
    - ui_eval success returns the JSON value as text. JS exception, empty callback string, dropped callback, eval error and timeout each return a tool result with isError true
    - Configuration: no token means disabled; a 31-character token, port 0 and a non-numeric port are errors; the default port is 5030
  </behavior>
  <action>
    Write the tests first, then the code.

    Cargo.toml: add a `[features]` section with an empty `dev-mcp` feature and a comment saying it is dev-only. No default entry, no new dependency, Cargo.lock unchanged.

    lib.rs: declare the module under `cfg(all(feature = "dev-mcp", debug_assertions))`. Under the same cfg, call `dev_mcp::start_from_env(app.handle().clone())` at the end of `setup`, after `app.manage`. Change nothing else there.

    dev_mcp.rs opens with a `//!` block stating the purpose and the security posture. Contents:

    1. Configuration. A pure function takes the optional token and port strings and returns disabled, a config, or a typed `thiserror` error. Minimum token length is 32 characters. `start_from_env` reads PLC_MCP_TOKEN and PLC_MCP_PORT. On a configuration or bind error it logs with `error!` and the app keeps running without the server. On success it logs a `warn!` with the bound address. Never log the token or the submitted JS.

    2. Listener. Bind to Ipv4Addr::LOCALHOST only, with no setting to change that. Spawn one task per connection. On an accept error, log it and pause briefly so the loop does not spin.

    3. HTTP, one request per connection, generic over AsyncRead + AsyncWrite. Caps: 16 KiB for the header block, 256 KiB for the body, 10 s to read the whole request. Every response carries Content-Length and Connection: close; JSON bodies use application/json. Header names are case-insensitive. Reject duplicates of Host, Authorization and Content-Length. Content-Length must be ASCII digits only. Check in this order, all before reading the body: Host and Origin, then token, then path and method, then body length. Host must be exactly 127.0.0.1 or localhost with an optional numeric port. Compare the SHA-256 digests of the expected and received tokens (sha2 is already a dependency), so the comparison does not leak the matching prefix. Use checked slicing (`get`, `split_once`) throughout; no unwrap, expect or direct indexing outside tests.

    4. JSON-RPC, as listed in behavior. Answer initialize with protocolVersion "2025-06-18", a tools capability and serverInfo (name plus CARGO_PKG_VERSION). Offering one version whatever the client asks for is allowed by the MCP spec. A message with no id never runs anything and gets 202; a null id is an invalid request. Parse errors and invalid requests use HTTP 400; other JSON-RPC errors use HTTP 200.

    5. Tool ui_eval, with an inputSchema requiring string `js`. Its description says that `js` is the body of a synchronous function, that `return` gives back a value, and that promises are not awaited. Wrap the JS in a function with a newline before the closing brace, so a trailing line comment is harmless. The wrapper catches exceptions, reports a returned promise as an error, turns undefined into null, and always returns one JSON string holding either the value or the error message. Decode it in two steps: callback text to string, then string to envelope. For an empty callback string, say that the JS probably has a syntax error.

    6. Eval seam. Inject eval as a shared boxed function taking the script and a boxed `Fn(String) + Send` callback and returning Result with a String error. Collect the result through a tokio mpsc channel of capacity 1 using `try_send`, so a dropped callback shows up at once as a closed channel. Keep the eval timeout as a field, 10 s in production and a few ms in tests; the timeout message says the script may still be running. The production function looks up the "main" webview window on every call and returns an error if it is missing.

    Stay within Rust 1.77 std APIs (no LazyLock, no let-chains). Leave tauri.conf.json, capabilities, CSP, the Modbus defaults and the frontend untouched.
  </action>
  <verify>
    <automated>cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check && cargo clippy --manifest-path src-tauri/Cargo.toml --locked --all-targets --all-features -- -D warnings && cargo clippy --manifest-path src-tauri/Cargo.toml --locked --all-targets -- -D warnings && cargo test --manifest-path src-tauri/Cargo.toml --locked --all-features && cargo test --manifest-path src-tauri/Cargo.toml --locked</automated>
  </verify>
  <acceptance_criteria>
    - `cargo test --manifest-path src-tauri/Cargo.toml --all-features -- --list | grep -c '^dev_mcp::.*: test$'` is at least 10 [HEAD=0 EXPECT>=10 @2d94ed9]
    - `grep -c '^dev-mcp = \[\]' src-tauri/Cargo.toml` is 1 [HEAD=0 EXPECT==1 @2d94ed9]
    - `git diff --exit-code 2d94ed9 -- src-tauri/Cargo.lock src-tauri/tauri.conf.json src-tauri/capabilities src-tauri/src/plc src` reports no change
  </acceptance_criteria>
  <done>All listed behaviors are covered by passing tests; formatting, clippy and tests are clean with and without the feature; work is committed.</done>
</task>

<task type="auto">
  <name>Task 2: Doc note, release check and live run against the real window</name>
  <files>docs/SETUP.md</files>
  <precondition>`node_modules` exists at the checkout root, and nothing listens on ports 1500 and 5030. If a port is taken, stop and report it; do not kill a process you did not start.</precondition>
  <action>
    docs/SETUP.md: add PLC_MCP_TOKEN and PLC_MCP_PORT (default 5030) to the table in section 3. Below it add a short subsection "Dev MCP server (agents)" in English, containing:
    - how to run it: export PLC_MCP_TOKEN from `openssl rand -hex 32`, then `npm run tauri:dev -- --features dev-mcp`
    - how to connect: MCP over HTTP at `http://127.0.0.1:5030/mcp` with the Authorization Bearer header, and an example `claude mcp add --transport http` command
    - the tool: `ui_eval`, where `js` is a function body and `return` gives the result
    - the caveat: whoever holds the token can do anything the UI can, including enabling Modbus writes. Use a fresh token per session and do not commit it. The server is off by default and is never part of a release build

    Then run both automated commands. The first proves the module is absent from a release build. The debug grep in it is the positive control and needs the Task 1 builds.

    The second starts the real app with a random token and waits up to 5 minutes for the build. It checks that the Svelte UI has rendered, that a request with no token gets 401 and that one with an Origin header gets 403, then stops the process group it started. Run it with a 600000 ms timeout. Afterwards confirm that ports 1500 and 5030 are free. If something it started is still running, stop that process by its id. If the check fails, fix the cause in dev_mcp.rs and rerun the Task 1 checks.
  </action>
  <verify>
    <automated>cargo check --manifest-path src-tauri/Cargo.toml --locked --release --all-features && ls src-tauri/target/release/deps/plc_ladder_sim_lib-*.d && grep -l 'src/dev_mcp.rs' src-tauri/target/debug/deps/plc_ladder_sim_lib-*.d && ! grep -l 'src/dev_mcp.rs' src-tauri/target/release/deps/plc_ladder_sim_lib-*.d</automated>
    <automated>bash -c 'set -mu; T=$(openssl rand -hex 32); L=$(mktemp); U=http://127.0.0.1:5030/mcp; PLC_MCP_TOKEN=$T npm run tauri:dev -- --features dev-mcp >"$L" 2>&1 & P=$!; trap "kill -- -$P" EXIT; B="{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/call\",\"params\":{\"name\":\"ui_eval\",\"arguments\":{\"js\":\"return document.body.innerText.length > 50\"}}}"; R=; for i in $(seq 1 150); do kill -0 $P 2>/dev/null || break; R=$(curl -s -m 15 -H "Authorization: Bearer $T" -H "Content-Type: application/json" -d "$B" $U); case "$R" in *"\"text\":\"true\""*) break;; esac; sleep 2; done; N=$(curl -s -m 5 -o /dev/null -w "%{http_code}" -d "$B" $U); O=$(curl -s -m 5 -o /dev/null -w "%{http_code}" -H "Authorization: Bearer $T" -H "Origin: http://localhost:1500" -d "$B" $U); echo "result=$R no-token=$N origin=$O"; case "$R" in *"\"text\":\"true\""*) [ "$N" = 401 ] && [ "$O" = 403 ];; *) tail -n 30 "$L"; exit 1;; esac'</automated>
  </verify>
  <acceptance_criteria>
    - `grep -c 'PLC_MCP_TOKEN' docs/SETUP.md` is at least 2 [HEAD=0 EXPECT>=2 @2d94ed9]
    - `grep -c 'features dev-mcp' docs/SETUP.md` is at least 1 [HEAD=0 EXPECT>=1 @2d94ed9]
  </acceptance_criteria>
  <done>The note is in docs/SETUP.md, the release build is shown to exclude the module, the live run returned a value from the real window with 401 and 403 for the bad requests, and no started process is left running.</done>
</task>

</tasks>

<threat_model>
## Trust Boundaries

| Boundary | Description |
|----------|-------------|
| local process or browser page to 127.0.0.1:5030 | Untrusted bytes reach the app process |
| MCP client to main webview | Authenticated JS runs with everything the UI can do, including IPC |

## STRIDE Threat Register

| Threat ID | Category | Component | Severity | Disposition | Mitigation Plan |
|-----------|----------|-----------|----------|-------------|-----------------|
| T-alu-01 | Spoofing | dev_mcp token check | high | mitigate | Bearer token of at least 32 characters, digests compared, checked before the body is read; tested |
| T-alu-02 | Elevation | web page calling localhost (CSRF, DNS rebinding) | high | mitigate | Reject any Origin header and any Host other than 127.0.0.1 or localhost; tested |
| T-alu-03 | Elevation | server shipped to users | high | mitigate | Off by default and compiled only with debug_assertions; release dep-info check in Task 2 |
| T-alu-04 | Denial of service | HTTP parser | medium | mitigate | Header and body caps, read timeout, checked slicing; malformed-input tests |
| T-alu-05 | Information disclosure | token in logs or repo | medium | mitigate | Never logged; docs say to use a fresh token and not commit it |
| T-alu-06 | Elevation | token holder can do anything the UI can | medium | accept | This is the purpose of the tool; documented in docs/SETUP.md |
</threat_model>

<verification>
Both tasks' automated checks pass. `git diff --stat 2d94ed9 -- src-tauri docs src` lists only the four files in `files_modified`.
</verification>

<success_criteria>
An agent holding the token can drive the real window through `ui_eval`. Nobody else can, and default and release builds behave as before.
</success_criteria>

<output>
Create `.planning/quick/261224-alu-dev-mcp-server/261224-alu-SUMMARY.md` when done
</output>
