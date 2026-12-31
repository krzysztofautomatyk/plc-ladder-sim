/** Keeps the look in one place: colours from the variables, texts that can be read, buttons from Button.svelte. */
import { readdirSync, readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

// start.css shows before the variables are there; it was a part of index.html.
const files = readdirSync("src", { recursive: true, encoding: "utf8" })
  .map((name) => `src/${name.replaceAll("\\", "/")}`)
  .filter((name) => /\.(svelte|css)$/.test(name) && !/(carbon-themes|\/start)\.css$/.test(name));
const read = (name: string) => readFileSync(name, "utf8");
/** The styles without comments. */
const styleOf = (name: string) =>
  (name.endsWith(".css") ? read(name) : (read(name).match(/<style[^]*<\/style>/)?.[0] ?? "")).replace(/\/\*[^]*?\*\//g, "");

/** Pictures with their own paper in both themes: the drawing of a plant, a photo of a rail, a printed page. */
const PICTURES = /^src\/features\/(hmi\/|mirror\/(printing\/|HmiView|blocks\/(Rail|PictureDefs)))/;

describe("the look", () => {
  it("takes every colour from a variable", () => {
    const own = files
      .filter((name) => !PICTURES.test(name))
      .flatMap((name) => [...styleOf(name).matchAll(/[^\n]*(?:#[\da-f]{3,8}\b|\b(?:rgb|hsl)a?\()[^\n]*/gi)].map(([line]) => `${name}: ${line.trim()}`));
    // The green behind white text is the only one that Carbon has no token for.
    expect(own).toEqual(["src/app/styles/base.css: --green-solid: #198038;"]);
  });

  it("has no text under 12 px", () => {
    // GraphSvg is drawn 1.2 times larger; a printed page is read from paper.
    const small = files
      .filter((name) => !/GraphSvg|printing\/|hmi\/drawing/.test(name))
      .flatMap((name) => [...read(name).matchAll(/font-size:\s*(\d+(?:\.\d+)?)px/g)].filter(([, px]) => Number(px) < 12).map(([rule]) => `${name}: ${rule}`));
    expect(small).toEqual([]);
  });

  it("never leaves the drawing of what is out of sight to the browser", () => {
    // With content-visibility WebKit left a network of a block empty until it was clicked. It was no quicker either:
    // 100 networks were laid out in 2.1 ms with it and in 0.3 ms with "contain: content" (macOS 27).
    const own = files.filter((name) => /content-visibility|contain-intrinsic/.test(styleOf(name)) || /contentVisibility|style="[^"]*content-visibility/.test(read(name)));
    expect(own).toEqual([]);
  });

  it("draws every button with a text through Button.svelte", () => {
    const own = files.filter((name) => /<(button|label|a)\b[^>]*class="[^"]*\btia-btn\b/.test(read(name)));
    expect(own).toEqual([]);
  });
});

// ── Contrast of the colours that belong together, in both themes ─────────────

const themes = read("src/app/styles/carbon-themes.css");
const block = (selector: string) => {
  const from = themes.indexOf(`${selector} {`);
  return Object.fromEntries([...themes.slice(from, themes.indexOf("}", from)).matchAll(/--([\w-]+):\s*([^;]+);/g)].map(([, k, v]) => [k, v]));
};
const base = Object.fromEntries([...styleOf("src/app/styles/base.css").matchAll(/--([\w-]+):\s*([^;]+);/g)].map(([, k, v]) => [k, v]));

function hex(name: string, theme: Record<string, string>): string {
  const value = theme[name] ?? base[name];
  if (!value) throw new Error(`no colour --${name}`);
  const next = value.match(/^var\(--([\w-]+)\)$/)?.[1];
  return next ? hex(next, theme) : value;
}
function light(color: string): number {
  if (!/^#[\da-f]{6}$/i.test(color)) throw new Error(`not a plain colour: ${color}`);
  const [r, g, b] = [1, 3, 5].map((at) => parseInt(color.slice(at, at + 2), 16) / 255).map((v) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r! + 0.7152 * g! + 0.0722 * b!;
}
const contrast = (a: string, b: string) => {
  const [low, high] = [light(a), light(b)].sort((x, y) => x - y);
  return (high! + 0.05) / (low! + 0.05);
};

const PAPERS = ["bg-app", "bg-panel", "bg-card", "bg-card-2", "bg-hover"];
const TEXTS: [text: string, on: string[]][] = [
  ["text", [...PAPERS, "bg-active", "accent-soft", "amber-soft", "red-soft", "green-soft"]],
  ["text-muted", [...PAPERS, "bg-active"]],
  ["text-faint", PAPERS],
  ["accent-text", ["bg-app", "bg-card", "accent-soft"]],
  ["green-text", ["bg-app", "bg-card", "green-soft"]],
  ["red-text", ["bg-app", "bg-card", "red-soft"]],
  ["amber-text", ["bg-app", "bg-card", "amber-soft"]],
  ["purple", ["bg-app", "bg-card", "purple-soft"]],
  ["header-text", ["header", "header-hover", "header-active"]],
  ["cds-text-on-color", ["accent", "green-solid", "red-solid"]],
];
/** Lines and marks that carry a meaning. */
const MARKS: [mark: string, on: string[]][] = [
  ["wire", ["bg-app", "bg-card"]],
  ["wire-hot", ["bg-app", "bg-card"]],
  ["border-strong", ["bg-card"]],
  ["header-run", ["header", "header-hover"]],
  ["header-stop", ["header", "header-hover"]],
  ["cds-focus", PAPERS],
];

describe.each([
  ["light", block(":root")],
  ["dark", { ...block(":root"), ...block('[data-theme="dark"]') }],
] as const)("contrast, %s", (_, theme) => {
  const weak = (pairs: [string, string[]][], least: number) =>
    pairs.flatMap(([a, on]) =>
      on.map((b) => [`${a} on ${b}`, contrast(hex(a, theme), hex(b, theme))] as const).filter(([, c]) => c < least).map(([name, c]) => `${name}: ${c.toFixed(2)}`),
    );
  it("texts reach 4.5:1", () => expect(weak(TEXTS, 4.5)).toEqual([]));
  it("lines and marks reach 3:1", () => expect(weak(MARKS, 3)).toEqual([]));
});
