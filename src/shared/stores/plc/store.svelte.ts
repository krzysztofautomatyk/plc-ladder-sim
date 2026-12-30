/** Reactive PLC application store (Svelte 5 runes): the top layer, start and end. */
import { t } from "../../i18n/index.svelte";
import { api } from "../../ipc/api";
import { listenFault, listenMemory, listenScanTick, onListenFailure } from "../../ipc/events";
import type { MemorySnapshot, ScanTickEvent } from "../../types";
import { IDLE_REFRESH_MS, faultText } from "./helpers";
import { Workspace } from "./workspace.svelte";

export class PlcStore extends Workspace {
  async init() {
    this.gone = false;
    const st = await api.getStatus();
    if (st.ok && st.data) {
      this.status = st.data;
      this.cycleMs = st.data.cycle_ms;
    }

    // Bring back the whole workspace (all projects, favorites, last project)
    // or the legacy single saved project; on a fresh install load the
    // dual-pump wet-well so the canvas is never left on the tiny demo.
    const restored = (await this.tryRestoreWorkspace()) || (await this.tryRestoreSavedProject());
    if (!restored && this.projects.length) {
      // The projects are there, only the last one did not open: the user chooses.
      this.activeProjectId = null;
    } else if (!restored) {
      const problem = this.restoreProblem;
      await this.installWaterTank();
      await this.seedWorkspaceCatalog();
      if (problem) this.problem = problem;
      else this.greet();
    } else if (this.projects.length === 0) {
      this.ensureCatalogHasCurrent();
    }

    const mem = await api.getMemory(true);
    if (mem.ok && mem.data) this.memory = mem.data;

    await this.refreshSymbols();
    await this.refreshModbus();
    await this.refreshMemoryConfig();
    await this.refreshForces();

    onListenFailure((event, error) => {
      this.problem = t("Okno nie odbiera zdarzeń symulatora ({0}): {1}. Wartości na ekranie mogą być stare.", event, error);
    });
    this.keep(
      await listenScanTick((payload) => {
        const tick = payload as ScanTickEvent;
        this.applyScanEvent(tick);
        // The end of a run releases the forces of Q.
        if (tick.run_state !== "run" && this.forces.length) void this.refreshForces();
      }),
    );
    this.keep(
      await listenMemory((payload) => {
        const image = payload as MemorySnapshot;
        if (!this.isLateRunEvent(image)) this.memory = image;
      }),
    );
    this.keep(
      await listenFault((payload) => {
        const t = payload as ScanTickEvent;
        this.applyScanEvent(t);
        this.problem = faultText(t.fault_code, t.fault_message);
      }),
    );

    // No scan events arrive outside RUN, but a Modbus client can still write.
    const refresh = setInterval(() => void this.refreshIdleMemory(), IDLE_REFRESH_MS);
    this.keep(() => clearInterval(refresh));
  }

  /** `init()` waits several times, and the window can close meanwhile. */
  private keep(stop: () => void) {
    if (this.gone) stop();
    else this.unsubs.push(stop);
  }

  destroy() {
    this.gone = true;
    for (const u of this.unsubs) u();
    this.unsubs = [];
  }
}
