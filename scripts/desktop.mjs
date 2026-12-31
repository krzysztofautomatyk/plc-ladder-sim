/**
 * The real application with the real scan, driven through its window: `npm run test:desktop`.
 *
 * It builds a debug version with an identifier of its own, so the projects, the audit log and the secrets of the user
 * stay untouched. A window opens for some seconds. The browser suite (scripts/e2e.mjs) has a stand-in for all of this.
 */
import { spawn } from "node:child_process";
import { randomBytes } from "node:crypto";
import { existsSync, rmSync } from "node:fs";
import { connect, createServer } from "node:net";
import { homedir } from "node:os";
import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("..", import.meta.url));
const IDENTIFIER = "com.plc-ladder-sim.e2e";
const target = join(root, "src-tauri", "target", "desktop");
const program = join(target, "debug", process.platform === "win32" ? "plc-ladder-sim.exe" : "plc-ladder-sim");

let count = 0;
function check(good, what) {
  if (!good) throw new Error(`desktop: ${what}`);
  count += 1;
  console.log(`ok     ${what}`);
}

function build() {
  const args = ["tauri", "build", "--debug", "--no-bundle", "--features", "dev-mcp", "--config", "src-tauri/tauri.e2e.conf.json"];
  return new Promise((done, fail) => {
    const child = spawn("npx", args, { cwd: root, shell: process.platform === "win32", stdio: "inherit", env: { ...process.env, CARGO_TARGET_DIR: target } });
    child.on("close", (code) => (code === 0 ? done() : fail(new Error(`the build ended with ${code}`))));
  });
}

/** Folders that only this test uses; the name is checked, so nothing else is ever removed. */
function clean() {
  const home = homedir();
  const places = {
    win32: [process.env.APPDATA, process.env.LOCALAPPDATA],
    darwin: ["Library/Application Support", "Library/Logs", "Library/Caches", "Library/WebKit"].map((p) => join(home, p)),
    linux: [".local/share", ".config", ".cache"].map((p) => join(home, p)),
  };
  for (const place of (places[process.platform] ?? []).filter(Boolean)) rmSync(join(place, IDENTIFIER), { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
}

const freePort = () =>
  new Promise((done) => {
    const server = createServer().listen(0, "127.0.0.1", () => {
      const { port } = server.address();
      server.close(() => done(port));
    });
  });

async function until(ask, what, limit = 10_000) {
  const end = Date.now() + limit;
  let last;
  while (Date.now() < end) {
    try {
      last = await ask();
      if (last) return last;
    } catch (e) {
      last = e;
    }
    await sleep(100);
  }
  throw new Error(`desktop: waited in vain for ${what}: ${last instanceof Error ? last.message : JSON.stringify(last)}`);
}

class App {
  static async start() {
    const app = new App();
    app.port = await freePort();
    app.token = randomBytes(32).toString("hex");
    app.child = spawn(program, [], { env: { ...process.env, PLC_MCP_TOKEN: app.token, PLC_MCP_PORT: String(app.port) }, stdio: "ignore" });
    app.ended = new Promise((done) => app.child.on("close", done));
    await until(() => app.js("return document.querySelector('.app-shell') !== null"), "the window", 40_000);
    return app;
  }

  async tool(name, args = {}) {
    const answer = await fetch(`http://127.0.0.1:${this.port}/mcp`, {
      method: "POST",
      headers: { "Content-Type": "application/json", Accept: "application/json, text/event-stream", Authorization: `Bearer ${this.token}` },
      body: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "tools/call", params: { name, arguments: args } }),
    });
    const { result, error } = await answer.json();
    if (error) throw new Error(error.message);
    const text = result.content[0].text;
    if (result.isError) throw new Error(text);
    return JSON.parse(text);
  }
  js(js) {
    return this.tool("ui_eval", { js });
  }
  plc() {
    return this.tool("plc_state");
  }

  /** A command as the window sends it. The driver does not wait for promises, so the answer is put aside. */
  async invoke(command, args = {}) {
    const key = `_e2e${count}_${Math.floor(performance.now())}`;
    await this.js(`window.${key} = null; window.__TAURI_INTERNALS__.invoke(${JSON.stringify(command)}, ${JSON.stringify(args)}).then((r) => (window.${key} = { r }), (e) => (window.${key} = { e: String(e) })); return true`);
    const { r, e } = await until(() => this.js(`return window.${key}`), command);
    if (e) throw new Error(`${command}: ${e}`);
    return r;
  }
  async good(command, args) {
    const answer = await this.invoke(command, args);
    if (!answer.ok) throw new Error(`${command}: ${answer.error}`);
    return answer.data;
  }

  async quit() {
    await this.good("set_unsaved_changes", { unsaved: false });
    await this.invoke("discard_and_close").catch(() => {});
    const code = await Promise.race([this.ended, sleep(15_000, "still open")]);
    return code;
  }
}

