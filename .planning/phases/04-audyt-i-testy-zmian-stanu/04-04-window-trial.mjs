// Window trial of plan 04-04 (D-23). Drives a separate copy of the app
// (com.plc-ladder-sim.verify) through its dev MCP server, writes to it with a
// Modbus client made of raw TCP sockets and computes every verdict from its own
// assertions. Every start has HOME under src-tauri/target/smoke-home-04.
//
// Build of the copy (the overlay sets identifier com.plc-ladder-sim.verify and
// productName "PLC Ladder Verify"):
//   npx tauri build --debug --bundles app --config <overlay> --features dev-mcp
// Run:
//   TOKEN_FILE=<file with mode 0600 outside the repository> node <this file>
//
// Paths in the results are relative to the repository. The token is read from
// TOKEN_FILE and is never written anywhere.
import { execFileSync, spawn } from "node:child_process";
import crypto from "node:crypto";
import fs from "node:fs";
import http from "node:http";
import net from "node:net";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const SELF = fileURLToPath(import.meta.url);
const REPO = path.resolve(path.dirname(SELF), "../../..");
const ROOT = path.join(REPO, "src-tauri/target/smoke-home-04");
const HOME = path.join(ROOT, "home");
const BIN = path.join(REPO, "src-tauri/target/debug/bundle/macos/PLC Ladder Verify.app/Contents/MacOS/plc-ladder-sim");
const RESULTS = path.join(path.dirname(SELF), "04-04-window-trial.jsonl");
const ID = "com.plc-ladder-sim.verify";
const DATA = path.join(HOME, "Library/Application Support", ID);
const LOG = path.join(DATA, "audit_trail.jsonl");
const MCP_PORT = 5032;
const FIRST_PORT = 5031;
const SECOND_PORT = 5033;

const token = fs.readFileSync(process.env.TOKEN_FILE, "utf8").trim();
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const relative = (p) => path.relative(REPO, p);

// ---------------------------------------------------------------- MCP

function mcp(name, args = {}) {
  const body = JSON.stringify({ jsonrpc: "2.0", id: 1, method: "tools/call", params: { name, arguments: args } });
  return new Promise((res, rej) => {
    const r = http.request(
      {
        host: "127.0.0.1", port: MCP_PORT, path: "/mcp", method: "POST", timeout: 20000,
        headers: { authorization: `Bearer ${token}`, "content-type": "application/json", "content-length": Buffer.byteLength(body) },
      },
      (x) => {
        let s = "";
        x.on("data", (d) => (s += d));
        x.on("end", () => {
          try {
            const j = JSON.parse(s);
            const t = j.result?.content?.[0]?.text;
            if (j.error || j.result?.isError) rej(new Error(t ?? s));
            else {
              try { res(JSON.parse(t)); } catch { res(t); }
            }
          } catch {
            rej(new Error(`${x.statusCode} ${s}`));
          }
        });
      },
    );
    r.on("timeout", () => r.destroy(new Error("MCP timeout")));
    r.on("error", rej);
    r.end(body);
  });
}
const ui = (js) => mcp("ui_eval", { js });
const plcState = () => mcp("plc_state");

async function until(what, fn, ms = 20000) {
  const t = Date.now();
  for (;;) {
    const v = await fn().catch(() => null);
    if (v) return v;
    if (Date.now() - t > ms) throw new Error(`timeout: ${what}`);
    await sleep(100);
  }
}

// ---------------------------------------------------------------- app process

let app = null;
let starts = 0;

/** PIDs that listen on a TCP port; an empty list when nobody does. */
function listeners(port) {
  try {
    return execFileSync("lsof", ["-nP", `-iTCP:${port}`, "-sTCP:LISTEN", "-t"], { encoding: "utf8" })
      .split("\n").filter(Boolean).map(Number);
  } catch (e) {
    if (e.status === 1) return [];
    throw e;
  }
}

/** The TCP ports a process listens on. */
function portsOf(pid) {
  const out = execFileSync("lsof", ["-nP", "-a", "-p", String(pid), "-iTCP", "-sTCP:LISTEN", "-Fn"], { encoding: "utf8" });
  return out.split("\n").filter((l) => l.startsWith("n")).map((l) => Number(l.split(":").pop())).sort();
}

