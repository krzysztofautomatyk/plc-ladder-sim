/**
 * Watch / Force tables: project-level definitions with sections, 2/4/6/8
 * columns (1–10) and per-column widths. Pure helpers are used by the store, save/load
 * and the watch/force view.
 */
import { perLanguage, t } from "../i18n/index.svelte";
import { isFormat } from "../lib/valueFormat";
import type {
  LadderProgram,
  MemoryConfig,
  ModbusMapSnapshot,
  PlcSymbol,
  TiaTarget,
  ProjectFile,
  ProjectLayout,
  Seed,
  WatchAccess,
  WatchColor,
  WatchColorCondition,
  WatchColumns,
  WatchItem,
  WatchSection,
  WatchTable,
  WatchViewMode,
  WatchWriteMode,
} from "../types";
import { normalizeRange } from "./watchRange";
import { formatAddress, parseVarString } from "../ladder/address/addressFormat";
import { migrateLegacyProgram, normalizeProgramUnits, stableProjectId } from "./projectPrograms";

export const WATCH_COLUMN_CHOICES: WatchColumns[] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10];
export const MIN_COLUMN_WIDTH = 120;
export const MAX_COLUMN_WIDTH = 720;
export const DEFAULT_COLUMN_WIDTH = 230;
/** Narrowest readable column when the table is fitted to its container. */
export const FIT_MIN_COLUMN_WIDTH = 72;
export const DEFAULT_SPLIT_RATIO = 0.55;

/** 16 default per-table colours; background and readable foreground. */
const DEFAULT_COLOR_DEFS = perLanguage((): [string, string, string][] => [
  [t("Czerwony"), "#c62828", "#ffffff"],
  [t("Bordo"), "#7f1d1d", "#ffffff"],
  [t("Pomarańczowy"), "#ef6c00", "#ffffff"],
  [t("Bursztynowy"), "#ffb300", "#1a1a1a"],
  [t("Żółty"), "#fdd835", "#1a1a1a"],
  [t("Limonkowy"), "#9ccc65", "#1a1a1a"],
  [t("Zielony"), "#2e7d32", "#ffffff"],
  [t("Miętowy"), "#80cbc4", "#1a1a1a"],
  [t("Turkusowy"), "#00838f", "#ffffff"],
  [t("Błękitny"), "#29b6f6", "#1a1a1a"],
  [t("Niebieski"), "#1565c0", "#ffffff"],
  [t("Indygo"), "#283593", "#ffffff"],
  [t("Fioletowy"), "#6a1b9a", "#ffffff"],
  [t("Różowy"), "#d81b60", "#ffffff"],
  [t("Szary"), "#546e7a", "#ffffff"],
  [t("Ciemny"), "#263238", "#ffffff"],
]);

export function defaultWatchColors(): WatchColor[] {
  return DEFAULT_COLOR_DEFS().map(([name, background, foreground], i) => ({
    id: `c${String(i + 1).padStart(2, "0")}`,
    name,
    background,
    foreground,
  }));
}

export function hexOr(value: unknown, fallback: string): string {
  return typeof value === "string" && /^#[0-9a-f]{6}$/i.test(value) ? value : fallback;
}
export const DEFAULT_MEMORY_CONFIG: MemoryConfig = {
  inputs: 128,
  outputs: 128,
  markers: 1024,
  data16: 1024,
  data32: 0,
  internal16: 1024,
  timers: 64,
  counters: 64,
};

/** All that the simulator has: a real S7 does not ask for an allocation either. */
export const SIEMENS_MEMORY_CONFIG: MemoryConfig = {
  inputs: 4096,
  outputs: 4096,
  markers: 4096,
  data16: 2048,
  data32: 0,
  internal16: 4096,
  timers: 256,
  counters: 256,
};

let _seq = 0;
function wid(prefix: string): string {
  _seq += 1;
  return `${prefix}_${Date.now().toString(36)}_${_seq}_${Math.random().toString(36).slice(2, 7)}`;
}

