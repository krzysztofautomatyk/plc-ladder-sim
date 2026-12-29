// Collects the licence texts of everything that ends up in the app and writes
// src/assets/third-party-licenses.json, which the About window shows.
//
//   npm run licenses      (the release workflow does it before every build)
//
// Rust: all packages that `cargo tree` puts into the app on Windows, macOS and
// Linux, without tests. JavaScript: `dependencies` and Svelte, whose runtime is
// compiled in.
import { execFileSync } from "node:child_process";
import { mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("..", import.meta.url));
const target = join(root, "src/assets/third-party-licenses.json");
const manifest = join(root, "src-tauri/Cargo.toml");
const run = (command, args) =>
  execFileSync(command, args, { maxBuffer: 2 ** 28, stdio: ["ignore", "pipe", "inherit"] }).toString();
const TARGETS = [
  "x86_64-pc-windows-msvc",
  "x86_64-apple-darwin",
  "aarch64-apple-darwin",
  "x86_64-unknown-linux-gnu",
];
const LICENCE_FILE = /^(un)?licen[cs]e|^copying|^notice|^copyright/i;

function texts(folder) {
  return readdirSync(folder, { withFileTypes: true })
    .filter((entry) => entry.isFile() && LICENCE_FILE.test(entry.name))
    .map((entry) => readFileSync(join(folder, entry.name), "utf8").replaceAll("\r\n", "\n").trim())
    // Some files only name the licences whose texts lie beside them.
    .filter((text) => text.length > 50);
}

/** Crates that carry the source of a library with terms of its own, which the crate does not name in its licence. */
const INSIDE = {
  "libgit2-sys": {
    license: "MIT OR Apache-2.0, libgit2: GPL-2.0 WITH linking exception",
    files: ["libgit2/COPYING", "libgit2/deps/llhttp/LICENSE-MIT", "libgit2/deps/pcre2/LICENCE.md"],
  },
  "libz-sys": { files: ["src/zlib/LICENSE"] },
  ring: { files: ["third_party/fiat/LICENSE"] },
};

function inside(name, folder) {
  // A file that is gone stops the script: then the terms have moved and have to be looked up.
  return (INSIDE[name]?.files ?? []).map((file) => readFileSync(join(folder, file), "utf8").replaceAll("\r\n", "\n").trim());
}

function rustPackages() {
  const used = new Set();
  for (const name of TARGETS) {
    const tree = run("cargo", [
      "tree", "--locked", "--manifest-path", manifest, "--target", name, "-e", "normal",
      "--prefix", "none", "--format", "{p}",
    ]);
    for (const line of tree.split("\n")) {
      const found = line.match(/^(\S+) v(\S+)/);
      if (found) used.add(`${found[1]} ${found[2]}`);
    }
  }
  const metadata = JSON.parse(
    run("cargo", ["metadata", "--locked", "--format-version", "1", "--manifest-path", manifest]),
  );
  return metadata.packages
    .filter((p) => p.source && used.has(`${p.name} ${p.version}`))
    .map((p) => ({
      name: p.name,
      version: p.version,
      license: INSIDE[p.name]?.license ?? p.license ?? "see text",
      url: p.repository ?? `https://crates.io/crates/${p.name}`,
      authors: p.authors,
      texts: [...texts(dirname(p.manifest_path)), ...inside(p.name, dirname(p.manifest_path))],
    }));
}

function npmPackages() {
  const own = JSON.parse(readFileSync(join(root, "package.json"), "utf8"));
  return [...Object.keys(own.dependencies), "svelte"].map((name) => {
    const folder = join(root, "node_modules", name);
    const p = JSON.parse(readFileSync(join(folder, "package.json"), "utf8"));
    const url = (typeof p.repository === "string" ? p.repository : p.repository?.url) ?? p.homepage ?? "";
    return {
      name, version: p.version, license: p.license, url: url.replace(/^git\+|\.git$/g, ""),
      authors: [], texts: texts(folder),
    };
  });
}

/** Drawings in the library of symbols that somebody else has made. */
function drawings() {
  const text = (name) => readFileSync(join(root, "src/assets/licenses", name), "utf8").trim();
  return [
    {
      name: "@siemens/ix-icons (18 icons)", version: "4.0.1", license: "MIT", url: "https://github.com/siemens/ix-icons",
      authors: [], texts: [text("siemens-ix-icons.txt")],
    },
    {
      name: "ISO 7010 signs (14 drawings)", version: "2026-12-29", license: "Public domain, CC0-1.0",
      url: "https://commons.wikimedia.org/wiki/Category:ISO_7010_safety_signs_(vector_drawings)", authors: [], texts: [text("iso-7010-signs.txt")],
    },
  ];
}

const packages = [...npmPackages(), ...rustPackages(), ...drawings()].sort(
  (a, b) => a.name.localeCompare(b.name, "en") || a.version.localeCompare(b.version, "en"),
);
// Many packages share a text, so each text is kept once.
const all = [];
const indexOf = new Map();
const list = packages.map(({ texts, authors, ...rest }) => {
  const numbers = texts.map((text) => {
    if (!indexOf.has(text)) indexOf.set(text, all.push(text) - 1);
    return indexOf.get(text);
  });
  return { ...rest, authors: numbers.length ? [] : authors, texts: numbers };
});
// Some packages come without the text of their licence. They get it from another
// package under the same one, and keep the names of their own authors.
for (const p of list.filter((p) => p.texts.length === 0)) {
  const same = list.find((other) => other.license === p.license && other.texts.length > 0 && !other.borrowed);
  if (!same) throw new Error(`no licence text for ${p.name} (${p.license})`);
  p.borrowed = true;
  p.texts = same.texts;
}
const result = JSON.stringify({ packages: list, texts: all }) + "\n";

mkdirSync(dirname(target), { recursive: true });
writeFileSync(target, result);
console.log(`${list.length} packages, ${all.length} texts, ${Math.round(result.length / 1024)} KiB`);