async function start(home) {
  if (path.resolve(home) !== HOME || !HOME.startsWith(`${ROOT}${path.sep}`)) {
    throw new Error(`refusing to start: HOME ${relative(home)} is not ${relative(HOME)}`);
  }
  if (app) throw new Error("an app of this script is still running");
  for (const port of [FIRST_PORT, MCP_PORT, SECOND_PORT]) {
    if (listeners(port).length) throw new Error(`port ${port} is taken`);
  }
  const out = fs.openSync(path.join(ROOT, `app-${++starts}.log`), "a");
  const child = spawn(BIN, [], {
    env: { PATH: process.env.PATH, TMPDIR: process.env.TMPDIR, LANG: "en_US.UTF-8", HOME: home, PLC_MCP_TOKEN: token, PLC_MCP_PORT: String(MCP_PORT) },
    stdio: ["ignore", out, out],
  });
  fs.closeSync(out);
  const mine = { child, exit: null };
  mine.exited = new Promise((res) => child.on("exit", (code, signal) => res((mine.exit = { code, signal }))));
  app = mine;
  fs.writeFileSync(path.join(ROOT, `app-${starts}.pid`), `${child.pid}\n`);
  console.log(`  start pid=${child.pid} HOME=${relative(home)}`);
  await until("window with the program", () => ui(`return /Water tank \\(50\\)/.test(document.body.innerText)`), 90000);
  await mcp("window", { action: "focus" });
  await until("Water Tank loaded", () => ui(`return /^Modbus map replaced/.test(document.querySelector('.msg-bar')?.textContent.trim()??'')`), 30000);
  await sleep(1500);
  return child.pid;
}

/** Ends the process this script started, and no other one. */
async function stop() {
  if (!app) return;
  const mine = app;
  if (!mine.exit) await mcp("menu", { action: "quit" }).catch(() => {});
  await Promise.race([mine.exited, sleep(8000)]);
  if (!mine.exit) {
    mine.child.kill("SIGTERM");
    await Promise.race([mine.exited, sleep(10000)]);
  }
  console.log(`  stop pid=${mine.child.pid}: ${JSON.stringify(mine.exit)}`);
  app = null;
}

process.on("exit", () => app && !app.exit && app.child.kill("SIGTERM"));
for (const signal of ["SIGINT", "SIGTERM"]) process.on(signal, () => process.exit(3));

// ---------------------------------------------------------------- window

async function nav(label) {
  await ui(`[...document.querySelectorAll('.tia-tree-item')].find(b=>b.textContent.includes(${JSON.stringify(label)})).click()`);
  await sleep(400);
}

const clickButton = (text) =>
  ui(`const b=[...document.querySelectorAll('button')].find(b=>b.textContent.trim()===${JSON.stringify(text)});
    if(!b||b.disabled)throw new Error('button not ready: '+${JSON.stringify(text)});b.click()`);

/** The rows of the Audit trail table after Refresh, newest first as shown. */
async function table() {
  if (!(await ui(`return !!document.querySelector('.audit-view')`))) await nav("Audit trail");
  const button = `[...document.querySelectorAll('.audit-view button')].find(b=>b.textContent.trim()==='Refresh')`;
  await until("Refresh ready", () => ui(`return !${button}.disabled`));
  await ui(`${button}.click()`);
  await sleep(200);
  await until("entries loaded", () => ui(`return !${button}.disabled`));
  await sleep(500);
  return ui(`return [...document.querySelectorAll('.audit-view tbody tr')].map(r=>({
    seq:Number(r.cells[0].textContent),actor:r.cells[2].textContent.trim(),action:r.cells[3].textContent.trim(),
    detail:r.cells[4].textContent.trim(),hash:r.cells[5].getAttribute('title')}))`);
}

let lastSeq = 0;

/** The rows added since the last call, oldest first. None may be missing. */
async function newRows() {
  const fresh = (await table()).filter((r) => r.seq > lastSeq).reverse();
  fresh.forEach((r, i) => {
    if (r.seq !== lastSeq + 1 + i) throw new Error(`row ${lastSeq + 1 + i} is not in the table`);
  });
  if (fresh.length) lastSeq = fresh.at(-1).seq;
  return fresh;
}

const brief = (r) => [r.actor, r.action, r.detail];

/** The path the Audit trail view names. A path outside the trial stops the run. */
async function guardPath() {
  await nav("Audit trail");
  const line = await until("line about the log file", () =>
    ui(`return [...document.querySelectorAll('.audit-view > p.audit-line')].map(p=>p.textContent.trim()).join('\\n')||null`), 30000);
  const shown = /(?:started a new one|File checked at startup): (.+?)\. (?:The next start|The check finds)/.exec(line)?.[1];
  if (shown !== LOG || !shown.startsWith(`${ROOT}${path.sep}`) || !shown.includes(ID)) {
    await stop();
    console.error(`SAFETY STOP: the window names ${shown}, expected ${relative(LOG)}`);
    process.exit(2);
  }
  return relative(shown);
}

// ---------------------------------------------------------------- Modbus client

