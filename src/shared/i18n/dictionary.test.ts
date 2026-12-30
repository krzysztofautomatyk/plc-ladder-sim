import fs from "node:fs";
import path from "node:path";
import { describe, expect, it } from "vitest";
import { areas, toEnglish, toPolish } from "./dictionary";
import { same } from "./dictionary/same";

const files = (dir: string): string[] =>
  fs.readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const file = path.join(dir, entry.name);
    return entry.isDirectory() ? files(file) : [file];
  });

/** Every text given to `t` in the code. */
const used = new Map<string, string>();
for (const file of files("src")) {
  if (!/\.(ts|svelte)$/.test(file) || file.endsWith(".test.ts") || file.includes("i18n")) continue;
  for (const [, text] of fs.readFileSync(file, "utf8").matchAll(/(?<![\w.$])t\(\s*("(?:[^"\\]|\\.)*")/g)) {
    used.set(JSON.parse(text!) as string, file);
  }
}

const holes = (text: string) => new Set(text.match(/\{\d+\}|\$\d/g) ?? []);

describe("the dictionary of the window", () => {
  it("has every text of the code", () => {
    const known = new Set([...Object.keys(toEnglish), ...Object.keys(toPolish), ...same]);
    expect([...used].filter(([text]) => !known.has(text)).map(([text, file]) => `${file}: ${text}`)).toEqual([]);
  });

  it("has nothing that the code no longer uses", () => {
    const texts = [...Object.keys(toEnglish), ...Object.keys(toPolish), ...same];
    expect(texts.filter((text) => !used.has(text))).toEqual([]);
  });

  it("has Polish texts of the code only on the side that makes them English", () => {
    // Names of views that stand in an English sentence follow an arrow.
    expect(Object.keys(toPolish).filter((text) => /[ąćęłńóśźż]/i.test(text) && !text.includes("→"))).toEqual([]);
  });
  it("says every text once", () => {
    const all = [...Object.values(areas).flatMap((a) => [a.english ?? {}, a.polish ?? {}].flatMap(Object.keys)), ...same];
    expect(all.filter((text, i) => all.indexOf(text) !== i)).toEqual([]);
  });

  it("puts no value into a translation that the text does not have", () => {
    const wrong = [...Object.entries(toEnglish), ...Object.entries(toPolish)].filter(([text, translation]) =>
      [...holes(translation)].some((hole) => !holes(text).has(hole)),
    );
    expect(wrong).toEqual([]);
  });

  it("has no Polish letters in English", () => {
    const names = /„|Zapisz mapę/;
    expect(Object.values(toEnglish).filter((text) => /[ąćęłńóśźż]/i.test(text) && !names.test(text))).toEqual([]);
  });
});
