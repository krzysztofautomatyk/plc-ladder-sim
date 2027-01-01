/**
 * Project-level actions for the File menu and the Save button.
 * Drafts of the tags, Modbus map and allocation views are committed first so
 * that "Save" saves everything visible in the project.
 */
import { t } from "../../shared/i18n/index.svelte";
import { plc } from "../../shared/stores/plc.svelte";
import { projectFiles } from "./projectFiles.svelte";
import { dialogs } from "../../shared/stores/dialogs.svelte";
import { symbolDraft } from "../symbols/symbolDraft.svelte";
import { modbusDraft, normalizeEntry } from "../modbus/modbusDraft.svelte";
import { allocationDraft } from "../memory/allocationDraft.svelte";
import { unsaved } from "../../shared/stores/unsaved.svelte";

/** `blocks`: also what is written in S7 blocks. It goes into a running CPU, so only the user decides that. */
async function commitDrafts(blocks = true): Promise<boolean> {
  if (blocks && !(await unsaved.save("blocks"))) return false;
  if (symbolDraft.isDirty()) {
    const error = await symbolDraft.save();
    if (error) {
      plc.problem = t("Project not saved — PLC tags: {0}", error);
      return false;
    }
  }
  if (modbusDraft.isMapDirty(plc.modbusMap)) {
    const error = await plc.saveModbusMap({
      entries: modbusDraft.entries.map((e) => normalizeEntry(e)),
      identity_fallback: modbusDraft.identity,
      write_protect_mode: "strict",
    });
    if (error) {
      plc.problem = t("Project not saved — Modbus map: {0}", error);
      return false;
    }
    modbusDraft.loadMap(plc.modbusMap);
  }
  if (allocationDraft.isDirty()) {
    const values = allocationDraft.values;
    const invalid = Object.values(values).some(
      (v) => v === null || !Number.isFinite(v) || v < 0,
    );
    if (invalid) {
      plc.problem = t("Project not saved — memory allocation has an empty or invalid field");
      return false;
    }
    const error = await allocationDraft.save();
    if (error) {
      plc.problem = t("Project not saved — memory allocation: {0}", error);
      return false;
    }
  }
  return true;
}

/** `ask`: whether a project without a file of its own asks for a place. */
async function saveEverywhere(ask: "if_new" | "never"): Promise<boolean> {
  if (!(await commitDrafts())) return false;
  // The copy in the application first: it is there whatever happens to the file.
  if ((await plc.saveProject()) !== null) return false;
  if (projectFiles.here) await projectFiles.write(ask);
  return true;
}

export const saveProjectNow = () => saveEverywhere("if_new");

/** For a step that only needs the project saved, not a file: a window of the system would hold that step up. */
export const saveProjectQuietly = () => saveEverywhere("never");

/** Auto Save: save the project/workspace if needed and persist the catalog. */
export async function autoSaveNow(): Promise<boolean> {
  if (!plc.autoSaveEnabled) return false;
  const draftsDirty =
    symbolDraft.isDirty() || modbusDraft.isMapDirty(plc.modbusMap) || allocationDraft.isDirty();
  if (draftsDirty) {
    if (!(await commitDrafts(false))) return false;
    if (typeof plc.persistWorkspace === "function") await plc.persistWorkspace();
  }
  const saved = await plc.autoSaveProject();
  if (saved && projectFiles.here) await projectFiles.write("never");
  if (!saved && draftsDirty) await plc.persistWorkspace();
  return saved || draftsDirty;
}

export async function saveProjectAsNow(): Promise<boolean> {
  if (!(await commitDrafts())) return false;
  if (projectFiles.here) {
    if ((await plc.saveProject()) !== null) return false;
    return (await projectFiles.write("always")) !== null;
  }
  await plc.saveProjectAs();
  return true;
}

/** Everything that is typed goes into the copy as well. */
export async function exportProjectCopy(): Promise<string | null> {
  return (await commitDrafts()) ? projectFiles.exportCopy() : null;
}

/** Deleting a project cannot be undone, so it asks first. */
export async function askDeleteProject(id: string): Promise<void> {
  const project = plc.projects.find((p) => p.id === id);
  if (!project) return;
  const agreed = await dialogs.confirm({
    title: t("Usunąć projekt „{0}”?", project.name),
    text: t("Znikną wszystkie jego programy, tagi i tabele. Tego nie można cofnąć."),
    confirmLabel: t("Usuń projekt"),
    danger: true,
  });
  if (agreed) await plc.deleteProject(id);
}
