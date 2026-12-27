// Benchmark of the industrial MCP server: latency, CPU, memory and the effect on
// the scan. Simulator data only; a free port and no audit file are used.
//
//   node scripts/mcp-bench.mjs [seconds per run, default 5] [repeats, default 3]
//
// Requests start on a fixed schedule whether or not earlier ones have ended, and
// latency counts from the planned start, so a stall is not hidden (open loop).
// Exits with 1 when a target is missed.
import { spawn, execFileSync } from "node:child_process";
import { randomBytes } from "node:crypto";
import { readFileSync, utimesSync, writeFileSync } from "node:fs";
import http from "node:http";
import os from "node:os";
import { fileURLToPath } from "node:url";

const SECONDS = Number(process.argv[2] ?? 5);
const REPEATS = Number(process.argv[3] ?? 3);
const RATE = 20;
const CALLERS = 10;
const manifest = fileURLToPath(new URL("../src-tauri/Cargo.toml", import.meta.url));
const token = randomBytes(32).toString("base64url");
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const at = (sorted, p) => sorted[Math.min(sorted.length - 1, Math.ceil(sorted.length * p) - 1)];
const stats = (values) => {
  const s = [...values].sort((a, b) => a - b);
  return { n: s.length, p50: at(s, 0.5), p95: at(s, 0.95), p99: at(s, 0.99), max: s.at(-1) };
};
const round = (x, d = 2) => (x === undefined ? null : Number(x.toFixed(d)));
const rounded = (o) => Object.fromEntries(Object.entries(o).map(([k, v]) => [k, round(v)]));

/** CPU seconds and memory of a process, from the system: private bytes on
 *  Windows, resident set elsewhere. */
function usage(pid) {
  if (process.platform === "win32") {
    const command = `$p=Get-Process -Id ${pid}; "$($p.TotalProcessorTime.TotalSeconds.ToString([cultureinfo]::InvariantCulture)) $($p.PrivateMemorySize64) $($p.WorkingSet64) $($p.HandleCount) $($p.Threads.Count)"`;
    const out = execFileSync("powershell", ["-NoProfile", "-Command", command]).toString().trim();
    const [cpu, priv, ws, handles, threads] = out.split(" ").map(Number);
    return { cpu, mib: priv / 2 ** 20, workingSet: ws / 2 ** 20, handles, threads };
  }
  if (process.platform === "linux") {
    // `ps` gives whole seconds. Fields 14 and 15 count ticks of 10 ms.
    const fields = readFileSync(`/proc/${pid}/stat`, "utf8").split(") ")[1].split(" ");
    const pages = Number(readFileSync(`/proc/${pid}/statm`, "utf8").split(" ")[1]);
    return { cpu: (Number(fields[11]) + Number(fields[12])) / 100, mib: (pages * 4096) / 2 ** 20 };
  }
  const out = execFileSync("ps", ["-o", "time=,rss=", "-p", String(pid)]).toString().trim();
  const [time, rss] = out.split(/\s+/);
  const cpu = time.split(/[-:]/).reduce((sum, part) => sum * 60 + Number(part), 0);
  return { cpu, mib: Number(rss) / 1024 };
}

/** Builds the host and gives the path of the test binary. */
function buildHost() {
  const args = ["test", "--release", "--manifest-path", manifest, "--lib", "--features", "industrial-mcp"];
  const out = execFileSync("cargo", [...args, "--no-run", "--message-format=json"], {
    maxBuffer: 2 ** 28,
    stdio: ["ignore", "pipe", "inherit"],
  });
  const messages = out.toString().split("\n").filter((line) => line.startsWith("{")).map((line) => JSON.parse(line));
  const path = messages.findLast((m) => m.executable && m.target?.kind.includes("staticlib"))?.executable;
  if (!path) throw new Error("cargo named no test binary");
  if (process.platform === "win32") {
    // Tauri needs version 6 of the common controls. The application has a manifest
    // that asks for it; a unit test binary has none and would not start.
    writeFileSync(
      `${path}.manifest`,
      `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0"><dependency><dependentAssembly>
<assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0"
 processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
</dependentAssembly></dependency></assembly>`,
    );
    // Windows remembers per binary whether there was a manifest.
    utimesSync(path, new Date(), new Date());
  }
  return path;
}

