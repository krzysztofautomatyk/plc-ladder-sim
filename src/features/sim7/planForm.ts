/** The description of a plant as tables: which lists there are, their columns, and changes of one cell. */
import { perLanguage, t } from "../../shared/i18n/index.svelte";
import type { PlantPlan, PlantTrack } from "./plant";

export type CellKind = "text" | "number" | "check" | "condition" | "drive" | "track";
export interface Column {
  key: string;
  label: string;
  kind: CellKind;
  hint?: string;
}
export type Row = Record<string, unknown>;

/** The lists of the plan that the form shows. The others stay as they are. */
export type ListKey = "drives" | "tracks" | "carriers" | "links" | "pulses" | "start" | "initial";
export type PartKey = "sensors" | "stops" | "exits";

const col = (key: string, label: string, kind: CellKind = "text", hint?: string): Column => ({ key, label, kind, ...(hint ? { hint } : {}) });

export const LISTS = perLanguage((): { key: ListKey; title: string; about: string; columns: Column[] }[] => [
  {
    key: "drives",
    title: t("Napędy"),
    about: t("Telegram napędu: słowa sterowania i zadane pod adresem Q, statusu pod adresem I."),
    columns: [
      col("name", t("Nazwa")),
      col("input", t("Adres I"), "number", t("Pierwszy bajt telegramu wejściowego")),
      col("output", t("Adres Q"), "number", t("Pierwszy bajt telegramu wyjściowego")),
      col("highest", t("Najwyższe obr./min"), "number"),
      col("up", t("Rozbieg [s]"), "number"),
      col("down", t("Hamowanie [s]"), "number"),
      col("metresPerTurn", t("Metry na obrót"), "number"),
      col("released", t("Zwolniony, gdy"), "condition"),
      col("power", t("Zasilany, gdy"), "condition"),
    ],
  },
  {
    key: "tracks",
    title: t("Tory"),
    about: t("Droga wózków. Bez napędu tor rusza się ze stałą prędkością."),
    columns: [col("name", t("Nazwa")), col("length", t("Długość [m]"), "number"), col("drive", t("Napęd"), "drive"), col("speed", t("Prędkość [m/s]"), "number")],
  },
  {
    key: "carriers",
    title: t("Wózki"),
    about: t("Gdzie stoją na początku."),
    columns: [col("name", t("Nazwa")), col("track", t("Tor"), "track"), col("at", t("Miejsce [m]"), "number"), col("kind", t("Rodzaj"))],
  },
  {
    key: "links",
    title: t("Powiązania"),
    about: t("Wejście programu, które wynika z innych zmiennych."),
    columns: [
      col("to", t("Zmienna")),
      col("when", t("Gdy"), "condition"),
      col("onMs", t("Po czasie [ms]"), "number"),
      col("offMs", t("Znika po [ms]"), "number"),
      col("note", t("Uwaga")),
    ],
  },
  {
    key: "pulses",
    title: t("Impulsy"),
    about: t("Sygnał, który chodzi razem z napędem, na przykład czujnik na łańcuchu."),
    columns: [col("to", t("Zmienna")), col("drive", t("Napęd"), "drive"), col("every", t("Co ile metrów"), "number")],
  },
  {
    key: "start",
    title: t("Rozruch linii"),
    about: t("Przyciski, które naciska polecenie „Rozruch linii”."),
    columns: [col("to", t("Zmienna")), col("at", t("Po [ms]"), "number"), col("hold", t("Trzyma [ms]"), "number"), col("note", t("Uwaga"))],
  },
  {
    key: "initial",
    title: t("Wartości na początku"),
    about: t("Są od startu i każdy może je zmienić."),
    columns: [col("to", t("Zmienna")), col("value", t("Wartość")), col("note", t("Uwaga"))],
  },
]);

/** What stands along a track. */
export const PARTS = perLanguage((): { key: PartKey; title: string; columns: Column[] }[] => [
  {
    key: "sensors",
    title: t("Czujniki"),
    columns: [col("to", t("Zmienna")), col("from", t("Od [m]"), "number"), col("until", t("Do [m]"), "number"), col("inverted", t("Odwrócony"), "check"), col("kind", t("Tylko rodzaj"))],
  },
  { key: "stops", title: t("Stopery"), columns: [col("at", t("Miejsce [m]"), "number"), col("open", t("Przepuszcza, gdy"), "condition")] },
  { key: "exits", title: t("Dalsza droga"), columns: [col("to", t("Tor"), "track"), col("when", t("Gdy"), "condition"), col("kind", t("Tylko rodzaj"))] },
]);

