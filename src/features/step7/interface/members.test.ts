/** Changes of an interface: names in the code go along, and nothing gets lost on the way. */
import { describe, expect, it } from "vitest";
import type { MirrorBody } from "../../../shared/types/mirror";
import { dropMember, editMember, freeName, insertMember, isType, moveMember, renameMember, rowsOf, stepMember } from "./members";

const body = (): MirrorBody => ({
  title: "", comment: "", facts: {},
  sections: [
    { name: "Input", members: [{ name: "a", type: "Bool" }, { name: "b", type: "Bool" }] },
    { name: "Static", members: [{ name: "s", type: "Struct", members: [{ name: "x", type: "Int" }, { name: "y", type: "Int" }] }] },
  ],
  networks: [
    { title: "", comment: "", language: "SCL", text: '#b := #a; // #a\n"D".a := #abc;' },
    { title: "", comment: "", language: "LAD", graph: { parts: [{ id: 1, name: "Contact", reads: { operand: "#a" } }], wires: [] } },
  ],
});
const names = (b: MirrorBody) => b.sections.map((s) => rowsOf(s.name, s.members, new Set()).map((r) => `${r.place}=${r.path.join(".")}`).join(" "));

describe("an interface", () => {
  it("shows what is inside a structure", () => {
    expect(names(body())).toEqual(["Input.0=a Input.1=b", "Static.0=s Static.0.0=s.x Static.0.1=s.y"]);
  });
  it("takes a new name into the code", () => {
    const b = renameMember(body(), "Input.0", "go");
    expect(b.networks[0]!.text).toBe('#b := #go; // #a\n"D".a := #abc;');
    expect(b.networks[1]!.graph!.parts[0]!.reads).toEqual({ operand: "#go" });
    expect(renameMember(body(), "Static.0.0", "z").networks).toEqual(body().networks);
  });
  it("adds, drops and moves", () => {
    expect(names(insertMember(body(), "Static.0.2", { name: "z", type: "Int" }))[1]).toContain("Static.0.2=s.z");
    expect(names(dropMember(body(), "Input.0"))[0]).toBe("Input.0=b");
    expect(names(stepMember(body(), "Input.0", 1))[0]).toBe("Input.0=b Input.1=a");
    const same = body();
    expect(stepMember(same, "Input.0", -1)).toBe(same);
    expect(names(moveMember(body(), "Input.0", "Static.0.1"))).toEqual(["Input.0=b", "Static.0=s Static.0.0=s.x Static.0.1=s.a Static.0.2=s.y"]);
    expect(names(moveMember(body(), "Input.0", "Input.2"))[0]).toBe("Input.0=b Input.1=a");
    expect(names(moveMember(body(), "Static.0", "Static.0.1"))).toEqual(names(body()));
    expect(editMember(body(), "Static.0.1", { start: "4" }).sections[1]!.members[0]!.members![1]!.start).toBe("4");
  });
  it("knows types and free names", () => {
    expect(["Int", "Array[0..3] of Real", '"UDT"', "String[20]"].every((x) => isType(x, (n) => n === "UDT"))).toBe(true);
    expect(["Itn", '"No"'].some((x) => isType(x, () => false))).toBe(false);
    expect(freeName([{ name: "In_1", type: "Bool" }, { name: "In_2", type: "Bool" }], "In_1")).toBe("In_3");
  });
});
