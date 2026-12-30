/**
 * New advisories for versions that people have already: `npm run advisories`.
 *
 *   node scripts/advisories.mjs              the list of parts of every published release that has one
 *   node scripts/advisories.mjs file.json    one list, for example of `node scripts/sbom.mjs`
 *
 * It asks osv.dev for the packages by name and version; these names are public in the repository. What the VEX part of
 * a list explains is not repeated. Ends with 1 when something is new, so that a task of the system can tell it.
 */
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";

const REPOSITORY = "krzysztofautomatyk/plc-ladder-sim";
const OSV = "https://api.osv.dev/v1/querybatch";
/** So many questions go into one request at most. */
const MOST = 1000;

export const purlsOf = (bom) => bom.components.map((c) => c.purl).filter(Boolean);

/** What is found and not explained, as lines. `answers` stand in the order of the packages. */
export function open(bom, answers) {
  const known = new Set((bom.vulnerabilities ?? []).filter((v) => v.analysis?.state === "not_affected").flatMap((v) => v.affects.map((a) => `${v.id} ${a.ref}`)));
  return purlsOf(bom).flatMap((purl, i) => (answers[i]?.vulns ?? []).filter((v) => !known.has(`${v.id} ${purl}`)).map((v) => `${purl}: https://osv.dev/${v.id}`));
}

async function ask(purls) {
  const answers = [];
  for (let at = 0; at < purls.length; at += MOST) {
    const queries = purls.slice(at, at + MOST).map((purl) => ({ package: { purl } }));
    const res = await fetch(OSV, { method: "POST", body: JSON.stringify({ queries }), signal: AbortSignal.timeout(30_000) });
    if (!res.ok) throw new Error(`osv.dev answers ${res.status}`);
    const { results } = await res.json();
    if (results?.length !== queries.length) throw new Error("osv.dev has not answered every question");
    answers.push(...results);
  }
  return answers;
}

/** Name and content of every published list. */
function published() {
  const gh = (...args) => execFileSync("gh", args, { encoding: "utf8", maxBuffer: 2 ** 26 });
  const tags = JSON.parse(gh("release", "list", "-R", REPOSITORY, "--exclude-drafts", "-L", "100", "--json", "tagName"));
  return tags.flatMap(({ tagName }) => {
    const { assets } = JSON.parse(gh("release", "view", tagName, "-R", REPOSITORY, "--json", "assets"));
    const file = assets.find((a) => /^sbom_.*\.cdx\.json$/.test(a.name))?.name;
    if (!file) return [];
    return [[tagName, JSON.parse(gh("release", "download", tagName, "-R", REPOSITORY, "-p", file, "-O", "-"))]];
  });
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  const file = process.argv[2];
  const lists = file ? [[file, JSON.parse(readFileSync(file, "utf8"))]] : published();
  if (!lists.length) console.log("No published release has a list of its parts yet.");
  let found = 0;
  for (const [name, bom] of lists) {
    const lines = open(bom, await ask(purlsOf(bom)));
    found += lines.length;
    console.log(`${name}: ${purlsOf(bom).length} packages, ${lines.length ? `${lines.length} open` : "nothing open"}`);
    for (const line of lines) console.log(`  ${line}`);
  }
  if (found) process.exitCode = 1;
}
