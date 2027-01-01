/** The Polish and the English version of a document keep the same sections, tables and code. */
import { existsSync, readFileSync, readdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { describe, expect, it } from "vitest";

const DOCS = "docs";
/** English page to Polish page. */
const PAIRS = [
  ["LIMITATIONS", "OGRANICZENIA"],
  ["PUMP_NETWORK", "SIEC_POMPOWNI"],
  ["SUPPORT", "WSPARCIE"],
  ...["COMPATIBILITY", "GITHUB", "S7_SIMULATOR", "TIA_PORTAL", "WATER_TANK_MODBUS_MAP"].map((n) => [n, n]),
] as [string, string][];
const read = (path: string) => readFileSync(path, "utf8").replaceAll("\r\n", "\n");
/** How deep the headings are, and how many rows of tables, points of lists and blocks of code follow. */
function shape(text: string) {
  const out: string[] = [];
  for (const line of text.split("\n")) {
    const heading = /^#+ /.exec(line)?.[0];
    const kind = heading ?? (/^\|/.test(line) ? "row" : /^ *(?:- |\d+\. )/.test(line) ? "point" : /^ *```\w/.test(line) ? "code" : "");
    if (kind) out.push(kind);
  }
  return out;
}
const anchor = (heading: string) => heading.toLowerCase().replace(/[^\p{L}\p{N} _-]/gu, "").replaceAll(" ", "-");

describe("documents in two languages", () => {
  it("has a pair for every English page", () => {
    expect(readdirSync(join(DOCS, "en")).sort()).toEqual(PAIRS.map(([en]) => `${en}.md`).sort());
  });
  it.each(PAIRS)("%s has the same parts in both", (en, pl) => {
    expect(shape(read(join(DOCS, "en", `${en}.md`)))).toEqual(shape(read(join(DOCS, `${pl}.md`))));
  });
  it("has no link to a page or a heading that is not there", () => {
    const wrong: string[] = [];
    const pages = ["README.md", "SECURITY.md", ...PAIRS.flatMap(([en, pl]) => [`docs/en/${en}.md`, `docs/${pl}.md`]), "docs/MANUAL.md", "docs/PODRECZNIK.md", "docs/SETUP.md"];
    for (const page of pages) {
      for (const [, link] of read(page).matchAll(/\]\(([^)\s]+\.md(?:#[^)\s]*)?|#[^)\s]+)\)/g)) {
        if (/^https?:/.test(link!)) continue;
        const [file, part] = link!.split("#") as [string, string | undefined];
        const path = file ? join(dirname(page), file) : page;
        if (!existsSync(path)) wrong.push(`${page}: ${link}`);
        else if (part && ![...read(path).matchAll(/^#+ (.+)$/gm)].some((m) => anchor(m[1]!) === decodeURIComponent(part))) wrong.push(`${page}: ${link}`);
      }
    }
    expect(wrong).toEqual([]);
  });
});