/** One TCP connection. Every frame it sends is well formed. */
function connect(port) {
  return new Promise((resolve, reject) => {
    const socket = net.connect({ host: "127.0.0.1", port });
    let buffer = Buffer.alloc(0);
    let waiting = null;
    let transaction = 0;
    const fail = (e) => {
      reject(e);
      waiting?.reject(e);
      waiting = null;
    };
    socket.setTimeout(10000, () => socket.destroy(new Error("Modbus timeout")));
    socket.on("error", fail);
    socket.on("close", () => fail(new Error("connection closed")));
    socket.on("data", (d) => {
      buffer = Buffer.concat([buffer, d]);
      if (buffer.length < 7 || buffer.length < 6 + buffer.readUInt16BE(4)) return;
      const reply = buffer.subarray(7, 6 + buffer.readUInt16BE(4));
      buffer = buffer.subarray(6 + buffer.readUInt16BE(4));
      waiting?.resolve(reply);
      waiting = null;
    });
    socket.once("connect", () =>
      resolve({
        request(pdu) {
          return new Promise((res, rej) => {
            waiting = { resolve: res, reject: rej };
            const header = Buffer.alloc(7);
            header.writeUInt16BE(++transaction & 0xffff, 0);
            header.writeUInt16BE(pdu.length + 1, 4);
            header.writeUInt8(1, 6);
            socket.write(Buffer.concat([header, pdu]));
          });
        },
        close: () => socket.end(),
      }),
    );
  });
}

const words = (...values) => {
  const b = Buffer.alloc(values.length * 2);
  values.forEach((v, i) => b.writeUInt16BE(v, i * 2));
  return b;
};
const fc03 = (addr, qty) => Buffer.concat([Buffer.from([3]), words(addr, qty)]);
const fc06 = (addr, value) => Buffer.concat([Buffer.from([6]), words(addr, value)]);
const fc16 = (addr, values) =>
  Buffer.concat([Buffer.from([0x10]), words(addr, values.length), Buffer.from([values.length * 2]), words(...values)]);
const fc22 = (addr, and, or) => Buffer.concat([Buffer.from([0x16]), words(addr, and, or)]);

/** Acknowledged, or refused with an exception code. */
function outcome(pdu, reply) {
  if (reply[0] === pdu[0]) return { ack: true };
  if (reply[0] === (pdu[0] | 0x80)) return { exception: reply[1] };
  throw new Error(`unexpected reply ${reply.toString("hex")}`);
}

/** One write on a connection of its own. */
async function writeOnce(port, pdu) {
  const c = await connect(port);
  try {
    return outcome(pdu, await c.request(pdu));
  } finally {
    c.close();
  }
}

async function readHolding(port, addr) {
  const c = await connect(port);
  try {
    const reply = await c.request(fc03(addr, 1));
    if (reply[0] !== 3) throw new Error(`read of HR${addr} refused: ${reply.toString("hex")}`);
    return reply.readUInt16BE(2);
  } finally {
    c.close();
  }
}

// What the client was told, for the account of steps 5 to 9 (and step 4).
const told = { acknowledged: 0, write_disabled: 0, protected: 0, unmapped: 0, unsupported: 0 };

/** The same numbers, as the entries of the audit log give them. */
function counted(entries) {
  const sum = { acknowledged: 0, write_disabled: 0, protected: 0, unmapped: 0, unsupported: 0 };
  for (const e of entries.filter((e) => e.actor === "modbus")) {
    const reason = /^reason=(\w+)/.exec(e.detail)?.[1];
    if (e.action === "MODBUS_WRITE") sum.acknowledged += 1;
    else if (e.action === "MODBUS_WRITE_COUNT") sum.acknowledged += Number(/^requests=(\d+)$/.exec(e.detail)[1]);
    else if (e.action === "MODBUS_WRITE_REFUSED") sum[reason] += 1;
    else if (e.action === "MODBUS_WRITE_REFUSED_COUNT") sum[reason] += Number(/ requests=(\d+)$/.exec(e.detail)[1]);
  }
  return sum;
}

const seen = []; // every row the table showed in the first session

// ---------------------------------------------------------------- files

const fileEntries = () => fs.readFileSync(LOG, "utf8").split("\n").filter(Boolean).map((l) => JSON.parse(l));

/** The entries follow each other from the first one, hashes included. */
function chainHolds(entries) {
  let prev = "0".repeat(64);
  return entries.every((e, i) => {
    const text = [e.prev_hash, e.timestamp.replace(/Z$/, "+00:00"), e.actor, e.action, e.detail, e.program_hash, e.sequence].join("|");
    const ok = e.sequence === i + 1 && e.prev_hash === prev && e.entry_hash === crypto.createHash("sha256").update(text).digest("hex");
    prev = e.entry_hash;
    return ok;
  });
}

// ---------------------------------------------------------------- runner

function record(step, verdict, measured, failed) {
  const line = JSON.stringify({ step, verdict, measured, failed })
    .split(`${REPO}${path.sep}`).join("")
    .split(os.homedir()).join("~");
  fs.appendFileSync(RESULTS, `${line}\n`);
  console.log(`step ${step}: ${verdict}`);
}

