/**
 * The values of an instruction that a person types: one table for editing on the
 * diagram and in the properties dialog, so both accept and refuse the same.
 */
import { perLanguage, t } from "../i18n/index.svelte";
import type { Address, FnOp, LadderElement, MemArea, MemoryConfig, NumType, PlcSymbol } from "../types";
import { newId } from "./elements/_shared/id";
import { formatAddress, isSiemens, parseVarString } from "./address/addressFormat";
import { bankOf } from "./address/banks";
import { doubleError, isDouble, NUM_NAMES, operandText, parseDouble, parseNumber, secondWord, typeOfField } from "./numberTypes";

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
export const TIMER_TYPES = ["ton", "tof", "rto", "tp"] as const;
export const COUNTER_TYPES = ["ctu", "ctd", "ctud"] as const;

export const TYPE_NAMES = perLanguage((): Record<ElementType, string> => ({
  contact_no: t("Styk zwierny (NO)"),
  contact_nc: t("Styk rozwierny (NC)"),
  contact_rising: t("Zbocze narastające"),
  contact_falling: t("Zbocze opadające"),
  coil: t("Cewka"),
  coil_negated: t("Cewka zanegowana"),
  coil_set: t("Ustaw (SET)"),
  coil_reset: t("Kasuj (RESET)"),
  ton: t("Opóźnione załączenie (TON)"),
  tof: t("Opóźnione wyłączenie (TOF)"),
  rto: t("Timer z pamięcią (RTO)"),
  tp: t("Impuls (TP)"),
  ctu: t("Licznik w górę (CTU)"),
  ctd: t("Licznik w dół (CTD)"),
  ctud: t("Licznik w górę i w dół (CTUD)"),
  math: t("Obliczenie"),
  move: t("Przepisanie wartości (MOVE)"),
  convert: t("Zamiana typu liczby (CONV)"),
  compare: t("Porównanie"),
  edge: t("Zbocze zasilania (P_TRIG, N_TRIG)"),
  bistable: t("Przerzutnik (SR, RS)"),
  function: t("Ograniczenie, wybór i skalowanie"),
  wire: t("Przewód"),
}));

/** Types that an element can become without losing what it is wired for. */
export function typeFamily(type: ElementType): readonly ElementType[] {
  for (const family of [CONTACT_TYPES, COIL_TYPES, TIMER_TYPES, COUNTER_TYPES]) {
    if ((family as readonly ElementType[]).includes(type)) return family;
  }
  return [type];
}

const DONE = perLanguage((): FieldDef => ({
  key: "done_address",
  label: t("Wyjście Q"),
  kind: "bit",
  optional: true,
  hint: t("Bit, który blok ustawia po zadziałaniu. Może zostać pusty."),
}));

