/** Values of a block, sorted to the places where they are drawn. */
import { pieces } from "../mirror/blocks/codeText";
import type { S7Probe } from "../../shared/types/s7";

/** Values at the pins of one network, by box and pin. */
export type PinValues = Map<string, string>;
export const pinKey = (part: number, pin: string) => `${part}|${pin.toLowerCase()}`;

export interface LiveNet {
  pins: PinValues;
  /** Values of a text, by its lines counted from 1. */
  lines: Map<number, { col: number; value: string }[]>;
}

const EMPTY: LiveNet = { pins: new Map(), lines: new Map() };

export function sortValues(probes: S7Probe[], values: (string | null)[]): Map<string, LiveNet> {
  const out = new Map<string, LiveNet>();
  probes.forEach((p, i) => {
    const value = values[i];
    if (value === null || value === undefined) return;
    const key = `${p.net}${p.of ? `:${p.of}` : ""}`;
    let net = out.get(key);
    if (!net) out.set(key, (net = { pins: new Map(), lines: new Map() }));
    if (p.line) net.lines.set(p.line, [...(net.lines.get(p.line) ?? []), { col: p.col, value }]);
    else net.pins.set(pinKey(p.part, p.pin), value);
  });
  return out;
}

export const netOf = (all: Map<string, LiveNet>, net: number, of = ""): LiveNet => all.get(`${net}${of ? `:${of}` : ""}`) ?? EMPTY;

/** The last part of a name: enough beside the line that has the whole one. */
const short = (name: string) => name.match(/[^."#]+"?$/)?.[0].replace(/"/g, "") ?? name;

/** `name = value` for every line of a text. */
export function besideLines(text: string, lines: LiveNet["lines"]): string[] {
  const names = new Map<string, string>();
  let line = 1;
  let begin = 0;
  let at = 0;
  for (const p of pieces(text)) {
    if (p.kind === "local" || p.kind === "global") names.set(`${line}:${at - begin}`, p.text);
    for (let i = p.text.indexOf("\n"); i >= 0; i = p.text.indexOf("\n", i + 1)) {
      line += 1;
      begin = at + i + 1;
    }
    at += p.text.length;
  }
  return text.split("\n").map((_, i) => {
    const seen = new Set<string>();
    for (const { col, value } of lines.get(i + 1) ?? []) {
      const name = names.get(`${i + 1}:${col}`);
      seen.add(name ? `${short(name)} = ${value}` : value);
    }
    return [...seen].join("   ");
  });
}

/** What is a member of an instance is asked for by the name of the instance. */
export const within = (name: string, instance: string) => (name.startsWith("#") ? (instance ? `${instance}.${name.slice(1)}` : "") : name);