export function isWatchColumns(value: unknown): value is WatchColumns {
  return (
    typeof value === "number" &&
    Number.isInteger(value) &&
    value >= 1 &&
    value <= 10
  );
}

export function clampColumnWidth(value: number): number {
  if (!Number.isFinite(value)) return DEFAULT_COLUMN_WIDTH;
  return Math.max(MIN_COLUMN_WIDTH, Math.min(MAX_COLUMN_WIDTH, Math.round(value)));
}

export function resizeWidths(widths: number[], columns: WatchColumns): number[] {
  const next: number[] = [];
  for (let i = 0; i < columns; i++) {
    next.push(clampColumnWidth(widths[i] ?? DEFAULT_COLUMN_WIDTH));
  }
  return next;
}

/**
 * Fit column widths into the available content width.
 *
 * Preferred widths keep their proportions and fill the whole container; when
 * the container is too narrow, columns shrink proportionally down to
 * FIT_MIN_COLUMN_WIDTH and below that stay at the minimum (horizontal scroll).
 * `available <= 0` means "not measured yet" and returns the stored widths.
 */
export function fitColumnWidths(
  preferred: number[],
  available: number,
  minWidth = FIT_MIN_COLUMN_WIDTH,
): number[] {
  const base = preferred.map(clampColumnWidth);
  const n = base.length;
  if (n === 0) return [];
  const avail = Number.isFinite(available) ? Math.floor(available) : 0;
  if (avail <= 0) return base;
  const min = Math.max(1, Math.round(minWidth));
  if (avail <= n * min) return base.map(() => min);

  const active = new Set<number>(base.map((_, i) => i));
  const widths = base.map(() => min);
  let remaining = avail;
  while (active.size > 0) {
    const weight = [...active].reduce((sum, i) => sum + (base[i] ?? 0), 0);
    if (weight <= 0) {
      for (const i of active) widths[i] = remaining / active.size;
      break;
    }
    const scale = remaining / weight;
    const tooNarrow: number[] = [];
    for (const i of active) {
      if ((base[i] ?? 0) * scale < min) tooNarrow.push(i);
    }
    if (tooNarrow.length > 0) {
      for (const i of tooNarrow) {
        widths[i] = min;
        remaining -= min;
        active.delete(i);
      }
      continue;
    }
    for (const i of active) widths[i] = (base[i] ?? 0) * scale;
    break;
  }

  // Integer pixels summing exactly to the available content width.
  const ints = widths.map((w) => Math.floor(w));
  let leftover = avail - ints.reduce((sum, w) => sum + w, 0);
  const byFraction = widths
    .map((w, i) => ({ i, fraction: w - Math.floor(w) }))
    .sort((a, b) => b.fraction - a.fraction);
  for (let k = 0; leftover > 0 && byFraction.length > 0; k += 1, leftover -= 1) {
    const entry = byFraction[k % byFraction.length]!;
    ints[entry.i] = (ints[entry.i] ?? 0) + 1;
  }
  return ints;
}

/**
 * New stored column widths after dragging one column resizer by `delta` px in
 * a fitted table. The dragged column moves by `delta` while the others absorb
 * the change, so the table keeps filling the available width.
 */
export function resizedColumnWidths(
  preferred: number[],
  available: number,
  index: number,
  delta: number,
  minWidth = FIT_MIN_COLUMN_WIDTH,
): number[] {
  const base = preferred.map(clampColumnWidth);
  const n = base.length;
  if (index < 0 || index >= n || !Number.isFinite(delta)) return base;
  const avail = Number.isFinite(available) ? Math.floor(available) : 0;
  const min = Math.max(1, Math.round(minWidth));
  if (avail <= n * min || n === 1) {
    if (n === 1) return base;
    const next = [...base];
    next[index] = clampColumnWidth((base[index] ?? DEFAULT_COLUMN_WIDTH) + delta);
    return next;
  }

  const displayed = fitColumnWidths(base, avail, min);
  const current = displayed[index] ?? min;
  const target = Math.max(min, Math.min(avail - (n - 1) * min, current + delta));
  const other = base.reduce((sum, w, i) => (i === index ? sum : sum + w), 0);
  const denominator = avail - target;
  if (other <= 0 || denominator <= 0) return base;

  const next = [...base];
  next[index] = clampColumnWidth((target * other) / denominator);
  return next;
}

