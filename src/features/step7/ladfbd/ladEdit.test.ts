import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { addCoil, insert, join, move, nextId, parallel, paste, pick, remove, unfinished, type Spot } from "./ladEdit";
import { emit, parse, type Item, type Seq } from "./ladTree";
import { newPart, setOperand } from "../model/edit";
import { INSTRUCTIONS } from "../model/instructions";
import type { MirrorBody, MirrorGraph, MirrorPart } from "../../../shared/types/mirror";

const blank: MirrorGraph = { parts: [], wires: [] };
const make = (graph: MirrorGraph, name: string, operand = ""): MirrorPart => {
  const part = newPart(graph, INSTRUCTIONS().find((i) => i.name === name)!);
  return operand ? setOperand({ parts: [part], wires: [] }, part.id, "operand", operand).parts[0]! : part;
};
/** A ladder in one line: `a (b | c) q` with `;` between rungs and `{ | }` for open ways. */
const said = (graph: MirrorGraph): string => {
  const item = (i: Item): string => {
    if (i.kind === "par") return `(${i.branches.map((b) => b.map(item).join(" ")).join(" | ")})`;
    const side = Object.entries(i.side).map(([pin, all]) => `${pin}: ${all.map(item).join(" ")}`);
    return `${i.part.reads?.operand ?? i.part.name}${side.length ? `[${side.join(", ")}]` : ""}`;
  };
  const seq = (s: Seq): string => s.items.map(item).join(" ") + (s.tails.length ? ` {${s.tails.map(seq).join(" | ")}}` : "");
  return (parse(graph) ?? []).map(seq).join("; ");
};
const id = (graph: MirrorGraph, operand: string) => graph.parts.find((p) => (p.reads?.operand ?? p.name) === operand)!.id;
const put = (graph: MirrorGraph, at: "before" | "after" | "under" | "branch" | "rung", near: string, name: string, operand = "") =>
  insert(graph, { at, id: near ? id(graph, near) : 0 }, [make(graph, name, operand)]);
/** a b q */
const line = (() => {
  let g = put(blank, "rung", "", "Contact", "a")!;
  g = put(g, "after", "a", "Contact", "b")!;
  return addCoil(g, id(g, "b"), make(g, "Coil", "q"))!;
})();