async function step(n, body) {
  if (!app) return record(n, "NOT RUN", {}, ["no running app of this script"]);
  const failed = [];
  const measured = {};
  let ran = 0;
  const check = (name, ok, got) => {
    ran++;
    if (!ok) failed.push(got === undefined ? name : `${name}: ${JSON.stringify(got)}`);
    console.log(`  ${ok ? "ok  " : "FAIL"} ${n} ${name}${ok ? "" : ` -> ${JSON.stringify(got)}`}`);
    return ok;
  };
  const same = (name, got, want) => check(name, JSON.stringify(got) === JSON.stringify(want), { got, want });
  const rows = async () => {
    const fresh = await newRows();
    seen.push(...fresh);
    return fresh;
  };
  let finished = false;
  console.log(`step ${n}`);
  try {
    await body({ check, same, measured, rows });
    finished = true;
  } catch (e) {
    failed.push(`exception: ${e.message}`);
    console.log(`  FAIL ${n} exception: ${e.stack}`);
  }
  measured.assertions = ran;
  record(n, finished && ran > 0 && failed.length === 0 ? "PASS" : "FAIL", measured, failed);
}

if (fs.existsSync(ROOT)) {
  let aside = `${ROOT}-przerwany`;
  for (let i = 2; fs.existsSync(aside); i++) aside = `${ROOT}-przerwany-${i}`;
  fs.renameSync(ROOT, aside);
}
fs.mkdirSync(HOME, { recursive: true });

try {
  await start(HOME);
} catch (e) {
  console.error(`start failed: ${e.message}`);
  await stop();
}
// Nothing is clicked that changes something before the window has named the log.
const logPath = app ? await guardPath() : null;

// ------------------------------------- 1: start and forcing

await step(1, async ({ check, same, measured, rows }) => {
  measured.log = logPath;
  measured.pid = app.child.pid;
  const startup = await rows();
  const holdings = [[100, 500], [101, 150], [102, 10], [105, 200], [106, 700], [107, 800], [108, 100], [109, 0],
    [110, 1000], [115, 1], [116, 60], [120, 0], [121, 0], [122, 0], [123, 0], [124, 0], [125, 0], [126, 0], [127, 0]];
  same("actions at start", startup.map((r) => `${r.actor} ${r.action}`), [
    "system APPLICATION_START", "operator UPDATE_PROGRAM", ...holdings.map(() => "operator SET_HOLDING"),
    "operator SET_DISCRETE", "operator SET_SYMBOLS", "operator MODBUS_SET_MAP",
  ]);
  same("start detail", startup[0]?.detail, "PLC Ladder Simulator Pro boot (restored=0, log=new)");
  same("19 SET_HOLDING", startup.filter((r) => r.action === "SET_HOLDING").map((r) => r.detail), holdings.map(([a, v]) => `R${a}=${v}`));
  const tags = startup.find((r) => r.action === "SET_SYMBOLS")?.detail;
  same("SET_SYMBOLS", tags, "count=41 added=41 [SIM_EN I0, FLT_LO I1, FLT_HI I2, P1_FAULT I3, P2_FAULT I4, P1_LOCK I5, " +
    "P2_LOCK I6, RST_STAT I7, MAN_P1 I8, MAN_P2 I9, +31 more] removed=12 [Start_PB I0, Stop_PB I1, Count_Pulse I2, " +
    "Count_Reset I3, Motor_Run Q0, Delay_Done Q1, Count_Done Q2, Cmp_Ok Q3, Timer_ET R2048, Setpoint R40, +2 more] changed=0");
  measured.startupRows = startup.length;
  measured.symbols = tags;

  same("engine stopped", (await plcState()).run_state.toLowerCase(), "stop");
  await nav("Process image");
  const bitM5 = `[...document.querySelectorAll('.mem-view tbody tr')].find(r=>r.cells[0].textContent.trim()==='M5').querySelector('button.bit')`;
  const bitQ5 = `document.querySelector('.mem-view button[aria-label="Q5"]')`;
  const input = (addr) => `[...document.querySelectorAll('.mem-view tbody tr')].find(r=>r.cells[0].textContent.trim()==='${addr}').querySelector('input')`;
  const type = (addr, value) => `const i=${input(addr)};i.value='${value}';i.dispatchEvent(new Event('change',{bubbles:true}))`;
  const changes = [
    [`${bitQ5}.click()`, "SET_COIL", "Q5=true", `return ${bitQ5}.textContent.trim()`, "1"],
    [`${bitM5}.click()`, "SET_MEMORY_BIT", "M5=true", `return ${bitM5}.textContent.trim()`, "1"],
    [type("R60", 888), "SET_HOLDING", "R60=888", `return ${input("R60")}.value`, "888"],
    [type("MR5", 12), "SET_MEMORY_WORD", "MR5=12", `return ${input("MR5")}.value`, "12"],
  ];
  measured.forced = [];
  for (const [act, action, detail, read, want] of changes) {
    await nav("Process image");
    await ui(act);
    await sleep(1200);
    same(`view shows ${detail}`, await ui(read), want);
    const added = await rows();
    same(`one row for ${detail}`, added.map(brief), [["operator", action, detail]]);
    measured.forced.push(...added.map((r) => `${r.actor} ${r.action} ${r.detail}`));
  }
  // The view is built again here, from what the backend sends.
  await nav("Process image");
  await sleep(1500);
  same("values after the view is opened again", await ui(`return [${bitQ5}.textContent.trim(),${bitM5}.textContent.trim(),${input("R60")}.value,${input("MR5")}.value]`), ["1", "1", "888", "12"]);
  const state = await plcState();
  check("Q5 is on in plc_state", state.outputs_on.includes(5), state.outputs_on);
  measured.outputsOn = state.outputs_on;
});

