/**
 * The values of an instruction that a person types: one table for editing on the
 * diagram and in the properties dialog, so both accept and refuse the same.
 */
import type { Address, LadderElement, MemArea, MemoryConfig, PlcSymbol } from "../../../shared/lib/types";
import { newId } from "../elements/_shared/id";
import { formatAddress, isSiemens, parseConstant, parseVarString } from "./addressFormat";

export type FieldKind = "bit" | "word" | "time" | "count" | "timer" | "counter";

export interface FieldDef {
  key: string;
  label: string;
  kind: FieldKind;
  /** May stay empty: the block then has no such output or input. */
  optional?: boolean;
  hint?: string;
}

export interface FieldContext {
  symbols: PlcSymbol[];
  memory: MemoryConfig;
  /** Who else has this timer or counter number, e.g. "sieć 3, Main". */
  instanceOwner: (el: LadderElement, number: number) => string | null;
}

/** A tag typed together with its address, e.g. "I5 Start". */
export interface NewTag {
  address: Address;
  name: string;
}

export type FieldResult =
  | { ok: true; element: LadderElement; tag?: NewTag }
  | { ok: false; error: string };

type ElementType = LadderElement["type"];

export const CONTACT_TYPES = ["contact_no", "contact_nc", "contact_rising", "contact_falling"] as const;
export const COIL_TYPES = ["coil", "coil_negated", "coil_set", "coil_reset"] as const;
export const TIMER_TYPES = ["ton", "tof", "rto"] as const;
export const COUNTER_TYPES = ["ctu", "ctd"] as const;

export const TYPE_NAMES: Record<ElementType, string> = {
  contact_no: "Styk zwierny (NO)",
  contact_nc: "Styk rozwierny (NC)",
  contact_rising: "Zbocze narastające",
  contact_falling: "Zbocze opadające",
  coil: "Cewka",
  coil_negated: "Cewka zanegowana",
  coil_set: "Ustaw (SET)",
  coil_reset: "Kasuj (RESET)",
  ton: "Opóźnione załączenie (TON)",
  tof: "Opóźnione wyłączenie (TOF)",
  rto: "Timer z pamięcią (RTO)",
  ctu: "Licznik w górę (CTU)",
  ctd: "Licznik w dół (CTD)",
  math: "Obliczenie",
  move: "Przepisanie wartości (MOVE)",
  compare: "Porównanie",
  wire: "Przewód",
};

/** Types that an element can become without losing what it is wired for. */
export function typeFamily(type: ElementType): readonly ElementType[] {
  for (const family of [CONTACT_TYPES, COIL_TYPES, TIMER_TYPES, COUNTER_TYPES]) {
    if ((family as readonly ElementType[]).includes(type)) return family;
  }
  return [type];
}

const DONE: FieldDef = {
  key: "done_address",
  label: "Wyjście Q",
  kind: "bit",
  optional: true,
  hint: "Bit, który blok ustawia po zadziałaniu. Może zostać pusty.",
};

const FIELDS: Record<ElementType, FieldDef[]> = {
  contact_no: [{ key: "address", label: "Adres", kind: "bit" }],
  contact_nc: [{ key: "address", label: "Adres", kind: "bit" }],
  contact_rising: [{ key: "address", label: "Adres", kind: "bit" }],
  contact_falling: [{ key: "address", label: "Adres", kind: "bit" }],
  coil: [{ key: "address", label: "Adres", kind: "bit" }],
  coil_negated: [{ key: "address", label: "Adres", kind: "bit" }],
  coil_set: [{ key: "address", label: "Adres", kind: "bit" }],
  coil_reset: [{ key: "address", label: "Adres", kind: "bit" }],
  ton: [
    { key: "preset_ms", label: "Czas PT", kind: "time" },
    DONE,
    { key: "timer_index", label: "Numer timera", kind: "timer" },
  ],
  tof: [
    { key: "preset_ms", label: "Czas PT", kind: "time" },
    DONE,
    { key: "timer_index", label: "Numer timera", kind: "timer" },
  ],
  rto: [
    { key: "preset_ms", label: "Czas PT", kind: "time" },
    DONE,
    { key: "reset_address", label: "Kasowanie R", kind: "bit", optional: true },
    { key: "timer_index", label: "Numer timera", kind: "timer" },
  ],
  ctu: [
    { key: "preset", label: "Wartość PV", kind: "count" },
    DONE,
    { key: "reset_address", label: "Kasowanie R", kind: "bit", optional: true },
    { key: "counter_index", label: "Numer licznika", kind: "counter" },
  ],
  ctd: [
    { key: "preset", label: "Wartość PV", kind: "count" },
    DONE,
    { key: "load_address", label: "Wczytanie LD", kind: "bit", optional: true },
    { key: "counter_index", label: "Numer licznika", kind: "counter" },
  ],
  math: [
    { key: "a", label: "Wejście IN1", kind: "word" },
    { key: "b", label: "Wejście IN2", kind: "word" },
    { key: "dest", label: "Wynik OUT", kind: "word" },
  ],
  move: [
    { key: "source", label: "Skąd (IN)", kind: "word" },
    { key: "dest", label: "Dokąd (OUT)", kind: "word" },
  ],
  compare: [
    { key: "a", label: "Wartość IN1", kind: "word" },
    { key: "b", label: "Wartość IN2", kind: "word" },
  ],
  wire: [],
};