/** One Modbus TCP request; the answer without its header. */
function modbus(port, pdu) {
  return new Promise((done, fail) => {
    const socket = connect(port, "127.0.0.1");
    socket.setTimeout(3000, () => socket.destroy(new Error("no answer")));
    socket.on("error", fail);
    socket.on("connect", () => socket.write(Buffer.from([0, 1, 0, 0, 0, pdu.length + 1, 1, ...pdu])));
    socket.on("data", (data) => {
      socket.end();
      done([...data.subarray(7)]);
    });
  });
}

const network = (elements) => ({ id: "rung_e2e", comment: "", enabled: true, or_branches: [], elements });
const word = (index) => ({ area: "holding", index });

async function scan(app) {
  await app.good("load_demo_program");
  check((await app.plc()).run_state === "stop", "the application opens in STOP");
  await app.good("start_simulation");
  const first = (await app.plc()).scan_count;
  await until(async () => (await app.plc()).scan_count > first + 5, "scans");
  await app.good("set_discrete_input", { address: 0, value: true });
  await until(async () => (await app.plc()).outputs_on.includes(0), "Q0");
  await app.good("set_discrete_input", { address: 0, value: false });
  await sleep(200);
  check((await app.plc()).outputs_on.includes(0), "the scan runs, and Q0 of the demo holds itself");
  await until(() => app.js("return /RUN/.test(document.querySelector('.statusbar').innerText)"), "RUN in the status bar");
  check(true, "the window shows RUN");
}

async function server(app) {
  const port = await freePort();
  await app.good("set_modbus_port", { port });
  await app.good("start_modbus");
  const read = await until(() => modbus(port, [1, 0, 0, 0, 8]), "Modbus TCP");
  check(read[0] === 1 && (read[2] & 1) === 1, "Modbus TCP reads Q0 of the running program");
  const refused = await modbus(port, [6, 0, 5, 0, 1]);
  check(refused[0] === 0x86, `writing over Modbus is refused by default (exception ${refused[1]})`);
  await app.good("stop_modbus");
}

/** Another program for the running PLC: it is taken over without a stop, or refused and nothing changes. */
async function online(app) {
  const contact = (area, index, id) => ({ type: "contact_no", id, address: { area, index } });
  const coil = (index, id) => ({ type: "coil", id, address: { area: "coil", index } });
  const seal = { ...network([coil(0, "o1")]), or_branches: [[contact("discrete", 0, "c1")], [contact("coil", 0, "c2")]] };
  const program = (more) => ({ name: "Online", version: "1", description: "", rungs: [seal, ...more], metadata: {} });
  const before = await app.plc();
  await app.good("update_program", { program: program([{ ...network([contact("coil", 0, "c3"), coil(5, "o2")]), id: "rung_new" }]) });
  const after = await until(async () => {
    const now = await app.plc();
    return now.outputs_on.includes(5) && now;
  }, "Q5 of the changed program");
  check(after.run_state === "run" && after.scan_count > before.scan_count && after.outputs_on.includes(0), "a change goes into the running PLC, and Q0 still holds itself");
  const divide = { type: "math", id: "m0", op: "div", a: { area: "constant", index: 1 }, b: word(10), dest: word(11) };
  const refused = await app.invoke("update_program", { program: program([{ ...network([divide]), id: "rung_bad" }]) });
  const still = await until(async () => {
    const now = await app.plc();
    return now.scan_count > after.scan_count + 5 && now;
  }, "more scans");
  check(!refused.ok && refused.fault?.code === "TRIAL_DIVIDE_BY_ZERO" && still.run_state === "run" && still.outputs_on.includes(5), `a change that would end in FAULT is refused, and the old program runs on (${refused.error})`);
}

