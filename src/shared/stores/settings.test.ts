import { describe, expect, it } from "vitest";
import { DEFAULT_SETTINGS, readSettings } from "./settings.svelte";

describe("the settings of the application", () => {
  it("protect the work when nothing was chosen yet", () => {
    expect(readSettings(null)).toEqual(DEFAULT_SETTINGS);
    expect([DEFAULT_SETTINGS.autoSave, DEFAULT_SETTINGS.recovery]).toEqual([true, true]);
  });
  it("keep what was chosen", () => {
    const own = { autoSave: false, autoSaveSeconds: 60, recovery: false, recoverySeconds: 30 };
    expect(readSettings(JSON.stringify(own))).toEqual(own);
  });
  it("fall back one by one for what is damaged", () => {
    expect(readSettings("{broken")).toEqual(DEFAULT_SETTINGS);
    expect(readSettings("null")).toEqual(DEFAULT_SETTINGS);
    expect(readSettings('{"autoSave":"no","autoSaveSeconds":0,"recoverySeconds":-1,"recovery":false}')).toEqual({ ...DEFAULT_SETTINGS, recovery: false });
  });
});
