/** The TIA Portal view: nothing is replaced without consent, and errors say what to do. */
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { TiaDifferences, TiaPreview, TiaRequest, TiaResult, TiaRow } from "../../shared/types";

const api = {
  tiaStatus: vi.fn(),
  tiaInspect: vi.fn(),
  tiaPreview: vi.fn(),
  tiaExport: vi.fn(),
  tiaImport: vi.fn(),
  tiaRequests: vi.fn(),
  tiaDecide: vi.fn(),
  tiaSetProject: vi.fn(),
  tiaAccess: vi.fn(),
  tiaAddAccess: vi.fn(),
  leaveWindows: vi.fn(),
  tiaCompare: vi.fn(),
  tiaMerge: vi.fn(),
  tiaSideBySide: vi.fn(),
  tiaDefaultFolder: vi.fn(async () => ({ ok: true, data: "C:\\TIA" })),
};
// The events of the backend come from the same stand-in.
vi.mock("../../shared/ipc/events", async () => ({
  onListenFailure: () => {},
  ...(await import("../../shared/ipc/api")),
}));
vi.mock("../../shared/ipc/api", () => ({
  api,
  listenTiaStage: vi.fn(async () => () => {}),
  listenScanTick: vi.fn(),
  listenMemory: vi.fn(),
  listenFault: vi.fn(),
}));

const session = { processId: 7, version: 19, project: "C:\\P\\Linia.ap19", withWindow: true };
const cpu = (name: string) => ({ name, type: "CPU 1511-1 PN", order: "", online: "offline" });
const project = { name: "P", programs: [], tags: [], seeds: [] };
const preview = (over: Partial<TiaPreview> = {}): TiaPreview => ({
  hash: "h1",
  tia: "t1",
  project: "Linia",
  steps: [{ name: "Main", kind: "OB", action: "replace", detail: "" }],
  findings: [],
  ready: true,
  ...over,
});
const result: TiaResult = {
  objects: [{ name: "Main", action: "replaced" }],
  errors: 0,
  warnings: 0,
  messages: [],
  saved: false,
  project: "Linia",
  cpu: "PLC_1",
  verified: { equal: 3, different: [] },
};

async function view() {
  const { render } = await import("svelte/server");
  const { tia } = await import("./tia.svelte");
  const { plc } = await import("../../shared/stores/plc.svelte");
  const { default: TiaView } = await import("./TiaView.svelte");
  plc.controller = "siemens";
  const draw = () => render(TiaView).body.replace(/<!--.*?-->/g, "");
  const button = (text: string) =>
    [...draw().matchAll(/<button[^>]*>[\s\S]*?<\/button>/g)].map((m) => m[0]).find((b) => b.includes(text));
  return { tia, plc, draw, button };
}

/** Connected to the only CPU of a project. */
async function connected(names = ["PLC_1"], mode: "send" | "fetch" | "sync" = "send") {
  const v = await view();
  v.tia.open(mode);
  api.tiaStatus.mockResolvedValue({ ok: true, data: { installed: [{ version: 19 }], sessions: [session], problem: null } });
  api.tiaInspect.mockResolvedValue({ ok: true, data: { project: "Linia", path: "", modified: false, cpus: names.map(cpu) } });
  await v.tia.refresh();
  await v.tia.connect(session);
  return v;
}

beforeEach(() => {
  vi.resetModules();
  vi.resetAllMocks();
  api.tiaDefaultFolder.mockResolvedValue({ ok: true, data: "C:\\TIA" });
});

