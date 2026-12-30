/**
 * Guards the layout described in docs/STRUCTURE.md:
 *  - no source file is longer than LIMIT lines,
 *  - `shared` imports neither features nor the application,
 *  - a feature imports only the areas listed for it below,
 *  - every feature and Rust module is on the maps of that page,
 *  - every path that the documentation names exists.
 *
 * Usage: npm run structure
 */
import fs from "node:fs";
import path from "node:path";
import { pathToFileURL } from "node:url";

export const LIMIT = 600;

/** Which other areas a feature may use. Add an edge here only on purpose. */
const IMPORTED_PROJECT = ["mirror", "step7", "sim7", "hmi", "tia", "export"]; // views of one project of TIA Portal
export const FEATURE_EDGES = {
  diagnostics: ["audit"],
  export: IMPORTED_PROJECT,
  github: ["ladder", "projects", "mirror", "step7"], // its comparison draws the programs of both kinds of PLC
  hmi: IMPORTED_PROJECT,
  ladder: ["symbols", "watch"],
  mcp: ["ladder", "modbus", "mirror", "sim7"],
  mirror: [...IMPORTED_PROJECT, "projects"],
  projects: ["memory", "modbus", "symbols"],
  siemens: ["symbols"],
  sim7: IMPORTED_PROJECT,
  step7: IMPORTED_PROJECT,
  tia: [...IMPORTED_PROJECT, "projects"],
  watch: ["ladder"],
};

/**
 * Every kind of PLC is a path of its own: none may use code of another one, whatever FEATURE_EDGES says.
 * What they have in common is in `shared`; `app` puts them side by side. A new kind of PLC is a new line here.
 */
export const PATHS = {
  ladder: ["ladder", "siemens", "watch"],
  step7: ["step7", "mirror", "sim7", "hmi", "tia"],
};
export const pathOf = (area) => Object.keys(PATHS).find((name) => PATHS[name].includes(area));

const SOURCE = /\.(ts|svelte|css|rs|mjs|cs)$/;
const IMPORT = /(?:from\s+|import\s*\(?\s*|vi\.mock\(\s*)"(\.[^"]+)"/g;

function walk(dir) {
  return fs.readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const file = path.posix.join(dir, entry.name);
    if (entry.isDirectory()) return ["target", "gen", "node_modules"].includes(entry.name) ? [] : walk(file);
    return [file];
  });
}

/** `src/features/tia/x.ts` → `tia`, `src/app/...` → `app`, `src/shared/...` → `shared`. */
export function areaOf(file) {
  const [, top, feature] = file.split("/");
  return top === "features" ? feature : top;
}

export function edges(root = ".") {
  const found = [];
  for (const file of walk(path.posix.join(root, "src"))) {
    if (!/\.(ts|svelte)$/.test(file) || /\.test\.ts$/.test(file)) continue;
    const from = areaOf(file);
    for (const [, target] of fs.readFileSync(file, "utf8").matchAll(IMPORT)) {
      const imported = path.posix.join(path.posix.dirname(file), target);
      if (!imported.startsWith("src/")) continue;
      const to = areaOf(imported);
      if (to !== from && to !== "shared") found.push({ file, from, to });
    }
  }
  return found;
}

const MAP = "docs/STRUCTURE.md";
/** Old notes, and pages that are about another time. */
const HISTORY = /^docs\/(release-notes|QUALITY_REPORT|archive)/;
const NAMED = /(?:src|src-tauri|scripts|programs|docs)\/[\w./-]*[\w]/g;

/** Pages that people and agents read to find their way. */
export function pages() {
  const all = ["docs", ".github", "src", "src-tauri/src", "src-tauri/tia-bridge"].flatMap(walk).filter((f) => f.endsWith(".md") && !HISTORY.test(f));
  return ["AGENTS.md", "README.md", "CONTRIBUTING.md", "SECURITY.md", ".claude/CLAUDE.md", ...all].filter((f) => fs.existsSync(f));
}

function strayPaths() {
  return pages().flatMap((page) =>
    // Links are relative to the page; only paths from the root are looked at.
    [...fs.readFileSync(page, "utf8").matchAll(/`([^`\n]+)`/g)]
      .flatMap(([, code]) => (/[<*$]/.test(code) || /^[./]/.test(code) ? [] : (code.match(new RegExp(`^${NAMED.source}`)) ?? [])))
      .filter((named) => !/^src-tauri\/(target|gen)|^src\/(plc|main)\b/.test(named) && !fs.existsSync(named))
      .map((named) => `${page}: ${named} does not exist`),
  );
}

function missingOnMap() {
  const map = fs.readFileSync(MAP, "utf8");
  const folders = (dir) => fs.readdirSync(dir, { withFileTypes: true }).filter((e) => e.isDirectory()).map((e) => e.name);
  const names = [...["src/app", "src/features", "src/shared"].flatMap(folders).map((name) => `${name}/`)];
  for (const { name } of fs.readdirSync("src-tauri/src", { withFileTypes: true })) {
    if (name.endsWith(".rs")) names.push(name);
    else if (!fs.existsSync(`src-tauri/src/${name}.rs`)) names.push(`${name}/`);
  }
  return names.filter((name) => !map.includes(`\`${name}\``)).map((name) => `${MAP}: \`${name}\` is not on the map`);
}

export function problems() {
  const list = [...strayPaths(), ...missingOnMap()];
  for (const file of ["src", "src-tauri/src", "src-tauri/tia-bridge", "scripts"].flatMap(walk).filter((f) => SOURCE.test(f))) {
    const lines = fs.readFileSync(file, "utf8").split("\n").length - 1;
    if (lines > LIMIT) list.push(`${file}: ${lines} lines, the limit is ${LIMIT} - split it by responsibility`);
  }
  for (const { file, from, to } of edges()) {
    if (from === "app" || from === "main.ts") continue;
    if (pathOf(from) && pathOf(to) && pathOf(from) !== pathOf(to)) list.push(`${file}: the path "${pathOf(from)}" must not use the path "${pathOf(to)}"`);
    if (from === "shared") list.push(`${file}: shared code must not import "${to}"`);
    else if (!FEATURE_EDGES[from]?.includes(to)) list.push(`${file}: the "${from}" feature must not import "${to}"`);
  }
  return list;
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  const list = problems();
  for (const line of list) console.error(line);
  if (list.length) process.exit(1);
  console.log("The structure is in order.");
}