// ------------------------------------- 2: tags

await step(2, async ({ same, measured, rows }) => {
  await nav("PLC tags");
  const save = async () => {
    await clickButton("Save table");
    await sleep(800);
    return rows();
  };
  const nameOf = (name) => `[...document.querySelectorAll('.lad-paper tbody input[maxlength="10"]')].find(i=>i.value==='${name}')`;
  const rename = (from, to) => ui(`const i=${nameOf(from)};i.value='${to}';i.dispatchEvent(new Event('input',{bubbles:true}))`);
  measured.rows = [];
  const expect = async (edit, detail) => {
    await nav("PLC tags");
    await edit();
    await sleep(300);
    const added = await save();
    same(`row for ${detail}`, added.map(brief), [["operator", "SET_SYMBOLS", detail]]);
    measured.rows.push(...added.map((r) => r.detail));
  };
  await expect(async () => {
    await clickButton("+ Tag");
    await sleep(300);
    await rename("New_Tag", "Trial_Tag");
  }, "count=42 added=1 [Trial_Tag I0] removed=0 changed=0");
  await expect(() => rename("Trial_Tag", "Trial_Tg2"), "count=42 added=0 removed=0 changed=1 [Trial_Tag I0 -> Trial_Tg2 I0]");
  await expect(() => ui(`${nameOf("Trial_Tg2")}.closest('tr').querySelector('button').click()`), "count=41 added=0 removed=1 [Trial_Tg2 I0] changed=0");
  await expect(async () => {}, "count=41 no changes");
});

// ------------------------------------- 3: clearing the logs

await step(3, async ({ check, same, measured, rows }) => {
  await nav("Logs");
  await sleep(1500);
  await clickButton("Clear");
  await sleep(2500);
  const lines = await mcp("logs", { limit: 500, level: "info" });
  const oldest = lines[0];
  check("oldest log line is the audit entry", oldest?.message === "audit" && /::audit$/.test(oldest?.target ?? "") && /CLEAR_LOGS/.test(oldest?.fields ?? ""), oldest);
  const first = await ui(`return document.querySelector('.logs-table tbody tr')?.textContent.replace(/\\s+/g,' ').trim()??null`);
  check("first row of the Logs view is that line", /audit.*CLEAR_LOGS/.test(first ?? ""), first);
  const added = await rows();
  same("one row", added.map((r) => [r.actor, r.action]), [["operator", "CLEAR_LOGS"]]);
  const removed = Number(/^removed=(\d+)$/.exec(added[0]?.detail ?? "")?.[1]);
  check("removed is above zero", removed > 0, added[0]?.detail);
  measured.detail = added[0]?.detail;
  measured.linesAfter = lines.length;
  measured.oldestFields = oldest?.fields?.replace(/hash=\S+/, "hash=...");
});

// ------------------------------------- 4: server on, writes off

const setPort = async (port) => {
  await nav("Modbus TCP");
  await ui(`const i=document.querySelector('.lad-paper section input[type=number]');i.value='${port}';i.dispatchEvent(new Event('input',{bubbles:true}))`);
  await clickButton("Apply port");
  await until(`port ${port} in plc_state`, async () => (await plcState()).modbus.port === port);
};

await step(4, async ({ check, same, measured, rows }) => {
  same("nobody listens on 5031", listeners(FIRST_PORT), []);
  await setPort(FIRST_PORT);
  await clickButton("Enable Modbus");
  await until("server running", async () => (await plcState()).modbus.running);
  same("the copy listens on 5031", listeners(FIRST_PORT), [app.child.pid]);
  same("writes are off", (await plcState()).modbus.write_enabled, false);
  const markers = await readHolding(FIRST_PORT, 102);
  check("bit 5 of HR102 is set (M5)", (markers & (1 << 5)) !== 0, markers);
  const before = await readHolding(FIRST_PORT, 104);
  const replies = [];
  for (let i = 0; i < 5; i++) {
    const r = await writeOnce(FIRST_PORT, fc06(104, 321));
    if (r.exception === 4) told.write_disabled++;
    replies.push(r);
  }
  same("five exceptions 4", replies, Array(5).fill({ exception: 4 }));
  same("R100 did not change", await readHolding(FIRST_PORT, 104), before);
  const added = await rows();
  same("rows", added.map(brief), [
    ["operator", "MODBUS_SET_PORT", "5031"],
    ["operator", "MODBUS_START", "port=5031"],
    ["modbus", "MODBUS_WRITE_REFUSED", "reason=write_disabled FC06 addr=104 qty=1"],
  ]);
  Object.assign(measured, { listener: listeners(FIRST_PORT), hr102: markers, hr104: before, replies: replies.map((r) => r.exception), modbusRows: added.filter((r) => r.actor === "modbus").length });
});

