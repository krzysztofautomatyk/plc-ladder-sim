/**
 * Project-level actions for the File menu and the Save button.
 * Drafts of the tags, Modbus map and allocation views are committed first so
 * that "Save" saves everything visible in the project.
 */
import { plc } from "../shared/stores/plc.svelte";
import { projectFiles } from "./projectFiles.svelte";
import { dialogs } from "../shared/stores/dialogs.svelte";
import { symbolDraft } from "../features/symbols/symbolDraft.svelte";
import { modbusDraft, normalizeEntry } from "../features/modbus/modbusDraft.svelte";
import { allocationDraft } from "../features/memory/allocationDraft.svelte";

async function commitDrafts(): Promise<boolean> {
  if (symbolDraft.isDirty()) {
    const error = await symbolDraft.save();
    if (error) {
      plc.message = `Project not saved — PLC tags: ${error}`;
      return false;
    }
  }
  if (modbusDraft.isMapDirty(plc.modbusMap)) {
    const error = await plc.saveModbusMap({
      entries: modbusDraft.entries.map((e) => normalizeEntry(e)),
      identity_fallback: modbusDraft.identity,
      write_protect_mode: modbusDraft.writeMode,
    });
    if (error) {
      plc.message = `Project not saved — Modbus map: ${error}`;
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
      plc.message = "Project not saved — memory allocation has an empty or invalid field";
      return false;
    }
    const error = await allocationDraft.save();
    if (error) {
      plc.message = `Project not saved — memory allocation: ${error}`;
      return false;
    }
  }
  return true;
}

export async function saveProjectNow(): Promise<boolean> {
  if (!(await commitDrafts())) return false;
  // The copy in the application first: it is there whatever happens to the file.
  if ((await plc.saveProject()) !== null) return false;
  if (projectFiles.here) await projectFiles.write("if_new");
  return true;
}

/** Auto Save: save the project/workspace if needed and persist the catalog. */
export async function autoSaveNow(): Promise<boolean> {
  if (!plc.autoSaveEnabled) return false;
  const draftsDirty =
    symbolDraft.isDirty() || modbusDraft.isMapDirty(plc.modbusMap) || allocationDraft.isDirty();
  if (draftsDirty) {
    if (!(await commitDrafts())) return false;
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

/** Deleting a project cannot be undone, so it asks first. */
export async function askDeleteProject(id: string): Promise<void> {
  const project = plc.projects.find((p) => p.id === id);
  if (!project) return;
  const agreed = await dialogs.confirm({
    title: `Usunąć projekt „${project.name}”?`,
    text: "Znikną wszystkie jego programy, tagi i tabele. Tego nie można cofnąć.",
    confirmLabel: "Usuń projekt",
    danger: true,
  });
  if (agreed) await plc.deleteProject(id);
}
