import { describe, expect, it } from "vitest";
import type { MirrorBody, MirrorItem, MirrorPart } from "../../../shared/types/mirror";
import { faceOf, renewCalls } from "./calls";
import { emptyBody } from "./edit";

const face = (...members: [string, string, string][]): MirrorBody => ({
  ...emptyBody("FC", "LAD"),
  sections: ["Input", "Output", "InOut"].map((name) => ({ name, members: members.filter(([s]) => s === name).map(([, n, type]) => ({ name: n, type })) })),
});
const item = (body: MirrorBody): MirrorItem => ({ id: 1, kind: "block", name: "Drive", group: "", class: "FC", number: 1, body });
const call: MirrorPart = {
  id: 21, name: "drive", call: "FC", pins: [["Go", "Input", "Bool"], ["Old", "Input", "Int"], ["Run", "Output", "Bool"]],
  reads: { Old: '"Speed"' }, writes: { Run: ['"Q"'] }, open: ["en"],
};
const contact: MirrorPart = { id: 22, name: "Contact", reads: { operand: '"S"' } };
const graph = { parts: [call, contact], wires: [[22, "out", 21, "Go"], [22, "out", 21, "Old"]] as [number, string, number, string][] };
const caller: MirrorBody = { ...emptyBody("OB", "LAD"), networks: [{ title: "", comment: "", language: "LAD", graph }] };

describe("calls after a change of the interface", () => {
  it("leave alone what fits, also with types written in another way", () => {
    expect(renewCalls(caller, item(face(["Input", "Go", "BOOL"], ["Input", "Old", "int"], ["Output", "Run", "bool"])))).toBeNull();
  });
  it("get the new pins, keep what stays and say what is lost", () => {
    const done = renewCalls(caller, item(face(["Input", "Go", "Bool"], ["Input", "New", "Real"], ["Output", "Run", "Bool"])))!;
    const next = done.body.networks[0]!.graph!;
    expect(next.parts[0]!.pins!.map(([n]) => n)).toEqual(["Go", "New", "Run"]);
    expect([next.parts[0]!.reads, next.parts[0]!.writes, next.wires]).toEqual([{}, { Run: ['"Q"'] }, [[22, "out", 21, "Go"]]]);
    expect([done.count, done.lost]).toEqual([1, ['Old := "Speed"', "Old"]]);
    expect(caller.networks[0]!.graph).toBe(graph);
  });
  it("lose a pin that went to the other side", () => {
    const done = renewCalls(caller, item(face(["Input", "Go", "Bool"], ["Input", "Old", "Int"], ["Input", "Run", "Bool"])))!;
    expect([done.body.networks[0]!.graph!.parts[0]!.writes, done.lost]).toEqual([{}, ['Run := "Q"']]);
  });
  it("are found in the transitions of a sequence as well", () => {
    const sequence = { steps: [], links: [], transitions: [{ number: 1, name: "T", language: "LAD", graph }] };
    const done = renewCalls({ ...emptyBody("FB", "GRAPH"), networks: [], sequence }, item(face()));
    expect([done!.count, done!.body.sequence!.transitions[0]!.graph!.wires]).toEqual([1, []]);
  });
  it("only depend on the parameters", () => {
    const a = face(["Input", "Go", "Bool"]);
    expect(faceOf({ ...a, sections: [...a.sections, { name: "Temp", members: [{ name: "x", type: "Int" }] }] })).toBe(faceOf(a));
  });
});