// ------------------------------------- 5: writes on, 65 s of writes

await step(5, async ({ check, same, measured, rows }) => {
  await nav("Modbus TCP");
  await ui(`[...document.querySelectorAll('.lad-paper label')].find(l=>l.textContent.includes('Allow SCADA writes')).querySelector('input').click()`);
  await until("writes on", async () => (await plcState()).modbus.write_enabled);
  same("count of refusals before the switch", (await rows()).map(brief), [
    ["modbus", "MODBUS_WRITE_REFUSED_COUNT", "reason=write_disabled requests=4"],
    ["operator", "MODBUS_SET_WRITE_ENABLED", "true"],
  ]);
  await clickButton("▶ RUN");
  await until("RUN", async () => (await plcState()).run_state.toLowerCase() === "run");
  same("rows of RUN", (await rows()).map((r) => `${r.actor} ${r.action}`), ["operator UPDATE_PROGRAM", "operator START_SIMULATION"]);

  const SECONDS = 65;
  const PERIOD = 50;
  const total = (SECONDS * 1000) / PERIOD;
  const samples = [];
  const sample = async (t) => {
    const s = await plcState();
    samples.push({ t, scan_count: s.scan_count, state: s.run_state.toLowerCase() });
  };
  let kept = await connect(FIRST_PORT);
  let acknowledged = 0;
  const other = [];
  const t0 = Date.now();
  await sample(0);
  const sampling = [];
  for (let s = 5; s <= SECONDS; s += 5) sampling.push(sleep(s * 1000).then(() => sample(s)));
  for (let i = 0; i < total; i++) {
    const wait = t0 + i * PERIOD - Date.now();
    if (wait > 0) await sleep(wait);
    const pdu = fc06(104, (i % 900) + 1);
    // Every second write on a new connection.
    const r = i % 2 ? await writeOnce(FIRST_PORT, pdu) : outcome(pdu, await kept.request(pdu));
    if (r.ack) acknowledged++;
    else other.push(r);
  }
  const elapsed = (Date.now() - t0) / 1000;
  kept.close();
  await Promise.all(sampling);
  told.acknowledged += acknowledged;
  samples.sort((a, b) => a.t - b.t);

  same("every write acknowledged", [acknowledged, other.length], [total, 0]);
  check("about 20 writes a second for 65 s", elapsed >= 64 && elapsed <= 68, elapsed);
  const growth = samples.slice(1).map((s, i) => s.scan_count - samples[i].scan_count);
  check("scan_count grows in every 5 s sample", growth.length === 13 && growth.every((g) => g > 0), growth);
  check("state is RUN in every sample", samples.every((s) => s.state === "run"), samples.map((s) => s.state));

  const added = await rows();
  same("exactly two rows", added.map((r) => [r.actor, r.action]), [["modbus", "MODBUS_WRITE"], ["modbus", "MODBUS_WRITE_COUNT"]]);
  same("first write", added[0]?.detail, "FC06 addr=104 R100=1");
  check("count text", /^requests=\d+$/.test(added[1]?.detail ?? ""), added[1]?.detail);
  const entries = fileEntries();
  const at = (row) => Date.parse(entries.find((e) => e.entry_hash === row?.hash)?.timestamp);
  const gap = (at(added[1]) - at(added[0])) / 1000;
  check("the count came 59 to 63 s after the first write", gap >= 59 && gap <= 63, gap);
  Object.assign(measured, {
    writes: total, acknowledged, seconds: elapsed, secondsToCount: gap,
    firstWrite: added[0]?.detail, count: added[1]?.detail, scanGrowthPer5s: growth, loadavg: os.loadavg().map(Math.round),
  });
});

// ------------------------------------- 6: three more reasons

