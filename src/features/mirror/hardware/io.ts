/** Inputs and outputs: which module an address belongs to, and the list of all of them. */
import { addressText, orderOf, type DeviceFacts } from "./hardware";
import type { MirrorHardware, MirrorItem, MirrorTag } from "../../../shared/types/mirror";

export interface IoModule {
  device: string;
  item: MirrorHardware;
  slot: number;
  /** `I` or `Q`. */
  area: "I" | "Q";
  start: number;
  bits: number;
}

export interface PlcAddress {
  area: "I" | "Q" | "M" | "DB";
  byte: number;
  /** Null for a byte, word or double word. */
  bit: number | null;
  bits: number;
}

export interface IoRow {
  tag: string;
  type: string;
  address: string;
  comment: string;
  item: number;
  module: IoModule | null;
  /** Counted from 0, as it is printed on the modules of Siemens. */
  channel: number | null;
}

const WIDTH: Record<string, number> = { "": 1, X: 1, B: 8, W: 16, D: 32 };

/** `%I12.3`, `%QW4` or `%MD20`. */
export function parseAddress(text: string): PlcAddress | null {
  const m = text.trim().match(/^%?([IEQAM])([XBWD]?)(\d+)(?:\.([0-7]))?(?::P)?$/i);
  if (!m) return null;
  const letter = m[1]!.toUpperCase();
  const size = m[2]!.toUpperCase();
  if ((size === "" || size === "X") !== (m[4] !== undefined)) return null;
  return {
    // E and A are the German letters.
    area: letter === "E" ? "I" : letter === "A" ? "Q" : (letter as "I" | "Q" | "M"),
    byte: Number(m[3]),
    bit: m[4] === undefined ? null : Number(m[4]),
    bits: WIDTH[size]!,
  };
}

export function ioModules(devices: DeviceFacts[]): IoModule[] {
  const out: IoModule[] = [];
  for (const { device, name } of devices) {
    // The address belongs to a part inside; what one can touch is the module around it.
    const look = (item: MirrorHardware, outer: MirrorHardware) => {
      const own = item.builtIn ? outer : item;
      for (const a of item.addresses ?? []) {
        const area = a.io === "Input" ? "I" : a.io === "Output" ? "Q" : null;
        if (area && a.start >= 0 && a.bits > 0) out.push({ device: name, item: own, slot: own.position, area, start: a.start, bits: a.bits });
      }
      for (const inner of item.items ?? []) look(inner, own);
    };
    for (const item of device.items) look(item, item);
  }
  return out;
}

export function moduleOf(address: PlcAddress | null, modules: IoModule[]): IoModule | null {
  if (!address || (address.area !== "I" && address.area !== "Q")) return null;
  const inside = modules.filter((m) => m.area === address.area && address.byte >= m.start && address.byte < m.start + Math.ceil(m.bits / 8));
  // A submodule tells it better than the station around it.
  return inside.sort((a, b) => a.bits - b.bits)[0] ?? null;
}

export function channelOf(address: PlcAddress, module: IoModule): number {
  const bit = (address.byte - module.start) * 8 + (address.bit ?? 0);
  // One channel of an analog module takes a whole word.
  return address.bits > 1 ? Math.floor(bit / address.bits) : bit;
}

export const moduleName = (m: IoModule) => {
  const type = m.item.typeName ?? "";
  return type && !/^\[.*\]$/.test(type) ? type : orderOf(m.item.type) || m.item.name;
};

/** `%I12.3 "Start"` for `"Start"`; members of a DB stay as they are. */
export const withAddress = (text: string, addressOf: (name: string) => string | undefined) =>
  text.replace(/"([^"]+)"(?=$|, |:P)/g, (all, name: string) => {
    const address = addressOf(name);
    return address ? `${address} ${all}` : all;
  });

