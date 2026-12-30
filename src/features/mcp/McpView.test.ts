/** The MCP view: what it offers in each state of the server. */
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { McpProposal, McpStatus } from "../../shared/types";

const api = {
  getMcpStatus: vi.fn(),
  startMcp: vi.fn(),
  addMcpClient: vi.fn(),
  removeMcpClient: vi.fn(),
  testMcp: vi.fn(),
  getMcpProposals: vi.fn(),
  decideMcpProposal: vi.fn(),
};
// The events of the backend come from the same stand-in.
vi.mock("../../shared/ipc/events", async () => ({
  onListenFailure: () => {},
  ...(await import("../../shared/ipc/api")),
}));
vi.mock("../../shared/ipc/api", () => ({
  api,
  listenScanTick: vi.fn(),
  listenMemory: vi.fn(),
  listenFault: vi.fn(),
}));

const client = { id: "claude", role: "viewer" as const, tags: ["*"], expires_at: "2027-03-27T10:00:00Z", expired: false };
const status = (over: Partial<McpStatus> = {}): McpStatus => ({
  running: false,
  port: 5031,
  url: "http://127.0.0.1:5031/mcp",
  last_error: "",
  read_only: false,
  config_path: null,
  clients: [],
  recent: [],
  calls: 0,
  waiting: 0,
  revision: 0,
  refusals: 0,
  import: null,
  simulated: "",
  ...over,
});

async function view() {
  const { render } = await import("svelte/server");
  const { mcp } = await import("../../shared/stores/mcp.svelte");
  const { default: McpView } = await import("./McpView.svelte");
  const draw = () => render(McpView).body.replace(/<!--.*?-->/g, "");
  /** The tag of the button with this text. */
  const button = (text: string) => draw().match(new RegExp(`<button[^>]*>(?=[^<]*${text})`))?.[0];
  return { mcp, draw, button };
}

beforeEach(() => {
  vi.resetModules();
  vi.resetAllMocks();
});