export function createWatchTable(
  name: string,
  columns: WatchColumns = 4,
  sections?: WatchSection[],
): WatchTable {
  return {
    id: wid("wt"),
    name: name.trim() || "Watch_Force",
    columns,
    columnWidths: resizeWidths([], columns),
    sections: sections?.length
      ? sections
      : [{ id: wid("ws"), name: t("Sekcja 1"), items: [] }],
    colors: defaultWatchColors(),
  };
}

export function normalizeAccess(value: unknown): WatchAccess {
  return value === "ro" ? "ro" : "rw";
}

export function normalizeColorWhen(value: unknown): WatchColorCondition {
  return value === "always" || value === "off" ? value : "on";
}

export function normalizeWriteMode(value: unknown): WatchWriteMode {
  return value === "hold1" || value === "hold0" ? value : "toggle";
}

export function normalizeWatchViewMode(value: unknown): WatchViewMode {
  return value === "work" ? "work" : "edit";
}

export function normalizeWatchColor(raw: unknown, index: number): WatchColor {
  const fallback = defaultWatchColors()[Math.min(index, 15)] ?? {
    id: `c${index + 1}`,
    name: t("Kolor {0}", index + 1),
    background: "#546e7a",
    foreground: "#ffffff",
  };
  const r = (raw && typeof raw === "object" ? raw : {}) as Record<string, unknown>;
  return {
    id: typeof r.id === "string" && r.id ? r.id : fallback.id,
    name: typeof r.name === "string" && r.name.trim() ? r.name : fallback.name,
    background: hexOr(r.background, fallback.background),
    foreground: hexOr(r.foreground, fallback.foreground),
  };
}

export function normalizeWatchColors(raw: unknown): WatchColor[] {
  if (!Array.isArray(raw) || raw.length === 0) return defaultWatchColors();
  return raw.map(normalizeWatchColor);
}

/** Resolve a user string (tag name or PLC address) to a canonical address. */
export function resolveWatchAddress(input: string, symbols: PlcSymbol[]): string | null {
  const raw = input.trim();
  if (!raw) return null;
  const byAddress = parseVarString(raw);
  if (byAddress) return byAddress.display;
  const named = symbols.find((s) => s.name.toLowerCase() === raw.toLowerCase());
  if (named) {
    return named.address_display || formatAddress({ area: named.area, index: named.index });
  }
  return null;
}

/** Default sections for a tag table: all symbols grouped by memory area. */
export function createDefaultWatchTables(symbols: PlcSymbol[]): WatchTable[] {
  const groups: { name: string; areas: PlcSymbol["area"][] }[] = [
    { name: t("Wejścia (I)"), areas: ["discrete"] },
    { name: t("Wyjścia (Q)"), areas: ["coil"] },
    { name: t("Markery (M)"), areas: ["memory_bit"] },
    { name: t("Rejestry (R)"), areas: ["holding"] },
    { name: t("Rejestry wewnętrzne (MR)"), areas: ["memory_word"] },
    { name: t("Wejścia analogowe (IW)"), areas: ["input_reg"] },
  ];
  const sections: WatchSection[] = [];
  for (const group of groups) {
    const rows = symbols
      .filter((s) => group.areas.includes(s.area))
      .sort((a, b) => a.index - b.index);
    if (rows.length === 0) continue;
    const items: WatchItem[] = rows.map((s) => ({
      id: wid("wi"),
      address: s.address_display || formatAddress({ area: s.area, index: s.index }),
      tagId: s.id,
    }));
    sections.push({ id: wid("ws"), name: group.name, items });
  }
  if (sections.length === 0) {
    sections.push({ id: wid("ws"), name: t("Sygnały"), items: [] });
  }
  return [createWatchTable("Watch_Force_1", 4, sections)];
}

