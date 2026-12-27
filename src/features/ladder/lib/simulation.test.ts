import { describe, expect, it } from "vitest";
import type { ForceRecord, LadderElement } from "../../../shared/lib/types";
import {
  elementForceMatches,
  elementIsForced,
  forceForAddress,
  forceTarget,
  quickBitField,
  simulationFields,
} from "./simulation";

describe("ladder simulation helpers", () => {
  it("maps coils/contacts to bit addresses and FBs to registers", () => {
    const coil: LadderElement = {
      type: "coil",
      id: "q",
      address: { area: "coil", index: 5 },
    };
    expect(quickBitField(coil)?.address).toEqual({ area: "coil", index: 5 });

    const math: LadderElement = {
      type: "math",
      id: "m",
      op: "add",
      a: { area: "holding", index: 0 },
      b: { area: "holding", index: 1 },
      dest: { area: "holding", index: 2 },
    };
    expect(simulationFields(math).map((f) => f.address)).toEqual([
      { area: "holding", index: 0 },
      { area: "holding", index: 1 },
      { area: "holding", index: 2 },
    ]);
    expect(quickBitField(math)).toBeNull();
  });

  it("exposes timer/counter live banks and bit-like Q values", () => {
    const timer: LadderElement = {
      type: "ton",
      id: "t",
      timer_index: 2,
      preset_ms: 500,
      done_address: { area: "coil", index: 0 },
    };
    const timerFields = simulationFields(timer);
    expect(timerFields.map((f) => f.key)).toEqual(["et", "q", "done"]);
    expect(timerFields[0].address).toEqual({ area: "holding", index: 2048 + 4 });
    expect(timerFields[1].address).toEqual({ area: "holding", index: 2048 + 5 });
    expect(timerFields[1].bitLike).toBe(true);

    const counter: LadderElement = {
      type: "ctu",
      id: "c",
      preset: 5,
      counter_index: 1,
      done_address: { area: "coil", index: 1 },
      reset_address: { area: "coil", index: 2 },
    };
    const counterFields = simulationFields(counter);
    expect(counterFields.map((f) => f.key)).toEqual(["cv", "q", "done", "reset"]);
    expect(counterFields[0].address).toEqual({ area: "holding", index: 3072 + 2 });
  });

  it("builds force targets with bit-level word forcing", () => {
    expect(forceTarget({ area: "coil", index: 1 })).toEqual({
      area: "coil",
      index: 1,
      bit: null,
    });
    expect(forceTarget({ area: "holding", index: 20, bit: 3 })).toEqual({
      area: "holding",
      index: 20,
      bit: 3,
    });
    expect(forceTarget({ area: "holding", index: 20 })).toEqual({
      area: "holding",
      index: 20,
      bit: null,
    });
  });

  it("matches active forces to an element and releasing it clears all fields", () => {
    const move: LadderElement = {
      type: "move",
      id: "mv",
      source: { area: "holding", index: 10 },
      dest: { area: "holding", index: 11 },
    };
    const forces: ForceRecord[] = [
      { area: "holding", index: 10, bit: null, value: 42 },
      { area: "coil", index: 0, bit: null, value: 1 },
    ];
    expect(forceForAddress(forces, { area: "holding", index: 10 })).toBe(forces[0]);
    expect(elementIsForced(move, forces)).toBe(true);
    expect(elementForceMatches(move, forces)).toEqual([forces[0]]);

    const coil: LadderElement = {
      type: "coil",
      id: "q",
      address: { area: "coil", index: 0 },
    };
    expect(elementIsForced(coil, forces)).toBe(true);
    expect(elementIsForced(move, [forces[1]])).toBe(false);
  });
});
