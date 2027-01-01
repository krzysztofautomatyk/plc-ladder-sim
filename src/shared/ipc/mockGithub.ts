/**
 * GitHub in a browser: one repository in memory, so that the view can be tried without an account.
 * Only programs and tags are compared, as whole things. Any token signs in.
 */
import type { CommandResult, ProjectFile } from "../types";
import { createStarterProjects } from "../samples/sampleProjects";
import type { GithubAccount, GithubBranch, GithubChange, GithubPoint, GithubSpot, GithubVersion } from "../types/github";

type Made = GithubVersion & { json: string };
let account: GithubAccount | null = null;
let name = "";
let project = "";
let versions: Made[] = [];
/** The older version that is open, as it was right after that. */
let visit: { version: string; json: string } | null = null;

const ok = (data: unknown): CommandResult<unknown> => ({ ok: true, data });
const err = (error: string): CommandResult<unknown> => ({ ok: false, error });

function compare(before: string | undefined, after: string): GithubChange[] {
  const [a, b] = [before ? (JSON.parse(before) as ProjectFile) : null, JSON.parse(after) as ProjectFile];
  const one = (area: "program" | "tag", old: { id: string; name: string }[], now: { id: string; name: string }[]): GithubChange[] => [
    ...now
      .filter((n) => JSON.stringify(old.find((o) => o.id === n.id)) !== JSON.stringify(n))
      .map((n): GithubChange => ({
        area,
        name: n.name,
        kind: old.some((o) => o.id === n.id) ? "changed" : "added",
        networks: area === "program" ? [{ number: 1, kind: "changed", before: "Start -> Q0", after: "Start & !Stop -> Q0" }] : [],
      })),
    ...old.filter((o) => !now.some((n) => n.id === o.id)).map((o): GithubChange => ({ area, name: o.name, kind: "removed", networks: [] })),
  ];
  return [...one("program", a?.programs ?? [], b.programs ?? []), ...one("tag", a?.tags ?? [], b.tags)];
}

/** A second branch, so that there is something to compare: the first version with some edits. */
const TRIAL = "f".repeat(40);
function trial(): string {
  const doc = JSON.parse(versions.at(-1)!.json) as ProjectFile;
  const rungs = doc.programs?.find((p) => p.program.rungs.length > 2)?.program.rungs;
  if (rungs) {
    const first = rungs[0]!;
    first.elements.splice(1, 0, { type: "contact_nc", id: "trial", address: { area: "discrete", index: 7 } });
    first.comment = `${first.comment} (blokada)`;
    for (const el of rungs.flatMap((r) => r.elements)) if (el.type === "ton") el.preset_ms += 3000;
    rungs.pop();
    rungs.push({ id: "trial_rung", comment: "Nowa sieć", enabled: true, or_branches: [], elements: [{ type: "contact_no", id: "trial_a", address: { area: "coil", index: 0 } }, { type: "coil", id: "trial_b", address: { area: "coil", index: 9 } }] });
  }
  if (doc.tags[0]) doc.tags[0].comment = "Zmieniony opis";
  return JSON.stringify(doc);
}

function branches(): GithubBranch[] {
  const last = versions.find((v) => !v.unsent);
  if (!last) return [];
  return [
    { name: "main", own: true, last },
    { name: "proba", own: false, last: { ...last, id: TRIAL, title: "Próba blokady", parent: versions.at(-1)!.id } },
  ];
}

/** `demo/linia` has a project on two branches, `demo/kod` has none, `demo/pusta` is empty. */
let arriving = "";
function arrive(from: string, spot: GithubSpot | null): CommandResult<unknown> {
  if (from === "demo/pusta") return err("empty");
  if (from !== "demo/linia") return ok({ kind: "nothing", main: "main", branches: ["main", "release/1.0"] });
  const spots = ["linia-1/project.plcproj", "linia-2/project.plcproj"].map((file): GithubSpot => ({ branch: "main", file, title: "Z innego komputera", at: "2026-12-01T12:00:00Z" }));
  if (!spot) return ok({ kind: "choose", main: "main", spots });
  arriving = JSON.stringify({ ...createStarterProjects()[0]!, id: "from-github", name: "Linia z GitHuba" });
  return ok({ kind: "ready", spot, project: { json: arriving, id: "from-github", name: "Linia z GitHuba", linked: false, import_problem: null } });
}

