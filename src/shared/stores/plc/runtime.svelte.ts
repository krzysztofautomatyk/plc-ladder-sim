/** The running simulation: start, stop, scans, faults and loading a program. */
import { t } from "../../i18n/index.svelte";
import { api } from "../../ipc/api";
import type { Fault } from "../../ipc/faults";
import {
  defaultActiveProgramId,
  flattenProjectPrograms,
  migrateLegacyProgram,
  programsContent,
} from "../../project/projectPrograms";
import type { LadderProgram, PlcProgramUnit, ProgramInfo, ScanTickEvent } from "../../types";
import {
  faultText,
  errorDetail,
  syncSet,
  normalizeProgram,
  programContent,
  programsLogic,
} from "./helpers";
import type { EngineState } from "./helpers";
import { ProgramGraph } from "./graph.svelte";

export class Runtime extends ProgramGraph {
  protected inRun(): boolean {
    return this.status?.run_state === "run";
  }

  /** `running` follows `run_state`: a stopped or faulted engine never reads as running. */
  protected applyEngineState(s: EngineState) {
    if (!this.status) return;
    this.status = {
      ...this.status,
      running: s.run_state === "run",
      run_state: s.run_state,
      scan_count: s.scan_count,
      last_scan_us: s.last_scan_us,
      cycle_ms: s.cycle_ms,
      fault_code: s.fault_code,
      fault_message: s.fault_message,
    };
  }

  /**
   * A `run` event can arrive after the STOP or FAULT that ended its run. The
   * engine raises `scan_count` after every good scan and RUN does not clear it,
   * so only a larger count belongs to a new run, whoever started it.
   */
  protected isLateRunEvent(s: EngineState): boolean {
    const shown = this.status;
    return (
      !!shown &&
      shown.run_state !== "run" &&
      s.run_state === "run" &&
      s.scan_count <= shown.scan_count
    );
  }

  protected applyScanEvent(t: ScanTickEvent) {
    if (t.run_state === "fault") this.faultSeen = t;
    if (this.isLateRunEvent(t)) return;
    syncSet(this.activeElements, t.active_elements ?? []);
    syncSet(this.activeRungs, t.active_rungs ?? []);
    this.applyEngineState(t);
  }

  /**
   * Silent: it never writes `message`. A reply is used only if nothing replaced
   * the image or the status since the request, because that data is newer.
   */
  protected async refreshIdleMemory() {
    if (this.inRun() || this.refreshInFlight) return;
    const { memory, status } = this;
    this.refreshInFlight = true;
    try {
      const res = await api.getMemory(true);
      if (!res.ok || !res.data || this.inRun()) return;
      if (this.memory !== memory || this.status !== status) return;
      this.memory = res.data;
      // A `run` image here is a new run: the request left after STOP or FAULT.
      this.applyEngineState(res.data);
    } finally {
      this.refreshInFlight = false;
    }
  }

  /** A refused load leaves the engine on its program, which in RUN keeps scanning. */
  protected loadErrorText(error: string | null | undefined): string {
    if (this.inRun()) {
      return error
        ? t("{0}. Not loaded, previous program still running: fix it and apply again.", error)
        : t("Program not loaded, previous program still running. Apply again or restart the app.");
    }
    return error
      ? t("{0}. Not loaded: fix the program and press RUN.", error)
      : t("Program not loaded. Press RUN again or restart the app.");
  }

  /** Every load goes through here, or the footer keeps the previous program's hash. */
  protected applyProgramInfo(info: ProgramInfo | null | undefined) {
    this.compileError = null;
    this.loadedLogic = null;
    this.loadedUnits = null;
    if (!info || !this.status) return;
    this.status = { ...this.status, program_hash: info.hash, program_version: info.version };
  }

  /** The compiler names networks by their position in the program it was given. */
  protected markCompileError(
    sent: LadderProgram,
    fault: Fault | undefined,
    text: string,
    rungSource?: Array<{ programId: string; rungId: string }>,
  ) {
    const { network, firstNetwork, rung } = fault?.params ?? {};
    const rungIds = [network, firstNetwork, rung === undefined ? undefined : String(sent.rungs.findIndex((r) => r.id === rung))]
      .map((at) => (at === undefined ? undefined : (rungSource?.[Number(at)]?.rungId ?? sent.rungs[Number(at)]?.id)))
      .filter((id): id is string => !!id);
    this.compileError = { text, rungIds };
  }

  /** An edit is unsaved until it is exported: RUN and "load" do not keep the program. */
  readonly programDirty = $derived(programsContent(this.programs) !== this.savedContent);

  /** The editor has logic that the PLC did not get. */
  readonly logicBehind = $derived(
    this.loadedLogic !== null && programsLogic(this.programs) !== this.loadedLogic,
  );

  readonly canDiscardOnline = $derived(this.loadedUnits !== null);

  /** The editor goes back to the program that the PLC runs. It is one step for Undo. */
  discardOnline() {
    if (!this.loadedUnits) return;
    const { units, mainId } = structuredClone(this.loadedUnits);
    this.programs = units;
    this.mainProgramId = mainId;
    if (!units.some((u) => u.id === this.activeProgramId)) this.activeProgramId = defaultActiveProgramId(units);
    if (!this.program.rungs.some((r) => r.id === this.selectedRungId)) this.selectedRungId = null;
    this.selectedBranch = null;
    this.selectedParallel = null;
    this.compileError = null;
    this.message = t("Program jest znowu taki jak w sterowniku.");
  }

