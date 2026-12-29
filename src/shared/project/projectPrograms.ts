/**
 * Project-centric PLC program units: Main is the mandatory entry point and
 * calls real user programs. Pure validation/flattening is unit-tested; the
 * backend engine receives the flattened bytecode program.
 */
import { t } from "../i18n/index.svelte";
import type {
  LadderProgram,
  LadderElement,
  PlcProgramUnit,
  ProjectFile,
  Rung,
  RungNode,
} from "../types";

export const MAIN_PROGRAM_ID = "main";

/** `callat:<program id>`: the network in front of which a call stands, as in TIA Portal. */
export const CALL_AT = "callat:";

let localSeq = 0;

function newId(prefix: string): string {
  localSeq += 1;
  return `${prefix}_${Date.now().toString(36)}_${localSeq}_${Math.random().toString(36).slice(2, 7)}`;
}

/** Small deterministic hash for legacy migration ids (no crypto dependency). */
function hashText(text: string): string {
  let h = 0x811c9dc5;
  for (let i = 0; i < text.length; i++) {
    h ^= text.charCodeAt(i);
    h = Math.imul(h, 0x01000193) >>> 0;
  }
  return h.toString(16).padStart(8, "0");
}

export function slugId(text: string): string {
  const slug = text
    .toLowerCase()
    .normalize("NFKD")
    .replace(/[^a-z0-9]+/g, "_")
    .replace(/^_+|_+$/g, "")
    .slice(0, 28);
  return `${slug || "project"}_${hashText(text)}`;
}

export function stableProjectId(name: string, savedAt = ""): string {
  return `prj_${slugId(`${name}|${savedAt}`)}`;
}

export function normalizeLadderProgram(raw: unknown, fallbackName = "Program"): LadderProgram {
  const p = (raw && typeof raw === "object" ? raw : {}) as Partial<LadderProgram>;
  const rungsRaw = Array.isArray(p.rungs) ? p.rungs : [];
  return {
    name: typeof p.name === "string" && p.name.trim() ? p.name : fallbackName,
    version: typeof p.version === "string" && p.version ? p.version : "1.0.0",
    description: typeof p.description === "string" ? p.description : "",
    rungs: rungsRaw.map((r): Rung => ({
      ...r,
      or_branches: (r.or_branches ?? []) as LadderElement[][],
      elements: (r.elements ?? []) as RungNode[],
      enabled: r.enabled !== false,
    })),
    metadata: p.metadata && typeof p.metadata === "object" ? { ...p.metadata } : {},
  };
}

export function createMainProgram(calls: string[] = []): PlcProgramUnit {
  return {
    id: MAIN_PROGRAM_ID,
    name: "Main",
    kind: "main",
    description: t("Entry point — runs its called programs in order every scan"),
    calls: [...calls],
    program: {
      name: "Main",
      version: "1.0.0",
      description: t("Entry point — runs its called programs in order every scan"),
      rungs: [],
      metadata: {},
    },
  };
}

export function createUserProgram(
  name: string,
  rungs: Rung[] = [],
  options: { id?: string; description?: string; version?: string; calls?: string[] } = {},
): PlcProgramUnit {
  const clean = name.trim() || "Program";
  return {
    id: options.id ?? newId("prog"),
    name: clean,
    kind: "program",
    description: options.description ?? "",
    calls: [...(options.calls ?? [])],
    program: {
      name: clean,
      version: options.version ?? "1.0.0",
      description: options.description ?? "",
      rungs,
      metadata: {},
    },
  };
}

/** Wrap a legacy single ladder program in Main → program units. */
export function migrateLegacyProgram(
  program: LadderProgram,
  projectName = program.name,
): { programs: PlcProgramUnit[]; mainProgramId: string } {
  const ladder = normalizeLadderProgram(program, projectName || program.name);
  const id = `prog_${slugId(ladder.name)}`;
  const unit: PlcProgramUnit = {
    id,
    name: ladder.name || "Program",
    kind: "program",
    description: ladder.description,
    calls: [],
    program: ladder,
  };
  return {
    programs: [createMainProgram([id]), unit],
    mainProgramId: MAIN_PROGRAM_ID,
  };
}