const FIELDS = perLanguage((): Record<ElementType, FieldDef[]> => ({
  contact_no: [{ key: "address", label: t("Adres"), kind: "bit" }],
  contact_nc: [{ key: "address", label: t("Adres"), kind: "bit" }],
  contact_rising: [{ key: "address", label: t("Adres"), kind: "bit" }],
  contact_falling: [{ key: "address", label: t("Adres"), kind: "bit" }],
  coil: [{ key: "address", label: t("Adres"), kind: "bit" }],
  coil_negated: [{ key: "address", label: t("Adres"), kind: "bit" }],
  coil_set: [{ key: "address", label: t("Adres"), kind: "bit" }],
  coil_reset: [{ key: "address", label: t("Adres"), kind: "bit" }],
  ton: [
    { key: "preset_ms", label: t("Czas PT"), kind: "time" },
    DONE(),
    { key: "timer_index", label: t("Numer timera"), kind: "timer" },
  ],
  tof: [
    { key: "preset_ms", label: t("Czas PT"), kind: "time" },
    DONE(),
    { key: "timer_index", label: t("Numer timera"), kind: "timer" },
  ],
  tp: [
    { key: "preset_ms", label: t("Czas PT"), kind: "time" },
    DONE(),
    { key: "timer_index", label: t("Numer timera"), kind: "timer" },
  ],
  rto: [
    { key: "preset_ms", label: t("Czas PT"), kind: "time" },
    DONE(),
    { key: "reset_address", label: t("Kasowanie R"), kind: "bit", optional: true },
    { key: "timer_index", label: t("Numer timera"), kind: "timer" },
  ],
  ctu: [
    { key: "preset", label: t("Wartość PV"), kind: "count" },
    DONE(),
    { key: "reset_address", label: t("Kasowanie R"), kind: "bit", optional: true },
    { key: "counter_index", label: t("Numer licznika"), kind: "counter" },
  ],
  ctd: [
    { key: "preset", label: t("Wartość PV"), kind: "count" },
    DONE(),
    { key: "load_address", label: t("Wczytanie LD"), kind: "bit", optional: true },
    { key: "counter_index", label: t("Numer licznika"), kind: "counter" },
  ],
  ctud: [
    { key: "preset", label: t("Wartość PV"), kind: "count" },
    { key: "down_address", label: t("W dół CD"), kind: "bit", optional: true, hint: t("Zbocze tego bitu odejmuje 1. W górę liczy zasilanie sieci.") },
    { key: "reset_address", label: t("Kasowanie R"), kind: "bit", optional: true },
    { key: "load_address", label: t("Wczytanie LD"), kind: "bit", optional: true },
    { key: "done_address", label: t("Wyjście QU"), kind: "bit", optional: true, hint: t("1, gdy CV osiągnie PV.") },
    { key: "zero_address", label: t("Wyjście QD"), kind: "bit", optional: true, hint: t("1, gdy CV wynosi 0.") },
    { key: "counter_index", label: t("Numer licznika"), kind: "counter" },
  ],
  math: [
    { key: "a", label: t("Wejście IN1"), kind: "word" },
    { key: "b", label: t("Wejście IN2"), kind: "word" },
    { key: "dest", label: t("Wynik OUT"), kind: "word" },
  ],
  move: [
    { key: "source", label: t("Skąd (IN)"), kind: "word" },
    { key: "dest", label: t("Dokąd (OUT)"), kind: "word" },
  ],
  convert: [
    { key: "source", label: t("Skąd (IN)"), kind: "word" },
    { key: "dest", label: t("Dokąd (OUT)"), kind: "word" },
  ],
  compare: [
    { key: "a", label: t("Wartość IN1"), kind: "word" },
    { key: "b", label: t("Wartość IN2"), kind: "word" },
  ],
  edge: [],
  bistable: [],
  function: [],
  wire: [],
}));

/** The inputs of a box change their names with what it does. */
const FUNCTIONS = perLanguage((): Record<FnOp, FieldDef[]> => {
  const out: FieldDef = { key: "dest", label: t("Wynik OUT"), kind: "word" };
  const word = (key: string, label: string): FieldDef => ({ key, label, kind: "word" });
  const range = [word("a", t("Dół zakresu MIN")), word("b", t("Wartość VALUE")), word("c", t("Góra zakresu MAX")), out];
  return {
    limit: [word("a", t("Najmniej MN")), word("b", t("Wejście IN")), word("c", t("Najwięcej MX")), out],
    sel: [{ key: "a", label: t("Wybór G"), kind: "bit", hint: t("0 wybiera IN0, 1 wybiera IN1.") }, word("b", t("Wejście IN0")), word("c", t("Wejście IN1")), out],
    mux: [
      { ...word("a", t("Numer K")), hint: t("0 wybiera IN0, 1 wybiera IN1, inny numer ELSE.") },
      word("b", t("Wejście IN0")),
      word("c", t("Wejście IN1")),
      { ...word("d", t("Wejście ELSE")), optional: true },
      out,
    ],
    norm_x: range,
    scale_x: range,
  };
});

export function fieldsOf(el: LadderElement): FieldDef[] {
  if (el.type === "function") return FUNCTIONS()[el.op];
  if (el.type === "bistable") {
    const other = el.op === "sr" ? t("Kasowanie R1") : t("Ustawianie S1");
    return [{ key: "address", label: t("Bit Q"), kind: "bit" }, { key: "other_address", label: other, kind: "bit", hint: t("To wejście wygrywa, gdy oba są aktywne.") }];
  }
  return FIELDS()[el.type];
}

