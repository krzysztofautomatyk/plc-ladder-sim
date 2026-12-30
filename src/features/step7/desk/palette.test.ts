import { describe, expect, it } from "vitest";
import { instructions, signOf } from "./palette";

describe("an instruction in the list", () => {
  const signs = (ladder: boolean) => Object.fromEntries(instructions(ladder).map((i) => [`${i.name}${i.negated ? "-" : ""}`, signOf(i, ladder)]));
  it("has the sign that it has in the network", () => {
    const lad = signs(true);
    expect(lad.Contact).toEqual({ sign: "–| |–", name: "Styk zwierny" });
    expect(lad["Contact-"]).toEqual({ sign: "–|/|–", name: "Styk rozwierny" });
    expect(lad.Coil).toEqual({ sign: "–( )–", name: "Przypisanie" });
    expect(lad.SCoil).toEqual({ sign: "–(S)–", name: "Ustaw" });
    expect(lad.NegCoil).toEqual({ sign: "–(/)–", name: "Przypisanie z negacją" });
    expect(lad.PContact).toEqual({ sign: "–|P|–", name: "Styk zbocza narastającego" });
    expect(lad.TON).toEqual({ sign: "TON", name: "" });
    const fbd = signs(false);
    expect([fbd.A, fbd.O, fbd.Coil]).toEqual([{ sign: "&", name: "AND" }, { sign: ">=1", name: "OR" }, { sign: "=", name: "Przypisanie" }]);
  });
});