describe("a ladder", () => {
  it("is made in series, and every part is wired", () => {
    expect(said(line)).toBe("a b q");
    expect(line.wires).toHaveLength(3);
    expect(line.parts.every((p) => !p.open?.includes("in"))).toBe(true);
    expect(said(put(line, "before", "a", "Contact", "z")!)).toBe("z a b q");
    expect(said(put(line, "after", "a", "Not")!)).toBe("a Not b q");
  });

  it("closes the gap when an element in the middle goes", () => {
    const g = remove(line, [id(line, "a")])!;
    expect(said(g)).toBe("b q");
    expect(g.wires[0]![0]).toBe(0);
    expect(said(remove(line, line.parts.map((p) => p.id))!)).toBe("");
  });

  it("puts a contact in parallel, and one more under it", () => {
    let g = put(line, "under", "a", "Contact", "c")!;
    expect(said(g)).toBe("(a | c) b q");
    g = put(g, "under", "c", "Contact", "d")!;
    expect(said(g)).toBe("(a | c | d) b q");
    expect(g.parts.find((p) => p.name === "O")!.card).toBe(3);
    g = put(g, "after", "c", "Contact", "e")!;
    expect(said(g)).toBe("(a | c e | d) b q");
    g = remove(g, [id(g, "c"), id(g, "e")])!;
    expect(said(g)).toBe("(a | d) b q");
    g = remove(g, [id(g, "d")])!;
    expect(said(g)).toBe("a b q");
    expect(g.parts.some((p) => p.name === "O")).toBe(false);
  });

  it("puts a contact in parallel with several", () => {
    const g = parallel(line, new Set([id(line, "a"), id(line, "b")]), [make(line, "Contact", "c")])!;
    expect(said(g)).toBe("(a b | c) q");
    expect(parallel(line, new Set([id(line, "b"), id(line, "q")]), [make(line, "Contact", "c")])).toBeNull();
  });

  it("opens a branch and joins it with the line above", () => {
    let g = put(line, "branch", "", "Contact", "c")!;
    expect(said(g)).toBe("a b q; c");
    expect(unfinished(g)).toEqual([id(g, "c")]);
    expect(said(join(g, id(g, "c"), id(g, "a"))!)).toBe("(a | c) b q");
    expect(said(join(g, id(g, "c"))!)).toBe("(a b | c) q");
    g = put(line, "branch", "a", "Contact", "c")!;
    expect(said(g)).toBe("a {b q | c}");
    expect(said(join(g, id(g, "c"))!)).toBe("a (b | c) q");
    expect(join(line, id(line, "q"))).toBeNull();
  });

  it("gives a second coil a way of its own", () => {
    const g = addCoil(line, id(line, "q"), make(line, "Coil", "r"))!;
    expect(said(g)).toBe("a b {q | r}");
    expect(said(addCoil(line, id(line, "a"), make(line, "Coil", "r"))!)).toBe("a {b q | r}");
    expect(said(remove(g, [id(g, "r")])!)).toBe("a b q");
  });

  it("keeps coils out of parallel branches, and logic behind a jump", () => {
    const g = put(line, "under", "b", "Contact", "c")!;
    expect(put(g, "after", "c", "Coil", "x")).toBeNull();
    expect(put(g, "after", "c", "Not")).toBeNull();
    expect(put(line, "under", "q", "Contact", "c")).toBeNull();
    const jump = insert(blank, { at: "rung", id: 0 }, [make(blank, "Jump")])!;
    expect(insert(jump, { at: "after", id: jump.parts[0]!.id }, [make(jump, "Contact", "a")])).toBeNull();
  });

  it("wires a box with its enable, a compare with its logic and a counter with a reset", () => {
    let g = put(line, "after", "b", "Eq")!;
    expect(g.wires.find((w) => w[2] === id(g, "Eq"))![3]).toBe("pre");
    g = put(g, "after", "Eq", "Add")!;
    expect(g.wires.find((w) => w[2] === id(g, "Add"))![3]).toBe("en");
    expect(g.wires.find((w) => w[0] === id(g, "Add"))![1]).toBe("eno");
    g = put(g, "after", "Add", "CTU")!;
    g = insert(g, { at: "side", id: id(g, "CTU"), pin: "R" }, [make(g, "Contact", "res")])!;
    expect(said(g)).toBe("a b Eq Add CTU[R: res] q");
    expect(said(remove(g, [id(g, "res")])!)).toBe("a b Eq Add CTU q");
    expect(remove(g, [id(g, "res")])!.parts.find((p) => p.name === "CTU")!.open).toContain("R");
  });

  it("moves elements with their numbers, also a branch", () => {
    const g = move(line, new Set([id(line, "a")]), { at: "after", id: id(line, "b") })!;
    expect(said(g)).toBe("b a q");
    expect(id(g, "a")).toBe(id(line, "a"));
    const wide = put(line, "under", "a", "Contact", "c")!;
    expect(said(move(wide, new Set([id(wide, "a"), id(wide, "c")]), { at: "after", id: id(wide, "b") })!)).toBe("b (a | c) q");
    expect(said(move(wide, new Set([id(wide, "c")]), { at: "after", id: id(wide, "b") })!)).toBe("a b c q");
    expect(said(move(wide, new Set([id(wide, "c")]), { at: "rung", id: id(wide, "q") })!)).toBe("a b q; c");
    expect(move(line, new Set([id(line, "a")]), { at: "after", id: id(line, "a") })).toBeNull();
  });

  it("copies and pastes with new numbers", () => {
    const clip = pick(line, new Set([id(line, "a"), id(line, "b")]))!;
    const { graph, ids } = paste(line, { at: "after", id: id(line, "b") }, clip)!;
    expect(said(graph)).toBe("a b a b q");
    expect(new Set(graph.parts.map((p) => p.id)).size).toBe(5);
    expect(ids).toHaveLength(2);
    expect(nextId(graph)).toBeGreaterThan(Math.max(...ids));
  });
});

describe("networks of real blocks", () => {
  const bodies: MirrorBody[] = [];
  const find = (value: unknown) => {
    if (!value || typeof value !== "object") return;
    if (Array.isArray((value as MirrorBody).networks)) bodies.push(value as MirrorBody);
    Object.values(value).forEach(find);
  };
  find(JSON.parse(readFileSync("src-tauri/src/s7/example/packing_line.json", "utf8")));
  find(JSON.parse(readFileSync("src/features/step7/model/edited.blocks.json", "utf8")));
  const ladders = bodies.flatMap((b) => b.networks).filter((n) => n.language.endsWith("LAD") && n.graph?.parts.length);

  it("are ladders and come back as they were", () => {
    expect(ladders.length).toBeGreaterThan(0);
    for (const net of ladders) {
      const rungs = parse(net.graph!);
      expect(rungs, `${net.title} ${JSON.stringify(net.graph)}`).not.toBeNull();
      expect(parse(emit(rungs!, net.graph!)), net.title).toEqual(rungs);
    }
  });
});