export function fieldsOf(type: ElementType): FieldDef[] {
  return FIELDS[type];
}

const valueOf = (el: LadderElement, key: string): unknown =>
  (el as unknown as Record<string, unknown>)[key];

/** The value as a person would type it. */
export function fieldText(el: LadderElement, key: string): string {
  const def = FIELDS[el.type].find((f) => f.key === key);
  const value = valueOf(el, key);
  if (!def || value == null) return "";
  if (def.kind === "bit" || def.kind === "word") return formatAddress(value as Address);
  if (def.kind === "timer") return `T${value}`;
  if (def.kind === "counter") return `C${value}`;
  return String(value);
}

const TIME_UNITS: Record<string, number> = { "": 1, ms: 1, s: 1000, m: 60_000, min: 60_000, h: 3_600_000 };
/** Longest preset: 32 bits of milliseconds. */
export const MAX_MS = 4_294_967_295;

/** Milliseconds of "1500", "1500 ms", "1.5s", "T#2s" or "1m30s". */
export function parseTime(raw: string): number | null {
  const text = raw.trim().toLowerCase().replace(/^t#/, "").replace(/,/g, ".").replace(/\s+/g, "");
  if (!/^(\d+(\.\d+)?(ms|min|s|m|h)?)+$/.test(text)) return null;
  let total = 0;
  for (const [, number, unit] of text.matchAll(/(\d+(?:\.\d+)?)(ms|min|s|m|h)?/g)) {
    total += Number(number) * TIME_UNITS[unit ?? ""]!;
  }
  return Math.round(total);
}

export function timeText(ms: number): string {
  if (ms < 1000) return `${ms} ms`;
  if (ms < 60_000) return `${Number((ms / 1000).toFixed(3))} s`;
  const minutes = Math.floor(ms / 60_000);
  const rest = Number(((ms % 60_000) / 1000).toFixed(3));
  return rest ? `${minutes} min ${rest} s` : `${minutes} min`;
}

export function symbolAt(symbols: PlcSymbol[], a: Address | null): PlcSymbol | null {
  if (!a || a.bit != null) return null;
  return symbols.find((s) => s.area === a.area && s.index === a.index) ?? null;
}

/** Row of the tag table for a tag that was typed on the diagram. */
export function tagSymbol({ address, name }: NewTag): PlcSymbol {
  const { area, index } = address;
  const bit = area === "discrete" || area === "coil" || area === "memory_bit";
  return {
    id: newId("tag"),
    name,
    area,
    index,
    data_type: bit ? "bool" : isSiemens() ? "int" : "word",
    comment: "",
    address_display: formatAddress({ area, index }),
  };
}

/** An address typed as such, or as the name of a tag. */
export function resolveAddress(raw: string, symbols: PlcSymbol[]): Address | null {
  const parsed = parseVarString(raw);
  if (parsed) return parsed.address;
  const name = raw.trim().toLowerCase();
  if (!name) return null;
  const tag = symbols.find((s) => s.name.trim().toLowerCase() === name);
  return tag ? { area: tag.area, index: tag.index } : null;
}

/** Status banks of timers and counters lie outside the user registers. */
function inStatusBank(a: Address): boolean {
  return a.area === "holding" && ((a.index >= 2048 && a.index < 2560) || (a.index >= 3072 && a.index < 3584));
}

/** Fixed size of the IW area (`INPUT_REGISTER_COUNT` in the backend). */
export const INPUT_REGISTERS = 1024;

const LIMITS: Partial<Record<MemArea, keyof MemoryConfig>> = {
  discrete: "inputs",
  coil: "outputs",
  memory_bit: "markers",
  holding: "data16",
  memory_word: "internal16",
};

/** Why an address cannot be used here, else null. */
export function addressError(a: Address, kind: "bit" | "word", memory: MemoryConfig): string | null {
  if (kind === "word" && a.bit != null) {
    return `${formatAddress(a)} to pojedynczy bit, a blok potrzebuje całego rejestru, np. ${formatAddress({ area: a.area, index: a.index })}.`;
  }
  if (inStatusBank(a) || a.area === "constant") return null;
  if (a.area === "input_reg" && a.index >= INPUT_REGISTERS) {
    return `${formatAddress(a)} jest poza zakresem 0–${INPUT_REGISTERS - 1}.`;
  }
  const limit = LIMITS[a.area];
  if (limit && a.index >= memory[limit]) {
    const last = memory[limit] - 1;
    return last < 0
      ? `${formatAddress(a)}: ten obszar pamięci ma rozmiar 0. Zwiększ go w Memory Allocation.`
      : `${formatAddress(a)} jest poza zakresem 0–${last}. Zwiększ go w Memory Allocation.`;
  }
  return null;
}

/** Labels on the diagram have this many characters, and so do the names of tags. */
export const TAG_NAME_LENGTH = 10;
/** Siemens allows 128; longer ones than this are not readable on the diagram. */
const SIEMENS_NAME_LENGTH = 60;

export const tagNameLength = () => (isSiemens() ? SIEMENS_NAME_LENGTH : TAG_NAME_LENGTH);

const TAG_NAME = /^[\p{L}_][\p{L}\d_]*$/u;
/** `Motor.Speed` is the member Speed of the data block Motor. */
const SIEMENS_NAME = /^[\p{L}_][\p{L}\d_]*(\.[\p{L}_][\p{L}\d_]*)*$/u;

/** Address and name of "I5 Start"; null when the text is something else. */
export function splitNamed(text: string): { address: Address; name: string } | null {
  const m = text.match(/^\s*(%?[a-z][\w.]*)\s+(\S.*?)\s*$/i);
  const parsed = m && parseVarString(m[1]!);
  return parsed ? { address: parsed.address, name: m[2]! } : null;
}

/** Why this address cannot get a tag of this name, else null. */
export function newTagError({ address, name }: NewTag, symbols: PlcSymbol[]): string | null {
  const at = formatAddress(address);
  if (address.bit != null) return `${at} to jeden bit rejestru. Tag dostaje cały rejestr.`;
  if (address.area === "constant") return "Stała nie dostaje tagu.";
  if (inStatusBank(address)) return `${at} należy do timera albo licznika i nie dostaje tagu.`;
  const old = symbolAt(symbols, address);
  if (old && old.name.toLowerCase() !== name.toLowerCase()) {
    return `${at} ma już tag „${old.name}”. Zmienisz go w PLC Tags.`;
  }
  if (!(isSiemens() ? SIEMENS_NAME : TAG_NAME).test(name) || parseVarString(name)) {
    return "Nazwa tagu to litery, cyfry i _, zaczyna się od litery i nie wygląda jak adres.";
  }
  if (name.length > tagNameLength()) return `Nazwa tagu ma najwyżej ${tagNameLength()} znaków.`;
  const other = symbols.find((s) => s.name.toLowerCase() === name.toLowerCase());
  return other && other !== old
    ? `Tag „${other.name}” już jest, pod adresem ${formatAddress({ area: other.area, index: other.index })}.`
    : null;
}

/** Why a timer or counter cannot have this number, else null. */
export function instanceError(
  el: LadderElement,
  kind: "timer" | "counter",
  number: number,
  ctx: FieldContext,
): string | null {
  const letter = kind === "timer" ? "T" : "C";
  const size = kind === "timer" ? ctx.memory.timers : ctx.memory.counters;
  if (number >= size) {
    return `${letter}${number} jest poza zakresem 0–${Math.max(0, size - 1)}. Zwiększ go w Memory Allocation.`;
  }
  const owner = ctx.instanceOwner(el, number);
  return owner ? `${letter}${number} jest już zajęty: ${owner}.` : null;
}

/** One typed value, with a tag when its address got a name on the way. */
export type ReadValue = { value: unknown; tag?: NewTag } | { error: string };

/** A value that belongs to no element yet. */
export function readValue(
  def: { label: string; kind: "bit" | "word" | "time" | "count" },
  raw: string,
  ctx: FieldContext,
): ReadValue {
  return parseField(null, { key: "", ...def }, raw, ctx);
}

/** A number can stand where a box reads a word, but nothing can be written to it. */
function constantFor(def: { key: string; kind: FieldKind }, text: string): Address | null {
  return def.kind === "word" && ["a", "b", "source"].includes(def.key) ? parseConstant(text) : null;
}

function parseField(el: LadderElement | null, def: FieldDef, raw: string, ctx: FieldContext): ReadValue {
  const text = raw.trim();
  if (!text || text === "—") {
    return def.optional ? { value: null } : { error: `${def.label}: wpisz wartość.` };
  }
  switch (def.kind) {
    case "bit":
    case "word": {
      const known = resolveAddress(text, ctx.symbols) ?? constantFor(def, text);
      const named = known ? null : splitNamed(text);
      const address = known ?? named?.address;
      if (!address) {
        const example = isSiemens()
          ? def.kind === "bit"
            ? "%I0.0, %Q0.1, %M10.2, %DB1.DBX0.0"
            : "%MW10, %IW64, %DB1.DBW2, 100"
          : def.kind === "bit"
            ? "I0, Q1, M2, R1.5"
            : "R10, IW4, TV0, 100";
        return { error: `Nie ma takiego adresu ani tagu: „${text}”. Przykłady: ${example}.` };
      }
      const error = addressError(address, def.kind, ctx.memory);
      if (error) return { error };
      if (!named) return { value: address };
      const refused = newTagError(named, ctx.symbols);
      if (refused) return { error: refused };
      return symbolAt(ctx.symbols, address) ? { value: address } : { value: address, tag: named };
    }
    case "time": {
      const ms = parseTime(text);
      return ms != null && ms >= 1 && ms <= MAX_MS
        ? { value: ms }
        : { error: "Podaj czas od 1 ms, np. 500, 2s albo 1m30s." };
    }
    case "count": {
      const n = Number(text);
      return Number.isInteger(n) && n >= 1 && n <= 65535
        ? { value: n }
        : { error: "Podaj liczbę całkowitą od 1 do 65535." };
    }
    case "timer":
    case "counter": {
      const letter = def.kind === "timer" ? "T" : "C";
      const m = text.toUpperCase().match(new RegExp(`^${letter}?(\\d+)$`));
      if (!m) return { error: `Podaj numer, np. ${letter}0.` };
      const error = el && instanceError(el, def.kind, Number(m[1]), ctx);
      return error ? { error } : { value: Number(m[1]) };
    }
  }
}

/** Write one typed value into a copy of the element. */
export function writeField(el: LadderElement, key: string, raw: string, ctx: FieldContext): FieldResult {
  const def = FIELDS[el.type].find((f) => f.key === key);
  if (!def) return { ok: false, error: "Ten element nie ma takiej wartości." };
  const parsed = parseField(el, def, raw, ctx);
  if ("error" in parsed) return { ok: false, error: parsed.error };
  return { ok: true, element: { ...el, [key]: parsed.value } as LadderElement, tag: parsed.tag };
}

/** Why a field did not let this text in. */
export function refusal(el: LadderElement, key: string, raw: string, ctx: FieldContext): string {
  // After a space comes the name of a new tag; ask as if it had begun.
  const result = writeField(el, key, /\S\s$/.test(raw) ? `${raw}x` : raw, ctx);
  return result.ok ? "Tej wartości nie można tu wpisać." : result.error;
}

/** Write all typed values; `errors` holds one text per refused field. */
export function writeFields(
  el: LadderElement,
  texts: Record<string, string>,
  ctx: FieldContext,
): { element: LadderElement; errors: Record<string, string>; tags: NewTag[] } {
  const errors: Record<string, string> = {};
  const tags: NewTag[] = [];
  let element = el;
  for (const def of FIELDS[el.type]) {
    // A tag named in one field is known in the next one.
    const symbols = [...ctx.symbols, ...tags.map(tagSymbol)];
    const result = writeField(element, def.key, texts[def.key] ?? "", { ...ctx, symbols });
    if (!result.ok) errors[def.key] = result.error;
    else {
      element = result.element;
      if (result.tag) tags.push(result.tag);
    }
  }
  return { element, errors, tags };
}

/** Change the type inside its family and keep everything both types have. */
export function convertElement(el: LadderElement, type: ElementType): LadderElement {
  if (el.type === type || !typeFamily(el.type).includes(type)) return el;
  const from = el as unknown as Record<string, unknown>;
  const out: Record<string, unknown> = { type, id: el.id };
  for (const { key } of FIELDS[type]) out[key] = from[key] ?? null;
  // The second input of a counter clears CTU and loads CTD: the same wire.
  if (type === "ctd") out.load_address = from.reset_address ?? null;
  if (type === "ctu") out.reset_address = from.load_address ?? null;
  return out as unknown as LadderElement;
}
