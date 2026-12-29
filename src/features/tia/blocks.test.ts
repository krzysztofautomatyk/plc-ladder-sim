/** Changed blocks go back to TIA Portal only as the plan has shown it. */
import { beforeEach, expect, it, vi } from "vitest";
import type { MirrorIndex, MirrorItem } from "../../shared/types/mirror";

const api = {
  tiaPlanBlocks: vi.fn(),
  tiaSendBlocks: vi.fn(),
  tiaMirrorItem: vi.fn(async () => ({ ok: true, data: null })),
};
vi.mock("../../shared/ipc/api", () => ({
  api: new Proxy(api, { get: (all, key) => (all as Record<string | symbol, unknown>)[key] ?? (async () => ({ ok: false, error: "none" })) }),
}));
vi.mock("../../shared/ipc/events", () => ({ onListenFailure: () => {}, listenTiaStage: async () => () => {}, listenScanTick: vi.fn(), listenMemory: vi.fn(), listenFault: vi.fn() }));

const item = (id: number, name: string, over: Partial<MirrorItem> = {}): MirrorItem => ({ id, kind: "block", name, group: "", class: "FC", number: id, language: "LAD", edited: true, ...over });
const index = (items: MirrorItem[]) => ({ name: "Line", path: "", readAt: "", cpus: [{ name: "PLC_1", items }], panels: [], devices: [], subnets: [] }) as unknown as MirrorIndex;
const target = { processId: 7, version: 19, cpu: "PLC_1" };

async function started() {
  const { tia } = await import("./tia.svelte");
  const { mirror } = await import("../mirror/mirror.svelte");
  const { blocks } = await import("./blocks.svelte");
  mirror.replace("m1", index([item(1, "Main"), item(2, "Motor"), item(3, "Same", { edited: false }), item(4, "Data", { kind: "type", class: "" })]));
  tia.session = { processId: 7, version: 19, project: "Line", withWindow: true };
  tia.cpu = "PLC_1";
  tia.open("blocks");
  return { tia, mirror, blocks };
}

beforeEach(() => {
  vi.resetModules();
  vi.clearAllMocks();
});

it("offers what was changed here and leaves out what the user leaves out", async () => {
  const { blocks, tia } = await started();
  expect(blocks.changed.map((i) => i.name)).toEqual(["Main", "Motor", "Data"]);
  expect(blocks.chosen).toEqual([1, 2]);
  tia.preview = { hash: "h", tia: "", project: "Line", steps: [], findings: [], ready: true };
  blocks.toggle("Motor");
  expect(blocks.chosen).toEqual([1]);
  expect(tia.preview).toBeNull();
  await blocks.open("Motor");
  expect(blocks.chosen).toEqual([2]);
});

it("asks for consent and sends the plan that was shown", async () => {
  const { blocks, tia, mirror } = await started();
  const steps = [{ name: "Main", kind: "OB", action: "replace", detail: "Network 2" }];
  api.tiaPlanBlocks.mockResolvedValue({ ok: true, data: { hash: "h1", tia: "", project: "Line", steps, findings: [], ready: true } });
  await blocks.plan();
  expect(api.tiaPlanBlocks).toHaveBeenCalledWith(mirror.id, [1, 2], target);
  const { render } = await import("svelte/server");
  const { default: TiaBlocks } = await import("./TiaBlocks.svelte");
  const drawn = render(TiaBlocks).body.replace(/<!--.*?-->/g, "");
  expect(drawn).toContain("Zgadzam się zastąpić");
  expect([...drawn.matchAll(/<button[^>]*>[\s\S]*?<\/button>/g)].map((m) => m[0]).find((b) => b.includes("Przenieś"))).toContain("disabled");

  const before = mirror.id;
  const result = { objects: [], errors: 0, warnings: 0, messages: [], saved: false, project: "Line", cpu: "PLC_1" };
  api.tiaSendBlocks.mockResolvedValue({ ok: true, data: { result, archived: { id: "m2", mirror: index([item(1, "Main", { edited: false }), item(2, "Motor", { edited: false })]) } } });
  expect(await blocks.send(false)).toBe(true);
  expect(api.tiaSendBlocks).toHaveBeenCalledWith(before, [1, 2], target, "h1", false, true);
  expect(mirror.id).toBe("m2");
  expect(blocks.changed).toEqual([]);
  expect(tia.preview).toBeNull();
});

it("keeps the blocks as changed when TIA Portal refuses them", async () => {
  const { blocks, tia } = await started();
  tia.preview = { hash: "h1", tia: "", project: "Line", steps: [], findings: [], ready: true };
  api.tiaSendBlocks.mockResolvedValue({ ok: false, error: "STALE_PLAN: changed" });
  expect(await blocks.send(false)).toBe(false);
  expect(tia.error).toContain("Program zmienił się w międzyczasie");
  expect(blocks.chosen).toEqual([1, 2]);
});
