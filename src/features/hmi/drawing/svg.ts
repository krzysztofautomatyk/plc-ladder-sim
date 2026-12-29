/**
 * Drawings of symbols come from other people and from AI clients. This is the only way of them
 * into the window: a drawing is read into plain data, only known elements and attributes stay,
 * and the elements are made one by one. Nothing ever goes through `innerHTML`.
 */
import { t } from "../../../shared/i18n/index.svelte";
import allowed from "../svgAllowed.json";

export interface Art {
  tag: string;
  attrs: Record<string, string>;
  children: Art[];
  text: string;
}

export interface Drawing {
  art: Art;
  box: { x: number; y: number; w: number; h: number };
  /** What was left out, in words. */
  dropped: string[];
}

const ELEMENTS = new Set(allowed.elements);
const ATTRIBUTES = new Set(allowed.attributes);
const IGNORED = new Set(allowed.ignored);
const MOST = 1000;
const DEEP = 40;

const LOCAL = /^\s*url\(\s*["']?#([\w.:-]+)["']?\s*\)/i;
const foreign = (value: string) => /url\s*\(/i.test(value) && !LOCAL.test(value);

/** `fill:red; stroke:none` as pairs, only what may stand as an attribute as well. */
function declarations(css: string): [string, string][] {
  return css.split(";").flatMap((one): [string, string][] => {
    const at = one.indexOf(":");
    const [name, value] = [one.slice(0, at).trim(), one.slice(at + 1).replace(/!important/i, "").trim()];
    return at > 0 && value && ATTRIBUTES.has(name) && name !== "id" ? [[name, value]] : [];
  });
}

/** Rules like `.a, .b { fill: red }` that drawing programs write. */
function classes(css: string): Map<string, [string, string][]> {
  const out = new Map<string, [string, string][]>();
  for (const [, names, body] of css.replace(/\/\*[\s\S]*?\*\//g, "").matchAll(/([^{}]+)\{([^{}]*)\}/g)) {
    for (const name of names!.split(",").map((n) => n.trim())) {
      if (/^\.[\w-]+$/.test(name)) out.set(name.slice(1), [...(out.get(name.slice(1)) ?? []), ...declarations(body!)]);
    }
  }
  return out;
}

const length = (text: string | undefined) => {
  const n = parseFloat(text ?? "");
  return Number.isFinite(n) && n > 0 && !text!.trim().endsWith("%") ? n : 0;
};

/** Reads an SVG. An error is a text for the user. */
export function readSvg(text: string): Drawing | { error: string } {
  const doc = new DOMParser().parseFromString(text, "image/svg+xml");
  const top = doc.documentElement;
  if (doc.querySelector("parsererror")) return { error: t("To nie jest poprawny plik SVG.") };
  return fromElement(top);
}

export function fromElement(top: Element): Drawing | { error: string } {
  if (top.localName !== "svg") return { error: t("Rysunek musi zaczynać się od <svg>.") };
  const styles = classes([...top.getElementsByTagName("style")].map((s) => s.textContent ?? "").join("\n"));
  const dropped = new Set<string>();
  let count = 0;

  const read = (el: Element, depth: number): Art | null => {
    count += 1;
    if (count > MOST || depth > DEEP) return null;
    const tag = el.localName;
    if (!ELEMENTS.has(tag)) {
      if (!["style", "metadata", "namedview", "desc"].includes(tag)) dropped.add(`<${tag}>`);
      return null;
    }
    const attrs: Record<string, string> = {};
    const put = (name: string, value: string) => {
      if (foreign(value)) dropped.add(`${name} z adresem`);
      else attrs[name] = value;
    };
    let label = "";
    for (const a of [...el.attributes]) {
      if (a.name === "inkscape:label") label = a.value;
      else if (ATTRIBUTES.has(a.name)) put(a.name, a.value);
      else if (!a.name.startsWith("xmlns") && !a.name.includes(":") && !a.name.startsWith("data-") && !IGNORED.has(a.name)) dropped.add(a.name);
    }
    // As in a browser: a class is stronger than an attribute, a style than both.
    for (const name of (el.getAttribute("class") ?? "").split(/\s+/)) for (const [k, v] of styles.get(name) ?? []) put(k, v);
    for (const [k, v] of declarations(el.getAttribute("style") ?? "")) put(k, v);
    // Names of layers in Inkscape say more than `g1234`.
    if (label && /^\w*\d+$/.test(attrs.id ?? "0")) attrs.id = label.trim().replace(/\s+/g, "_").replace(/[^\p{L}\d_.-]/gu, "") || attrs.id || "";
    if (!attrs.id) delete attrs.id;
    const children = [...el.children].map((c) => read(c, depth + 1)).filter((c) => c !== null);
    const own = ["text", "tspan", "title"].includes(tag) && !el.children.length ? (el.textContent ?? "") : "";
    return { tag, attrs, children, text: own };
  };

  const art = read(top, 0);
  if (count > MOST) return { error: t("Rysunek ma więcej niż {0} elementów. Uprość go w programie graficznym.", MOST) };
  if (!art) return { error: t("Rysunek jest pusty.") };
  const view = (art.attrs.viewBox ?? "").split(/[\s,]+/).map(Number);
  const box =
    view.length === 4 && view.every(Number.isFinite) && view[2]! > 0 && view[3]! > 0
      ? { x: view[0]!, y: view[1]!, w: view[2]!, h: view[3]! }
      : { x: 0, y: 0, w: length(art.attrs.width) || 100, h: length(art.attrs.height) || 100 };
  return { art, box, dropped: [...dropped] };
}

const escaped = (text: string) => text.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/"/g, "&quot;");

/** The drawing as text again: what is saved is what is shown. */
export function writeSvg({ art, box }: Drawing): string {
  const write = (a: Art): string => {
    const attrs = Object.entries(a.attrs).filter(([k]) => a !== art || !["viewBox", "width", "height", "x", "y"].includes(k));
    const head = `${a.tag}${a === art ? ` viewBox="${box.x} ${box.y} ${box.w} ${box.h}"` : ""}${attrs.map(([k, v]) => ` ${k}="${escaped(v)}"`).join("")}`;
    const inside = escaped(a.text) + a.children.map(write).join("");
    return inside ? `<${head}>${inside}</${a.tag}>` : `<${head}/>`;
  };
  return write(art);
}

export interface Layer {
  id: string;
  tag: string;
  depth: number;
}

/** The elements that a rule can change, as a tree. */
export function layersOf(art: Art, depth = 0): Layer[] {
  return art.children.flatMap((c) => {
    if (["defs", "title", "clipPath"].includes(c.tag)) return [];
    const own = c.attrs.id ? [{ id: c.attrs.id, tag: c.tag, depth }] : [];
    return [...own, ...layersOf(c, depth + own.length)];
  });
}

/** Gives an id to every shape that has none, so that a rule can take hold of it. */
export function withIds(art: Art): Art {
  const taken = new Set<string>();
  const walk = (a: Art) => (a.attrs.id && taken.add(a.attrs.id), a.children.forEach(walk));
  walk(art);
  const name = (a: Art, top: boolean): Art => {
    if (["defs", "title", "clipPath", "tspan"].includes(a.tag)) return a;
    let { attrs } = a;
    if (!top && !attrs.id) {
      let n = 1;
      while (taken.has(`${a.tag}${n}`)) n += 1;
      taken.add(`${a.tag}${n}`);
      attrs = { id: `${a.tag}${n}`, ...attrs };
    }
    return { ...a, attrs, children: a.children.map((c) => name(c, false)) };
  };
  return name(art, true);
}

// ---------------------------------------------------------------------------
// Into the window
// ---------------------------------------------------------------------------

const NS = "http://www.w3.org/2000/svg";
const SHAPES = new Set(["path", "rect", "circle", "ellipse", "line", "polyline", "polygon", "text"]);

interface Part {
  /** Around the element, for moving and turning it. */
  frame: SVGElement;
  /** What a colour goes to: the element, or the shapes in a group. */
  fills: SVGElement[];
  strokes: SVGElement[];
  texts: { el: SVGElement; was: string }[];
}

export interface Built {
  nodes: SVGElement[];
  /** By layer; the empty one is all of it. */
  parts: Map<string, Part>;
}

/** Makes the elements of a drawing. `own` tells the ids of two drawings on a page apart. */
export function build(art: Art, own: string): Built {
  const parts = new Map<string, Part>();
  const all: Part = { frame: null as unknown as SVGElement, fills: [], strokes: [], texts: [] };

  const make = (a: Art, above: Part[], paint: { fill: string; stroke: string }, inside: boolean): SVGElement => {
    const el = document.createElementNS(NS, a.tag);
    for (const [name, value] of Object.entries(a.attrs)) {
      if (!ATTRIBUTES.has(name) || foreign(value)) continue;
      if (name === "id") el.setAttribute("id", `${own}-${value}`);
      else el.setAttribute(name, value.replace(LOCAL, (_, id: string) => `url(#${own}-${id})`));
    }
    const now = { fill: a.attrs.fill ?? paint.fill, stroke: a.attrs.stroke ?? paint.stroke };
    const layer = inside && !!a.attrs.id && (a.tag === "g" || SHAPES.has(a.tag));
    const part: Part | null = layer ? { frame: el, fills: [], strokes: [], texts: [] } : null;
    const over = part ? [...above, part] : above;
    if (inside && SHAPES.has(a.tag)) {
      for (const p of over) {
        // A rule for the shape itself can also fill what has been empty.
        if (now.fill !== "none" || p === part) p.fills.push(el);
        if (now.stroke !== "none" || p === part) p.strokes.push(el);
      }
    }
    if (inside && (a.tag === "text" || a.tag === "tspan") && !a.children.length) for (const p of over) p.texts.push({ el, was: a.text });
    // Before the layers inside it: what is said later about a shape is stronger.
    if (part && !parts.has(a.attrs.id!)) parts.set(a.attrs.id!, part);
    if (a.text) el.textContent = a.text;
    const deeper = inside && !["defs", "clipPath", "title"].includes(a.tag);
    for (const c of a.children) el.appendChild(make(c, over, now, deeper));
    if (!part) return el;
    const frame = document.createElementNS(NS, "g");
    frame.appendChild(el);
    part.frame = frame;
    return frame;
  };

  const { fill = "black", stroke = "none" } = art.attrs;
  const top = document.createElementNS(NS, "g");
  for (const name of ["fill", "stroke", "stroke-width", "font-size", "font-family", "stroke-linecap", "stroke-linejoin"]) {
    const value = art.attrs[name];
    if (value && !foreign(value)) top.setAttribute(name, value);
  }
  for (const c of art.children) top.appendChild(make(c, [all], { fill, stroke }, !["defs", "clipPath", "title"].includes(c.tag)));
  all.frame = top;
  parts.set("", all);
  return { nodes: [top], parts };
}
