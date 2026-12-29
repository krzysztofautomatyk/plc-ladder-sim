import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";

const read = (path: string) => readFileSync(fileURLToPath(new URL(`../${path}`, import.meta.url)), "utf8");
const licences = JSON.parse(read("src/assets/third-party-licenses.json")) as {
  packages: { name: string; license: string; texts: number[] }[];
  texts: string[];
};
const textsOf = (name: string) =>
  licences.packages.filter((p) => p.name === name).flatMap((p) => p.texts.map((n) => licences.texts[n]));

describe("licences of the parts of others", () => {
  it("names every crate that the application uses itself", () => {
    const own = read("src-tauri/Cargo.toml").split("[dependencies]")[1].split(/^\[/m)[0];
    const crates = [...own.matchAll(/^([\w-]+)\s*=/gm)].map((m) => m[1]);
    expect(crates).toContain("git2");
    const named = new Set(licences.packages.map((p) => p.name));
    expect(crates.filter((name) => !named.has(name)), "run `npm run licenses`").toEqual([]);
  });

  it("has the terms of libgit2, whose source is inside a crate with another licence", () => {
    const [libgit2] = licences.packages.filter((p) => p.name === "libgit2-sys");
    expect(libgit2.license).toContain("GPL-2.0");
    const text = textsOf("libgit2-sys").join("\n");
    expect(text).toContain("LINKING EXCEPTION");
    expect(text).toContain("GNU GENERAL PUBLIC LICENSE");
  });

  it("gives every package a text", () => {
    expect(licences.packages.filter((p) => !p.texts.length)).toEqual([]);
  });
});