async function fault(app) {
  const divide = { type: "math", id: "m1", op: "div", a: { area: "constant", index: 1 }, b: word(10), dest: word(11) };
  const program = { name: "Fault", version: "1", description: "", rungs: [network([divide])], metadata: {} };
  await app.good("stop_simulation");
  await app.good("update_program", { program });
  await app.good("start_simulation");
  const state = await until(async () => {
    const now = await app.plc();
    return now.run_state === "fault" && now;
  }, "FAULT");
  check(state.fault_code === 3 && state.outputs_on.length === 0, `a division by zero is a FAULT and all outputs are off (${state.fault_message})`);
  const wrong = { name: "Wrong", version: "1", description: "", metadata: {}, rungs: [network([{ type: "math", id: "m2", op: "add", a: { ...word(1), bit: 3 }, b: word(1), dest: word(2) }])] };
  const refused = await app.invoke("update_program", { program: wrong });
  check(!refused.ok && refused.fault?.code === "COMPILE_BIT_AS_WORD" && refused.fault.params.network === "0", "the compiler refuses with a code and the network");
  await app.good("load_demo_program");
}

async function siemens(app) {
  const { archived } = await app.good("s7_example", { language: "en" });
  await app.good("s7_load", { id: archived.id, cpu: 0 });
  await app.good("s7_control", { action: "run" });
  const now = await until(async () => {
    const status = await app.good("s7_status");
    return status.scans > 20 && status;
  }, "the simulated S7");
  check(now.state === "run" && now.events.every((e) => !e.stopped), `the example for S7 runs (${now.blocks} blocks)`);
  await app.good("s7_unload").catch(() => {});
}

/** SCL written in the window of the example: an unknown function is told, and the list at the caret is whole. */
async function writing(app) {
  const press = (words, where) => app.js(`const b = [...document.querySelectorAll(${JSON.stringify(where)})].find((x) => ${words}.test(x.innerText.trim())); b?.click(); return !!b;`);
  await until(() => press("/^(Pomoc|Help)$/", ".app-menu-btn"), "the menu Help");
  await until(() => press("/Przykład S7|S7 example/", "[role=menuitem]"), "the example in the menu");
  await until(() => app.js("return !!document.querySelector('.tree')"), "the tree of the project", 20_000);
  await until(async () => (await press("/^Statistics/", ".tree button")) || ((await press("/^(Linia|Line)\\s/", ".tree button[aria-expanded=false]")), false), "the block Statistics");
  await until(() => app.js("return !!document.querySelector('.code textarea')"), "the editor of SCL");
  const type = (text) => app.js(`const a = document.querySelector('.code textarea'); a.focus(); a.setSelectionRange(a.value.length, a.value.length); return document.execCommand('insertText', false, ${JSON.stringify(text)});`);
  await type('\n"Line".packed := RealToIngfgft("Line".progress);');
  await until(() => app.js("return /RealToIngfgft.*REAL_TO_INT/.test(document.querySelector('.code .faults')?.innerText ?? '')"), "the fault");
  check(true, "a function of SCL that does not exist is an error, with the one that was meant");
  await type('\n"Line".packed := i');
  const list = await until(
    () => app.js("const l = document.querySelector('[role=listbox].names'); if (!l) return null; const seen = [...l.children].filter((x) => { const b = x.getBoundingClientRect(); const e = document.elementFromPoint(b.left + 40, b.top + b.height / 2); return e && x.contains(e); }); return { all: l.children.length, seen: seen.length };"),
    "the list at the caret",
  );
  check(list.seen >= 10, `the list behind a name in quotes is not cut off (${list.seen} of ${list.all} rows in sight)`);
  await app.js("return document.execCommand('delete')");
  await type("lim");
  await until(() => app.js("return /LIMIT/.test(document.querySelector('[role=listbox].names')?.innerText ?? '')"), "LIMIT in the list");
  await app.js("document.querySelector('.code textarea').dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true })); return true;");
  await until(() => app.js("return document.querySelector('.code textarea').value.endsWith('LIMIT(MN := , IN :=, MX :=)')"), "the call");
  check(await app.js("return /MN.*IN.*MX/s.test(document.querySelector('[data-hint]')?.innerText ?? '')"), "Enter writes the function, and its parameters are told");
}

