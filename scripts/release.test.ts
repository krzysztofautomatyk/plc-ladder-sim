import { describe, expect, it } from "vitest";
// @ts-expect-error: a plain script without types
import { assetName, authenticode, holds, latestJson, missingSystems, platformsOf, sending, signedVersion } from "./release.mjs";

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

  it("sees when another computer has overwritten the announcement", () => {
    const mine = { "a_2.0.0_x64-setup.exe": "w", "a_2.0.0_x64-offline-setup.exe": "o" };
    const both = latestJson(latestJson(null, { ...at, signatures: { "a.AppImage": "l" } }), { ...at, signatures: mine });
    expect(holds(both, mine)).toBe(true);
    expect(holds(latestJson(null, { ...at, signatures: { "a.AppImage": "l" } }), mine)).toBe(false);
    expect(holds(null, mine)).toBe(false);
  });

  it("takes the command of the certificate from the computer that builds", () => {
    expect(authenticode(undefined, "win32")).toEqual([]);
    expect(authenticode("signtool %1", "linux")).toEqual([]);
    expect(authenticode('"C:/Program Files/sign.exe" -a "my account" %1', "win32")).toEqual([
      { bundle: { windows: { signCommand: { cmd: "C:/Program Files/sign.exe", args: ["-a", "my account", "%1"] } } } },
    ]);
    expect(() => authenticode("signtool file.exe", "win32")).toThrow("%1");
  });

  it("starts again for a new version", () => {
    const old = latestJson(null, { ...at, signatures: { "a.msi": "w" } });
    const next = latestJson(old, { ...at, version: "2.1.0", signatures: { "a.deb": "l" } });
    expect(Object.keys(next.platforms)).toEqual(["linux-x86_64-deb"]);
  });
});

describe("what a release must not do", () => {
  it("tells which systems would find no update", () => {
    const signatures = { "a-setup.exe": "w", "a_aarch64.app.tar.gz": "m", "a.AppImage": "l" };
    const latest = latestJson(null, { ...at, signatures });
    expect(missingSystems(latest)).toEqual(["darwin-x86_64"]);
    expect(missingSystems(null)).toHaveLength(4);
    expect(platformsOf("a_2.0.0_x64-offline-setup.exe")).toEqual([]);
  });

  it("reads the version out of the signature", () => {
    const file = (comment: string) => Buffer.from(`untrusted comment: x\nAAAA\ntrusted comment: ${comment}\nBBBB\n`).toString("base64");
    expect(signedVersion(file("timestamp:1\tfile:a.exe\tversion:2.0.0"))).toBe("2.0.0");
    expect(signedVersion(file("timestamp:1\tfile:a.exe"))).toBeNull();
  });

  it("never changes a file that is published", () => {
    const assets = [{ name: "a.exe", digest: "sha256:11" }];
    expect(sending({ isDraft: false, assets }, "b.exe", "22")).toBe("send");
    expect(sending({ isDraft: false, assets }, "a.exe", "11")).toBe("skip");
    expect(sending({ isDraft: true, assets }, "a.exe", "22")).toBe("send");
    expect(() => sending({ isDraft: false, assets }, "a.exe", "22")).toThrow("published already");
  });
});