export function mockGithub(cmd: string, args: Record<string, unknown> = {}): CommandResult<unknown> {
  const json = String(args.json ?? "");
  const head = versions[0];
  switch (cmd.slice("github_".length)) {
    case "status": {
      const linked = !!name && !!json && (JSON.parse(json) as ProjectFile).id === project;
      const link = linked && {
        full_name: name,
        branch: "main",
        file: name === "demo/linia" ? "linia-1/project.plcproj" : "project.plcproj",
        changes: compare(head?.json, json),
        ahead: versions.filter((v) => v.unsent).length,
        behind: 0,
        last: head ?? null,
        visited: (compare(head?.json, json).length && visit && versions.find((v) => v.id === visit!.version)) || null,
        edited: !!visit && !!compare(visit.json, json).length,
        import_missing: false,
      };
      return ok({ account, browser: false, tool: false, link: link || null });
    }
    case "sign_in":
      return ok((account = { id: 1, login: "demo", name: "Demo" }));
    case "sign_out":
      account = null;
      return ok(null);
    case "repositories":
      return ok(["kod", "linia", "pusta"].map((n) => ({ full_name: `demo/${n}`, private: true, description: null, pushed_at: "2026-12-01T12:00:00Z" })));
    case "contents":
      return ok({ "demo/kod": "other", "demo/linia": "project", "demo/pusta": "empty" });
    case "create":
    case "connect":
      name = cmd === "github_create" ? `demo/${args.name}` : String(args.name);
      project = (JSON.parse(json) as ProjectFile).id ?? "";
      return ok(name);
    case "commit": {
      if (head && !compare(head.json, json).length) return err("nothing_changed");
      const [title = "", ...rest] = String(args.message).split("\n");
      const id = (versions.length + 1).toString(16).padEnd(40, "a");
      versions = [{ id, title, text: rest.join("\n").trim(), author: "Demo", at: new Date().toISOString(), merge: false, parent: head?.id ?? null, unsent: true, incoming: false, json }, ...versions];
      visit = null;
      return ok(id);
    }
    case "visit":
      visit = !args.version || args.version === head?.id ? null : { version: String(args.version), json };
      return ok(null);
    case "push":
      versions = versions.map((v) => ({ ...v, unsent: false }));
      return ok(null);
    case "history":
      return ok(versions.slice(0, Number(args.count)));
    case "changes": {
      const at = versions.findIndex((v) => v.id === args.version);
      return ok(compare(versions[at + 1]?.json, versions[at]!.json));
    }
    case "branches":
      return ok(branches());
    case "compare": {
      const read = (point: GithubPoint) => {
        if (point.kind === "nothing") return undefined;
        return point.kind === "now" ? json : point.id === TRIAL ? trial() : versions.find((v) => v.id === point.id)!.json;
      };
      const [before, after] = [read(args.from as GithubPoint), read(args.to as GithubPoint)];
      return ok({ before: before ? JSON.parse(before) : null, after: after ? JSON.parse(after) : null, changes: after ? compare(before, after) : [] });
    }
    case "version":
      return ok({ json: versions.find((v) => v.id === args.version)!.json, id: project, name: "", linked: true, import_problem: null });
    case "unlink":
      name = project = "";
      versions = [];
      visit = null;
      return ok(null);
    case "arrive":
      return arrive(String(args.name), args.spot as GithubSpot | null);
    case "arrived": {
      name = "demo/linia";
      project = String(args.project);
      versions = [{ id: "c".repeat(40), title: "Z innego komputera", text: "", author: "Demo", at: new Date().toISOString(), merge: false, parent: null, unsent: false, incoming: false, json: arriving }];
      return ok(null);
    }
    default:
      return ok(null);
  }
}
