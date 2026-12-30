import { describe, expect, it } from "vitest";
import { faultsOf, freshRow, LISTS, PARTS, renamed, withCell, type Row } from "./planForm";
import type { PlantPlan } from "./plant";

const plan: PlantPlan = {
  name: "Line",
  spacing: 1,
  drives: [{ name: "M1", input: 256, output: 256 }],
  tracks: [
    { name: "A", length: 10, drive: "M1", sensors: [{ to: "S", from: 1, until: 2 }], exits: [{ to: "B" }] },
    { name: "B", length: 5, drive: "" },
  ],
  carriers: [{ name: "W1", track: "A", at: 2 }],
  pulses: [{ to: "P", drive: "M1", every: 1 }],
};

describe("the plan in tables", () => {
  it("takes a new name along to everything that uses the old one", () => {
    const drive = renamed(plan, "drives", "M1", "Motor");
    expect([drive.tracks![0]!.drive, drive.tracks![1]!.drive, drive.pulses![0]!.drive]).toEqual(["Motor", "", "Motor"]);
    const track = renamed(plan, "tracks", "B", "Exit");
    expect(track.tracks![0]!.exits).toEqual([{ to: "Exit" }]);
    expect(renamed(plan, "tracks", "", "X")).toBe(plan);
  });

  it("writes a cell, and leaves out what is empty and need not be there", () => {
    const [drives, sensors] = [LISTS().find((l) => l.key === "drives")!.columns, PARTS().find((p) => p.key === "sensors")!.columns];
    const of = (key: string) => [...drives, ...sensors].find((c) => c.key === key)!;
    const rows: Row[] = [{ name: "M1", input: 256, up: 2 }];
    expect(withCell(rows, 0, of("up"), NaN)).toEqual([{ name: "M1", input: 256 }]);
    expect(withCell(rows, 0, of("input"), NaN)).toEqual([{ name: "M1", input: 0, up: 2 }]);
    expect(withCell(rows, 0, of("name"), "")).toEqual([{ name: "", input: 256, up: 2 }]);
    expect(withCell([{ to: "S", inverted: true }], 0, of("inverted"), false)).toEqual([{ to: "S" }]);
  });

  it("gives new rows names that nobody has", () => {
    expect(freshRow("tracks", [{ name: "T2" }], plan).name).toBe("T3");
    expect(freshRow("carriers", [], plan)).toEqual({ name: "W1", track: "A", at: 0 });
  });

  it("says what cannot work", () => {
    expect(faultsOf(plan)).toEqual([]);
    const bad: PlantPlan = {
      ...plan,
      tracks: [{ name: "A", length: 0, drive: "M9", stops: [{ at: 3, open: "TRUE" }], exits: [{ to: "C" }] }, { name: "A", length: 1, drive: "" }],
      carriers: [{ name: "W1", track: "Z", at: 0 }],
    };
    expect(faultsOf(bad).map((f) => `${f.list} ${f.row}`)).toEqual(["tracks 1", "tracks 0", "tracks 0", "tracks 0", "tracks 0", "carriers 0"]);
  });
});