/** Normalize arbitrary saved program units and guarantee one Main entry point. */
export function normalizeProgramUnits(
  raw: unknown,
  mainProgramId?: unknown,
): { programs: PlcProgramUnit[]; mainProgramId: string } {
  const list = Array.isArray(raw) ? raw : [];
  const programs: PlcProgramUnit[] = [];
  const seen = new Set<string>();
  for (const item of list) {
    if (!item || typeof item !== "object") continue;
    const r = item as Partial<PlcProgramUnit>;
    const ladder = normalizeLadderProgram(r.program, typeof r.name === "string" ? r.name : "Program");
    const kind = r.kind === "main" || r.id === MAIN_PROGRAM_ID ? "main" : "program";
    const id = kind === "main" ? MAIN_PROGRAM_ID : typeof r.id === "string" && r.id && !seen.has(r.id) ? r.id : newId("prog");
    if (seen.has(id)) continue;
    seen.add(id);
    const name =
      kind === "main"
        ? "Main"
        : typeof r.name === "string" && r.name.trim()
          ? r.name.trim().slice(0, 60)
          : id;
    ladder.name = name;
    const calls = Array.isArray(r.calls)
      ? r.calls.filter((c): c is string => typeof c === "string" && c.length > 0)
      : [];
    programs.push({
      id,
      name,
      kind,
      description: typeof r.description === "string" ? r.description : ladder.description,
      calls: kind === "main" ? calls : calls,
      program: ladder,
    });
  }
  const mains = programs.filter((p) => p.kind === "main");
  if (mains.length === 0) {
    const user = programs.find((p) => p.kind === "program");
    programs.unshift(createMainProgram(user ? [user.id] : []));
  } else if (mains.length > 1) {
    // Keep the explicitly named main if valid, otherwise the first one.
    const keep =
      typeof mainProgramId === "string"
        ? mains.find((p) => p.id === mainProgramId) ?? mains[0]!
        : mains[0]!;
    for (const extra of mains) {
      if (extra === keep) continue;
      extra.kind = "program";
      if (!extra.id || seen.has(extra.id)) extra.id = newId("prog");
      seen.add(extra.id);
    }
  }
  if (!programs.some((p) => p.kind === "main")) {
    programs.unshift(createMainProgram());
  }
  return { programs, mainProgramId: MAIN_PROGRAM_ID };
}

export interface CallGraphResult {
  errors: string[];
  /** Reachable programs in execution order, starting with Main. */
  order: string[];
  /** Calls that refer to a missing program / Main or repeat a program. */
  invalid: Set<string>;
}

/**
 * Validate Main and all program calls. Detects missing targets, calls into Main,
 * duplicate program calls and any cycle (including self-calls).
 */