export function normalizeWatchItem(raw: unknown): WatchItem | null {
  if (!raw || typeof raw !== "object") return null;
  const r = raw as Record<string, unknown>;
  const address = typeof r.address === "string" ? r.address.trim() : "";
  if (!address) return null;
  return {
    id: typeof r.id === "string" && r.id ? r.id : wid("wi"),
    address,
    ...(typeof r.tagId === "string" && r.tagId ? { tagId: r.tagId } : {}),
    access: normalizeAccess(r.access),
    colorId: typeof r.colorId === "string" && r.colorId ? r.colorId : null,
    colorWhen: normalizeColorWhen(r.colorWhen),
    writeMode: normalizeWriteMode(r.writeMode),
    ...(isFormat(r.format) && r.format !== "dec" ? { format: r.format } : {}),
    ...normalizeRange(r),
  };
}

export function normalizeWatchSection(raw: unknown, index: number): WatchSection {
  const r = (raw && typeof raw === "object" ? raw : {}) as Record<string, unknown>;
  const itemsRaw = Array.isArray(r.items) ? r.items : [];
  const items = itemsRaw
    .map(normalizeWatchItem)
    .filter((item): item is WatchItem => item !== null);
  return {
    id: typeof r.id === "string" && r.id ? r.id : wid("ws"),
    name: typeof r.name === "string" && r.name.trim() ? r.name : t("Sekcja {0}", index + 1),
    items,
    collapsed: r.collapsed === true,
  };
}

export function normalizeWatchTable(raw: unknown, index: number): WatchTable {
  const r = (raw && typeof raw === "object" ? raw : {}) as Record<string, unknown>;
  const columns = isWatchColumns(r.columns) ? r.columns : 4;
  const rawWidths = Array.isArray(r.columnWidths) ? r.columnWidths : [];
  const widths = resizeWidths(
    rawWidths.map((v) => (typeof v === "number" ? v : DEFAULT_COLUMN_WIDTH)),
    columns,
  );
  const rawSections = Array.isArray(r.sections) ? r.sections : [];
  const sections = rawSections.map(normalizeWatchSection);
  return {
    id: typeof r.id === "string" && r.id ? r.id : wid("wt"),
    name: typeof r.name === "string" && r.name.trim() ? r.name : `Watch_Force_${index + 1}`,
    columns,
    columnWidths: widths,
    sections: sections.length
      ? sections
      : [{ id: wid("ws"), name: t("Sekcja 1"), items: [] }],
    colors: normalizeWatchColors(r.colors),
  };
}

export function normalizeWatchTables(raw: unknown): WatchTable[] {
  if (!Array.isArray(raw)) return [];
  return raw.map(normalizeWatchTable);
}

/** Stable content used for unsaved-change checking (sections, widths, items). */
export function watchTablesContent(tables: WatchTable[]): string {
  return JSON.stringify(
    tables.map((t) => ({
      id: t.id,
      name: t.name,
      columns: t.columns,
      columnWidths: t.columnWidths,
      colors: normalizeWatchColors(t.colors),
      sections: t.sections.map((s) => ({
        id: s.id,
        name: s.name,
        collapsed: s.collapsed === true,
        items: s.items.map((item) => ({
          id: item.id,
          address: item.address,
          ...(item.tagId ? { tagId: item.tagId } : {}),
          access: normalizeAccess(item.access),
          colorId: item.colorId ?? null,
          colorWhen: normalizeColorWhen(item.colorWhen),
          writeMode: normalizeWriteMode(item.writeMode),
          ...(item.format ? { format: item.format } : {}),
          ...normalizeRange(item),
        })),
      })),
    })),
  );
}

