import { expect, it } from "vitest";
// @ts-expect-error: a plain script without types
import { lockSums, sbom } from "./sbom.mjs";

it("names every part once, with the sum of the package", () => {
  const sums = lockSums('version = 4\n\n[[package]]\nname = "zip"\nversion = "9.0.0"\nsource = "x"\nchecksum = "ab12"\n\n[[package]]\nname = "own"\nversion = "1.0.0"\n');
  expect([...sums]).toEqual([["zip 9.0.0", "ab12"]]);
  const packages = [
    { name: "zip", version: "9.0.0", license: "MIT", url: "https://a" },
    { name: "@ibm/plex-sans", version: "2.0.0", license: "OFL-1.1", url: "" },
    { name: "signs", version: "2026", license: "CC0-1.0", url: "" },
  ];
  const npmLock = { packages: { "node_modules/@ibm/plex-sans": { version: "2.0.0" } } };
  const bom = sbom({ packages, version: "1.0.0", date: "2026-01-01T00:00:00Z", sums, npmLock });
  expect(bom.components.map((c: { purl?: string }) => c.purl)).toEqual(["pkg:cargo/zip@9.0.0", "pkg:npm/%40ibm/plex-sans@2.0.0", undefined]);
  expect(bom.components[0].hashes).toEqual([{ alg: "SHA-256", content: "ab12" }]);
  expect(bom.serialNumber).toMatch(/^urn:uuid:[0-9a-f]{8}-[0-9a-f]{4}-5[0-9a-f]{3}-8[0-9a-f]{3}-[0-9a-f]{12}$/);
});
