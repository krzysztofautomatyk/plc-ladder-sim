/**
 * The list of everything from others inside the application, in the CycloneDX format, for the
 * people who look after security in a company:
 *
 *   node scripts/sbom.mjs [file]
 *
 * Rust: what `cargo tree` puts into the application on Windows, macOS and Linux, with the sums
 * of Cargo.lock. JavaScript: the dependencies that are not only for development, and Svelte.
 */
import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath, pathToFileURL } from "node:url";
import { accepted, vex } from "./vex.mjs";

const root = fileURLToPath(new URL("..", import.meta.url));
const read = (path) => readFileSync(`${root}/${path}`, "utf8");

/** Name and version → SHA-256 of the package, from Cargo.lock. */
export function lockSums(lock) {
  const sums = new Map();
  for (const part of lock.split("[[package]]")) {
    const field = (name) => new RegExp(`^${name} = "(.+)"$`, "m").exec(part)?.[1];
    if (field("checksum")) sums.set(`${field("name")} ${field("version")}`, field("checksum"));
  }
  return sums;
}

/** `packages` as src/assets/third-party-licenses.json has them. */
export function sbom({ packages, version, date, sums, npmLock, advisories = [] }) {
  const components = [];
  for (const p of packages) {
    const sum = sums.get(`${p.name} ${p.version}`);
    const npm = npmLock.packages[`node_modules/${p.name}`];
    // Drawings of others have a licence, but nobody publishes advisories about them.
    const purl = sum
      ? `pkg:cargo/${p.name}@${p.version}`
      : npm?.version === p.version
        ? `pkg:npm/${p.name.replace("@", "%40")}@${p.version}`
        : null;
    components.push({
      type: purl ? "library" : "data",
      "bom-ref": purl ?? `data:${p.name}@${p.version}`,
      name: p.name,
      version: p.version,
      // Not every package writes it as SPDX does.
      licenses: [{ license: { name: p.license } }],
      ...(purl ? { purl } : {}),
      ...(sum ? { hashes: [{ alg: "SHA-256", content: sum }] } : {}),
      ...(/^https?:/.test(p.url) ? { externalReferences: [{ type: "website", url: p.url }] } : {}),
    });
  }
  const id = createHash("sha256").update(JSON.stringify([version, components])).digest("hex");
  const uuid = [id.slice(0, 8), id.slice(8, 12), `5${id.slice(13, 16)}`, `8${id.slice(17, 20)}`, id.slice(20, 32)].join("-");
  return {
    bomFormat: "CycloneDX",
    specVersion: "1.5",
    serialNumber: `urn:uuid:${uuid}`,
    version: 1,
    metadata: {
      timestamp: date,
      component: { type: "application", "bom-ref": "application", name: "PLC Ladder Simulator Pro", version, licenses: [{ license: { id: "MIT" } }] },
    },
    components,
    dependencies: [{ ref: "application", dependsOn: components.map((c) => c["bom-ref"]) }],
    vulnerabilities: vex(advisories, components),
  };
}

export function writeSbom(file) {
  const { version } = JSON.parse(read("package.json"));
  const bom = sbom({
    packages: JSON.parse(read("src/assets/third-party-licenses.json")).packages,
    version,
    date: new Date().toISOString(),
    sums: lockSums(read("src-tauri/Cargo.lock")),
    npmLock: JSON.parse(read("package-lock.json")),
    advisories: accepted(read("src-tauri/.cargo/audit.toml").replaceAll("\r\n", "\n")),
  });
  writeFileSync(file, `${JSON.stringify(bom, null, 2)}\n`);
  return bom;
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  // The licences are the source, so they have to be those of the lock files.
  execFileSync(process.execPath, [`${root}/scripts/licenses.mjs`], { stdio: "inherit" });
  const file = process.argv[2] ?? "sbom.cdx.json";
  console.log(`${writeSbom(file).components.length} components in ${file}`);
}