describe("the TIA Portal view", () => {
  it("never chooses between several CPUs by itself", async () => {
    const one = await connected();
    expect(one.tia.target).toEqual({ processId: 7, version: 19, cpu: "PLC_1" });
    const { tia, draw } = await connected(["PLC_1", "PLC_2"]);
    expect(tia.target).toBeNull();
    expect(draw()).toContain("wybierz CPU");
    expect(draw()).not.toContain("Pokaż plan zmian");
  });

  it("replaces nothing before the user has agreed", async () => {
    const { tia, draw, button } = await connected();
    api.tiaPreview.mockResolvedValue({ ok: true, data: preview() });
    await tia.plan(project);
    expect(draw()).toContain("Zgadzam się zastąpić");
    expect(button("Przenieś do TIA Portal")).toContain("disabled");
    tia.preview = preview({ steps: [{ name: "Motor", kind: "FC", action: "create", detail: "" }] });
    expect(button("Przenieś do TIA Portal")).not.toContain("disabled");
    tia.preview = preview({ ready: false, findings: [{ level: "error", at: "Main", message: "źle" }] });
    expect(button("Przenieś do TIA Portal")).toBeUndefined();
  });

  it("sends the plan that was shown, once", async () => {
    const { tia, draw } = await connected();
    api.tiaPreview.mockResolvedValue({ ok: true, data: preview() });
    api.tiaExport.mockResolvedValue({ ok: true, data: result });
    await tia.plan(project);
    expect(await tia.send(project, false)).toBe(true);
    expect(api.tiaExport).toHaveBeenCalledWith(project, tia.target, "h1", false, true);
    expect(await tia.send(project, false)).toBe(false);
    expect(draw()).toMatch(/<strong>3<\/strong> sieci zgodnych/);
    expect(draw()).toContain("nie jest jeszcze zapisany");
    expect(tia.logText()).toContain("Zastąpiono: Main");
    expect(tia.logText()).toContain("błędy 0");
  });

  it("offers to compile when TIA Portal holds blocks back, and does it only then", async () => {
    const { tia, draw } = await connected(["PLC_1"], "fetch");
    const found = { project, findings: [], networks: 0, kept: 0, uncompiled: true };
    api.tiaImport.mockResolvedValueOnce({ ok: true, data: found });
    await tia.read();
    expect(api.tiaImport).toHaveBeenLastCalledWith(tia.target, false);
    expect(draw()).toContain("Skompiluj w TIA Portal i pobierz ponownie");
    api.tiaImport.mockResolvedValueOnce({ ok: true, data: { ...found, uncompiled: false } });
    await tia.read(true);
    expect(draw()).not.toContain("Skompiluj w TIA Portal");
  });

  it("replaces a block that cannot be copied only on demand", async () => {
    const { tia, draw } = await connected();
    api.tiaPreview.mockResolvedValue({ ok: true, data: preview() });
    api.tiaExport.mockResolvedValue({ ok: false, error: "BACKUP_FAILED: the old Main" });
    await tia.plan(project);
    await tia.send(project, false);
    expect(draw()).toContain("Zastąp bez kopii");
    await tia.plan(project);
    expect(draw()).not.toContain("Zastąp bez kopii");
    await tia.send(project, false, false);
    expect(api.tiaExport).toHaveBeenLastCalledWith(project, tia.target, "h1", false, false);
  });

  it("says what to do about an error", async () => {
    const { tia, draw } = await connected();
    api.tiaPreview.mockResolvedValue({ ok: false, error: "AUTH_DENIED: Security error" });
    await tia.plan(project);
    expect(draw()).toContain("Sprawdź dostęp");
    expect(tia.busy).toBe("");
  });

  it("shows what an AI client asks for, and only a project for Siemens can answer", async () => {
    const { tia, plc, draw, button } = await connected();
    const request: TiaRequest = {
      id: "T1", client: "claude", at: "", direction: "to_tia", target: { processId: 7, version: 19, cpu: "PLC_1" },
      title: "Nowa pompa", summary: "Dodaje FC Pompa", state: "pending", note: "",
    };
    tia.requests = [request, { ...request, id: "T0", title: "Stara", state: "rejected" }];
    expect(draw()).toContain("claude prosi o transfer: Nowa pompa");
    expect(draw()).not.toContain("Stara");
    plc.controller = "plc_sim";
    expect(button(">Sprawdź<")).toContain("disabled");
  });

  it("asks first what the user wants, and offers a finished example", async () => {
    const { plc, draw, button } = await view();
    for (const way of ["Utwórz projekt w TIA Portal", "Wyślij do TIA Portal", "Pobierz program do edycji", "Synchronizuj"]) {
      expect(button(way), way).not.toContain("disabled");
    }
    plc.controller = "plc_sim";
    expect(button("Synchronizuj")).toContain("disabled");
    expect(button("Pobierz program do edycji")).not.toContain("disabled");
    expect(draw()).toContain("Otwórz przepompownię");
  });

  it("shows TIA Portal next to the application only when it has a window", async () => {
    const { tia } = await connected();
    api.tiaSideBySide.mockResolvedValue({ ok: true, data: null });
    await tia.sideBySide(false);
    expect(api.tiaSideBySide).toHaveBeenCalledWith(tia.target);
    tia.session = { ...session, withWindow: false };
    await tia.sideBySide(false);
    expect(api.tiaSideBySide).toHaveBeenCalledTimes(1);
  });
});

