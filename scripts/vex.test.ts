import { readFileSync } from "node:fs";
import { expect, it } from "vitest";
// @ts-expect-error: a plain script without types
import { open } from "./advisories.mjs";
// @ts-expect-error: a plain script without types
import { accepted, vex } from "./vex.mjs";

const TOML = `# head
[advisories]
ignore = [
    # git2 0.21.0, unsound.
    # Fix: 0.22.0. There macOS
    #   takes OpenSSL.
    # Reason: only \`x\` is affected,
    #   and nothing calls it.
    # Review: later.
    "RUSTSEC-2026-0706",
]
`;
const ref = "pkg:cargo/git2@0.21.0";

it("says why an accepted advisory does not matter", () => {
  const list = accepted(TOML);
  expect(list).toEqual([{ id: "RUSTSEC-2026-0706", name: "git2", version: "0.21.0", fix: "0.22.0. There macOS takes OpenSSL.", reason: "only `x` is affected, and nothing calls it." }]);
  expect(vex(list, [{ "bom-ref": ref }])[0]).toMatchObject({ id: "RUSTSEC-2026-0706", analysis: { state: "not_affected" }, affects: [{ ref }] });
  expect(vex(list, [])).toEqual([]);
  expect(() => accepted(TOML.replace("Reason", "Because"))).toThrow("Reason");
});

it("reads every entry of the real list, for a version that is in use", () => {
  const text = readFileSync("src-tauri/.cargo/audit.toml", "utf8");
  const lock = readFileSync("src-tauri/Cargo.lock", "utf8").replaceAll("\r\n", "\n");
  const list = accepted(text.replaceAll("\r\n", "\n"));
  expect(list).toHaveLength((text.match(/^\s*"[A-Z]+-/gm) ?? []).length);
  for (const { name, version } of list) expect(lock, name).toContain(`name = "${name}"\nversion = "${version}"`);
});

it("tells only what is not explained", () => {
  const bom = { components: [{ purl: ref }, { name: "a drawing" }, { purl: "pkg:cargo/zip@9.0.0" }], vulnerabilities: vex(accepted(TOML), [{ "bom-ref": ref }]) };
  const answers = [{ vulns: [{ id: "RUSTSEC-2026-0706" }] }, { vulns: [{ id: "RUSTSEC-2027-0001" }] }];
  expect(open(bom, answers)).toEqual(["pkg:cargo/zip@9.0.0: https://osv.dev/RUSTSEC-2027-0001"]);
  expect(open(bom, [{}, {}])).toEqual([]);
});
