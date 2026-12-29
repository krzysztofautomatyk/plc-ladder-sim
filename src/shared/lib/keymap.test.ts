import { describe, expect, it } from "vitest";
import { combosOf, comboOf, commandFor, DEFAULTS, readChanges, refused, writeCombo, type CommandId } from "./keymap";
import type { Os } from "./keys";

const SYSTEMS: Os[] = ["mac", "windows", "linux"];
const ids = Object.keys(DEFAULTS) as CommandId[];
const press = (key: string, code: string, held = "") => ({
  key,
  code,
  ctrlKey: held.includes("c"),
  altKey: held.includes("a"),
  shiftKey: held.includes("s"),
  metaKey: held.includes("m"),
});

describe("the shortcuts of each system", () => {
  it.each(SYSTEMS)("gives every default of %s to one command, and none is refused", (os) => {
    const all = ids.flatMap((id) => DEFAULTS[id][os]);
    expect(new Set(all).size).toBe(all.length);
    expect(all.filter((combo) => refused(combo, os))).toEqual([]);
  });

  it("starts and stops the PLC with the keys that are usual there", () => {
    const shown = SYSTEMS.map((os) => [DEFAULTS.start[os][0]!, DEFAULTS.stop[os][0]!].map((c) => writeCombo(c, os)));
    expect(shown).toEqual([["⌘R", "⇧⌘R"], ["F5", "Shift+F5"], ["F5", "Shift+F5"]]);
  });
});

describe("a pressed key", () => {
  it("is read with its modifiers in one order", () => {
    expect(comboOf(press("S", "KeyS", "cs"))).toBe("Ctrl+Shift+S");
    expect(comboOf(press("z", "KeyZ", "ms"))).toBe("Shift+Meta+Z");
    expect(comboOf(press("F5", "F5"))).toBe("F5");
    expect(comboOf(press(" ", "Space", "c"))).toBe("Ctrl+Space");
  });
  it("is the same key when Alt, Shift or another alphabet changes the character", () => {
    expect(comboOf(press("ß", "KeyS", "am"))).toBe("Alt+Meta+S");
    expect(comboOf(press("ы", "KeyS", "c"))).toBe("Ctrl+S");
    expect(comboOf(press("!", "Digit1", "cs"))).toBe("Ctrl+Shift+1");
  });
  it("follows the letter on the key, not its place", () => {
    expect(comboOf(press("z", "KeyY", "c"))).toBe("Ctrl+Z");
  });
  it("is nothing for a modifier alone and for AltGr", () => {
    expect(comboOf(press("Control", "ControlLeft", "c"))).toBeNull();
    expect(comboOf({ ...press("ś", "KeyS", "ca"), getModifierState: (m: string) => m === "AltGraph" })).toBeNull();
  });
  it("is written as the system does it", () => {
    expect(writeCombo("Ctrl+Alt+Shift+Meta+K", "mac")).toBe("⌃⌥⇧⌘K");
    expect(writeCombo("Ctrl++", "windows")).toBe("Ctrl++");
    expect(writeCombo("Alt+Shift+ArrowUp", "linux")).toBe("Alt+Shift+↑");
  });
});

describe("what cannot be a shortcut", () => {
  it("is a key that types text", () => {
    expect(refused("N", "windows")).toBe("modifier");
    expect(refused("Shift+N", "linux")).toBe("modifier");
    expect(refused("Alt+S", "mac")).toBe("modifier");
    expect(refused("Ctrl+Alt+S", "windows")).toBe("modifier");
  });
  it("is what the editor or the system uses", () => {
    expect(refused("Ctrl+C", "windows")).toBe("taken");
    expect(refused("Meta+Q", "mac")).toBe("taken");
    expect(refused("Alt+F4", "windows")).toBe("taken");
    expect(refused("F2", "linux")).toBe("taken");
    expect(refused("Alt+ArrowUp", "linux")).toBe("taken");
  });
  it("leaves the rest to the user", () => {
    expect(refused("F9", "mac")).toBeNull();
    expect(refused("Ctrl+R", "mac")).toBeNull();
    expect(refused("Ctrl+C", "mac")).toBeNull();
  });
});

describe("the choice of the user", () => {
  it("replaces all defaults of the command and can take the shortcut away", () => {
    expect(combosOf("redo", "windows", {})).toEqual(["Ctrl+Y", "Ctrl+Shift+Z"]);
    expect(combosOf("redo", "windows", { redo: "F9" })).toEqual(["F9"]);
    expect(combosOf("start", "windows", { start: "" })).toEqual([]);
  });
  it("wins over a default of another command", () => {
    expect(commandFor("F5", "windows", { save: "F5" })).toBe("save");
    expect(combosOf("start", "windows", { save: "F5" })).toEqual([]);
  });
  it("is read from what was saved without what is wrong in it", () => {
    const saved = { start: "F9", stop: "F9", save: "S", open: 5, unknown: "F8", undo: "", redo: "" };
    expect(readChanges(saved, "windows")).toEqual({ start: "F9", undo: "", redo: "" });
    expect(readChanges(null, "mac")).toEqual({});
  });
});
