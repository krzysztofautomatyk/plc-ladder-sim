/** Programs and calls between them, the selected network and labels. */
import { t } from "../../i18n/index.svelte";
import { tagNameLength } from "../../ladder/elementFields";
import { createUserProgram } from "../../project/projectPrograms";
import type { Address, PlcProgramUnit, PlcSymbol } from "../../types";
import { ensureOr } from "./helpers";
import { Services } from "./services.svelte";

export class Programs extends Services {
  // ── PLC programs (Main + real user programs) ──────────────────────────────

  selectProgram(id: string) {
    const unit = this.programs.find((p) => p.id === id);
    if (!unit) return;
    this.activeProgramId = id;
    this.view = "ladder";
    this.rungFocusRequest = null;
    const rungs = unit.program.rungs;
    const keep = this.selectedRungId && rungs.some((r) => r.id === this.selectedRungId);
    if (!keep) this.selectedRungId = rungs[0]?.id ?? null;
    this.selectedBranch = null;
    this.selectedParallel = null;
  }

  protected uniqueProgramName(base: string, excludeId?: string): string {
    const names = new Set(
      this.programs.filter((p) => p.id !== excludeId).map((p) => p.name.toLowerCase()),
    );
    let name = base;
    let n = 2;
    while (names.has(name.toLowerCase())) {
      name = `${base}_${n}`;
      n += 1;
    }
    return name;
  }

  addProgram(name?: string): string {
    const clean = this.uniqueProgramName((name ?? `Program_${this.programs.length}`).trim() || "Program");
    const unit = createUserProgram(clean);
    this.programs = [...this.programs, unit];
    const main = this.mainProgram;
    main.calls = [...main.calls, unit.id];
    this.selectProgram(unit.id);
    this.message = t("Program added: {0}", clean);
    return unit.id;
  }

  removeProgram(id: string): boolean {
    const unit = this.programs.find((p) => p.id === id);
    if (!unit || unit.kind === "main" || id === this.mainProgramId) {
      this.problem = t("Main is the mandatory entry point and cannot be removed");
      return false;
    }
    if (this.programs.filter((p) => p.kind === "program").length <= 1) {
      this.problem = t("A project needs at least one user program");
      return false;
    }
    this.programs = this.programs
      .filter((p) => p.id !== id)
      .map((p) => ({ ...p, calls: p.calls.filter((c) => c !== id) }));
    if (this.activeProgramId === id) {
      const next = this.programs.find((p) => p.kind === "program") ?? this.mainProgram;
      this.activeProgramId = next.id;
      this.selectedRungId = next.program.rungs[0]?.id ?? null;
      this.selectedBranch = null;
      this.selectedParallel = null;
    }
    this.message = t("Program removed: {0}", unit.name);
    return true;
  }

  renameProgram(id: string, name: string): boolean {
    const unit = this.programs.find((p) => p.id === id);
    const clean = name.trim().slice(0, 60);
    if (!unit) return false;
    if (unit.kind === "main") return false;
    if (!clean) return false;
    const other = this.programs.find(
      (p) => p.id !== id && p.name.toLowerCase() === clean.toLowerCase(),
    );
    if (other) {
      this.problem = t("Program name already used: {0}", clean);
      return false;
    }
    unit.name = clean;
    unit.program.name = clean;
    this.message = t("Renamed program to {0}", clean);
    return true;
  }

  setProgramCalls(id: string, calls: string[]) {
    const unit = this.programs.find((p) => p.id === id);
    if (!unit) return;
    unit.calls = [...calls];
  }

  addProgramCall(id: string, targetId: string) {
    const unit = this.programs.find((p) => p.id === id);
    if (!unit) return;
    unit.calls = [...unit.calls, targetId];
  }

  removeProgramCall(id: string, targetId: string) {
    const unit = this.programs.find((p) => p.id === id);
    if (!unit) return;
    unit.calls = unit.calls.filter((c) => c !== targetId);
  }

  moveProgramCall(id: string, targetId: string, dir: -1 | 1) {
    const unit = this.programs.find((p) => p.id === id);
    if (!unit) return;
    const index = unit.calls.indexOf(targetId);
    const to = index + dir;
    if (index < 0 || to < 0 || to >= unit.calls.length) return;
    const calls = [...unit.calls];
    [calls[index], calls[to]] = [calls[to]!, calls[index]!];
    unit.calls = calls;
  }

