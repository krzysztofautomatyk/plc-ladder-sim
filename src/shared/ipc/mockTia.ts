/**
 * The imported project of TIA Portal in a browser: the packing line that the application brings along,
 * kept in memory. Blocks can be opened and changed as in the application; nothing runs.
 */
import type { CommandResult } from "../types";
import type { BlockDraft, MirrorIndex, MirrorItem } from "../types/mirror";
import line from "../../../src-tauri/src/s7/example/packing_line.json";

type Item = MirrorItem & { original?: MirrorItem["body"] | null };
let project: { id: string; mirror: { cpus: { items: Item[] }[] } } | null = null;
let count = 0;

/** Texts in both languages, as an import has them. */
function inLanguage(value: unknown, language: string): unknown {
  if (typeof value === "string") {
    if (!value.startsWith("\u0001")) return value;
    const all = value.slice(1).split("\u0001").map((p) => p.split("\u0002"));
    return (all.find(([l]) => l!.startsWith(language)) ?? all[0])?.[1] ?? "";
  }
  if (Array.isArray(value)) return value.map((v) => inLanguage(v, language));
  if (value && typeof value === "object") return Object.fromEntries(Object.entries(value).map(([k, v]) => [k, inLanguage(v, language)]));
  return value;
}

const items = () => project?.mirror.cpus.flatMap((c) => c.items) ?? [];
function archived() {
  const { mirror, id } = project!;
  const cpus = mirror.cpus.map((c) => ({ ...c, items: c.items.map(({ body: _, original: __, ...rest }) => rest) }));
  return structuredClone({ id, mirror: { ...mirror, cpus } as unknown as MirrorIndex, changes: null });
}
function next(item: number): CommandResult<unknown> {
  project!.id = `mock-${++count}`;
  return { ok: true, data: { archived: archived(), item, notes: [] } };
}

function edit(draft: BlockDraft): CommandResult<unknown> {
  const cpu = project!.mirror.cpus[0]!;
  const name = draft.name.trim();
  if (!name || name.includes('"')) return { ok: false, error: `BAD_NAME: ${name}` };
  if (items().some((i) => i.id !== draft.id && ["block", "system", "type"].includes(i.kind) && i.name.toLowerCase() === name.toLowerCase())) return { ok: false, error: `NAME_TAKEN: ${name}` };
  if (draft.id !== null) {
    const item = items().find((i) => i.id === draft.id);
    if (!item) return { ok: false, error: "NO_BLOCK: there is no such block" };
    if (item.protected) return { ok: false, error: `READ_ONLY: ${item.name}` };
    if (!item.edited) item.original = item.body ?? null;
    Object.assign(item, { edited: true, body: draft.body, error: "" });
    return next(item.id);
  }
  const id = Math.max(0, ...items().map((i) => i.id)) + 1;
  const number = Math.max(0, ...items().filter((i) => i.class?.slice(-2) === draft.class.slice(-2)).map((i) => i.number)) + 1;
  cpu.items.push({ id, kind: draft.kind, name, group: draft.group, class: draft.class, number, language: draft.language, edited: true, body: draft.body } as Item);
  return next(id);
}

export function mockTia(cmd: string, given: Record<string, unknown> = {}): CommandResult<unknown> | null {
  // What comes from the window is copied, as it is on the way to the application.
  const args = JSON.parse(JSON.stringify(given)) as Record<string, unknown>;
  if (cmd === "s7_example") {
    const language = String(args.language);
    project = { id: `mock-${++count}`, mirror: structuredClone(line.mirror) as never };
    return { ok: true, data: { archived: archived(), texts: { plant: JSON.stringify(inLanguage(line.plant, language)), hmi: JSON.stringify(inLanguage(line.hmi, language)) } } };
  }
  if (!project) return null;
  switch (cmd) {
    case "tia_mirror_index":
      return args.id === project.id ? { ok: true, data: archived().mirror } : null;
    case "tia_mirror_item":
      return { ok: true, data: structuredClone(items().find((i) => i.id === args.item) ?? null) };
    case "tia_mirror_tags":
      return { ok: true, data: structuredClone(items().filter((i) => i.kind === "tags")) };
    case "tia_mirror_calls":
    case "tia_mirror_uses":
    case "tia_mirror_panels":
    case "tia_mirror_problems":
    case "tia_gsd":
      return { ok: true, data: [] };
    case "tia_pictures":
      return { ok: true, data: {} };
    case "tia_edit":
      return edit(args.draft as unknown as BlockDraft);
    case "tia_revert": {
      const item = items().find((i) => i.id === args.item);
      if (!item) return { ok: false, error: "NO_BLOCK: there is no such block" };
      if (item.original) Object.assign(item, { edited: false, body: item.original, original: undefined });
      else for (const cpu of project.mirror.cpus) cpu.items = cpu.items.filter((i) => i !== item);
      return next(item.id);
    }
    default:
      return null;
  }
}
