/** The export for an AI chat: what is asked for, and what the user is told. */
import { beforeEach, describe, expect, it, vi } from "vitest";

const exportForAi = vi.fn();
const downloadText = vi.fn();
// The events of the backend come from the same stand-in.
vi.mock("../../shared/ipc/events", async () => ({
  onListenFailure: () => {},
  ...(await import("../../shared/ipc/api")),
}));
vi.mock("../../shared/ipc/api", () => ({ api: { exportForAi }, listenScanTick: vi.fn(), listenMemory: vi.fn(), listenFault: vi.fn() }));
vi.mock("../../shared/lib/downloadText", () => ({ downloadText }));

const load = async () => ({
  ...(await import("./exportAi.svelte")),
  plc: (await import("../../shared/stores/plc.svelte")).plc,
});

beforeEach(() => {
  vi.resetModules();
  vi.resetAllMocks();
});

describe("the export for an AI chat", () => {
  it("saves the file and names blocks without code", async () => {
    const { exportAi, plc } = await load();
    exportForAi.mockResolvedValue({ ok: true, data: { name: "Linia-dla-AI.md", text: "x".repeat(9000), blocks: 12, missing: 2 } });
    downloadText.mockResolvedValue(true);
    exportAi.show(7);
    expect(await exportAi.save(true, false)).toBe(true);
    expect(exportForAi.mock.calls[0]![3]).toMatchObject({ item: 7, panels: false });
    expect(downloadText).toHaveBeenCalledWith("Linia-dla-AI.md", "x".repeat(9000));
    expect(plc.message).toContain("bloki 12");
    expect(plc.message).toContain("Bez kodu: 2");
    expect(exportAi.open).toBe(false);
  });

  it("stays open with the reason when nothing came out", async () => {
    const { exportAi } = await load();
    exportForAi.mockResolvedValue({ ok: false, error: "NO_BLOCK: gone" });
    exportAi.show();
    expect(await exportAi.save(false, true)).toBe(false);
    expect(exportForAi.mock.calls[0]![3]).toMatchObject({ item: null, panels: true });
    expect([exportAi.open, exportAi.error]).toEqual([true, "NO_BLOCK: gone"]);
    expect(downloadText).not.toHaveBeenCalled();
  });

  it("warns about a size that does not fit into a chat", async () => {
    const { sizeText, tokensOf } = await load();
    expect(sizeText(tokensOf("x".repeat(3000)))).not.toContain("dużo");
    expect(sizeText(tokensOf("x".repeat(900_000)))).toContain("pojedynczy blok");
  });
});
