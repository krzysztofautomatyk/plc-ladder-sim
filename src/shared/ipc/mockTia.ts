/**
 * The imported project of TIA Portal in a browser: the packing line that the application brings along,
 * kept in memory. Blocks can be opened and changed as in the application; nothing runs. A stand-in for the open
 * project takes the changed blocks back.
 */
import type { CommandResult } from "../types";
import type { BlockDraft, MirrorCall, MirrorIndex, MirrorItem } from "../types/mirror";
import line from "../../../src-tauri/src/s7/example/packing_line.json";

type Item = MirrorItem & { original?: MirrorItem["body"] };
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
    if (!item.edited) item.original = item.body;
    Object.assign(item, { edited: true, body: draft.body, error: "" });
    return next(item.id);
  }
  const id = Math.max(0, ...items().map((i) => i.id)) + 1;
  const number = Math.max(0, ...items().filter((i) => i.class?.slice(-2) === draft.class.slice(-2)).map((i) => i.number)) + 1;
  cpu.items.push({ id, kind: draft.kind, name, group: draft.group, class: draft.class, number, language: draft.language, edited: true, body: draft.body } as Item);
  return next(id);
}

/** Who calls whom, from the boxes of the drawings. */
function calls(): MirrorCall[] {
  const blocks = new Map(items().filter((i) => i.kind === "block").map((i) => [i.name.toLowerCase(), i.id]));
  return items().flatMap((item) =>
    (item.body?.networks ?? []).flatMap((net, i) =>
      (net.graph?.parts ?? []).flatMap((part) => {
        const to = part.call ? blocks.get(part.name.toLowerCase()) : undefined;
        return to === undefined ? [] : [{ from: item.id, network: i + 1, part: part.id, to, instance: part.instance }];
      }),
    ),
  );
}

const cpuName = () => (project!.mirror.cpus[0] as unknown as { name: string }).name;
const chosen = (args: Record<string, unknown>) => items().filter((i) => i.edited && (args.items as number[]).includes(i.id));
/** The plan of a transfer; it stands for the content of the blocks. */
function planned(args: Record<string, unknown>) {
  const all = chosen(args);
  const steps = all.map((i) => ({ name: i.name, kind: i.class, action: i.original ? "replace" : "create", detail: "" }));
  return { hash: `mock-${JSON.stringify(all).length}`, tia: "", project: "Line", steps, findings: [], ready: true };
}
function sent(args: Record<string, unknown>): CommandResult<unknown> {
  const { steps, hash } = planned(args);
  if (hash !== args.hash) return { ok: false, error: "STALE_PLAN: the blocks have changed" };
  const all = chosen(args);
  const equal = all.reduce((n, i) => n + (i.body?.networks.length ?? 0), 0);
  for (const item of all) Object.assign(item, { edited: false, original: undefined });
  project!.id = `mock-${++count}`;
  const objects = steps.map((s) => ({ name: s.name, action: `${s.action}d` }));
  const result = { objects, errors: 0, warnings: 0, messages: [], saved: false, project: "Line", cpu: cpuName(), verified: { equal, different: [] } };
  return { ok: true, data: { result, archived: archived() } };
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
      return { ok: true, data: structuredClone(calls()) };
    case "tia_mirror_uses":
    case "tia_mirror_panels":
    case "tia_mirror_problems":
    case "tia_gsd":
      return { ok: true, data: [] };
    case "tia_pictures":
      return { ok: true, data: {} };
    case "tia_edit":
      return edit(args.draft as unknown as BlockDraft);
    case "tia_edit_all": {
      const drafts = args.drafts as BlockDraft[];
      for (const draft of drafts) {
        const done = edit(draft);
        if (!done.ok) return done;
      }
      return { ok: true, data: { archived: archived(), items: drafts.map((d) => d.id), notes: [] } };
    }
    case "tia_status":
      return { ok: true, data: { installed: [{ version: 19 }], sessions: [{ processId: 1, version: 19, project: "Line.ap19", withWindow: false }], problem: null } };
    case "tia_inspect":
      return { ok: true, data: { project: "Line", path: "", modified: false, cpus: [{ name: cpuName(), type: "CPU 1511-1 PN", order: "", online: "offline" }] } };
    case "tia_plan_blocks":
      return { ok: true, data: planned(args) };
    case "tia_send_blocks":
      return sent(args);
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
