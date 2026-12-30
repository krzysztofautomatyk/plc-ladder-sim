/**
 * Releases built on the maintainer's own computers; nothing runs on GitHub.
 *
 *   node scripts/release.mjs build     installers of this system, signed, into release-assets/
 *   node scripts/release.mjs upload    release-assets/ into a draft release (or an existing one)
 *   node scripts/release.mjs publish   publish the draft; the latest release once every system is in it
 *
 * `build` runs all checks first and only builds what is committed and on GitHub. `--checked` is for a
 * second system that builds the same commit (scripts/build-linux.sh): only the tests of Rust run there.
 * `publish --incomplete` marks the release as the latest although a system is missing.
 * `build --unsigned` and `upload --unsigned` are for a computer without the signing
 * key: installers only, no packages for the updates inside the application.
 *
 * Each system adds its own files and its own entries of latest.json, so a Mac can
 * complete a release that is published already. See docs/RELEASES.md.
 */
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { homedir, tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { OF_THE_SYSTEM, verify } from "./checks.mjs";
import { writeSbom } from "./sbom.mjs";

const REPOSITORY = "krzysztofautomatyk/plc-ladder-sim";
const OUT = "release-assets";
const UNSIGNED = process.argv.includes("--unsigned");
const CHECKED = process.argv.includes("--checked");
const INCOMPLETE = process.argv.includes("--incomplete");
/** An installed application of each of these looks for its own entry and shows an error without it. */
const EVERY_SYSTEM = ["windows-x86_64", "darwin-aarch64", "darwin-x86_64", "linux-x86_64"];
const BUNDLES = /\.(exe|msi|AppImage|deb|rpm|dmg|app\.tar\.gz)(\.sig)?$/;

/** GitHub puts dots where a file name has spaces; a Mac bundle gets version and processor. */
export function assetName(file, version, arch) {
  let name = file.replaceAll(" ", ".");
  if (arch) name = name.replace(/\.app\.tar\.gz/, `_${version}_${arch}.app.tar.gz`);
  return name;
}

/** The keys of latest.json that a signed package answers to. */
export function platformsOf(name) {
  // For computers without a network: it brings WebView2 along and is no update.
  if (name.includes("offline")) return [];
  if (name.endsWith("-setup.exe")) return ["windows-x86_64-nsis", "windows-x86_64"];
  if (name.endsWith(".msi")) return ["windows-x86_64-msi"];
  if (name.endsWith(".AppImage")) return ["linux-x86_64-appimage", "linux-x86_64"];
  if (name.endsWith(".deb")) return ["linux-x86_64-deb"];
  if (name.endsWith(".rpm")) return ["linux-x86_64-rpm"];
  if (name.endsWith("_aarch64.app.tar.gz")) return ["darwin-aarch64"];
  if (name.endsWith("_x64.app.tar.gz")) return ["darwin-x86_64"];
  return [];
}

/** The systems whose users would find no update in this release. */
export function missingSystems(latest) {
  return EVERY_SYSTEM.filter((key) => !latest?.platforms?.[key]?.signature);
}

/** The version that a signature was made for; the application refuses an update without the right one. */
export function signedVersion(signature) {
  return /^trusted comment:.*\tversion:(\S+)/m.exec(Buffer.from(signature, "base64").toString("utf8"))?.[1] ?? null;
}

/** What to do with a file: a release that people have downloaded from never changes. */
export function sending({ isDraft, assets }, name, digest) {
  const there = assets.find((a) => a.name === name);
  if (!there) return "send";
  if (there.digest === `sha256:${digest}`) return "skip";
  if (isDraft) return "send";
  throw new Error(`${name} is published already with other content: raise the version instead`);
}

/** Whether latest.json has every signature of this computer. */
export function holds(latest, signatures) {
  return Object.entries(signatures).every(([name, signature]) => platformsOf(name).every((key) => latest?.platforms?.[key]?.signature === signature));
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

/** The version that people get has to be one that everybody can look at. */
function cleanCommit() {
  if (read("git", ["status", "--porcelain"])) throw new Error("commit or remove your changes first: a release is built from a commit");
  if (!read("git", ["branch", "-r", "--contains", "HEAD"])) throw new Error("push this commit first: the release tag points at it");
}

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

async function build() {
  const v = version();
  if (!CHECKED) cleanCommit();
  // The code of others runs in all of these steps, so the signing key is not there yet.
  const { TAURI_SIGNING_PRIVATE_KEY: _key, TAURI_SIGNING_PRIVATE_KEY_PASSWORD: _password, ...open } = process.env;
  npm("npm", ["ci"], open);
  npm("npm", ["run", "licenses"], open);
  // The licences are in the repository and in the application: they must not differ from the commit.
  if (!CHECKED && read("git", ["status", "--porcelain"])) throw new Error("npm run licenses has changed files: commit and push them first");
  const failed = await verify(CHECKED ? OF_THE_SYSTEM : undefined);
  if (failed.length) throw new Error(`failed: ${failed.join(", ")}`);
  mkdirSync(OUT, { recursive: true });
  const parts = join(OUT, `sbom_${v}.cdx.json`);
  writeSbom(parts);
  if (!UNSIGNED) sign(parts, v);
  const targets =
    process.platform === "darwin"
      ? [["aarch64-apple-darwin", "aarch64"], ["x86_64-apple-darwin", "x64"]]
      : [[null, null]];
  for (const [target, arch] of targets) {
    const base = join("src-tauri", "target", ...(target ? [target] : []), "release", "bundle");
    // Bundles of an earlier version must not end up in this release.
    rmSync(base, { recursive: true, force: true });
    const system = target ? ["--target", target] : [];
    // The compiler of rust-toolchain.toml has its own set of targets.
    if (target) run("rustup", ["target", "add", target], { cwd: "src-tauri" });
    npm("npx", ["tauri", "build", "--no-bundle", ...system, "--", "--locked"], open);
    // Only the packing sees the key.
    const env = UNSIGNED ? open : signingEnv();
    npm("npx", ["tauri", "bundle", ...(UNSIGNED ? [] : ["--config", "src-tauri/tauri.release.conf.json"]), ...signing(), ...system], env);
    for (const folder of readdirSync(base)) {
      for (const file of readdirSync(join(base, folder))) {
        if (BUNDLES.test(file)) copyFileSync(join(base, folder, file), join(OUT, assetName(file, v, arch)));
      }
    }
  }
  if (process.platform === "win32") offline(v, open);
  console.log(readdirSync(OUT).join("\n"));
}

/**
 * The Authenticode signature of Windows, once the owner has a certificate: PLC_SIGN_COMMAND is the whole command, with %1
 * for the file. It is not in the repository, because it names the account of the certificate.
 */
export function authenticode(command, platform = process.platform) {
  if (platform !== "win32" || !command?.trim()) return [];
  if (!command.includes("%1")) throw new Error("PLC_SIGN_COMMAND needs %1 where the file goes");
  const [cmd, ...args] = (command.match(/"[^"]*"|\S+/g) ?? []).map((part) => part.replace(/^"|"$/g, ""));
  return [{ bundle: { windows: { signCommand: { cmd, args } } } }];
}

/** `--config` with a file: quotes in an argument do not survive the shell that npx needs on Windows. */
function signing() {
  return authenticode(process.env.PLC_SIGN_COMMAND).flatMap((config) => {
    const file = join(tmpdir(), "plc-authenticode.conf.json");
    writeFileSync(file, JSON.stringify(config));
    return ["--config", file];
  });
}

/** A signature beside a file, with the key of the updates and for this version. */
function sign(file, v) {
  npm("npx", ["tauri", "signer", "sign", "--app-version", v, `"${file}"`], signingEnv());
}

/** One more installer for Windows without a network. It brings WebView2 along and is 130 MB larger. */
function offline(v, env) {
  const folder = join("src-tauri", "target", "release", "bundle", "nsis");
  rmSync(folder, { recursive: true, force: true });
  npm("npx", ["tauri", "bundle", "--bundles", "nsis", "--config", "src-tauri/tauri.offline.conf.json", ...signing()], env);
  for (const file of readdirSync(folder).filter((f) => f.endsWith("-setup.exe"))) {
    copyFileSync(join(folder, file), join(OUT, assetName(file, v, null).replace("-setup.exe", "-offline-setup.exe")));
  }
}

const sumOf = (file) => createHash("sha256").update(readFileSync(file)).digest("hex");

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
  for (const [name, signature] of Object.entries(signatures)) {
    if (signedVersion(signature) !== v) throw new Error(`${name} is not signed for ${v}: installed applications would refuse it`);
  }

  let found = release(tag);
  if (!found) {
    // The tag appears on publishing, at this commit; GitHub must have it.
    const commit = read("git", ["rev-parse", "HEAD"]);
    run("gh", ["release", "create", tag, "-R", REPOSITORY, "--draft", "--target", commit,
      "--title", `PLC Ladder Simulator Pro ${tag}`, "--notes-file", notes]);
    found = release(tag);
  }
  // Read again before each change: another computer may add its packages while a large installer goes out.
  const announced = () =>
    release(tag)?.assets.some((a) => a.name === "latest.json")
      ? JSON.parse(read("gh", ["release", "download", tag, "-R", REPOSITORY, "-p", "latest.json", "-O", "-"]))
      : null;
  // One file after the other, the small installers first, and latest.json after
  // each signed one: what has arrived can be used at once on a slow line.
  const packages = files.filter((f) => !f.endsWith(".sig"));
  packages.sort((x, y) => statSync(join(OUT, x)).size - statSync(join(OUT, y)).size);
  const latestFile = join(OUT, "latest.json");
  const replace = (file) => run("gh", ["release", "upload", tag, "-R", REPOSITORY, "--clobber", file]);
  const send = (name) => {
    const file = join(OUT, name);
    if (sending(found, name, sumOf(file)) === "send") replace(file);
  };
  const parts = `sbom_${v}.cdx.json`;
  // It holds the time, so a second computer does not replace the one that is there.
  if (existsSync(join(OUT, parts)) && !found.assets.some((a) => a.name === parts)) {
    send(parts);
    if (existsSync(join(OUT, `${parts}.sig`))) send(`${parts}.sig`);
  }
  const date = new Date().toISOString();
  let latest = announced();
  const announce = (mine) => {
    const next = latestJson(announced(), { version: v, notes: readFileSync(notes, "utf8"), date, signatures: mine });
    writeFileSync(latestFile, JSON.stringify(next, null, 2));
    replace(latestFile);
    return next;
  };
  for (const [at, name] of packages.entries()) {
    console.log(`${at + 1}/${packages.length}: ${name}`);
    send(name);
    if (!signatures[name]) continue;
    send(`${name}.sig`);
    latest = announce({ [name]: signatures[name] });
  }
  // Two computers at the same moment can still overwrite each other, so everything of this one is looked for at the end.
  if (Object.keys(signatures).length && !holds(announced(), signatures)) latest = announce(signatures);
  if (Object.keys(signatures).length && !holds(announced(), signatures)) throw new Error("latest.json does not have all packages of this computer: run upload again");

  // The sums of everything in the release, whichever computer put it there.
  const sums = release(tag)
    .assets.filter((a) => !a.name.startsWith("SHA256SUMS.txt") && a.digest)
    .map((a) => `${a.digest.replace("sha256:", "")}  ${a.name}`)
    .join("\n");
  const sumsFile = join(tmpdir(), "SHA256SUMS.txt");
  writeFileSync(sumsFile, `${sums}\n`);
  if (!UNSIGNED) sign(sumsFile, v);
  run("gh", ["release", "upload", tag, "-R", REPOSITORY, "--clobber", sumsFile, ...(UNSIGNED ? [] : [`${sumsFile}.sig`])]);
  console.log(`${tag}: ${Object.keys(latest?.platforms ?? {}).sort().join(", ") || "no signed packages yet"}`);
}

function publish() {
  const tag = `v${version()}`;
  // Installed applications read latest.json of the latest release: without it they would find no update at all.
  const there = release(tag)?.assets.some((a) => a.name === "latest.json") ?? false;
  const latest = there
    ? JSON.parse(read("gh", ["release", "download", tag, "-R", REPOSITORY, "-p", "latest.json", "-O", "-"]))
    : null;
  const missing = missingSystems(latest);
  const mark = there && (missing.length === 0 || INCOMPLETE);
  run("gh", ["release", "edit", tag, "-R", REPOSITORY, "--draft=false", `--latest=${mark}`]);
  if (missing.length) console.log(`${tag} has no signed packages for ${missing.join(", ")}.`);
  if (!mark) console.log("It is not marked as the latest release. Add them and run publish again, or use --incomplete.");
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  const step = { build, upload, publish }[process.argv[2]];
  if (!step) {
    console.error("usage: node scripts/release.mjs build|upload|publish");
    process.exit(1);
  }
  await step();
}
