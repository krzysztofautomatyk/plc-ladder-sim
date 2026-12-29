/**
 * Releases built on the maintainer's own computers; nothing runs on GitHub.
 *
 *   node scripts/release.mjs build     installers of this system, signed, into release-assets/
 *   node scripts/release.mjs upload    release-assets/ into a draft release (or an existing one)
 *   node scripts/release.mjs publish   publish the draft; the latest release once it has signed packages
 *
 * `build --unsigned` and `upload --unsigned` are for a computer without the signing
 * key: installers only, no packages for the updates inside the application.
 *
 * Each system adds its own files and its own entries of latest.json, so a Mac can
 * complete a release that is published already. See docs/RELEASES.md.
 */
import { execFileSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { homedir, tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

const REPOSITORY = "krzysztofautomatyk/plc-ladder-sim";
const OUT = "release-assets";
const UNSIGNED = process.argv.includes("--unsigned");
const BUNDLES = /\.(exe|msi|AppImage|deb|rpm|dmg|app\.tar\.gz)(\.sig)?$/;

/** GitHub puts dots where a file name has spaces; a Mac bundle gets version and processor. */
export function assetName(file, version, arch) {
  let name = file.replaceAll(" ", ".");
  if (arch) name = name.replace(/\.app\.tar\.gz/, `_${version}_${arch}.app.tar.gz`);
  return name;
}

/** The keys of latest.json that a signed package answers to. */
export function platformsOf(name) {
  if (name.endsWith("-setup.exe")) return ["windows-x86_64-nsis", "windows-x86_64"];
  if (name.endsWith(".msi")) return ["windows-x86_64-msi"];
  if (name.endsWith(".AppImage")) return ["linux-x86_64-appimage", "linux-x86_64"];
  if (name.endsWith(".deb")) return ["linux-x86_64-deb"];
  if (name.endsWith(".rpm")) return ["linux-x86_64-rpm"];
  if (name.endsWith("_aarch64.app.tar.gz")) return ["darwin-aarch64"];
  if (name.endsWith("_x64.app.tar.gz")) return ["darwin-x86_64"];
  return [];
}

/** Adds the packages of this computer to what the release announces already. */
export function latestJson(before, { version, notes, date, signatures }) {
  const platforms = before?.version === version ? { ...before.platforms } : {};
  for (const [name, signature] of Object.entries(signatures)) {
    const url = `https://github.com/${REPOSITORY}/releases/download/v${version}/${encodeURIComponent(name)}`;
    for (const key of platformsOf(name)) platforms[key] = { signature, url };
  }
  return { version, notes, pub_date: before?.version === version ? before.pub_date : date, platforms };
}

function version() {
  const npm = JSON.parse(readFileSync("package.json", "utf8")).version;
  const tauri = JSON.parse(readFileSync("src-tauri/tauri.conf.json", "utf8")).version;
  const cargo = /^version = "(.+)"$/m.exec(readFileSync("src-tauri/Cargo.toml", "utf8"))?.[1];
  if (npm !== tauri || npm !== cargo) throw new Error(`versions differ: ${npm}, ${tauri}, ${cargo}`);
  return npm;
}

const run = (command, args, options = {}) =>
  execFileSync(command, args, { stdio: "inherit", ...options });
const read = (command, args) => execFileSync(command, args, { encoding: "utf8" }).trim();
/** npm and npx are .cmd files on Windows and need a shell there. */
const npm = (command, args, env) =>
  run(command, args, { env, shell: process.platform === "win32" });

function signingEnv() {
  // Without a password the variable must still be there, or Tauri asks for one.
  if (process.env.TAURI_SIGNING_PRIVATE_KEY) return { TAURI_SIGNING_PRIVATE_KEY_PASSWORD: "", ...process.env };
  const file = join(homedir(), ".tauri", "plc-ladder-sim.key");
  if (!existsSync(file)) throw new Error(`no signing key: ${file}`);
  return {
    ...process.env,
    TAURI_SIGNING_PRIVATE_KEY: readFileSync(file, "utf8").trim(),
    TAURI_SIGNING_PRIVATE_KEY_PASSWORD: process.env.TAURI_SIGNING_PRIVATE_KEY_PASSWORD ?? "",
  };
}

function build() {
  const v = version();
  const env = UNSIGNED ? process.env : signingEnv();
  npm("npm", ["ci"], env);
  npm("npm", ["run", "licenses"], env);
  mkdirSync(OUT, { recursive: true });
  const targets =
    process.platform === "darwin"
      ? [["aarch64-apple-darwin", "aarch64"], ["x86_64-apple-darwin", "x64"]]
      : [[null, null]];
  for (const [target, arch] of targets) {
    const base = join("src-tauri", "target", ...(target ? [target] : []), "release", "bundle");
    // Bundles of an earlier version must not end up in this release.
    rmSync(base, { recursive: true, force: true });
    npm(
      "npx",
      ["tauri", "build", ...(UNSIGNED ? [] : ["--config", "src-tauri/tauri.release.conf.json"]), ...(target ? ["--target", target] : [])],
      env,
    );
    for (const folder of readdirSync(base)) {
      for (const file of readdirSync(join(base, folder))) {
        if (BUNDLES.test(file)) copyFileSync(join(base, folder, file), join(OUT, assetName(file, v, arch)));
      }
    }
  }
  console.log(readdirSync(OUT).join("\n"));
}

function release(tag) {
  try {
    return JSON.parse(
      execFileSync("gh", ["release", "view", tag, "-R", REPOSITORY, "--json", "isDraft,assets"], {
        encoding: "utf8",
        stdio: ["ignore", "pipe", "ignore"],
      }),
    );
  } catch {
    return null;
  }
}

function upload() {
  const v = version();
  const tag = `v${v}`;
  const notes = `docs/release-notes/${tag}.md`;
  if (!existsSync(notes)) throw new Error(`${notes} is missing`);
  const files = readdirSync(OUT).filter((f) => BUNDLES.test(f) && f.includes(v));
  const signatures = Object.fromEntries(
    files
      .filter((f) => f.endsWith(".sig"))
      .map((f) => [f.slice(0, -4), readFileSync(join(OUT, f), "utf8").trim()]),
  );
  if (files.length === 0) throw new Error(`no installers of ${v} in ${OUT}/`);
  if (Object.keys(signatures).length === 0 && !UNSIGNED) throw new Error(`no signed packages of ${v} in ${OUT}/`);

  let found = release(tag);
  if (!found) {
    // The tag appears on publishing, at this commit; GitHub must have it.
    const commit = read("git", ["rev-parse", "HEAD"]);
    run("gh", ["release", "create", tag, "-R", REPOSITORY, "--draft", "--target", commit,
      "--title", `PLC Ladder Simulator Pro ${tag}`, "--notes-file", notes]);
    found = release(tag);
  }
  let before = null;
  if (found.assets.some((a) => a.name === "latest.json")) {
    before = JSON.parse(read("gh", ["release", "download", tag, "-R", REPOSITORY, "-p", "latest.json", "-O", "-"]));
  }
  // One file after the other, the small installers first, and latest.json after
  // each signed one: what has arrived can be used at once on a slow line.
  const packages = files.filter((f) => !f.endsWith(".sig"));
  packages.sort((x, y) => statSync(join(OUT, x)).size - statSync(join(OUT, y)).size);
  const latestFile = join(OUT, "latest.json");
  const send = (file) => run("gh", ["release", "upload", tag, "-R", REPOSITORY, "--clobber", file]);
  const date = new Date().toISOString();
  let latest = before;
  for (const [at, name] of packages.entries()) {
    console.log(`${at + 1}/${packages.length}: ${name}`);
    send(join(OUT, name));
    if (!signatures[name]) continue;
    send(join(OUT, `${name}.sig`));
    latest = latestJson(latest, {
      version: v,
      notes: readFileSync(notes, "utf8"),
      date,
      signatures: { [name]: signatures[name] },
    });
    writeFileSync(latestFile, JSON.stringify(latest, null, 2));
    send(latestFile);
  }

  // The sums of everything in the release, whichever computer put it there.
  const sums = release(tag)
    .assets.filter((a) => a.name !== "SHA256SUMS.txt" && a.digest)
    .map((a) => `${a.digest.replace("sha256:", "")}  ${a.name}`)
    .join("\n");
  const sumsFile = join(tmpdir(), "SHA256SUMS.txt");
  writeFileSync(sumsFile, `${sums}\n`);
  run("gh", ["release", "upload", tag, "-R", REPOSITORY, "--clobber", sumsFile]);
  console.log(`${tag}: ${Object.keys(latest?.platforms ?? {}).sort().join(", ") || "no signed packages yet"}`);
}

function publish() {
  const tag = `v${version()}`;
  // Installed applications read latest.json of the latest release: without it they would find no update at all.
  const signed = release(tag)?.assets.some((a) => a.name === "latest.json") ?? false;
  run("gh", ["release", "edit", tag, "-R", REPOSITORY, "--draft=false", `--latest=${signed}`]);
  if (!signed) console.log(`${tag} has no signed packages yet, so it is not marked as the latest release.`);
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  const step = { build, upload, publish }[process.argv[2]];
  if (!step) {
    console.error("usage: node scripts/release.mjs build|upload|publish");
    process.exit(1);
  }
  step();
}