async function startHost(binary, withServer) {
  const env = { ...process.env, MCP_BENCH_TOKEN: token };
  delete env.MCP_BENCH_NO_SERVER;
  if (!withServer) env.MCP_BENCH_NO_SERVER = "1";
  const child = spawn(binary, ["bench_host", "--ignored", "--nocapture"], {
    env,
    stdio: ["pipe", "pipe", "inherit"],
  });
  const waiting = [];
  let text = "";
  child.stdout.on("data", (chunk) => {
    text += chunk;
    for (let end; (end = text.indexOf("\n")) >= 0; text = text.slice(end + 1)) {
      const found = text.slice(0, end).match(/BENCH (.*)/);
      if (found) waiting.shift()?.resolve(JSON.parse(found[1]));
    }
  });
  child.once("exit", (code) => waiting.splice(0).forEach((w) => w.reject(new Error(`the host ended with ${code}`))));
  const next = () => new Promise((resolve, reject) => waiting.push({ resolve, reject }));
  const { port, pid } = await next();
  return {
    port,
    pid,
    reset: () => child.stdin.write("reset\n"),
    report: () => {
      const answer = next();
      child.stdin.write("report\n");
      return answer;
    },
    stop: () => new Promise((resolve) => {
      child.once("exit", resolve);
      child.stdin.end();
    }),
  };
}

function call(host, agent, tags) {
  const body = JSON.stringify({
    jsonrpc: "2.0",
    id: 1,
    method: "tools/call",
    params: { name: "read_tag_values", arguments: { assetId: "plc-sim", tagIds: tags } },
  });
  const headers = {
    Authorization: `Bearer ${token}`,
    "Content-Type": "application/json",
    "Content-Length": Buffer.byteLength(body),
    Accept: "application/json, text/event-stream",
    "MCP-Protocol-Version": "2025-11-25",
  };
  return new Promise((resolve) => {
    const options = { host: "127.0.0.1", port: host.port, path: "/mcp", method: "POST", agent, headers };
    const request = http.request(options, (response) => {
      let size = 0;
      let text = "";
      response.on("data", (c) => ((size += c.length), (text += c)));
      response.on("end", () => {
        const ok = response.statusCode === 200 && text.includes('"structuredContent"');
        resolve({ status: ok ? "ok" : String(response.statusCode), size });
      });
    });
    request.on("error", (e) => resolve({ status: e.code ?? "error", size: 0 }));
    request.end(body);
  });
}

const tags = (from, n) => Array.from({ length: n }, (_, i) => `t${String((from + i) % 4096).padStart(4, "0")}`);

async function load(host, rate, size, seconds) {
  const agent = new http.Agent({ keepAlive: true, maxSockets: CALLERS });
  const latencies = [];
  const service = [];
  const outcomes = {};
  let bytes = 0;
  const pending = [];
  const start = performance.now();
  for (let i = 0; i < rate * seconds; i++) {
    const planned = start + (i * 1000) / rate;
    const wait = planned - performance.now();
    if (wait > 0) await sleep(wait);
    const sent = performance.now();
    pending.push(
      call(host, agent, tags(i * size, size)).then((r) => {
        outcomes[r.status] = (outcomes[r.status] ?? 0) + 1;
        if (r.status === "ok") {
          latencies.push(performance.now() - planned);
          service.push(performance.now() - sent);
          bytes = Math.max(bytes, r.size);
        }
      }),
    );
  }
  await Promise.all(pending);
  const elapsed = (performance.now() - start) / 1000;
  agent.destroy();
  return { latencies, service, outcomes, bytes, completedPerSecond: latencies.length / elapsed };
}

async function measure(host, scenario) {
  await sleep(500);
  // Both ends of the CPU time are read the same way, so the delay cancels out.
  const before = usage(host.pid);
  const t0 = performance.now();
  host.reset();
  const result = scenario.rate ? await load(host, scenario.rate, scenario.size, SECONDS) : (await sleep(SECONDS * 1000), {});
  const scans = await host.report();
  const wall = (performance.now() - t0) / 1000;
  const after = usage(host.pid);
  const cpuWall = (performance.now() - t0) / 1000;
  return {
    ...result,
    ...scans,
    cpu: ((after.cpu - before.cpu) / cpuWall) * 100,
    after,
    scansPerSecond: scans.lengths.length / wall,
  };
}

const scenarios = [
  { name: "no server", server: false },
  { name: "server idle", server: true },
  { name: "10 tags, 20/s", server: true, rate: RATE, size: 10 },
  { name: "100 tags, 20/s", server: true, rate: RATE, size: 100 },
  { name: "10 tags, 90/s", server: true, rate: 90, size: 10 },
  { name: "10 tags, 400/s (over the limit)", server: true, rate: 400, size: 10 },
];
const runs = new Map(scenarios.map((s) => [s.name, []]));
const binary = buildHost();
const bare = await startHost(binary, false);
const host = await startHost(binary, true);
const warm = await load(host, 50, 100, 2);
if (!warm.outcomes.ok) throw new Error(`warm-up failed: ${JSON.stringify(warm.outcomes)}`);
const bareMemory = usage(bare.pid).mib;
for (let r = 0; r < REPEATS; r++) {
  // Another order each time, so that drift does not favour one scenario.
  for (const scenario of r % 2 ? [...scenarios].reverse() : scenarios) {
    runs.get(scenario.name).push(await measure(scenario.server ? host : bare, scenario));
  }
}
await Promise.all([bare.stop(), host.stop()]);