export function validateProgramGraph(
  programs: PlcProgramUnit[],
  mainProgramId = MAIN_PROGRAM_ID,
  /** A block that nothing calls is no mistake in a project for Siemens. */
  allowUncalled = false,
): CallGraphResult {
  const errors: string[] = [];
  const invalid = new Set<string>();
  const byId = new Map(programs.map((p) => [p.id, p] as const));
  const main = byId.get(mainProgramId) ?? programs.find((p) => p.kind === "main");
  if (!main) {
    errors.push(t("Main entry point is missing"));
    return { errors, order: [], invalid };
  }
  const order: string[] = [];
  const visited = new Set<string>();
  const pathIds: string[] = [];
  const pathNames: string[] = [];

  const reportCycle = (from: PlcProgramUnit, target: PlcProgramUnit) => {
    const start = pathIds.indexOf(target.id);
    const chain = start >= 0 ? [...pathNames.slice(start), target.name] : [...pathNames, target.name];
    errors.push(t("Cyclic call: {0}", chain.join(" → ")));
    invalid.add(from.id);
    invalid.add(target.id);
  };

  const visit = (unit: PlcProgramUnit) => {
    if (pathIds.includes(unit.id)) {
      reportCycle(unit, unit);
      return;
    }
    if (visited.has(unit.id)) {
      errors.push(t("Program \"{0}\" is called more than once", unit.name));
      invalid.add(unit.id);
      return;
    }
    visited.add(unit.id);
    pathIds.push(unit.id);
    pathNames.push(unit.name);
    order.push(unit.id);
    const callsSeen = new Set<string>();
    for (const targetId of unit.calls) {
      if (callsSeen.has(targetId)) {
        errors.push(t("{0} calls \"{1}\" more than once", unit.name, byId.get(targetId)?.name ?? targetId));
        invalid.add(unit.id);
        continue;
      }
      callsSeen.add(targetId);
      const target = byId.get(targetId);
      if (!target) {
        errors.push(t("{0} calls missing program \"{1}\"", unit.name, targetId));
        invalid.add(unit.id);
        continue;
      }
      if (target.kind === "main" || target.id === main.id) {
        errors.push(t("{0} cannot call Main (entry point)", unit.name));
        invalid.add(unit.id);
        continue;
      }
      if (pathIds.includes(target.id)) {
        reportCycle(unit, target);
        continue;
      }
      if (visited.has(target.id)) {
        errors.push(t("Program \"{0}\" is called more than once", target.name));
        invalid.add(unit.id);
        continue;
      }
      visit(target);
    }
    pathIds.pop();
    pathNames.pop();
  };
  visit(main);
  for (const unit of allowUncalled ? [] : programs) {
    if (unit.kind === "program" && !visited.has(unit.id)) {
      errors.push(t("Program \"{0}\" is not called from Main", unit.name));
      invalid.add(unit.id);
    }
  }
  return { errors, order, invalid };
}

export interface FlattenedProjectProgram {
  program: LadderProgram | null;
  errors: string[];
  /** For each flattened rung index: which program unit and rung it came from. */
  rungSource: Array<{ programId: string; rungId: string }>;
}

