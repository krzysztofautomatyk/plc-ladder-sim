/**
 * The program blocks of a project for Siemens as TIA Portal shows them: OB, FC and data
 * blocks with their numbers, in folders. Numbers and folders are kept in the metadata of
 * the programs, under the keys that `src-tauri/src/tia/model.rs` names.
 */
import { perLanguage, t } from "../i18n/index.svelte";
import { formatSiemens, parseSiemens } from "../ladder/address/siemensAddress";
import { rungElements } from "../ladder/ladderPlace";
import type { Address, DataType, MemArea, PlcProgramUnit, PlcSymbol, SiemensTag } from "../types";

export const NUMBER = "tia:number";
export const GROUP = "tia:group";
export const GROUPS = "tia:groups";
export const DB_NUMBER = "tia:dbnumber:";
export const DB_GROUP = "tia:dbgroup:";
/** XML of a data block that came from TIA Portal. */
export const DB_SOURCE = "tia:db:";
/** A member with a type that the simulator does not calculate, as JSON. */
export const VAR = "tia:var:";
/** The members of a block in their order, one in a line. */
export const ORDER = "tia:order:";
const TIMER = "tia:timer:";
const COUNTER = "tia:counter:";

/** The block of the registers %DB1.DBW. */
export const DATA_BLOCK = "Data_block_1";
/** Memory of the edge contacts, which a transfer makes. Not a block of the user. */
const EDGES = "PLC_Sim_Edges";
export const DEFAULT_TABLE = perLanguage(() => t("Default tag table"));

/** Members of the other data blocks live here; what is typed as an address starts at 0. */
const MEMBER_BITS = { first: 2048, last: 4095 };
const MEMBER_WORDS = { first: 1024, last: 2047 };

export const USUAL: SiemensTag = {
  retain: false,
  accessible: true,
  writable: true,
  visible: true,
  setpoint: false,
  table: "",
};

type WithAccess = { siemens?: SiemensTag | null };

export const accessOf = (tag: WithAccess): SiemensTag => ({ ...USUAL, ...tag.siemens });

/** With `change`, and nothing stored where all is as usual. */
export function withAccess<T extends WithAccess>(tag: T, change: Partial<SiemensTag>): T {
  const next = { ...accessOf(tag), ...change };
  // What cannot be reached can neither be written nor seen, as in TIA Portal.
  if (change.accessible === false) next.writable = next.visible = false;
  if (change.writable || change.visible) next.accessible = true;
  const usual = (Object.keys(USUAL) as (keyof SiemensTag)[]).every((k) => next[k] === USUAL[k]);
  const { siemens: _, ...rest } = tag;
  return (usual ? rest : { ...rest, siemens: next }) as T;
}

/** A tag such as `Motor.Speed`: the member Speed of the data block Motor. */
export const isMember = (tag: Pick<PlcSymbol, "name">) => tag.name.includes(".");
export const isRegister = (tag: PlcSymbol) => tag.area === "holding" && !isMember(tag);
/** The tags that stand in a tag table and not in a data block. */
export const isPlcTag = (tag: PlcSymbol) => !isMember(tag) && tag.area !== "holding";

export interface Block {
  /** Id of the program, or `db:` and the name. */
  key: string;
  kind: "OB" | "FC" | "DB";
  name: string;
  number: number;
  group: string;
  /** Memory of one timer or counter, made with its box. */
  instance?: { timer: boolean; number: number };
}

function instances(programs: PlcProgramUnit[]): Map<string, { timer: boolean; number: number }> {
  const main = programs.find((p) => p.kind === "main")?.program.metadata ?? {};
  const found = new Map<string, { timer: boolean; number: number }>();
  for (const unit of programs) {
    for (const rung of unit.program.rungs) {
      for (const el of rungElements(rung)) {
        const timer = "timer_index" in el;
        if (!timer && !("counter_index" in el)) continue;
        const number = timer ? el.timer_index : (el as { counter_index: number }).counter_index;
        const known = main[`${timer ? TIMER : COUNTER}${number}`];
        found.set(known ?? `IEC_${timer ? "Timer" : "Counter"}_${number}_DB`, { timer, number });
      }
    }
  }
  return found;
}

/** The first number from 1 that is not taken. */
export function freeNumber(taken: Iterable<number>): number {
  const used = new Set(taken);
  let n = 1;
  while (used.has(n)) n += 1;
  return n;
}