await step(6, async ({ same, measured, rows }) => {
  const before = [await readHolding(FIRST_PORT, 105), await readHolding(FIRST_PORT, 107)];
  const attempts = [
    ["protected", fc06(107, 999), 2],
    ["unmapped", fc06(500, 999), 2],
    ["unsupported", fc22(105, 0xffff, 0), 1],
  ];
  measured.replies = {};
  for (const [reason, pdu, code] of attempts) {
    const replies = [];
    for (let i = 0; i < 3; i++) {
      const r = await writeOnce(FIRST_PORT, pdu);
      if (r.exception === code) told[reason]++;
      replies.push(r);
    }
    same(`${reason}: exception ${code} three times`, replies, Array(3).fill({ exception: code }));
    measured.replies[reason] = replies.map((r) => r.exception);
  }
  const added = await rows();
  same("three rows", added.map(brief), [
    ["modbus", "MODBUS_WRITE_REFUSED", "reason=protected FC06 addr=107 qty=1"],
    ["modbus", "MODBUS_WRITE_REFUSED", "reason=unmapped FC06 addr=500 qty=1"],
    ["modbus", "MODBUS_WRITE_REFUSED", "reason=unsupported FC22 addr=105 qty=1"],
  ]);
  const after = [await readHolding(FIRST_PORT, 105), await readHolding(FIRST_PORT, 107)];
  same("HR105 and HR107 unchanged", after, before);
  measured.hr105hr107 = { before, after };
});

// ------------------------------------- 7: port change on a running server

await step(7, async ({ check, same, measured, rows }) => {
  same("server still running", (await plcState()).modbus.running, true);
  await setPort(SECOND_PORT);
  await until("server running", async () => (await plcState()).modbus.running);
  const added = await rows();
  const rest = Number(/^requests=(\d+)$/.exec(added[0]?.detail ?? "")?.[1]);
  check("first row is the count of writes", added[0]?.action === "MODBUS_WRITE_COUNT" && rest > 0, added[0]);
  same("rows after it", added.slice(1).map(brief), [
    ["modbus", "MODBUS_WRITE_REFUSED_COUNT", "reason=protected requests=2"],
    ["modbus", "MODBUS_WRITE_REFUSED_COUNT", "reason=unmapped requests=2"],
    ["modbus", "MODBUS_WRITE_REFUSED_COUNT", "reason=unsupported requests=2"],
    ["operator", "MODBUS_SET_PORT", "5033"],
  ]);
  same("account since step 4", counted(seen), told);
  same("the copy listens on 5033", listeners(SECOND_PORT), [app.child.pid]);
  const r = await writeOnce(SECOND_PORT, fc16(104, [1, 2, 3]));
  if (r.ack) told.acknowledged++;
  same("FC16 acknowledged", r, { ack: true });
  const write = await rows();
  same("FC16 row", write.map(brief), [["modbus", "MODBUS_WRITE", "FC16 addr=104 qty=3 R100=1 R101=2 R102=3"]]);
  Object.assign(measured, { countsBeforeSetPort: added.slice(0, -1).map((x) => x.detail), account: { ...told }, fc16: write[0]?.detail });
});

// ------------------------------------- 8: server off

await step(8, async ({ check, same, measured, rows }) => {
  const replies = [];
  for (let i = 0; i < 4; i++) {
    const r = await writeOnce(SECOND_PORT, fc06(104, 10 + i));
    if (r.ack) told.acknowledged++;
    replies.push(r);
  }
  same("four writes acknowledged", replies, Array(4).fill({ ack: true }));
  await nav("Modbus TCP");
  await clickButton("Disable Modbus");
  await until("server stopped", async () => !(await plcState()).modbus.running);
  const added = await rows();
  same("count before the stop", added.map(brief), [
    ["modbus", "MODBUS_WRITE_COUNT", "requests=4"],
    ["operator", "MODBUS_STOP", "port=5033"],
  ]);
  const refused = await connect(SECOND_PORT).then((c) => (c.close(), "connected"), (e) => e.code);
  check("connection on 5033 is refused", refused === "ECONNREFUSED", refused);
  same("account since step 4", counted(seen), told);
  Object.assign(measured, { rows: added.map((r) => `${r.action} ${r.detail}`), connect: refused, account: { ...told } });
});

// ------------------------------------- 9: closing with a running server

