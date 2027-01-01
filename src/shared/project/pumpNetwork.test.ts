/** `programs/siec_pompowni.plcproj` opens in the editor as it is; how it works is tested in Rust. */
import { readFileSync } from "node:fs";
import { expect, it } from "vitest";
import { lintPrograms } from "../ladder/ladderLint";
import { parseVarString } from "../ladder/address/addressFormat";
import { flattenProjectPrograms } from "./projectPrograms";
import { parseProjectFile } from "./watchTables";

const { project, error } = parseProjectFile(readFileSync("programs/siec_pompowni.plcproj", "utf8"));

it("is a whole project: Main calls eight stations and the network", () => {
  expect(error).toBeUndefined();
  const programs = project!.programs!;
  expect(programs.map((p) => p.name)).toHaveLength(10);
  expect(programs[0]!.calls).toEqual(programs.slice(1).map((p) => p.id));
  const flat = flattenProjectPrograms(programs, project!.name);
  expect(flat.errors).toEqual([]);
  expect(lintPrograms(programs, project!.memoryConfig)).toEqual([]);
  expect(flat.program!.rungs).toHaveLength(programs.reduce((n, p) => n + p.program.rungs.length, 0));
});

it("explains every network and has a tag for everything in the Watch tables", () => {
  const tags = new Map(project!.tags.map((t) => [t.id, t]));
  expect(tags.size).toBe(project!.tags.length);
  expect(new Set(project!.tags.map((t) => t.name)).size).toBe(tags.size);
  for (const unit of project!.programs!) for (const rung of unit.program.rungs) expect(rung.comment.length, rung.id).toBeGreaterThan(5);
  const items = project!.watchTables.flatMap((t) => t.sections.flatMap((s) => s.items));
  expect(items.length).toBeGreaterThan(300);
  for (const item of items) {
    const at = parseVarString(item.address)!.address;
    expect(tags.get(item.tagId!), item.address).toMatchObject({ area: at.area, index: at.index });
  }
});
