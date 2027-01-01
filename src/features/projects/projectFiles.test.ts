import { beforeEach, describe, expect, it, vi } from "vitest";
import type { RecentFile } from "../../shared/types";

const backend = vi.hoisted(() => ({
  recentFiles: vi.fn(),
  forgetRecentFile: vi.fn(),
  openProjectFile: vi.fn(),
  writeProjectFile: vi.fn(),
  saveProject: vi.fn(),
}));
vi.mock("@tauri-apps/api/core", async (original) => ({ ...(await original<object>()), isTauri: () => true }));
vi.mock("../../shared/ipc/api", async (original) => {
  const real = await original<typeof import("../../shared/ipc/api")>();
  return { ...real, api: { ...real.api, ...backend, saveWorkspace: vi.fn(async () => ({ ok: true, data: "x" })) } };
});

import { dialogs } from "../../shared/stores/dialogs.svelte";
import { plc } from "../../shared/stores/plc.svelte";
import { savedFile } from "../../shared/stores/savedFile.svelte";
import { autoSaveNow, exportProjectCopy, saveProjectAsNow, saveProjectNow, saveProjectQuietly } from "./projectActions";
import { projectFiles } from "./projectFiles.svelte";

const recent = (id: string, path: string): RecentFile => ({ id, path, name: "Moj", kind: "project", at: "", found: true });

beforeEach(async () => {
  for (const f of Object.values(backend)) f.mockReset();
  backend.recentFiles.mockResolvedValue({ ok: true, data: [] });
  backend.saveProject.mockResolvedValue({ ok: true, data: "app" });
  backend.writeProjectFile.mockResolvedValue({ ok: true, data: "C:\\P\\Moj.plcproj" });
  savedFile.hide();
  await plc.newProject("Moj", "siemens");
});

describe("saving", () => {
  it("asks for a place only the first time, and says where the file is", async () => {
    expect(await saveProjectNow()).toBe(true);
    const [json, ask] = backend.writeProjectFile.mock.calls[0]!;
    expect(ask).toBe("if_new");
    expect(JSON.parse(json).name).toBe(plc.projectName);
    expect(plc.message).toContain("C:\\P\\Moj.plcproj");
    expect(savedFile.title).toBe("Projekt zapisany");
    expect(await saveProjectAsNow()).toBe(true);
    expect(backend.writeProjectFile.mock.calls[1]![1]).toBe("always");
  });

  it("asks for no place when another step only needs the project saved", async () => {
    expect(await saveProjectQuietly()).toBe(true);
    expect(backend.saveProject).toHaveBeenCalled();
    expect(backend.writeProjectFile.mock.calls[0]![1]).toBe("never");
  });

  it("keeps the project in the application when the user gives up or the disk refuses", async () => {
    backend.writeProjectFile.mockResolvedValueOnce({ ok: true, data: null });
    expect(await saveProjectNow()).toBe(true);
    expect(backend.saveProject).toHaveBeenCalled();
    expect(plc.message).toContain("tylko w aplikacji");
    backend.writeProjectFile.mockResolvedValueOnce({ ok: false, error: "brak miejsca" });
    await saveProjectNow();
    expect(savedFile.error).toContain("brak miejsca");
  });
});

describe("opening", () => {
  it("takes the project of the file and not a copy of it", async () => {
    const doc = { ...plc.buildProjectFile(), savedAt: "2099-01-01T00:00:00.000Z" };
    const count = plc.projects.length;
    backend.recentFiles.mockResolvedValue({ ok: true, data: [recent(doc.id!, "C:\\P\\Moj.plcproj")] });
    backend.openProjectFile.mockResolvedValue({ ok: true, data: { path: "C:\\P\\Moj.plcproj", json: JSON.stringify(doc) } });
    expect(await projectFiles.open("C:\\P\\Moj.plcproj")).toBe(true);
    expect(plc.projects).toHaveLength(count);
    expect(plc.projectName).toBe(doc.name);
    expect(projectFiles.pathOf(doc.id!)).toBe("C:\\P\\Moj.plcproj");
  });

  it("asks before an older file replaces what the application has", async () => {
    const doc = { ...plc.buildProjectFile(), savedAt: "2000-01-01T00:00:00.000Z" };
    backend.openProjectFile.mockResolvedValue({ ok: true, data: { path: "C:\\Moj.plcproj", json: JSON.stringify(doc) } });
    const ask = vi.spyOn(dialogs, "confirm").mockResolvedValue(false);
    expect(await projectFiles.open()).toBe(false);
    expect(ask).toHaveBeenCalledOnce();
    ask.mockRestore();
  });

  it("does nothing when the user closes the window, and tells a failure", async () => {
    backend.openProjectFile.mockResolvedValueOnce({ ok: true, data: null });
    expect(await projectFiles.open()).toBe(false);
    backend.openProjectFile.mockResolvedValueOnce({ ok: false, error: "gone" });
    await projectFiles.open("C:\\x.plcproj");
    expect(plc.message).toContain("gone");
  });
});

describe("copies", () => {
  it("an exported copy does not become the file of the project", async () => {
    expect(await exportProjectCopy()).toBe("C:\\P\\Moj.plcproj");
    expect(backend.writeProjectFile.mock.calls[0]![1]).toBe("copy");
    expect(savedFile.title).toBe("Kopia projektu zapisana");
    expect(plc.savedProjectPath).toBe("");
  });

  it("an imported project stands beside the one that it is a copy of", async () => {
    const id = plc.activeProjectId;
    backend.openProjectFile.mockResolvedValue({ ok: true, data: { path: "C:\\x.plcproj", json: JSON.stringify(plc.buildProjectFile()) } });
    expect(await projectFiles.importCopy()).toBe(true);
    expect(backend.openProjectFile).toHaveBeenCalledWith(null, true);
    expect(plc.activeProjectId).not.toBe(id);
    expect(plc.projects.some((p) => p.id === id)).toBe(true);
  });
});

describe("a file that another computer has changed", () => {
  const changed = { ok: false, error: "FILE_CHANGED: C:\\P\\Moj.plcproj" };

  it("is overwritten only after a question", async () => {
    const ask = vi.spyOn(dialogs, "confirm").mockResolvedValueOnce(false).mockResolvedValueOnce(true);
    backend.writeProjectFile.mockResolvedValueOnce(changed);
    await saveProjectNow();
    expect(backend.writeProjectFile).toHaveBeenCalledTimes(1);
    backend.writeProjectFile.mockResolvedValueOnce(changed);
    await saveProjectNow();
    expect(backend.writeProjectFile.mock.calls.map(([, how]) => how)).toEqual(["if_new", "if_new", "over"]);
    ask.mockRestore();
  });

  it("is left alone by autosave, which says so once and asks nothing", async () => {
    const ask = vi.spyOn(dialogs, "confirm");
    vi.spyOn(plc, "autoSaveProject").mockResolvedValue(true);
    vi.spyOn(plc, "autoSaveEnabled", "get").mockReturnValue(true);
    backend.writeProjectFile.mockResolvedValue(changed);
    await autoSaveNow();
    expect(plc.message).toContain("autozapis go nie nadpisuje");
    plc.message = "";
    await autoSaveNow();
    expect([plc.message, ask.mock.calls.length, backend.writeProjectFile.mock.calls.every(([, how]) => how === "never")]).toEqual(["", 0, true]);
    vi.restoreAllMocks();
  });
});