/** All blocks with a number each: the stored one, or the first that is free. */
export function listBlocks(programs: PlcProgramUnit[], symbols: PlcSymbol[]): Block[] {
  const main = programs.find((p) => p.kind === "main")?.program.metadata ?? {};
  const number = (text: string | undefined) => (text && /^\d+$/.test(text) ? Number(text) : 0);
  const code = programs.map((p): Block => {
    const notes = p.program.metadata ?? {};
    return p.kind === "main"
      ? { key: p.id, kind: "OB", name: p.name, number: 1, group: "" }
      : { key: p.id, kind: "FC", name: p.name, number: number(notes[NUMBER]), group: notes[GROUP] ?? "" };
  });
  const memory = instances(programs);
  const names = new Map<string, string>();
  const add = (name: string) => names.has(name.toLowerCase()) || names.set(name.toLowerCase(), name);
  if (symbols.some(isRegister) || usesRegisters(programs)) add(DATA_BLOCK);
  for (const tag of symbols) if (isMember(tag)) add(tag.name.split(".")[0]!);
  for (const key of Object.keys(main)) {
    if (key.startsWith(DB_SOURCE)) add(key.slice(DB_SOURCE.length));
    if (key.startsWith(VAR)) add(key.slice(VAR.length).split(".")[0]!);
    // A number alone may be left from a timer that is gone.
    if (key.startsWith(DB_NUMBER) && !/^IEC_(Timer|Counter)_\d+_DB$/.test(key.slice(DB_NUMBER.length))) {
      add(key.slice(DB_NUMBER.length));
    }
  }
  for (const name of memory.keys()) add(name);
  names.delete(EDGES.toLowerCase());
  const data = [...names.values()].map((name): Block => ({
    key: `db:${name}`,
    kind: "DB",
    name,
    // The addresses %DB1 mean this one.
    number: name === DATA_BLOCK ? 1 : number(main[`${DB_NUMBER}${name}`]),
    group: main[`${DB_GROUP}${name}`] ?? "",
    ...(memory.has(name) ? { instance: memory.get(name)! } : {}),
  }));
  for (const list of [code.filter((b) => b.kind === "FC"), data]) {
    const taken = new Set<number>(list === data ? [1, number(main[`${DB_NUMBER}${EDGES}`])] : []);
    for (const block of list) {
      if (block.number && (block.name === DATA_BLOCK || !taken.has(block.number))) taken.add(block.number);
      else block.number = 0;
    }
    for (const block of list) {
      if (block.number) continue;
      block.number = freeNumber(taken);
      taken.add(block.number);
    }
  }
  return [...code, ...data];
}

function usesRegisters(programs: PlcProgramUnit[]): boolean {
  const plain = (a: unknown) => {
    const { area, index } = (a ?? {}) as Partial<Address>;
    return area === "holding" && index !== undefined && index < MEMBER_WORDS.first;
  };
  return programs.some((p) =>
    p.program.rungs.some((r) => rungElements(r).some((el) => Object.values(el).some(plain))),
  );
}

/** All folders with a path such as `Pompy/Alarmy`, parents before children. */
export function listGroups(programs: PlcProgramUnit[], blocks: Block[]): string[] {
  const main = programs.find((p) => p.kind === "main")?.program.metadata ?? {};
  const all = new Set<string>();
  const add = (path: string) => {
    const parts = path.split("/").filter(Boolean);
    parts.forEach((_, i) => all.add(parts.slice(0, i + 1).join("/")));
  };
  (main[GROUPS] ?? "").split("\n").forEach(add);
  blocks.forEach((b) => add(b.group));
  return [...all].sort((a, b) => a.localeCompare(b));
}

/**
 * The programs with every number written down, as a transfer needs them: TIA Portal then
 * gives the blocks the numbers that the tree shows here.
 */
export function withNumbers(programs: PlcProgramUnit[], symbols: PlcSymbol[]): PlcProgramUnit[] {
  const blocks = listBlocks(programs, symbols);
  const data = blocks.filter((b) => b.kind === "DB");
  return programs.map((p) => {
    const own = blocks.find((b) => b.key === p.id)!;
    const metadata = { ...p.program.metadata };
    if (p.kind === "main") for (const b of data) metadata[`${DB_NUMBER}${b.name}`] = String(b.number);
    else metadata[NUMBER] = String(own.number);
    return { ...p, program: { ...p.program, metadata } };
  });
}

// -- names ---------------------------------------------------------------------

const NAME = /^[\p{L}_][\p{L}\d_ -]*$/u;

/** Why a block, folder or member cannot have this name, else empty. */
export function nameError(name: string, others: string[]): string {
  const text = name.trim();
  if (!text) return t("Podaj nazwę.");
  if (text.length > 60) return t("Nazwa ma najwyżej 60 znaków.");
  if (!NAME.test(text)) return t("Nazwa to litery, cyfry, spacja, _ i -, zaczyna się od litery.");
  if (parseSiemens(text)) return t("Nazwa nie może wyglądać jak adres.");
  return others.some((o) => o.toLowerCase() === text.toLowerCase()) ? t("Ta nazwa jest już zajęta.") : "";
}

export function freeName(base: string, others: string[]): string {
  const used = new Set(others.map((o) => o.toLowerCase()));
  let n = 1;
  while (used.has(`${base}_${n}`.toLowerCase())) n += 1;
  return `${base}_${n}`;
}

// -- values --------------------------------------------------------------------