describe("the MCP view", () => {
  it("cannot start a server that nobody could use", async () => {
    const { mcp, button, draw } = await view();
    mcp.status = status();
    expect(button("Uruchom serwer")).toContain("disabled");
    expect(draw()).toContain("Najpierw dodaj klienta");
    mcp.status = status({ clients: [client] });
    expect(button("Uruchom serwer")).not.toContain("disabled");
  });

  it("offers the token of a new client and its files, until the panel is closed", async () => {
    const { mcp, draw } = await view();
    mcp.status = status();
    api.addMcpClient.mockResolvedValue({ ok: true, data: { token: "plc_secret", status: status({ clients: [client] }) } });
    expect(await mcp.add("claude", "viewer", ["*"], 90)).toBe(true);
    // Only the button for copying has it, so nobody reads it from the screen.
    expect(draw()).toContain("Bearer ${PLC_SIM_TOKEN}");
    expect(draw()).toContain("Kopiuj token");
    expect(draw()).not.toContain("plc_secret");
    expect(draw()).toContain("Pobierz instrukcję");
    expect(draw()).toContain(".mcp.json");
    mcp.created = null;
    expect(draw()).not.toContain("Kopiuj token");
  });

  it("forgets the token when its client is removed", async () => {
    const { mcp } = await view();
    mcp.status = status({ clients: [client] });
    mcp.created = { id: "claude", token: "plc_secret" };
    api.removeMcpClient.mockResolvedValue({ ok: true, data: status() });
    await mcp.remove("claude");
    expect(mcp.created).toBeNull();
  });

  it("tests with the token it still has and explains what failed", async () => {
    const { mcp, draw } = await view();
    mcp.status = status({ clients: [client] });
    mcp.created = { id: "claude", token: "plc_secret" };
    api.testMcp.mockResolvedValue({
      ok: true,
      data: [
        { id: "clients", state: "ok", detail: "1/1" },
        { id: "server", state: "fail", detail: "" },
      ],
    });
    await mcp.test();
    expect(api.testMcp).toHaveBeenCalledWith("plc_secret");
    expect(draw()).toContain("Serwer nasłuchuje");
    expect(draw()).toContain("BŁĄD");
  });

  it("keeps the reason of a failed action through the next refresh", async () => {
    const { mcp, draw } = await view();
    mcp.status = status({ clients: [client] });
    api.startMcp.mockResolvedValue({ ok: false, error: "cannot listen on 127.0.0.1:5031" });
    api.getMcpStatus.mockResolvedValue({ ok: true, data: status({ clients: [client], last_error: "cannot listen on 127.0.0.1:5031" }) });
    await mcp.start();
    expect(draw().split("cannot listen").length - 1).toBe(1);
  });

  it("only shows a configuration that comes from a file", async () => {
    const { mcp, draw } = await view();
    mcp.status = status({ clients: [client], read_only: true, config_path: "/etc/mcp.json" });
    expect(draw()).toContain("/etc/mcp.json");
    expect(draw()).not.toContain("+ Dodaj klienta");
  });

  it("lists the latest calls while the server runs", async () => {
    const { mcp, draw } = await view();
    const recent = [{ at: "2026-12-27T10:00:00Z", client: null, target: "http", outcome: "BAD_TOKEN" }];
    mcp.status = status({ running: true, clients: [client], recent, refusals: 1 });
    expect(draw()).toContain("bez tokenu");
    expect(draw()).toContain("BAD_TOKEN");
  });

  const proposal = (id: string, state: McpProposal["state"] = "pending"): McpProposal => ({
    id, state, client: "claude", at: "2026-12-27T10:00:00Z", note: "", title: `Projekt ${id}`,
    summary: "s", warnings: [], program: null, networks: [], tags: [], seeds: [], base_hash: "",
    map: { entries: [], identity_fallback: true, write_protect_mode: "strict" },
  });
  const arrives = async (mcp: { refresh(): Promise<void> }, revision: number, list: McpProposal[]) => {
    api.getMcpStatus.mockResolvedValue({ ok: true, data: status({ running: true, waiting: 1, revision }) });
    api.getMcpProposals.mockResolvedValue({ ok: true, data: list });
    await mcp.refresh();
  };

  it("keeps the proposal that the user reads when a newer one comes", async () => {
    const { mcp, draw, button } = await view();
    await arrives(mcp, 1, [proposal("P1")]);
    expect(draw()).toContain("Projekt P1");
    // Said without opening the Modbus tab.
    expect(draw()).toContain("przepuszcza też adresy spoza listy");
    expect(button("Zastosuj")).not.toContain("disabled");
    await arrives(mcp, 2, [proposal("P2"), proposal("P1", "superseded")]);
    expect(draw()).toContain("Tę propozycję zastąpiła nowsza");
    expect(button("Zastosuj")).toContain("disabled");
    mcp.showNext();
    expect(draw()).toContain("Projekt P2");
    expect(button("Zastosuj")).not.toContain("disabled");
  });

  it("asks for the proposals only when they have changed", async () => {
    const { mcp } = await view();
    await arrives(mcp, 1, [proposal("P1")]);
    await arrives(mcp, 1, [proposal("P1")]);
    expect(api.getMcpProposals).toHaveBeenCalledTimes(1);
  });

  it("holds a proposal while it is loaded, and gives it back when loading fails", async () => {
    const { mcp } = await view();
    await arrives(mcp, 1, [proposal("P1")]);
    const steps: string[] = [];
    api.decideMcpProposal.mockImplementation(async (_id: string, step: string) => {
      steps.push(step);
      const state = ({ claim: "applying", release: "pending", applied: "applied" } as const)[step as "claim"];
      return { ok: true, data: [proposal("P1", state)] };
    });
    const load = (result: string[] | null) => async () => {
      steps.push("load");
      return result;
    };
    expect(await mcp.apply(mcp.reviewing!, "", load(["boom"]))).toEqual(["boom"]);
    expect(await mcp.apply(mcp.reviewing!, "", load(null))).toBeNull();
    expect(mcp.reviewing?.id).toBe("P1");
    expect(await mcp.apply(mcp.reviewing!, "", load([]))).toEqual([]);
    expect(steps.join()).toBe("claim,load,release,claim,load,release,claim,load,applied");
    expect(mcp.reviewing).toBeNull();
  });

  it("loads nothing when the backend no longer has the proposal", async () => {
    const { mcp } = await view();
    await arrives(mcp, 1, [proposal("P1")]);
    api.decideMcpProposal.mockResolvedValue({ ok: false, error: "no longer waits" });
    const load = vi.fn();
    expect(await mcp.apply(mcp.reviewing!, "", load)).toBeNull();
    expect(load).not.toHaveBeenCalled();
    expect(mcp.error).toContain("no longer waits");
  });
});
