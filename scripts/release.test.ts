import { describe, expect, it } from "vitest";
// @ts-expect-error: a plain script without types
import { assetName, latestJson } from "./release.mjs";

const at = { version: "2.0.0", notes: "n", date: "2026-01-01T00:00:00Z" };

describe("release files", () => {
  it("names files as GitHub will, and tells the Mac bundles apart", () => {
    expect(assetName("PLC Ladder Simulator Pro_2.0.0_x64-setup.exe", "2.0.0", null)).toBe(
      "PLC.Ladder.Simulator.Pro_2.0.0_x64-setup.exe",
    );
    expect(assetName("PLC Ladder.app.tar.gz.sig", "2.0.0", "aarch64")).toBe(
      "PLC.Ladder_2.0.0_aarch64.app.tar.gz.sig",
    );
  });

  it("lets a later computer add its packages to the same version", () => {
    const windows = latestJson(null, { ...at, signatures: { "a_2.0.0_x64-setup.exe": "w" } });
    const both = latestJson(windows, {
      ...at,
      date: "2026-02-02T00:00:00Z",
      signatures: { "a_2.0.0_aarch64.app.tar.gz": "m" },
    });
    expect(Object.keys(both.platforms).sort()).toEqual([
      "darwin-aarch64",
      "windows-x86_64",
      "windows-x86_64-nsis",
    ]);
    expect(both.pub_date).toBe(at.date);
    expect(both.platforms["darwin-aarch64"].url).toContain("/releases/download/v2.0.0/a_2.0.0_");
  });

  it("starts again for a new version", () => {
    const old = latestJson(null, { ...at, signatures: { "a.msi": "w" } });
    const next = latestJson(old, { ...at, version: "2.1.0", signatures: { "a.deb": "l" } });
    expect(Object.keys(next.platforms)).toEqual(["linux-x86_64-deb"]);
  });
});
