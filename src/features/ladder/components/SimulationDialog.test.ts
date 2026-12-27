import { describe, expect, it, vi } from "vitest";
import { render } from "svelte/server";
import type { LadderElement } from "../../../shared/lib/types";
import SimulationDialog from "./SimulationDialog.svelte";

describe("SimulationDialog", () => {
  it("lists register fields for a MOVE block with force controls", () => {
    const element: LadderElement = {
      type: "move",
      id: "mv",
      source: { area: "holding", index: 10 },
      dest: { area: "holding", index: 11 },
    };
    const html = render(SimulationDialog, {
      props: { element, onClose: vi.fn() },
    }).body.replace(/<!--.*?-->/g, "");

    expect(html).toContain("Symulacja — MOVE");
    expect(html).toContain("R10");
    expect(html).toContain("R11");
    expect(html).toContain("Wymuś");
    expect(html).toContain('role="dialog"');
  });

  it("shows timer ET/Q rows and a preset note for TON", () => {
    const element: LadderElement = {
      type: "ton",
      id: "t",
      timer_index: 2,
      preset_ms: 500,
      done_address: { area: "coil", index: 0 },
    };
    const html = render(SimulationDialog, {
      props: { element, onClose: vi.fn() },
    }).body.replace(/<!--.*?-->/g, "");

    expect(html).toContain("Symulacja — TON");
    expect(html).toContain("TV2");
    expect(html).toContain("T2");
    expect(html).toContain("Q0");
    expect(html).toContain("PT 500 ms");
    expect(html).toContain("Preset PT/PV");
  });
});