export function normalizeLayout(raw: unknown): ProjectLayout {
  const r = (raw && typeof raw === "object" ? raw : {}) as Record<string, unknown>;
  const ratio = typeof r.splitRatio === "number" && Number.isFinite(r.splitRatio)
    ? Math.max(0.2, Math.min(0.8, r.splitRatio))
    : DEFAULT_SPLIT_RATIO;
  const layout: ProjectLayout = {
    splitView: r.splitView === true,
    splitRatio: ratio,
    watchMode: normalizeWatchViewMode(r.watchMode),
  };
  if (r.watchDock === "floating" || r.watchDock === "hidden" || r.watchDock === "docked") {
    layout.watchDock = r.watchDock;
  }
  if (typeof r.watchWidth === "number" && Number.isFinite(r.watchWidth)) {
    layout.watchWidth = Math.max(240, Math.min(720, Math.round(r.watchWidth)));
  }
  if (r.watchFloating && typeof r.watchFloating === "object") {
    const f = r.watchFloating as Record<string, unknown>;
    const nums = ["x", "y", "width", "height"] as const;
    if (nums.every((k) => typeof f[k] === "number" && Number.isFinite(f[k]))) {
      layout.watchFloating = {
        x: Math.max(0, Math.round(f.x as number)),
        y: Math.max(0, Math.round(f.y as number)),
        width: Math.max(280, Math.min(1000, Math.round(f.width as number))),
        height: Math.max(240, Math.min(900, Math.round(f.height as number))),
      };
    }
  }
  return layout;
}

export function createBlankProgram(): LadderProgram {
  return {
    name: "New_Project",
    version: "1.0.0",
    description: "",
    rungs: [],
    metadata: {},
  };
}

function normalizeProgram(value: unknown): LadderProgram | null {
  if (!value || typeof value !== "object") return null;
  const p = value as Partial<LadderProgram>;
  if (!Array.isArray(p.rungs)) return null;
  return {
    name: typeof p.name === "string" && p.name ? p.name : "Project",
    version: typeof p.version === "string" && p.version ? p.version : "1.0.0",
    description: typeof p.description === "string" ? p.description : "",
    rungs: p.rungs.map((r) => ({
      ...r,
      or_branches: r.or_branches ?? [],
      elements: r.elements ?? [],
      enabled: r.enabled !== false,
    })),
    metadata: p.metadata && typeof p.metadata === "object" ? p.metadata : {},
  };
}

function normalizeMemoryConfig(value: unknown): MemoryConfig {
  const v = (value && typeof value === "object" ? value : {}) as Partial<MemoryConfig>;
  const n = (key: keyof MemoryConfig) =>
    typeof v[key] === "number" && Number.isFinite(v[key]) && (v[key] as number) >= 0
      ? Math.floor(v[key] as number)
      : DEFAULT_MEMORY_CONFIG[key];
  return {
    inputs: n("inputs"),
    outputs: n("outputs"),
    markers: n("markers"),
    data16: n("data16"),
    data32: n("data32"),
    internal16: n("internal16"),
    timers: n("timers"),
    counters: n("counters"),
  };
}

function normalizeSeeds(value: unknown): Seed[] {
  if (!Array.isArray(value)) return [];
  const seeds: Seed[] = [];
  for (const raw of value) {
    if (!raw || typeof raw !== "object") continue;
    const s = raw as Partial<Seed>;
    const area = s.area;
    if (
      area !== "discrete" &&
      area !== "memory_bit" &&
      area !== "holding" &&
      area !== "memory_word"
    ) {
      continue;
    }
    if (typeof s.index !== "number" || typeof s.value !== "number") continue;
    seeds.push({ area, index: Math.floor(s.index), value: Math.floor(s.value) });
  }
  return seeds;
}

/** The form of a project that this application writes. Raise it when an older one would lose something. */
const PROJECT_VERSION = 2;