/** All tags of inputs and outputs, in the order of their addresses. */
export function ioList(tables: MirrorItem[], devices: DeviceFacts[]): IoRow[] {
  const modules = ioModules(devices);
  const rows: (IoRow & { at: PlcAddress })[] = [];
  for (const table of tables) {
    for (const t of table.body?.tags ?? []) {
      const at = t.constant ? null : parseAddress(t.address);
      if (!at || (at.area !== "I" && at.area !== "Q")) continue;
      const module = moduleOf(at, modules);
      rows.push({ tag: t.name, type: t.type, address: t.address, comment: t.comment, item: table.id, module, channel: module && channelOf(at, module), at });
    }
  }
  return rows
    .sort((a, b) => a.at.area.localeCompare(b.at.area) || a.at.byte - b.at.byte || (a.at.bit ?? 0) - (b.at.bit ?? 0))
    .map(({ at: _, ...row }) => row);
}

/** Modules whose channels are words. */
export const isAnalog = (item: MirrorHardware) => /\b(AI|AQ|AO|AE|AA)\b/.test(item.typeName ?? "") || /^OrderNumber:6ES7 (13[45]|53[12]-7[KPLQNH])/.test(item.type);

export interface ChannelRow {
  /** `%I1.5` or `%IW20`. */
  address: string;
  channel: number;
  tags: IoRow[];
}

const MOST_BITS = 32;

/** Every input and output of a module, also those without a tag. */
export function channelRows(item: MirrorHardware, io: IoRow[]): ChannelRow[] {
  const all = new Map<string, ChannelRow & { at: PlcAddress }>();
  const put = (address: string, channel: number) => {
    const at = parseAddress(address)!;
    const key = `${at.area}${at.byte}.${at.bit ?? ""}.${at.bits}`;
    if (!all.has(key)) all.set(key, { address, channel, tags: [], at });
    return all.get(key)!;
  };
  const analog = isAnalog(item);
  const look = (part: MirrorHardware) => {
    for (const a of part.addresses ?? []) {
      const area = a.io === "Input" ? "I" : a.io === "Output" ? "Q" : "";
      if (!area || a.start < 0) continue;
      if (analog) for (let i = 0; i * 16 < a.bits; i++) put(`%${area}W${a.start + i * 2}`, i);
      // A telegram or a safety module has far more bits than anyone wires.
      else if (a.bits <= MOST_BITS) for (let i = 0; i < a.bits; i++) put(`%${area}${a.start + (i >> 3)}.${i % 8}`, i);
    }
    for (const inner of part.items ?? []) if (inner.builtIn) look(inner);
  };
  look(item);
  for (const row of io) if (row.module?.item === item) put(row.address, row.channel ?? 0).tags.push(row);
  return [...all.values()]
    .sort((a, b) => a.at.area.localeCompare(b.at.area) || a.at.byte - b.at.byte || (a.at.bit ?? -1) - (b.at.bit ?? -1))
    .map(({ at: _, ...row }) => row);
}

/** `I1.0 – I1.7` of the module that a row belongs to. */
export const rangeOf = (m: IoModule) => addressText({ io: m.area === "I" ? "Input" : "Output", start: m.start, bits: m.bits }, isAnalog(m.item));

export interface CpuTag {
  tag: MirrorTag;
  /** The table that it is in, and its id. */
  table: string;
  item: number;
}

/** What TIA Portal lists as IO tags of a CPU: the tags in its clock byte and system byte. */
export function cpuTags(item: MirrorHardware, tables: MirrorItem[]): CpuTag[] {
  const bytes = ["ClockMemoryByte", "SystemMemoryByte"]
    .filter((key) => item.params?.[key]?.toLowerCase() === "true")
    .map((key) => Number(item.params?.[`${key}Address`]));
  const place = (t: MirrorTag) => {
    const [, wide, byte, bit] = t.address.match(/^%M(B?)(\d+)(?:\.(\d))?$/) ?? [];
    return byte !== undefined && (wide || bit) && bytes.includes(Number(byte)) ? Number(byte) * 10 + Number(bit ?? -1) : -9;
  };
  return tables
    .flatMap((t) => (t.body?.tags ?? []).filter((tag) => !tag.constant && place(tag) > -9).map((tag) => ({ tag, table: t.name, item: t.id })))
    .sort((a, b) => place(a.tag) - place(b.tag));
}