const valueOf = (el: LadderElement, key: string): unknown =>
  (el as unknown as Record<string, unknown>)[key];

/** The value as a person would type it. */
export function fieldText(el: LadderElement, key: string): string {
  const def = fieldsOf(el).find((f) => f.key === key);
  const value = valueOf(el, key);
  if (!def || value == null) return "";
  if (def.kind === "word") return operandText(value as Address, typeOfField(el, key));
  if (def.kind === "bit") return formatAddress(value as Address);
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

/** Fixed size of the IW area (`INPUT_REGISTER_COUNT` in the backend). */
export const INPUT_REGISTERS = 1024;

const LIMITS: Partial<Record<MemArea, keyof MemoryConfig>> = {
  discrete: "inputs",
  coil: "outputs",
  memory_bit: "markers",
  holding: "data16",
  memory_word: "internal16",
};

/** Why an address cannot be used here, else null. The status banks of timers and counters lie outside the user registers. */
export function addressError(a: Address, kind: "bit" | "word", memory: MemoryConfig, type: NumType = "word"): string | null {
  if (kind === "word" && isDouble(type) && a.bit == null && a.area !== "constant") {
    const second = addressError(secondWord(a), kind, memory);
    return addressError(a, kind, memory) ?? doubleError(a) ?? (second && t("Liczba 32-bitowa zajmuje dwa rejestry. {0}", second));
  }
  if (kind === "word" && a.bit != null) {
    return t("{0} to pojedynczy bit, a blok potrzebuje całego rejestru, np. {1}.", formatAddress(a), formatAddress({ area: a.area, index: a.index }));
  }
  if (bankOf(a) || a.area === "constant") return null;
  if (a.area === "input_reg" && a.index >= INPUT_REGISTERS) {
    return t("{0} jest poza zakresem 0–{1}.", formatAddress(a), INPUT_REGISTERS - 1);
  }
  const limit = LIMITS[a.area];
  if (limit && a.index >= memory[limit]) {
    const last = memory[limit] - 1;
    return last < 0
      ? t("{0}: ten obszar pamięci ma rozmiar 0. Zwiększ go w Memory Allocation.", formatAddress(a))
      : t("{0} jest poza zakresem 0–{1}. Zwiększ go w Memory Allocation.", formatAddress(a), last);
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
  if (address.bit != null) return t("{0} to jeden bit rejestru. Tag dostaje cały rejestr.", at);
  if (address.area === "constant") return t("Stała nie dostaje tagu.");
  if (bankOf(address)) return t("{0} należy do timera albo licznika i nie dostaje tagu.", at);
  const old = symbolAt(symbols, address);
  if (old && old.name.toLowerCase() !== name.toLowerCase()) {
    return t("{0} ma już tag „{1}”. Zmienisz go w PLC Tags.", at, old.name);
  }
  if (!(isSiemens() ? SIEMENS_NAME : TAG_NAME).test(name) || parseVarString(name)) {
    return t("Nazwa tagu to litery, cyfry i _, zaczyna się od litery i nie wygląda jak adres.");
  }
  if (name.length > tagNameLength()) return t("Nazwa tagu ma najwyżej {0} znaków.", tagNameLength());
  const other = symbols.find((s) => s.name.toLowerCase() === name.toLowerCase());
  return other && other !== old
    ? t("Tag „{0}” już jest, pod adresem {1}.", other.name, formatAddress({ area: other.area, index: other.index }))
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
    return t("{0}{1} jest poza zakresem 0–{2}. Zwiększ go w Memory Allocation.", letter, number, Math.max(0, size - 1));
  }
  const owner = ctx.instanceOwner(el, number);
  return owner ? t("{0}{1} jest już zajęty: {2}.", letter, number, owner) : null;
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

/** Fields where a box reads a number, so a constant can stand there; nothing can be written to one. */
export const takesConstant = (key: string) => ["a", "b", "c", "d", "source"].includes(key);

function wordFor(key: string, type: NumType, text: string): Address | null {
  return (isDouble(type) ? parseDouble(text) : null) ?? (takesConstant(key) ? parseNumber(type, text) : null);
}

const NUMBER_EXAMPLES: Record<NumType, string> = { word: "100", int: "-100", d_int: "-100000", real: "3.5" };

function parseField(el: LadderElement | null, def: FieldDef, raw: string, ctx: FieldContext): ReadValue {
  const text = raw.trim();
  if (!text || text === "—") {
    return def.optional ? { value: null } : { error: t("{0}: wpisz wartość.", def.label) };
  }
  switch (def.kind) {
    case "bit":
    case "word": {
      const type = el && def.kind === "word" ? typeOfField(el, def.key) : "word";
      const known = resolveAddress(text, ctx.symbols) ?? (def.kind === "word" ? wordFor(def.key, type, text) : null);
      const named = known ? null : splitNamed(text);
      const address = known ?? named?.address;
      if (!address) {
        if (takesConstant(def.key) && /^[-+]?[\d.,]+$/.test(text)) {
          return { error: t("{0} nie mieści się w typie {1}, np. {2}.", text, NUM_NAMES[type], NUMBER_EXAMPLES[type]) };
        }
        const example = isSiemens()
          ? def.kind === "bit"
            ? "%I0.0, %Q0.1, %M10.2, %DB1.DBX0.0"
            : "%MW10, %IW64, %DB1.DBW2, 100"
          : def.kind === "bit"
            ? "I0, Q1, M2, R1.5"
            : "R10, IW4, TV0, 100";
        return { error: t("Nie ma takiego adresu ani tagu: „{0}”. Przykłady: {1}.", text, example) };
      }
      const error = addressError(address, def.kind, ctx.memory, type);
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
        : { error: t("Podaj czas od 1 ms, np. 500, 2s albo 1m30s.") };
    }
    case "count": {
      const n = Number(text);
      return Number.isInteger(n) && n >= 1 && n <= 65535
        ? { value: n }
        : { error: t("Podaj liczbę całkowitą od 1 do 65535.") };
    }
    case "timer":
    case "counter": {
      const letter = def.kind === "timer" ? "T" : "C";
      const m = text.toUpperCase().match(new RegExp(`^${letter}?(\\d+)$`));
      if (!m) return { error: t("Podaj numer, np. {0}0.", letter) };
      const error = el && instanceError(el, def.kind, Number(m[1]), ctx);
      return error ? { error } : { value: Number(m[1]) };
    }
  }
}

/** Write one typed value into a copy of the element. */
export function writeField(el: LadderElement, key: string, raw: string, ctx: FieldContext): FieldResult {
  const def = fieldsOf(el).find((f) => f.key === key);
  if (!def) return { ok: false, error: t("Ten element nie ma takiej wartości.") };
  const parsed = parseField(el, def, raw, ctx);
  if ("error" in parsed) return { ok: false, error: parsed.error };
  return { ok: true, element: { ...el, [key]: parsed.value } as LadderElement, tag: parsed.tag };
}

/** Why a field did not let this text in. */
export function refusal(el: LadderElement, key: string, raw: string, ctx: FieldContext): string {
  // After a space comes the name of a new tag; ask as if it had begun.
  const result = writeField(el, key, /\S\s$/.test(raw) ? `${raw}x` : raw, ctx);
  return result.ok ? t("Tej wartości nie można tu wpisać.") : result.error;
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
  for (const def of fieldsOf(el)) {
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
  for (const { key } of FIELDS()[type]) out[key] = from[key] ?? null;
  // The second input of a counter clears CTU and loads CTD: the same wire.
  if (el.type === "ctu" && type === "ctd") out.load_address = from.reset_address ?? null;
  if (el.type === "ctd" && type === "ctu") out.reset_address = from.load_address ?? null;
  return out as unknown as LadderElement;
}
