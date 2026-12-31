import { describe, expect, it } from "vitest";
import type { MirrorPart, MirrorUse } from "../../shared/types/mirror";
import { callerOf, deed, meant, writes } from "./click";

const call = (instance: string, reads: Record<string, string>): MirrorPart => ({ id: 1, name: "Conveyor", call: "FB", instance, reads, pins: [["start", "Input", "Bool"], ["stop", "Input", "Bool"], ["run", "Output", "Bool"]], writes: { run: ['"Lamp"'] } });

describe("the variable behind a parameter", () => {
  it("is the one that the caller has wired to it", () => {
    const caller = callerOf([call('"A_DB"', { start: '"Other"' }), call('"B_DB"', { start: '"Start"' })], "conveyor", '"B_DB"');
    expect(meant("#start", '"B_DB"', caller)).toEqual({ name: '"Start"', via: "#start", fed: false });
    expect(meant("#run", '"B_DB"', caller)).toEqual({ name: '"B_DB".run', via: "", fed: false });
    expect(meant('"Tag"', '"B_DB"', caller).name).toBe('"Tag"');
  });
  it("is the parameter itself where a line or a constant leads to it", () => {
    const caller = callerOf([call('"A_DB"', { stop: "TRUE" })], "Conveyor", '"A_DB"');
    for (const name of ["#start", "#stop"]) expect(meant(name, '"A_DB"', caller)).toEqual({ name: `"A_DB".${name.slice(1)}`, via: "", fed: true });
  });
  it("is found through an instance within an instance", () => {
    const caller = callerOf([call("#belt", { start: "#go" })], "Conveyor", '"Line_DB".belt');
    expect(meant("#start", '"Line_DB".belt', caller).name).toBe('"Line_DB".go');
  });
  it("is not guessed when two calls fit", () => {
    expect(callerOf([call("", {}), call("", {})], "Conveyor", "")).toBeNull();
    expect(meant("#start", "", null).name).toBe("");
  });
});

describe("a click on a bit", () => {
  const use = (access: MirrorUse["access"], at: string): MirrorUse => ({ item: 1, network: 1, access, at });
  it("forces what the program writes, and lets go of what is forced", () => {
    expect(writes([use("R", "Contact"), use("W", "Coil")])).toBe(true);
    expect(writes([use("W", "SCoil"), use("W", "RCoil"), use("", "")])).toBe(false);
    expect([deed({ forced: false }, true), deed({ forced: true }, true), deed({ forced: false }, false)]).toEqual(["force", "release", "write"]);
  });
});
