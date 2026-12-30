import { beforeEach, describe, expect, it, vi } from "vitest";
import type { MirrorGraph } from "../../../shared/types/mirror";
import { INSTRUCTIONS } from "../model/instructions";
import { Desk } from "./desk.svelte";

const scope = () => ({ local: [], tags: [], data: [], inside: () => undefined });
let graph: MirrorGraph;
let desk: Desk;
const contact = () => INSTRUCTIONS().find((i) => i.name === "Contact")!;
const operands = () => graph.parts.map((p) => p.reads?.operand ?? "");

beforeEach(() => {
  vi.stubGlobal("requestAnimationFrame", (run: () => void) => run());
  graph = { parts: [], wires: [] };
  desk = new Desk(scope, () => "");
  desk.add({ key: "n1", graph: () => graph, ladder: () => true, change: (g) => (graph = g), where: () => ({ x: 0, y: 0 }), focus: () => {} });
  desk.point("n1", null);
});

describe("the desk of a network", () => {
  it("asks for the operand of a new contact and goes on behind it", async () => {
    await desk.insert(contact());
    expect(desk.entry?.pin).toBe("operand");
    desk.commit("%I0.0");
    await desk.insert(contact());
    desk.commit("%I0.1");
    expect(operands()).toEqual(["%I0.0", "%I0.1"]);
    expect(desk.entry).toBeNull();
  });
  it("keeps the next field open when the one before it goes away", async () => {
    await desk.insert(contact());
    const first = desk.entry;
    await desk.insert(contact());
    const second = desk.entry;
    desk.commit("%I0.0", "stay", first);
    expect(desk.entry).toBe(second);
    desk.commit("%I0.1", "stay", second);
    expect(operands()).toEqual(["%I0.0", "%I0.1"]);
  });
  it("changes the chosen element into another of its kind, but not the one that was just put in", async () => {
    const closed = INSTRUCTIONS().find((i) => i.name === "Contact" && i.negated)!;
    const contacts = () => graph.parts.filter((p) => p.name === "Contact").map((p) => (p.negated?.length ? "NC" : "NO"));
    await desk.pick(contact());
    desk.commit("%I0.0", "stay");
    await desk.pick(closed);
    desk.commit("%I0.1", "stay");
    expect(contacts()).toEqual(["NO", "NC"]);
    desk.choose("n1", [graph.parts.find((p) => p.name === "Contact")!.id]);
    await desk.pick(closed);
    expect(contacts()).toEqual(["NC", "NC"]);
    expect(operands()).toContain("%I0.0");
    // Nothing chosen: a new one.
    desk.point("n1", null);
    await desk.pick(contact());
    expect(contacts()).toHaveLength(3);
  });
  it("copies between networks of the same language", async () => {
    await desk.insert(contact());
    desk.commit("%I0.0", "stay");
    await desk.duplicate();
    expect(operands()).toEqual(["%I0.0", "%I0.0"]);
    desk.chooseAll();
    desk.remove();
    expect(graph.parts.filter((p) => p.name === "Contact")).toEqual([]);
  });
});
