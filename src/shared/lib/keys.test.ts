import { describe, expect, it } from "vitest";
import { detectOs, keysFor } from "./keys";

const press = (mods: Partial<{ ctrlKey: boolean; metaKey: boolean; altKey: boolean }>) => ({
  ctrlKey: false,
  metaKey: false,
  altKey: false,
  ...mods,
});

describe("shortcuts of each system", () => {
  it("knows the system from the platform name", () => {
    expect(detectOs("MacIntel")).toBe("mac");
    expect(detectOs("Win32")).toBe("windows");
    expect(detectOs("Linux x86_64")).toBe("linux");
  });

  it("writes Windows shortcuts", () => {
    const k = keysFor("windows");
    expect([k.withMod("S"), k.withModShift("S"), k.REDO_KEYS, k.DELETE_KEY, k.QUIT_KEYS]).toEqual([
      "Ctrl+S",
      "Ctrl+Shift+S",
      "Ctrl+Y",
      "Del",
      "Alt+F4",
    ]);
  });

  it("writes Linux shortcuts", () => {
    const k = keysFor("linux");
    expect([k.withMod("S"), k.REDO_KEYS, k.DELETE_KEY, k.QUIT_KEYS]).toEqual([
      "Ctrl+S",
      "Ctrl+Shift+Z",
      "Delete",
      "Ctrl+Q",
    ]);
  });

  it("writes Mac shortcuts", () => {
    const k = keysFor("mac");
    expect([k.withMod("S"), k.withModShift("S"), k.REDO_KEYS, k.DELETE_KEY, k.QUIT_KEYS]).toEqual([
      "⌘S",
      "⇧⌘S",
      "⇧⌘Z",
      "⌫",
      "⌘Q",
    ]);
  });

  it("takes only the modifier of the system, and never AltGr", () => {
    const win = keysFor("windows");
    expect(win.isMod(press({ ctrlKey: true }))).toBe(true);
    expect(win.isMod(press({ metaKey: true }))).toBe(false);
    expect(win.isMod(press({ ctrlKey: true, altKey: true }))).toBe(false);
    const mac = keysFor("mac");
    expect(mac.isMod(press({ metaKey: true }))).toBe(true);
    expect(mac.isMod(press({ ctrlKey: true }))).toBe(false);
  });
});