/** The values of the running example: a click on an element changes them, watches them and leads to the editor. */
async function clicking(app) {
  const menu = (words) => app.js(`const b = [...document.querySelectorAll("[role=menu] button")].find((x) => ${words}.test(x.innerText)); b?.click(); return !!b;`);
  const click = (what, kind = "contextmenu") => app.js(`const e = document.querySelector(${JSON.stringify(what)}); if (!e) return false; e.scrollIntoView({ block: "center" }); const r = e.getBoundingClientRect(); e.dispatchEvent(new MouseEvent(${JSON.stringify(kind)}, { bubbles: true, cancelable: true, clientX: r.left + 5, clientY: r.top + 5 })); return true;`);
  await app.js("document.querySelector('[data-command=start]').click(); return true;");
  await until(() => app.js("return /RUN/.test(document.querySelector('.nav-project-heading').innerText)"), "RUN of the S7", 15_000);
  await app.js("[...document.querySelectorAll('.tree button')].find((b) => /^Main/.test(b.innerText.trim())).click(); return true;");
  await until(() => app.js(`return document.querySelectorAll('section.net .act').length > 3`), "elements that can be clicked");
  const last = await app.js("const all = [...document.querySelectorAll('section.net .act')]; all.at(-1).dataset.probe = '1'; return all.at(-1).getAttribute('aria-label');");
  check(/Lamp_Done/.test(last), `the coil at the end can be clicked (${last})`);
  await click("[data-probe]");
  await until(() => menu("/Wymuś 1|Force 1/"), "Force 1 in the menu");
  const forced = async () => (await app.good("s7_read", { names: ['"Lamp_Done"'] }))[0];
  await until(async () => (await forced()).forced && (await forced()).value === "TRUE", "the forced coil");
  check(true, "the menu of a coil forces it in the running CPU");
  await click("[data-probe]");
  await until(() => menu("/Dodaj do Watch|Add to Watch/"), "Add to Watch in the menu");
  await until(() => app.js("return /Lamp_Done/.test(document.querySelector('.s7-watch')?.innerText ?? '')"), "the variable in the Watch panel");
  check(true, "and the menu puts its variable into the Watch panel");
  await click("[data-probe]");
  await until(() => menu("/Zwolnij wymuszenie|Release/"), "the release");
  await until(async () => !(await forced()).forced, "the released coil");
  const badge = () => app.js("return !!document.querySelector('section.net .force')");
  await click("[data-probe]", "click");
  await until(async () => (await forced()).forced && (await badge()), "the coil forced by a click, with its mark");
  await click("[data-probe]", "click");
  await until(async () => !(await forced()).forced && !(await badge()), "the coil released by the next click");
  check(true, "a left click on a coil forces it, F marks it, and the next click releases it");
  await click("[data-probe]");
  await until(() => menu("/Zmień element|Change the element/"), "the way to the editor");
  await until(() => app.js("return document.querySelectorAll('.paper .part.chosen').length === 1"), "the chosen element");
  await app.js("document.querySelector('[data-favorite=\"–(S)–\"]').click(); return true;");
  await until(() => app.js("return /–?\\(?S\\)?/.test([...document.querySelectorAll('.paper .part.chosen')].map((p) => p.getAttribute('aria-label')).join()) && document.querySelectorAll('.paper.mine .part').length === 2"), "the exchanged coil");
  check(true, "in the editor another coil of the bar takes the place of the chosen one");
  const old = await app.good("s7_status");
  await app.js("[...document.querySelectorAll('button')].find((x) => /^(Zastosuj|Apply)$/.test(x.innerText.trim()) && !x.disabled).click(); return true;");
  await until(() => app.js("return /(bez zatrzymania sterownika|without stopping|without a stop)/i.test(document.body.innerText) && !document.querySelector('.refused')"), "the applied block");
  const now = await until(async () => {
    const status = await app.good("s7_status");
    return status.scans > old.scans && status;
  }, "more scans of the S7");
  check(now.state === "run", `the changed block goes into the running S7 without a restart (scan ${old.scans}, then ${now.scans})`);
  // A constant in the block of the drive, written decimal.
  await app.js("[...document.querySelectorAll('.tree button')].find((b) => /^Conveyor(?!_)/.test(b.innerText.trim())).click(); return true;");
  await until(() => app.js("const b = [...document.querySelectorAll('.mode-switch button')].find((x) => /^(Edycja|Edit)$/.test(x.innerText.trim())); if (!document.querySelector('.act') || !b) return false; b.click(); return true;"), "the block of the drive");
  const nets = await app.js("const all = [...document.querySelectorAll('section.net > .head')]; return { all: all.length, drawn: all.filter((x) => x.checkVisibility({ contentVisibilityAuto: true })).length };");
  check(nets.all > 2 && nets.drawn === nets.all, `the editor draws every network, also those out of sight (${nets.drawn} of ${nets.all})`);
  await until(() => click('.field[aria-label="16#047E"]'), "the constant");
  await until(() => menu("/(Dziesiętnie|Decimal): 1150$/"), "Decimal in the menu");
  await until(() => app.js("return !!document.querySelector('.field[aria-label=\"1150\"]')"), "the constant written decimal");
  await app.js("[...document.querySelectorAll('button')].find((x) => /^(Zastosuj|Apply)$/.test(x.innerText.trim()) && !x.disabled).click(); return true;");
  await until(() => app.js("return /(Blok|Block) Conveyor (zastosowany|applied)/.test(document.body.innerText) && !document.querySelector('.refused')"), "the applied block of the drive");
  check((await app.good("s7_status")).state === "run", "the menu of a constant writes 16#047E as 1150, and the running S7 takes it");
  await app.js("[...document.querySelectorAll('.mode-switch button')].find((x) => /^(Symulacja|Simulation)$/.test(x.innerText.trim())).click(); return true;");
  await until(() => app.js("return !!document.querySelector('section.net .glyph.hot, section.net .glyph.cold')"), "the lit symbols of the block");
  const symbols = () => app.js("return ['hot', 'cold'].map((c) => document.querySelectorAll(`section.net .glyph.${c}`).length)");
  const start = async () => (await app.good("s7_read", { names: ['"Start"'] }))[0].value;
  const [before, lit] = [await start(), await symbols()];
  await app.js("const e = [...document.querySelectorAll('section.net text.operand')].find((x) => x.firstChild.textContent.endsWith('#start')); e.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true, clientX: 200, clientY: 200 })); return true;");
  await until(async () => (await start()) !== before, "the input behind #start").catch(async (e) => {
    throw new Error(`${e.message}; forces ${JSON.stringify((await app.good("s7_status")).forces)}, ${await app.js("return [...document.querySelectorAll('[role=status], [role=alert], [role=menu]')].map((x) => x.innerText).join(' | ')")}`);
  });
  const now2 = await until(async () => { const all = await symbols(); return String(all) !== String(lit) && all; }, "other symbols lit");
  check(now2[0] + now2[1] > 0, `a click on the parameter #start turns the input "Start" over, and the symbols follow (lit ${lit[0]}, then ${now2[0]})`);
}

