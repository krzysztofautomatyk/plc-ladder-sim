import { readFileSync } from "node:fs";
import { describe, expect, it, vi } from "vitest";
import type { GithubBlock } from "../../../shared/types/github";
import type { MirrorBody, MirrorItem, MirrorNet } from "../../../shared/types/mirror";
import { countOf, diffBlock } from "./blocks";
import { aligned, diffLines } from "./lines";

vi.mock("../../../shared/ipc/events", async () => ({ onListenFailure: () => {}, ...(await import("../../../shared/ipc/api")) }));
vi.mock("../../../shared/ipc/api", () => ({
  api: new Proxy({}, { get: () => vi.fn(async () => ({ ok: false, error: "offline" })) }),
  listenScanTick: vi.fn(), listenMemory: vi.fn(), listenFault: vi.fn(),
}));

const say = (text: string | undefined) => text ?? "";
const scl = (text: string): MirrorNet => ({ title: "", comment: "", language: "SCL", text });
const item = (body: Partial<MirrorBody>, more: Partial<MirrorItem> = {}): MirrorItem => ({
  id: 0, kind: "block", name: "B", group: "", class: "FC", number: 1, language: "SCL",
  body: { title: "", comment: "", facts: {}, sections: [], networks: [], ...body }, ...more,
});
const pair = (before: MirrorItem | null, after: MirrorItem | null): GithubBlock => ({ kind: !before ? "added" : !after ? "removed" : "changed", name: "B [FC1]", before, after });
const kinds = (a: string, b: string) => diffLines(a, b).map((r) => `${r.kind[0]}${r.before?.number ?? "-"}${r.after?.number ?? "-"}`).join(" ");

describe("lines side by side", () => {
  it("find what came, went and changed", () => {
    expect(kinds("a\nb\nc", "a\nb\nc")).toBe("s11 s22 s33");
    expect(kinds("a\nc", "a\nb\nc")).toBe("s11 a-2 s23");
    expect(kinds("a\nb\nc", "a\nc")).toBe("s11 r2- s32");
    expect(kinds("a\nx := 1;\nc", "a\nx := 2;\nc")).toBe("s11 c22 s33");
    expect(kinds("", "a\nb")).toBe("a-1 a-2");
    expect(diffLines("x := 10;", "x := 25;")[0]).toMatchObject({ before: { part: [5, 7] }, after: { part: [5, 7] } });
    expect(aligned(["a", "b", "a"], ["a", "a"])).toEqual([[0, 0], [1, null], [2, 1]]);
  });
  it("lose nothing of long texts", () => {
    const a = Array.from({ length: 3000 }, (_, i) => `line ${i}`);
    const b = a.filter((_, i) => i % 500 !== 7).map((l, i) => (i % 700 === 3 ? `${l}!` : l));
    const rows = diffLines(a.join("\n"), b.join("\n"));
    expect(rows.flatMap((r) => (r.before ? [r.before.text] : []))).toEqual(a);
    expect(rows.flatMap((r) => (r.after ? [r.after.text] : []))).toEqual(b);
  });
});

describe("a block on both sides", () => {
  it("shows its code, its interface and its facts", () => {
    const face = (type: string) => [{ name: "Input", members: [{ name: "reset", type: "Bool" }, { name: "limit", type }] }];
    const d = diffBlock(pair(item({ networks: [scl("a;\nb;")], sections: face("Int") }), item({ networks: [scl("a;\nc;")], sections: face("Real") }, { number: 2 })), say);
    expect(d.rows).toHaveLength(1);
    expect(d.rows[0]!.lines!.map((l) => l.kind)).toEqual(["same", "changed"]);
    expect(d.members).toMatchObject([{ kind: "changed", before: ["Input", "limit", "Int", "", ""], after: ["Input", "limit", "Real", "", ""] }]);
    expect(d.notes).toEqual(["Numer: 1 → 2"]);
    expect(countOf(d)).toBe(2);
  });
  it("marks the boxes of a drawn network that differ", () => {
    const net = (name: string, extra = false): MirrorNet => ({
      title: "", comment: "", language: "LAD",
      graph: { parts: [{ id: 1, name: "Contact", reads: { operand: name } }, { id: 2, name: "Coil", writes: { operand: ['"Q"'] } }, ...(extra ? [{ id: 3, name: "Contact", reads: { operand: '"New"' } }] : [])], wires: [] },
    });
    const d = diffBlock(pair(item({ networks: [scl("x;"), net('"A"')] }), item({ networks: [scl("x;"), net('"B"', true)] })), say);
    expect(d.rows.map((r) => r.kind)).toEqual(["same", "changed"]);
    const row = d.rows[1]!;
    expect([[...row.before!.marks], [...row.after!.marks]]).toEqual([[[1, "changed"]], [[1, "changed"], [3, "added"]]]);
    expect(row.notes).toEqual(['Contact "A" → Contact "B"', 'Dodano: Contact "New"']);
  });
  it("tells what a step of GRAPH does now", () => {
    const seq = (text: string) => ({ steps: [{ number: 1, name: "Init", init: true, actions: [["N", text]] as [string, string][], conditions: [] }], transitions: [], links: [] });
    const d = diffBlock(pair(item({ sequence: seq('"A"') }), item({ sequence: seq('"B"') })), say);
    expect([...d.sequence!.marked]).toEqual(["S1"]);
    expect(d.sequence!.notes).toEqual(['S1 Init: − N "A"; + N "B"']);
  });
  it("is drawn, also when it is new or gone, for every block of the example", async () => {
    const { render } = await import("svelte/server");
    const { default: BlockCompare } = await import("./BlockCompare.svelte");
    const items = (JSON.parse(readFileSync("src-tauri/src/s7/example/packing_line.json", "utf8")) as { mirror: { cpus: { items: MirrorItem[] }[] } }).mirror.cpus[0]!.items;
    expect(items.length).toBeGreaterThan(5);
    for (const one of items) {
      for (const [a, b] of [[null, one], [one, null]] as const) {
        const block = diffBlock(pair(a, b), say);
        expect(render(BlockCompare, { props: { block, everything: true } }).body).toContain("rows");
      }
    }
    const statistics = items.find((i) => i.name === "Statistics")!;
    const next = structuredClone(statistics);
    next.body!.networks[0]!.text = next.body!.networks[0]!.text!.replace("* 100.0", "* 50.0");
    const { body } = render(BlockCompare, { props: { block: diffBlock(pair(statistics, next), say), everything: false } });
    expect(body.replace(/<[^>]+>/g, "")).toContain("Pokaż wiersze bez zmian");
    expect(body).toMatch(/class="[^"]*come/);
    expect(body).toMatch(/class="[^"]*other/);
  });
});