const report = scenarios.map(({ name, rate }) => {
  const all = runs.get(name);
  const spread = (pick) => all.map((r) => round(pick(r)));
  const outcomes = {};
  for (const r of all) for (const [k, n] of Object.entries(r.outcomes ?? {})) outcomes[k] = (outcomes[k] ?? 0) + n;
  return {
    name,
    latencyMs: rate ? rounded(stats(all.flatMap((r) => r.latencies))) : null,
    // From sending on, without the delay of the timer that starts the requests
    // (up to 16 ms on Windows).
    serviceMs: rate ? rounded(stats(all.flatMap((r) => r.service))) : null,
    outcomes,
    maxReplyBytes: rate ? Math.max(...all.map((r) => r.bytes)) : null,
    completedPerSecond: rate ? spread((r) => r.completedPerSecond) : null,
    cpuPercentOfOneCore: spread((r) => r.cpu),
    memoryMiB: spread((r) => r.after.mib),
    handles: all.map((r) => r.after.handles),
    scansPerSecond: spread((r) => r.scansPerSecond),
    scanPeriodUs: stats(all.flatMap((r) => r.periods)),
    scanLengthUs: stats(all.flatMap((r) => r.lengths)),
  };
});
const by = (name) => report.find((r) => r.name === name);
const mean = (xs) => xs.reduce((a, b) => a + b, 0) / xs.length;
const ten = by("10 tags, 20/s");
const hundred = by("100 tags, 20/s");
const over = by("10 tags, 400/s (over the limit)");
const none = by("no server");
const loaded = report.filter((r) => r.latencyMs);
const memory = Math.max(...report.slice(1).flatMap((r) => r.memoryMiB)) - bareMemory;
const baseRate = mean(none.scansPerSecond);
const worstRate = Math.min(...loaded.map((r) => mean(r.scansPerSecond)));
const worst = (metric) => Math.max(...loaded.map((r) => r[metric].p99));
const checks = [
  ["10 tags p95 <= 50 ms", ten.latencyMs.p95 <= 50, ten.latencyMs.p95],
  ["10 tags p99 <= 100 ms", ten.latencyMs.p99 <= 100, ten.latencyMs.p99],
  ["100 tags p99 <= 250 ms", hundred.latencyMs.p99 <= 250, hundred.latencyMs.p99],
  ["100 tags reply <= 128 KiB", hundred.maxReplyBytes <= 128 * 1024, hundred.maxReplyBytes],
  ["every call within the limit succeeds", [ten, hundred, by("10 tags, 90/s")].every((r) => Object.keys(r.outcomes).join() === "ok"), "ok only"],
  ["calls over the limit get 429 and nothing else", Object.keys(over.outcomes).sort().join() === "429,ok", JSON.stringify(over.outcomes)],
  ["memory with the server <= +100 MiB", memory <= 100, round(memory)],
  ["the engine scans in every run (>= 50/s)", report.every((r) => Math.min(...r.scansPerSecond) >= 50), round(worstRate)],
  // The engine sleeps for what is left of a cycle, so the rate alone would hide a
  // longer scan.
  ["p99 time between scans <= no server + 2 ms", worst("scanPeriodUs") <= none.scanPeriodUs.p99 + 2000, `${worst("scanPeriodUs")} us, no server ${none.scanPeriodUs.p99} us`],
  ["p99 length of a scan <= no server + 0.5 ms", worst("scanLengthUs") <= none.scanLengthUs.p99 + 500, `${worst("scanLengthUs")} us, no server ${none.scanLengthUs.p99} us`],
  ["scans per second under load >= 98% of no server", worstRate >= 0.98 * baseRate, `${round(worstRate)} of ${round(baseRate)}`],
];
const environment = {
  date: new Date().toISOString(),
  cpu: os.cpus()[0].model.trim(),
  logicalCores: os.cpus().length,
  memoryGiB: round(os.totalmem() / 2 ** 30, 1),
  os: `${os.type()} ${os.release()}`,
  node: process.version,
  rustc: execFileSync("rustc", ["--version"]).toString().trim(),
  build: "cargo test --release (lto, opt-level 3)",
  secondsPerRun: SECONDS,
  repeats: REPEATS,
  callers: CALLERS,
  tagsInTable: 4096,
  cycleMs: 10,
};
const summary = { environment, report, checks: checks.map(([name, pass, value]) => ({ name, pass, value })) };
if (process.env.MCP_BENCH_OUT) writeFileSync(process.env.MCP_BENCH_OUT, JSON.stringify(summary, null, 2));
console.log(JSON.stringify(summary, null, 2));
for (const [name, pass, value] of checks) console.log(`${pass ? "PASS" : "FAIL"} ${name}: ${value}`);
process.exitCode = checks.every(([, pass]) => pass) ? 0 : 1;
