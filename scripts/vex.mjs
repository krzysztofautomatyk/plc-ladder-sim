/**
 * Why the accepted advisories do not affect the application, as VEX in the CycloneDX format. The source is
 * src-tauri/.cargo/audit.toml, so there is one list for `cargo audit` and for the list of parts of a release.
 */

/** `text` is audit.toml: an ID with the comment above it. */
export function accepted(text) {
  const out = [];
  let notes = [];
  for (const line of text.slice(text.indexOf("ignore = [")).split("\n")) {
    const note = /^\s*# ?(.*)$/.exec(line)?.[1];
    if (note !== undefined) {
      notes.push(note.trim());
      continue;
    }
    const id = /^\s*"([A-Z]+-[\w-]+)"/.exec(line)?.[1];
    if (id) {
      const all = notes.join(" ").replace(/\s+/g, " ");
      const part = (name) => new RegExp(`${name}: (.*?)(?= (?:Fix|Reason|Review): |$)`).exec(all)?.[1] ?? "";
      // The first words are the crate and its version.
      const [, name, version] = /^([\w-]+) (\d[\w.+-]*)/.exec(all) ?? [];
      if (!name || !part("Reason")) throw new Error(`audit.toml: ${id} needs "crate version" and "Reason:" above it`);
      out.push({ id, name, version, fix: part("Fix"), reason: part("Reason") });
    }
    notes = [];
  }
  return out;
}

/** The part `vulnerabilities` of the SBOM. An entry whose crate is gone does not belong into it. */
export function vex(list, components) {
  return list.flatMap(({ id, name, version, fix, reason }) => {
    const ref = `pkg:cargo/${name}@${version}`;
    if (!components.some((c) => c["bom-ref"] === ref)) return [];
    return [
      {
        id,
        source: { name: "RustSec", url: `https://rustsec.org/advisories/${id}.html` },
        // The code is in the application, and nothing calls it.
        analysis: { state: "not_affected", justification: "code_not_reachable", detail: reason },
        ...(fix ? { recommendation: fix } : {}),
        affects: [{ ref }],
      },
    ];
  });
}