await step(9, async ({ check, same, measured, rows }) => {
  await nav("Modbus TCP");
  await clickButton("Enable Modbus");
  await until("server running", async () => (await plcState()).modbus.running);
  const replies = [];
  for (let i = 0; i < 3; i++) {
    const r = await writeOnce(SECOND_PORT, fc06(104, 20 + i));
    if (r.ack) told.acknowledged++;
    replies.push(r);
  }
  same("three writes acknowledged", replies, Array(3).fill({ ack: true }));
  same("rows before closing", (await rows()).map(brief), [
    ["operator", "MODBUS_START", "port=5033"],
    ["modbus", "MODBUS_WRITE", "FC06 addr=104 R100=20"],
  ]);
  const state = await plcState();
  same("server running at the moment of closing", [state.modbus.running, state.modbus.port], [true, SECOND_PORT]);
  const mine = app;
  const t0 = Date.now();
  await mcp("menu", { action: "quit" }).catch(() => {});
  await Promise.race([mine.exited, sleep(8000)]);
  const ms = Date.now() - t0;
  check("the process ended by itself", !!mine.exit, mine.exit);
  same("exit code 0", mine.exit, { code: 0, signal: null });
  check("in less than 5 s", ms < 5000, ms);
  measured.closeMs = ms;
  measured.exit = mine.exit;
  app = null;

  const entries = fileEntries();
  const last = entries.at(-1);
  same("last line of the log", [last.actor, last.action, last.detail], ["modbus", "MODBUS_WRITE_COUNT", "requests=2"]);
  const lastStart = entries.map((e) => e.action).lastIndexOf("MODBUS_START");
  check("no MODBUS_STOP after the last start", !entries.slice(lastStart).some((e) => e.action === "MODBUS_STOP"), entries.slice(lastStart).map((e) => e.action));
  check("hash chain holds", chainHolds(entries), entries.length);
  same("account of the whole session, from the file", counted(entries), told);
  measured.lastLine = `${last.actor} ${last.action} ${last.detail}`;
  measured.entries = entries.length;
  measured.account = { ...told };

  measured.pidAfterRestart = await start(HOME);
  measured.logAfterRestart = await guardPath();
  const badges = await ui(`return [...document.querySelectorAll('.audit-view .tia-actions .tia-badge')].map(b=>b.textContent.trim())`);
  same("badge after restart", badges, ["CHECK PASSED"]);
  const after = await plcState();
  same("Modbus is off after restart", [after.modbus.enabled, after.modbus.running], [false, false]);
  same("the copy listens only on the MCP port", portsOf(app.child.pid), [MCP_PORT]);
  const boot = fileEntries().filter((e) => e.action === "APPLICATION_START").at(-1);
  same("second start detail", boot.detail, `PLC Ladder Simulator Pro boot (restored=${entries.length}, log=ok)`);
  measured.badgeAfterRestart = badges;
});

// ------------------------------------- 10: the view at 1024x700

await step(10, async ({ check, same, measured }) => {
  await mcp("window", { action: "resize", width: 1024, height: 700 });
  await sleep(1500);
  await nav("Audit trail");
  const rows = await table();
  const win = await mcp("window", { action: "state" });
  same("window is 1024x700", [win.width, win.height], [1024, 700]);
  const actors = [...new Set(rows.map((r) => r.actor))].sort();
  same("actors in the table", actors, ["modbus", "operator", "system"]);
  const L = await ui(`const t=document.querySelector('.audit-view table');let a=t.parentElement;
    while(a&&!/(auto|scroll)/.test(getComputedStyle(a).overflowY))a=a.parentElement;
    const d=document.documentElement;const box=e=>e.getBoundingClientRect();
    const head=[...t.querySelectorAll('thead th')];const hash=head.at(-1);
    a.scrollLeft=0;a.scrollTop=a.scrollHeight;const scrolledTop=a.scrollTop;
    const document_=[d.scrollWidth,d.clientWidth,document.body.scrollWidth,d.scrollHeight,d.clientHeight];
    a.scrollTop=0;a.scrollLeft=a.scrollWidth;
    const h=box(hash),r=box(a);const right=r.left+a.clientLeft+a.clientWidth;
    const hit=document.elementFromPoint(h.right-2,h.top+h.height/2);
    const out={viewport:[innerWidth,innerHeight],headers:head.map(x=>x.textContent.trim()),
      columns:head.map(x=>Math.round(box(x).width*10)/10),table:Math.round(box(t).width*10)/10,
      area:{className:a.className||a.tagName,clientWidth:a.clientWidth,scrollWidth:a.scrollWidth,clientHeight:a.clientHeight,scrollHeight:a.scrollHeight,left:r.left,right},
      center:box(document.querySelector('.tia-center')).right,document:document_,scrolledTop,
      hash:{left:h.left,right:h.right},hashEdgeOnTop:!!hit&&hash.contains(hit),scrolledLeft:a.scrollLeft};
    a.scrollLeft=0;return out`);
  same("headers", L.headers, ["#", "Time", "Actor", "Action", "Detail", "Hash"]);
  check("the document does not scroll sideways", L.document[0] <= L.document[1] && L.document[2] <= L.document[1], L.document);
  check("the area is inside the centre column", L.area.right <= L.center + 0.5, [L.area.right, L.center]);
  check("the view scrolls vertically in its own area", L.area.scrollHeight > L.area.clientHeight && L.scrolledTop > 0 && L.document[3] <= L.document[4], [L.area, L.scrolledTop, L.document]);
  check("the Hash column can be shown whole", L.hash.right <= L.area.right + 0.5 && L.hash.left >= L.area.left - 0.5 && L.hashEdgeOnTop, [L.hash, L.area, L.hashEdgeOnTop]);
  Object.assign(measured, {
    window: [win.width, win.height], viewport: L.viewport, tableWidth: L.table, areaWidth: L.area.clientWidth,
    areaScrollWidth: L.area.scrollWidth, areaHeight: L.area.clientHeight, areaScrollHeight: L.area.scrollHeight,
    columns: Object.fromEntries(L.headers.map((h, i) => [h, L.columns[i]])), rows: rows.length, actors,
  });
});

await stop();
console.log("done");