export const TYPES: { id: DataType; name: string }[] = [
  { id: "bool", name: "Bool" },
  { id: "int", name: "Int" },
  { id: "u_int", name: "UInt" },
  { id: "word", name: "Word" },
];

/** Tags can also name two registers with one number; a member of such a type is only declared. */
export const TAG_TYPES: { id: DataType; name: string }[] = [...TYPES, { id: "d_int", name: "DInt" }, { id: "real", name: "Real" }];

/** The number type of a tag with 32 bits, else null. */
export const doubleOf = (type: DataType): "d_int" | "real" | null => (type === "d_int" || type === "real" ? type : null);

/** The 16 bits of a value as the type writes them. */
export function valueText(value: number, type: DataType): string {
  if (type === "bool") return value ? "TRUE" : "FALSE";
  if (type === "word") return `16#${value.toString(16).toUpperCase().padStart(4, "0")}`;
  return String(type === "int" && value > 32767 ? value - 65536 : value);
}

/** The 16 bits of a typed value, or null when the type cannot hold it. */
export function parseValue(text: string, type: DataType): number | null {
  const t = text.trim().toLowerCase().replace(/_/g, "");
  if (type === "bool") return ["true", "1"].includes(t) ? 1 : ["false", "0"].includes(t) ? 0 : null;
  const hex = t.match(/^16#([\da-f]{1,4})$/);
  if (hex) return parseInt(hex[1]!, 16);
  if (!/^-?\d{1,5}$/.test(t)) return null;
  const n = Number(t);
  if (type === "int") return n >= -32768 && n <= 32767 ? (n < 0 ? n + 65536 : n) : null;
  return n >= 0 && n <= 65535 ? n : null;
}

/** An address for a new member, or null when the memory is full. */
export function freePlace(block: string, type: DataType, symbols: PlcSymbol[]): { area: MemArea; index: number } | null {
  const area: MemArea = type === "bool" ? "memory_bit" : "holding";
  const taken = new Set(symbols.filter((s) => s.area === area).map((s) => s.index));
  if (block === DATA_BLOCK) {
    // Registers follow each other, as the offsets of a block without optimized access.
    if (type === "bool") return null;
    const last = Math.max(-1, ...symbols.filter(isRegister).map((s) => s.index));
    return last + 1 < MEMBER_WORDS.first ? { area, index: last + 1 } : null;
  }
  const { first, last } = type === "bool" ? MEMBER_BITS : MEMBER_WORDS;
  for (let index = first; index <= last; index++) if (!taken.has(index)) return { area, index };
  return null;
}

/** The members of a data block in their order. */
export function membersOf(block: string, symbols: PlcSymbol[]): PlcSymbol[] {
  if (block === DATA_BLOCK) return symbols.filter(isRegister).sort((a, b) => a.index - b.index);
  const prefix = `${block.toLowerCase()}.`;
  return symbols.filter((s) => s.name.toLowerCase().startsWith(prefix));
}

/** A member that is only declared; `start` is the text for TIA Portal. */
export interface Declared {
  type: string;
  start?: string;
  comment?: string;
  siemens?: SiemensTag;
}

/** One line of a data block: a tag of the simulator, or a declared member. */
export type Member = { name: string; tag: PlcSymbol; declared?: undefined } | { name: string; tag?: undefined; declared: Declared };

export function membersInOrder(block: string, symbols: PlcSymbol[], main: Record<string, string>): Member[] {
  const prefix = `${VAR}${block}.`.toLowerCase();
  const tags = membersOf(block, symbols).map((tag): Member => ({ name: memberName(tag), tag }));
  const declared: Member[] = [];
  for (const [key, text] of Object.entries(main)) {
    if (!key.toLowerCase().startsWith(prefix)) continue;
    try {
      const value = JSON.parse(text) as Declared;
      if (typeof value?.type === "string") declared.push({ name: key.slice(prefix.length), declared: value });
    } catch {
      // The transfer names a declaration that cannot be read.
    }
  }
  const order = new Map((main[`${ORDER}${block}`] ?? "").split("\n").map((name, i) => [name.toLowerCase(), i]));
  const at = (m: Member) => order.get(m.name.toLowerCase()) ?? order.size;
  const sorted = (list: Member[]) => list.sort((a, b) => at(a) - at(b));
  // The addresses %DB1.DBW are counted from the beginning, so the registers stay there.
  return block === DATA_BLOCK ? [...tags, ...sorted(declared)] : sorted([...tags, ...declared]);
}

export const memberName = (tag: PlcSymbol) => (isMember(tag) ? tag.name.slice(tag.name.indexOf(".") + 1) : tag.name);

export const offsetText = (tag: PlcSymbol) => (isRegister(tag) ? `${tag.index * 2}.0` : "");

/** The address in the tag table; a member of a data block has none. */
export function placeText(tag: PlcSymbol): string {
  const text = formatSiemens({ area: tag.area, index: tag.index });
  return doubleOf(tag.data_type) ? text.replace(/^%([IQM])W/, "%$1D") : text;
}