/** Flatten Main + reachable called programs into one deterministic engine program. */
export function flattenProjectPrograms(
  programs: PlcProgramUnit[],
  projectName: string,
  mainProgramId = MAIN_PROGRAM_ID,
  allowUncalled = false,
): FlattenedProjectProgram {
  const graph = validateProgramGraph(programs, mainProgramId, allowUncalled);
  if (graph.errors.length) return { program: null, errors: graph.errors, rungSource: [] };
  const byId = new Map(programs.map((p) => [p.id, p] as const));
  const rungs: Rung[] = [];
  const rungSource: Array<{ programId: string; rungId: string }> = [];
  const metadata: Record<string, string> = {};
  const rungIds = new Set<string>();
  const elementIds = new Set<string>();
  const errors: string[] = [];

  const collectIds = (nodes: (RungNode | LadderElement)[], rungName: string) => {
    for (const node of nodes) {
      if ("branches" in node && node.type === "parallel") {
        for (const branch of node.branches) collectIds(branch, rungName);
      } else if (typeof (node as { id?: unknown }).id === "string") {
        const id = (node as { id: string }).id;
        if (elementIds.has(id)) errors.push(t("Duplicate element id \"{0}\" in {1}", id, rungName));
        elementIds.add(id);
      }
    }
  };

  /** A program runs its networks and then its calls, unless a call has a place. */
  const add = (id: string) => {
    const unit = byId.get(id);
    if (!unit) return;
    const { metadata: notes = {} } = unit.program;
    const placed = new Set<string>();
    for (const rung of unit.program.rungs) {
      for (const callee of unit.calls) {
        if (placed.has(callee) || notes[`${CALL_AT}${callee}`] !== rung.id) continue;
        placed.add(callee);
        add(callee);
      }
      if (rungIds.has(rung.id)) {
        errors.push(t("Duplicate network id \"{0}\" in \"{1}\"", rung.id, unit.name));
      }
      rungIds.add(rung.id);
      collectIds(rung.elements, unit.name);
      for (const branch of rung.or_branches ?? []) collectIds(branch, unit.name);
      rungs.push({
        ...rung,
        or_branches: (rung.or_branches ?? []).map((b) => b.map((e) => ({ ...e }))),
        elements: rung.elements.map((n) => structuredCloneNode(n)),
      });
      rungSource.push({ programId: unit.id, rungId: rung.id });
    }
    for (const [key, value] of Object.entries(unit.program.metadata ?? {})) {
      if (key.startsWith("lbl:") && value) metadata[key] = value;
    }
    for (const callee of unit.calls) if (!placed.has(callee)) add(callee);
  };
  if (graph.order[0]) add(graph.order[0]);
  if (errors.length) return { program: null, errors, rungSource: [] };
  const users = programs.filter((p) => p.kind === "program");
  const single = programs.find((p) => p.kind === "main");
  const passthrough =
    users.length === 1 &&
    !!single &&
    single.calls.length === 1 &&
    single.calls[0] === users[0]!.id &&
    users[0]!.calls.length === 0;
  const version = users[0]?.program.version ?? "1.0.0";
  return {
    program: {
      name: passthrough ? users[0]!.program.name || projectName : projectName || "Project",
      version,
      description: passthrough
        ? users[0]!.program.description
        : t("Project {0}; entry Main → {1}", projectName, graph.order
            .slice(1)
            .map((id) => byId.get(id)?.name ?? id)
            .join(", ") || t("(no programs)")),
      rungs,
      metadata,
    },
    errors: [],
    rungSource,
  };
}

function structuredCloneNode<T extends LadderElement | RungNode>(node: T): T {
  if ("branches" in node && node.type === "parallel") {
    return {
      ...node,
      branches: node.branches.map((b) => b.map((e) => ({ ...e }))),
    } as T;
  }
  return { ...node } as T;
}

/** Stable content of the whole program graph for unsaved-change checking. */
export function programsContent(programs: PlcProgramUnit[]): string {
  return JSON.stringify(
    programs.map((unit) => ({
      id: unit.id,
      name: unit.name,
      kind: unit.kind,
      calls: unit.calls,
      program: normalizeLadderProgram(unit.program, unit.name),
    })),
    (_key, value: unknown) => {
      if (!value || typeof value !== "object" || Array.isArray(value)) return value;
      const fields = value as Record<string, unknown>;
      return Object.fromEntries(
        Object.keys(fields)
          .sort()
          .filter((key) => fields[key] != null)
          .map((key) => [key, fields[key]]),
      );
    },
  );
}

/** Program units from a project document, guaranteeing Main and valid shapes. */
export function projectProgramUnits(doc: Pick<ProjectFile, "programs" | "mainProgramId" | "program" | "name">): {
  programs: PlcProgramUnit[];
  mainProgramId: string;
} {
  if (Array.isArray(doc.programs) && doc.programs.length > 0) {
    return normalizeProgramUnits(doc.programs, doc.mainProgramId);
  }
  return migrateLegacyProgram(doc.program, doc.name);
}

/** All callable user programs (never Main). */
export function userPrograms(programs: PlcProgramUnit[]): PlcProgramUnit[] {
  return programs.filter((p) => p.kind === "program");
}

/** The default program shown in the editor: first user program, else Main. */
export function defaultActiveProgramId(programs: PlcProgramUnit[]): string {
  return programs.find((p) => p.kind === "program")?.id ?? MAIN_PROGRAM_ID;
}
