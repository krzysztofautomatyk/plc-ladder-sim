/** Which two states of the open project stand side by side. */
import { t } from "../../../shared/i18n/index.svelte";
import { api } from "../../../shared/ipc/api";
import { parseProjectFile } from "../../../shared/project/watchTables";
import { plc } from "../../../shared/stores/plc.svelte";
import type { GithubBranch, GithubChange, GithubPoint } from "../../../shared/types/github";
import type { ProjectFile } from "../../../shared/types";
import { mirror } from "../../mirror/mirror.svelte";
import { github } from "../github.svelte";
import { explain } from "../words";
import { diffBlock, type BlockDiff } from "./blocks";
import { diffPrograms, diffTags, type ProgramDiff, type TagDiff } from "./projects";

const BRANCH = "branch:";
/** `now`, `nothing`, the id of a version, or `branch:` with a name. */
export type PointKey = string;
export const branchKey = (name: string): PointKey => BRANCH + name;

export interface Difference {
  programs: ProgramDiff[];
  /** Of an S7 program. */
  blocks: BlockDiff[];
  tags: TagDiff[];
  /** Watch tables, the Modbus map, memory and settings: named, not drawn. */
  others: GithubChange[];
  names: { before: ProjectFile | null; after: ProjectFile | null };
}

function read(value: unknown): ProjectFile | null {
  if (!value) return null;
  const { project, error } = parseProjectFile(JSON.stringify(value));
  if (!project) throw new Error(error);
  return project;
}

class ComparisonState {
  /** The project whose comparison is open; empty when none is. */
  project = $state<string | null>("");
  from = $state<PointKey>("");
  to = $state<PointKey>("");
  branches = $state.raw<GithubBranch[]>([]);
  difference = $state.raw<Difference | null>(null);
  loading = $state(false);
  error = $state("");
  private asked = 0;

  /** Without sides: the own branch on GitHub against what is in the window. */
  async show(from?: PointKey, to: PointKey = "now") {
    const project = plc.activeProjectId;
    if (!project) return;
    this.project = project;
    this.difference = null;
    this.branches = [];
    this.from = this.to = this.error = "";
    await this.loadBranches();
    if (this.project !== project) return;
    const own = this.branches.find((b) => b.own);
    await this.choose(from ?? (own ? branchKey(own.name) : (github.link?.last?.id ?? "nothing")), to);
  }

  close() {
    this.asked += 1;
    this.project = "";
    this.difference = null;
  }

  /** Also when GitHub answers only after the comparison was opened: new branches then come into the list. */
  async loadBranches() {
    const project = this.project;
    if (!project) return;
    const res = await api.githubBranches(project);
    if (project !== this.project) return;
    if (res.ok) this.branches = res.data ?? [];
    else this.error = explain(res.error);
  }

  private point(key: PointKey): GithubPoint | null {
    if (key === "now" || key === "nothing") return { kind: key };
    if (!key.startsWith(BRANCH)) return { kind: "version", id: key };
    const branch = this.branches.find((b) => branchKey(b.name) === key);
    return branch ? { kind: "version", id: branch.last.id } : null;
  }

  async choose(from: PointKey, to: PointKey) {
    this.from = from;
    this.to = to;
    const [left, right] = [this.point(from), this.point(to)];
    const turn = ++this.asked;
    this.error = "";
    if (!left || !right) {
      this.difference = null;
      this.error = t("Tej gałęzi nie ma już na GitHubie. Wybierz inną.");
      return;
    }
    this.loading = true;
    const res = await api.githubCompare(JSON.stringify(plc.buildProjectFile()), left, right);
    // Only the answer to the last question counts.
    if (turn !== this.asked) return;
    this.loading = false;
    try {
      if (!res.ok || !res.data) throw new Error(explain(res.error));
      const [before, after] = [read(res.data.before), read(res.data.after)];
      this.difference = {
        programs: diffPrograms(before, after).filter((p) => p.kind !== "same"),
        blocks: (res.data.blocks ?? []).map((pair) => diffBlock(pair, (text) => mirror.tr(text))),
        tags: diffTags(before, after),
        others: res.data.changes.filter((c) => !["program", "block", "tag"].includes(c.area)),
        names: { before, after },
      };
    } catch (e) {
      this.difference = null;
      this.error = e instanceof Error ? e.message : String(e);
    }
  }

  swap = () => this.choose(this.to, this.from);

  /** Asks GitHub for new branches and versions, and compares again. */
  async refresh() {
    const project = this.project;
    await github.look();
    if (this.project !== project) return;
    const problem = github.error;
    await this.loadBranches();
    await this.choose(this.from, this.to);
    if (problem) this.error = problem;
  }
}

export const comparison = new ComparisonState();