  /** A single program that arrived from outside the editor: Main → that program. */
  protected showLoadedProgram(program: LadderProgram) {
    const source = normalizeProgram(program);
    const migrated = migrateLegacyProgram(source, source.name);
    // A network of the previous program would take the next instruction unseen.
    if (!source.rungs.some((r) => r.id === this.selectedRungId)) {
      this.selectedRungId = null;
    }
    // The network may have kept its id and lost the branch.
    this.selectedBranch = null;
    this.selectedParallel = null;
    this.programs = migrated.programs;
    this.mainProgramId = migrated.mainProgramId;
    this.activeProgramId = defaultActiveProgramId(this.programs);
    this.projectName = source.name;
    this.savedContent = programsContent(this.programs);
    this.acceptedContent = programContent(this.program);
    this.historyEpoch += 1;
  }

  async pushProgram() {
    this.busy = true;
    // Snapshot before awaiting: an edit made meanwhile is not part of the load.
    const units = $state.snapshot(this.programs) as PlcProgramUnit[];
    const mainId = this.mainProgramId;
    const activeContent = programContent(this.program);
    const flattened = flattenProjectPrograms(units, this.projectName, mainId, this.controller === "siemens");
    if (!flattened.program) {
      this.busy = false;
      const error = flattened.errors.join("; ") || t("invalid program graph");
      const text = this.loadErrorText(error);
      this.compileError = { text, rungIds: [] };
      this.problem = text;
      return { ok: false, error };
    }
    const sent = normalizeProgram(flattened.program);
    const res = await api.updateProgram(sent);
    this.busy = false;
    if (res.ok) {
      this.acceptedContent = this.isMultiProgram ? null : activeContent;
    }
    if (res.ok && res.data) {
      this.message = t("Program loaded · {0} instr · {1}…", res.data.instruction_count, res.data.hash.slice(0, 12));
      this.applyProgramInfo(res.data);
      this.loadedLogic = programsLogic(units);
      this.loadedUnits = structuredClone({ units, mainId });
    } else if (!res.ok) {
      this.problem = this.loadErrorText(res.error);
      this.markCompileError(sent, res.fault, this.message, flattened.rungSource);
    }
    return res;
  }

  /** The editor must never show a program that the backend refused. */
  protected async replaceProgram(candidate: LadderProgram) {
    const next = normalizeProgram(candidate);
    this.busy = true;
    const res = await api.updateProgram(next);
    this.busy = false;
    if (res.ok) {
      this.showLoadedProgram(next);
      this.applyProgramInfo(res.data);
    }
    return res;
  }

  async start() {
    this.starting = true;
    try {
      await this.loadAndRun();
    } finally {
      this.starting = false;
    }
  }

  private async loadAndRun() {
    const pushed = await this.pushProgram();
    // The engine still holds the previous program, which the editor no longer shows.
    if (!pushed.ok) return;

    this.faultSeen = null;
    const res = await api.start();
    if (!res.ok || !res.data) {
      this.problem = t("Simulation not started. Press RUN again or restart the app.{0}", errorDetail(res.error));
      return;
    }
    this.status = res.data;
    // The first scan can fault before the reply arrives, and the reply may still say `run`.
    const fault: EngineState | null =
      this.faultSeen ?? (res.data.run_state === "fault" ? res.data : null);
    if (fault) {
      this.applyEngineState(fault);
      this.problem = faultText(fault.fault_code, fault.fault_message);
    } else {
      this.message = t("Simulation RUN");
    }
  }

  async stop() {
    const res = await api.stop();
    if (res.ok && res.data) {
      this.status = res.data;
      this.applyEngineState(res.data);
      this.activeElements.clear();
      this.activeRungs.clear();
      if (res.data.run_state === "fault") this.problem = faultText(res.data.fault_code, res.data.fault_message);
      else this.message = t("Simulation STOP");
    } else {
      this.problem = t("Simulation not stopped. Press STOP again or close the app.{0}", errorDetail(res.error));
    }
  }

  async setCycle(ms: number) {
    const previous = this.cycleMs;
    this.cycleMs = ms;
    const res = await api.setCycleMs(ms);
    if (!res.ok) {
      this.cycleMs = previous;
      this.problem = t("Cycle time not changed, still {0} ms.{1}", previous, errorDetail(res.error));
    } else if (res.data != null) this.cycleMs = res.data;
  }

  async refreshProgramFromBackend() {
    const prog = await api.getProgram();
    if (prog.ok && prog.data) this.showLoadedProgram(normalizeProgram(prog.data));
  }

  async resetMemory() {
    const res = await api.resetMemory();
    if (res.ok && res.data) {
      this.memory = res.data;
      this.forces = [];
      // Reset also clears the fault and the scan counter that `isLateRunEvent` reads.
      this.applyEngineState(res.data);
      this.message = t("Process image reset");
    } else {
      this.problem = res.error ?? t("reset failed");
    }
  }

  isActive(id: string) {
    return this.activeElements.has(id);
  }

  isRungActive(id: string) {
    return this.activeRungs.has(id);
  }
}
