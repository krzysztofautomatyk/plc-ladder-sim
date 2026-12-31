/**
 * Which lines and symbols of a running network are lit, as TIA Portal shows them: a contact by its own
 * condition, a coil by the current that reaches it, a timer by its output and any other box by ENO.
 */
import { isCoil, isContact, COMPARES } from "../model/instructions";
import { pinKey, type PinValues } from "../../sim7/live";
import type { MirrorGraph, MirrorPart } from "../../../shared/types/mirror";

/** Nothing means that nobody knows it, for example in a network that the program has jumped over. */
export type Flow = "hot" | "cold" | "";
export type Source = [part: number, pin: string];

const as = (on: boolean): Flow => (on ? "hot" : "cold");
const not = (flow: Flow): Flow => (flow === "hot" ? "cold" : flow === "cold" ? "hot" : "");
/** One line that is live is enough where several come together. */
const any = (all: Flow[]): Flow => (all.includes("hot") ? "hot" : all.includes("") ? "" : "cold");

export interface Power {
  /** The line that begins at one of these outputs, or where several of them have come together. */
  line: (...from: Source[]) => Flow;
  /** The contact, the coil or the frame of the box. */
  symbol: (part: MirrorPart) => Flow;
}

export function power(graph: MirrorGraph, pins: PinValues | undefined, held: (operand: string) => string | undefined = () => undefined): Power {
  const parts = new Map(graph.parts.map((p) => [p.id, p]));
  const bit = (part: number, pin: string): Flow => ({ TRUE: as(true), FALSE: as(false) })[pins?.get(pinKey(part, pin))?.value ?? ""] ?? "";
  const first = (...all: Flow[]): Flow => all.find(Boolean) ?? "";
  const runs = !!pins?.size;

  const into = (part: MirrorPart, ...names: string[]): Flow => {
    const wires = graph.wires.filter(([, , to, pin]) => to === part.id && names.includes(pin.toLowerCase()));
    return wires.length ? any(wires.map(([from, pin]) => source(from, pin))) : "";
  };
  /** The bit above a symbol, with the value that it is forced to. */
  const operand = (part: MirrorPart): Flow => {
    const forced = held(part.reads?.operand ?? part.writes?.operand?.[0] ?? "");
    return forced === "TRUE" || forced === "FALSE" ? as(forced === "TRUE") : bit(part.id, "operand");
  };
  const enabled = (part: MirrorPart): Flow => first(bit(part.id, "en"), into(part, "en"));

  function symbol(part: MirrorPart): Flow {
    if (!runs) return "";
    const { name } = part;
    if (!part.call) {
      if (name === "Contact") return part.negated?.includes("operand") ? not(operand(part)) : operand(part);
      if (COMPARES.includes(name)) return first(bit(part.id, "result"), bit(part.id, "out"));
      if (isCoil(part)) {
        // These show the bit and not the current: it can be the other way round, or stay.
        if (["NegCoil", "SCoil", "RCoil", "PCoil", "NCoil"].includes(name) || held(part.reads?.operand ?? "")) return operand(part);
        return first(bit(part.id, "in"), into(part, "in"));
      }
      if (name === "Not") return first(bit(part.id, "out"), not(into(part, "in")));
      if (["Sr", "Rs"].includes(name)) return operand(part);
      if (isContact(part) || ["A", "O", "X", "PBox", "NBox"].includes(name)) return bit(part.id, "out");
      if (part.instance) return bit(part.id, "q");
    }
    return first(bit(part.id, "eno"), enabled(part), as(true));
  }

  function source(id: number, pin: string): Flow {
    if (!runs) return "";
    if (!id) return "hot";
    const known = bit(id, pin);
    const part = parts.get(id);
    if (known || !part) return known;
    const name = pin.toLowerCase();
    if (name === "eno") return symbol(part);
    if (isCoil(part)) return first(bit(id, "in"), into(part, "in"));
    if (name === "q" && ["Sr", "Rs"].includes(part.name)) return operand(part);
    if (name === "out" && part.name === "Contact") {
      const before = into(part, "in");
      return before === "hot" ? symbol(part) : before;
    }
    // Outputs of a box that did not run count as off.
    return enabled(part) === "cold" ? "cold" : "";
  }
  return { line: (...from) => any(from.map(([id, pin]) => source(id, pin))), symbol };
}

/** A value of its own has nothing to show: it stands there already. */
export const isName = (text: string) => /^[#"%]/.test(text);