describe("the group of Windows", () => {
  const access = { user: "PC\\Jan", group_exists: true, member: false, active: false };
  const dialog = async () => {
    const { render } = await import("svelte/server");
    const { default: TiaAccessDialog } = await import("./TiaAccessDialog.svelte");
    return render(TiaAccessDialog).body.replace(/<!--.*?-->/g, "");
  };

  it("offers to add the user, and a restart only afterwards", async () => {
    const { tia, draw } = await view();
    api.tiaAccess.mockResolvedValue({ ok: true, data: access });
    await tia.checkAccess();
    expect(await dialog()).toContain("Tak, dodaj mnie");
    expect(await dialog()).not.toContain("Uruchom ponownie teraz");
    expect(draw()).toContain("Napraw dostęp");
    api.tiaAddAccess.mockResolvedValue({ ok: true, data: { ...access, member: true } });
    await tia.addAccess();
    expect(await dialog()).toContain("Uruchom ponownie teraz");
    expect(api.leaveWindows).not.toHaveBeenCalled();
    api.leaveWindows.mockResolvedValue({ ok: true, data: null });
    await tia.leave("restart");
    expect(api.leaveWindows).toHaveBeenCalledWith("restart");
  });

  it("says that all is well, or that Openness is missing", async () => {
    const { tia } = await view();
    tia.access = { ...access, member: true, active: true };
    expect(await dialog()).toContain("Wszystko w porządku");
    tia.access = { ...access, group_exists: false };
    expect(await dialog()).toContain("TIA Portal Openness");
    expect(await dialog()).not.toContain("Tak, dodaj mnie");
  });

  it("keeps the old state when the user refuses the question of Windows", async () => {
    const { tia } = await view();
    tia.access = access;
    api.tiaAddAccess.mockResolvedValue({ ok: false, error: "ACCESS_REFUSED: x" });
    await tia.addAccess();
    expect(tia.access).toEqual(access);
    expect(tia.error).toContain("nic się nie zmieniło");
  });
});

describe("the synchronization", () => {
  const row = (name: string, state: TiaRow["state"]): TiaRow => ({
    key: `unit:${name}`, name, kind: "FC", state, here: "", tia: "",
  });
  const differences = (over: Partial<TiaDifferences> = {}): TiaDifferences => ({
    rows: [row("A", "same"), row("B", "changed"), row("C", "only_here"), row("D", "only_tia")],
    tia: "t1",
    findings: [],
    uncompiled: false,
    ...over,
  });
  const compared = async (over: Partial<TiaDifferences> = {}) => {
    const v = await connected(["PLC_1"], "sync");
    api.tiaCompare.mockResolvedValue({ ok: true, data: differences(over) });
    await v.tia.compare(project);
    return v;
  };

  it("waits for a choice where both sides have changed", async () => {
    const { tia, draw, button } = await compared();
    expect(button("Synchronizuj")).toContain("disabled");
    expect(draw()).toContain("Wybierz wersję: B");
    expect(draw()).toContain("dodam w TIA Portal");
    expect(draw()).toContain("dodam w aplikacji");
    expect(await tia.synchronize(project, false)).toBeNull();
    tia.chooseAll("tia");
    expect(tia.choices).toEqual({ "unit:B": "tia" });
    expect(button("Synchronizuj")).not.toContain("disabled");
  });

  it("changes TIA Portal first and gives the common program only after that", async () => {
    const { tia } = await compared();
    tia.chooseAll("here");
    const both = { ...project, name: "both" };
    api.tiaMerge.mockResolvedValue({ ok: true, data: both });
    api.tiaPreview.mockResolvedValue({ ok: true, data: preview() });
    api.tiaExport.mockResolvedValueOnce({ ok: false, error: "SDK_IMPORT_FAILED: x" });
    expect(await tia.synchronize(project, false)).toBeNull();
    expect(tia.differences).not.toBeNull();
    api.tiaExport.mockResolvedValueOnce({ ok: true, data: result });
    expect(await tia.synchronize(project, true)).toEqual(both);
    expect(api.tiaMerge).toHaveBeenLastCalledWith(project, tia.target, "t1", { "unit:B": "here" });
    expect(api.tiaExport).toHaveBeenLastCalledWith(both, tia.target, "h1", true, true);
  });

  it("does not overwrite what somebody has changed in TIA Portal meanwhile", async () => {
    const { tia } = await compared();
    tia.chooseAll("here");
    api.tiaMerge.mockResolvedValue({ ok: true, data: project });
    api.tiaPreview.mockResolvedValue({ ok: true, data: preview({ tia: "other" }) });
    expect(await tia.synchronize(project, false)).toBeNull();
    expect(api.tiaExport).not.toHaveBeenCalled();
    expect(tia.error).toContain("Porównaj jeszcze raz");
  });

  it("wants a compiled program, or it would not see all of it", async () => {
    const { button, draw } = await compared({ uncompiled: true });
    expect(draw()).toContain("Skompiluj w TIA Portal i porównaj ponownie");
    expect(button("Synchronizuj")).toBeUndefined();
  });
});