const FRESH: Record<ListKey | PartKey, Row> = {
  drives: { name: "", input: 0, output: 0 },
  tracks: { name: "", length: 10, drive: "" },
  carriers: { name: "", track: "", at: 0 },
  links: { to: "", when: "TRUE" },
  pulses: { to: "", drive: "", every: 1 },
  start: { to: "", at: 0, hold: 500 },
  initial: { to: "", value: "TRUE" },
  sensors: { to: "", from: 0, until: 1 },
  stops: { at: 0, open: "TRUE" },
  exits: { to: "", when: "TRUE" },
};

const NAMED = { drives: "M", tracks: "T", carriers: "W" } as Partial<Record<ListKey | PartKey, string>>;

/** A new row; drives, tracks and carriers get a name that nobody has. */
export function freshRow(list: ListKey | PartKey, rows: Row[], plan: PlantPlan): Row {
  const row = { ...FRESH[list] };
  const letter = NAMED[list];
  if (letter) {
    let n = rows.length + 1;
    while (rows.some((r) => r.name === `${letter}${n}`)) n += 1;
    row.name = `${letter}${n}`;
  }
  if (list === "carriers") row.track = plan.tracks?.[0]?.name ?? "";
  return row;
}

/** One cell; an empty field that need not be there goes away. */
export function withCell(rows: Row[], at: number, column: Column, value: unknown): Row[] {
  return rows.map((row, i) => {
    if (i !== at) return row;
    const { [column.key]: _, ...rest } = row;
    const empty = value === "" || value === false || (column.kind === "number" && !Number.isFinite(value));
    return empty && !needed(column.key, row) ? rest : { ...row, [column.key]: empty && column.kind === "number" ? 0 : value };
  });
}

/** Without these the reader of the plan cannot use a row. */
const needed = (key: string, row: Row) => ["name", "to", "track", "drive", "when", "open", "value"].includes(key) || (["input", "output", "length", "at", "from", "until", "every", "hold"].includes(key) && key in row);

/** A new name goes along to everything that uses the old one. */
export function renamed(plan: PlantPlan, list: "drives" | "tracks", old: string, name: string): PlantPlan {
  if (!old || old === name) return plan;
  const swap = (now: string) => (now === old ? name : now);
  if (list === "drives") {
    return {
      ...plan,
      tracks: plan.tracks?.map((track) => ({ ...track, drive: swap(track.drive) })),
      pulses: plan.pulses?.map((p) => ({ ...p, drive: swap(p.drive) })),
    };
  }
  return {
    ...plan,
    carriers: plan.carriers?.map((c) => ({ ...c, track: swap(c.track) })),
    tracks: plan.tracks?.map((track): PlantTrack => ({ ...track, ...(track.exits ? { exits: track.exits.map((e) => ({ ...e, to: swap(e.to) })) } : {}) })),
  };
}

/** What the backend would refuse or never move, by list and row. */
export function faultsOf(plan: PlantPlan): { list: ListKey; row: number; text: string }[] {
  const out: { list: ListKey; row: number; text: string }[] = [];
  const say = (list: ListKey, row: number, text: string) => out.push({ list, row, text });
  const tracks = new Map((plan.tracks ?? []).map((track) => [track.name, track]));
  const drives = new Set((plan.drives ?? []).map((d) => d.name));
  for (const list of ["drives", "tracks", "carriers"] as const) {
    const names = (plan[list] ?? []).map((r) => r.name);
    names.forEach((name, i) => {
      if (!name) say(list, i, t("Brak nazwy"));
      else if (names.indexOf(name) !== i) say(list, i, t("Nazwa „{0}” jest dwa razy", name));
    });
  }
  plan.tracks?.forEach((track, i) => {
    if (!(track.length > 0)) say("tracks", i, t("Długość musi być większa od zera"));
    if (track.drive && !drives.has(track.drive)) say("tracks", i, t("Nie ma napędu „{0}”", track.drive));
    for (const s of track.sensors ?? []) if (s.from > s.until || s.until > track.length) say("tracks", i, t("Czujnik {0} nie mieści się na torze", s.to));
    for (const s of track.stops ?? []) if (s.at > track.length) say("tracks", i, t("Stoper na {0} m jest za końcem toru", s.at));
    for (const e of track.exits ?? []) if (!tracks.has(e.to)) say("tracks", i, t("Nie ma toru „{0}”", e.to));
  });
  plan.carriers?.forEach((c, i) => {
    const track = tracks.get(c.track);
    if (!track) say("carriers", i, t("Nie ma toru „{0}”", c.track));
    else if (c.at > track.length) say("carriers", i, t("Miejsce jest za końcem toru"));
  });
  plan.links?.forEach((l, i) => !l.to && say("links", i, t("Brak zmiennej")));
  return out;
}