async function main() {
  if (!process.argv.includes("--no-build")) await build();
  if (!existsSync(program)) throw new Error(`${program} is missing; run without --no-build`);
  clean();
  let app = await App.start();
  try {
    await scan(app);
    await server(app);
    await online(app);
    await fault(app);
    await siemens(app);
    await writing(app);
    await clicking(app);
    const bad = await app.tool("logs", { limit: 50, level: "error" });
    // The fault above is logged as an error, and nothing else is.
    const other = bad.filter((line) => !/fault|divide/i.test(JSON.stringify(line)));
    check(other.length === 0, `the log has no other error${other.length ? `: ${JSON.stringify(other)}` : ""}`);
    const code = await app.quit();
    check(code === 0, `the application ends by itself (${code})`);

    app = await App.start();
    const audit = await until(async () => {
      const status = await app.good("get_audit_status");
      return status.checked && status;
    }, "the check of the audit log");
    check(audit.break_line === null && !audit.problem, "the audit log of the first run is whole after a restart");
    check((await app.quit()) === 0, "and it ends again");
  } finally {
    app.child.kill();
    await Promise.race([app.ended, sleep(3000)]);
    clean();
  }
  console.log(`desktop: ${count} checks passed`);
}

try {
  await main();
} catch (e) {
  console.error(e instanceof Error ? e.message : e);
  process.exit(1);
}
