/**
 * Reactive PLC application store (Svelte 5 runes).
 *
 * One object for the whole window. Its class is built in layers, one file each
 * in `plc/`: a layer uses only the layers below it (see `plc/README.md`).
 */
import { t } from "../i18n/index.svelte";
import { unsaved } from "./unsaved.svelte";
import { PlcStore } from "./plc/store.svelte";

export { SCENE } from "./plc/helpers";

export const plc = new PlcStore();

unsaved.register("program", {
  get label() { return t("Program (niewyeksportowany)"); },
  isDirty: () => plc.programDirty,
});

unsaved.register("watchTables", {
  get label() { return t("Watch / Force tables (not saved)"); },
  isDirty: () => plc.watchDirty,
});
