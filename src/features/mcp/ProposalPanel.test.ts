/** The panel shows a whole project before the user decides about it. */
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { McpProposal } from "../../shared/types";

// The events of the backend come from the same stand-in.
vi.mock("../../shared/ipc/events", async () => ({
  onListenFailure: () => {},
  ...(await import("../../shared/ipc/api")),
}));
vi.mock("../../shared/ipc/api", () => ({
  api: {}, listenScanTick: vi.fn(), listenMemory: vi.fn(), listenFault: vi.fn(),
}));

const proposal = (over: Partial<McpProposal> = {}): McpProposal => ({
  id: "P1", client: "claude", at: "2026-12-27T10:00:00Z", state: "pending", note: "",
  title: "Pompy", summary: "Opis <b>dla</b> użytkownika",
  warnings: [{ at: "networks[0]", message: "Q0 already has a coil" }],
  program: {
    name: "AI", version: "1", description: "", metadata: {},
    rungs: [{ id: "r", comment: "Start", enabled: true, or_branches: [], elements: [
      { type: "contact_no", id: "a", address: { area: "discrete", index: 0 } },
      { type: "coil", id: "b", address: { area: "coil", index: 0 } },
    ] }],
  },
  networks: ["Start_PB -> Motor"],
  tags: [{ id: "t", name: "Motor", area: "coil", index: 0, data_type: "bool", comment: "", address_display: "Q0" }],
  seeds: [{ area: "holding", index: 5, value: 80 }],
  map: { entries: [], identity_fallback: false, write_protect_mode: "strict" },
  base_hash: "one",
  ...over,
});

async function panel(p: McpProposal, status: object | null = null) {
  const { render } = await import("svelte/server");
  const { plc } = await import("../../shared/stores/plc.svelte");
  const { default: ProposalPanel } = await import("./ProposalPanel.svelte");
  plc.status = status as never;
  return render(ProposalPanel, { props: { proposal: p } }).body.replace(/<!--.*?-->/g, "");
}

beforeEach(() => vi.resetModules());

describe("the proposal panel", () => {
  it("draws the networks, which cannot be edited, and shows what the check found", async () => {
    const html = await panel(proposal());
    expect(html).toContain("<div inert");
    expect(html).toContain("<svg");
    expect(html).toContain("Q0 already has a coil");
    expect(html).toContain("Drabinka (1)");
    // Text of a client is text.
    expect(html).toContain("&lt;b>dla");
  });

  it("says what applying replaces", async () => {
    const html = await panel(proposal(), { run_state: "run", program_hash: "one" });
    expect(html).toContain("zatrzyma symulację");
    expect(html).toContain("zastąpi całą tabelę tagów");
    expect(html).toContain("zastąpi mapę Modbus");
    expect(html).not.toContain("zmienił się");
  });

  it("warns when the program in the PLC is another one now", async () => {
    expect(await panel(proposal(), { run_state: "stop", program_hash: "two" })).toContain("zmienił się");
  });

  it("only speaks of the parts that a proposal has", async () => {
    const html = await panel(proposal({ program: null, networks: [], seeds: [] }));
    expect(html).toContain("doda lub zmieni tagi");
    expect(html).not.toContain("Drabinka");
    expect(html).not.toContain("zastąpi program");
  });
});