/** Parse a saved/exported full project JSON. */
export function parseProjectFile(text: string): { project?: ProjectFile; error?: string } {
  let raw: unknown;
  try {
    raw = JSON.parse(text);
  } catch {
    return { error: t("Plik nie jest poprawnym JSON-em projektu.") };
  }
  if (!raw || typeof raw !== "object") return { error: t("Plik nie zawiera projektu.") };
  const r = raw as Record<string, unknown>;
  // Read as far as it is known, it would be saved without the rest.
  if (typeof r.version === "number" && r.version > PROJECT_VERSION) {
    return { error: t("Projekt pochodzi z nowszej wersji aplikacji. Zaktualizuj aplikację, żeby go otworzyć.") };
  }
  const legacyProgram = normalizeProgram(r.program);
  const hasPrograms = Array.isArray(r.programs) && r.programs.length > 0;
  if (!hasPrograms && !legacyProgram) {
    return { error: t("Brak programu drabinkowego w pliku projektu.") };
  }
  const units = hasPrograms
    ? normalizeProgramUnits(r.programs, r.mainProgramId)
    : migrateLegacyProgram(legacyProgram!, typeof r.name === "string" ? r.name : legacyProgram!.name);
  const fallbackName = legacyProgram?.name ?? units.programs.find((p) => p.kind === "program")?.name ?? "Project";
  const name = typeof r.name === "string" && r.name.trim() ? r.name : fallbackName;
  const savedAt = typeof r.savedAt === "string" && r.savedAt ? r.savedAt : new Date().toISOString();
  const baseProgram =
    normalizeProgram(r.program) ??
    units.programs.find((p) => p.kind === "program")?.program ??
    units.programs[0]?.program ?? {
      name,
      version: "1.0.0",
      description: "",
      rungs: [],
      metadata: {},
    };
  const tags = Array.isArray(r.tags)
    ? (r.tags.filter((t) => t && typeof t === "object") as PlcSymbol[])
    : [];
  const mapRaw = (r.modbusMap && typeof r.modbusMap === "object"
    ? r.modbusMap
    : { entries: [], identity_fallback: true, write_protect_mode: "strict" }) as Partial<ModbusMapSnapshot>;
  const modbusMap: ModbusMapSnapshot = {
    entries: Array.isArray(mapRaw.entries) ? mapRaw.entries : [],
    identity_fallback: mapRaw.identity_fallback !== false,
    write_protect_mode: "strict",
  };
  const watchTables = normalizeWatchTables(r.watchTables);
  const tables = watchTables.length ? watchTables : createDefaultWatchTables(tags);
  // Backfill stable tag references for legacy address-only watch items.
  const controller = r.controller === "siemens" ? "siemens" : "plc_sim";
  const tagByAddress = new Map<string, string>();
  for (const t of tags) {
    if (t && typeof t.area === "string" && typeof t.index === "number") {
      tagByAddress.set(`${t.area}:${t.index}`, t.id);
    }
  }
  for (const table of tables) {
    for (const section of table.sections) {
      for (const item of section.items) {
        if (item.tagId) continue;
        const parsed = parseVarString(item.address, controller);
        if (!parsed) continue;
        const tagId = tagByAddress.get(
          `${parsed.address.area}:${parsed.address.index}`,
        );
        if (tagId) item.tagId = tagId;
      }
    }
  }
  const selected =
    typeof r.activeWatchTableId === "string" && tables.some((t) => t.id === r.activeWatchTableId)
      ? r.activeWatchTableId
      : (tables[0]?.id ?? null);
  return {
    project: {
      schema: "plc-ladder-sim-project",
      version: PROJECT_VERSION,
      id: typeof r.id === "string" && r.id.trim() ? r.id.trim() : stableProjectId(name, savedAt),
      format: "plcproj",
      savedAt,
      name,
      ...(controller === "siemens" ? { controller } : {}),
      ...(r.tiaTarget && typeof r.tiaTarget === "object" ? { tiaTarget: r.tiaTarget as TiaTarget } : {}),
      programs: units.programs,
      mainProgramId: units.mainProgramId,
      program: baseProgram,
      tags,
      modbusMap,
      memoryConfig: normalizeMemoryConfig(r.memoryConfig),
      seeds: normalizeSeeds(r.seeds),
      watchTables: tables,
      activeWatchTableId: selected,
      layout: normalizeLayout(r.layout),
    },
  };
}
