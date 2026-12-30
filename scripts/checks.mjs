/**
 * The checks of every change, on every system: `npm run verify`.
 * Nothing runs on GitHub, so this is the only gate; a release is not built without it.
 *
 * What does not disturb each other runs at the same time. The output of a check is shown when
 * it fails. All checks of a phase are finished before the script stops.
 */
import { spawn } from "node:child_process";
import { fileURLToPath, pathToFileURL } from "node:url";

const root = fileURLToPath(new URL("..", import.meta.url));
const cargo = (...args) => ["cargo", args, "src-tauri"];
const npm = (...args) => ["npm", ["run", "--silent", ...args], "."];

export const PHASES = [
  {
    build: npm("build"),
    types: npm("check"),
    structure: npm("structure"),
    "npm audit": ["npm", ["audit"], "."],
    "cargo fmt": cargo("fmt", "--all", "--", "--check"),
    "cargo audit": cargo("audit", "--deny", "warnings"),
  },
  {
    "unit tests": npm("test"),
    "cargo clippy": cargo("clippy", "--locked", "--all-targets", "--all-features", "--", "-D", "warnings"),
  },
  // Both measure time, so each has the computer for itself.
  { "end to end": ["node", ["scripts/e2e.mjs"], "."] },
  { "cargo test": cargo("test", "--locked", "--all-features") },
];

/** What can come out differently on another system; the rest was checked where the commit was made. */
export const OF_THE_SYSTEM = [{ "cargo test": cargo("test", "--locked", "--all-features") }];

function one([command, args, folder]) {
  return new Promise((done) => {
    // npm is a .cmd file on Windows and needs a shell there; cargo and node are programs.
    const shell = process.platform === "win32" && command === "npm";
    const child = spawn(command, args, { cwd: `${root}/${folder}`, shell });
    let output = "";
    for (const stream of [child.stdout, child.stderr]) stream.on("data", (text) => (output += text));
    child.on("error", (e) => done({ good: false, output: String(e) }));
    child.on("close", (code) => done({ good: code === 0, output }));
  });
}

/** Runs all phases and gives the names of the checks that failed. */
export async function verify(phases = PHASES, log = console.log) {
  for (const phase of phases) {
    const failed = [];
    await Promise.all(
      Object.entries(phase).map(async ([name, check]) => {
        const since = Date.now();
        const { good, output } = await one(check);
        log(`${good ? "ok    " : "FAILED"} ${name} (${Math.round((Date.now() - since) / 1000)} s)`);
        if (good) return;
        failed.push(name);
        log(output);
      }),
    );
    if (failed.length) return failed;
  }
  return [];
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  const failed = await verify();
  if (failed.length) {
    console.error(`failed: ${failed.join(", ")}`);
    process.exit(1);
  }
  console.log("all checks passed");
}
