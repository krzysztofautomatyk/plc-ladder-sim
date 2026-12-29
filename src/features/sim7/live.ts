/** Values of a block, sorted to the places where they are drawn. */
import { pieces } from "../step7/text/codeText";
import type { S7Probe } from "../../shared/types/s7";

/** Values at the pins of one network, by box and pin. */
export interface LiveValue {
  value: string;
  type: string;
}
export type PinValues = Map<string, LiveValue>;
export const pinKey = (part: number, pin: string) => `${part}|${pin.toLowerCase()}`;

export interface LiveNet {
  pins: PinValues;
  /** Values of a text, by its lines counted from 1. */
  lines: Map<number, ({ col: number } & LiveValue)[]>;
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
    if (p.line) net.lines.set(p.line, [...(net.lines.get(p.line) ?? []), { col: p.col, value, type: p.type }]);
    else net.pins.set(pinKey(p.part, p.pin), { value, type: p.type });
  });
  return out;
}

export const netOf = (all: Map<string, LiveNet>, net: number, of = ""): LiveNet => all.get(`${net}${of ? `:${of}` : ""}`) ?? EMPTY;

/** The last part of a name: enough beside the line that has the whole one. */
const short = (name: string) => name.match(/[^."#]+"?$/)?.[0].replace(/"/g, "") ?? name;

export interface Beside extends LiveValue {
  /** The variable; empty for a value without a name. */
  name: string;
  short: string;
}

/** The variables with their values for every line of a text. */
export function besideLines(text: string, lines: LiveNet["lines"]): Beside[][] {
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
    const seen = new Map<string, Beside>();
    for (const { col, value, type } of lines.get(i + 1) ?? []) {
      const name = names.get(`${i + 1}:${col}`) ?? "";
      seen.set(`${name}|${value}`, { name, short: name && short(name), value, type });
    }
    return [...seen.values()];
  });
}

/** What is a member of an instance is asked for by the name of the instance. */
export const within = (name: string, instance: string) => (name.startsWith("#") ? (instance ? `${instance}.${name.slice(1)}` : "") : name);