  /** Update a program's name/description/version metadata without touching rungs. */
  updateProgramMeta(id: string, patch: Partial<Pick<PlcProgramUnit, "name" | "description">> & { version?: string }) {
    const unit = this.programs.find((p) => p.id === id);
    if (!unit) return;
    if (patch.name != null && unit.kind !== "main") this.renameProgram(id, patch.name);
    if (patch.description != null) {
      unit.description = patch.description;
      unit.program.description = patch.description;
    }
    if (patch.version != null && patch.version.trim()) unit.program.version = patch.version.trim();
  }

  /** Per-element override label from program metadata (max 10). */
  labelFor(id: string): string {
    return this.program.metadata?.[`lbl:${id}`] ?? "";
  }

  /**
   * Label shown above a ladder element (max 10 chars):
   * 1) manual override in program metadata (`lbl:<id>`)
   * 2) PLC tag `name` for the element's primary address
   */
  labelForElement(el: {
    id: string;
    type: string;
    address?: Address;
    done_address?: Address | null;
    source?: Address;
    dest?: Address;
    a?: Address;
  }, symbols: PlcSymbol[] = this.symbols): string {
    // Labels of the program in the editor are not for elements of another one.
    const override = symbols === this.symbols ? this.labelFor(el.id).trim() : "";
    if (override) return override.slice(0, tagNameLength());
    const addr = this.resolveLabelAddress(el);
    if (!addr) return "";
    const sym = symbols.find((s) => s.area === addr.area && s.index === addr.index);
    return (sym?.name ?? "").trim().slice(0, tagNameLength());
  }

  protected resolveLabelAddress(el: {
    type: string;
    address?: Address;
    done_address?: Address | null;
    source?: Address;
    dest?: Address;
    a?: Address;
  }): Address | null {
    if (el.address) return el.address;
    if ((el.type === "move" || el.type === "convert") && el.dest) return el.dest;
    if ((el.type === "math" || el.type === "compare") && el.a) return el.a;
    if (el.done_address) return el.done_address;
    if (el.dest) return el.dest;
    return null;
  }

  setElementLabel(id: string, label: string) {
    const trimmed = label.trim().slice(0, tagNameLength());
    const metadata = { ...(this.program.metadata ?? {}) };
    if (trimmed) metadata[`lbl:${id}`] = trimmed;
    else delete metadata[`lbl:${id}`];
    this.program = { ...this.program, metadata };
  }

  updateRungComment(rungId: string, comment: string) {
    this.program = {
      ...this.program,
      rungs: this.program.rungs.map((r) =>
        r.id === rungId ? { ...ensureOr(r), comment } : r
      ),
    };
  }

  // ── Insertion target + toolbar-driven editing ──────────────────────────────

  /** Select a network as the insertion target (main series). */
  selectRung(rungId: string) {
    this.selectedRungId = rungId;
    this.selectedBranch = null;
    this.selectedParallel = null;
  }

  /**
   * Open the program that contains a network, select it and ask the ladder
   * editor to scroll it into view (optionally highlighting one element).
   */
  jumpToRung(programId: string, rungId: string, elementId: string | null = null): boolean {
    const unit = this.programs.find((p) => p.id === programId);
    if (!unit || !unit.program.rungs.some((r) => r.id === rungId)) return false;
    this.activeProgramId = unit.id;
    this.view = "ladder";
    this.selectedRungId = rungId;
    this.selectedBranch = null;
    this.selectedParallel = null;
    this.rungFocusSeq += 1;
    this.rungFocusRequest = { rungId, elementId, seq: this.rungFocusSeq };
    return true;
  }

  /** Select a specific parallel OR branch of a network as the insertion target. */
  selectBranch(rungId: string, branchIdx: number) {
    this.selectedRungId = rungId;
    this.selectedBranch = branchIdx;
    this.selectedParallel = null;
  }

  /** Select a branch of an inline parallel group as the insertion target. */
  selectParallelBranch(rungId: string, groupId: string, branch: number) {
    this.selectedRungId = rungId;
    this.selectedBranch = null;
    this.selectedParallel = { groupId, branch };
  }

  get selectedRungIndex(): number {
    return this.program.rungs.findIndex((r) => r.id === this.selectedRungId);
  }

  /** Human-readable description of where the toolbar will insert. */
  get insertTargetLabel(): string {
    const i = this.selectedRungIndex;
    if (i < 0) return t("new network");
    if (this.selectedParallel)
      return t("Network {0} · ∥{1} (AND)", i, this.selectedParallel.branch);
    return this.selectedBranch != null
      ? t("Network {0} · OR{1} (AND)", i, this.selectedBranch)
      : t("Network {0} · series", i);
  }
}
