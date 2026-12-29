/** The call of a block, written out with all its parameters. `§` is where one goes on writing. */
import type { MirrorItem } from "../../../shared/types/mirror";
import { quoted } from "../../mirror/data/dbTree";
import type { Code } from "./codeText";

export function callText(item: MirrorItem, instance: string, language: Code): string {
  const of = (...names: string[]) => (item.body?.sections ?? []).filter((s) => names.includes(s.name)).flatMap((s) => s.members.filter((m) => m.type !== "Void"));
  const back = of("Return");
  const stl = language === "STL";
  // The type stands where the value is to come, as TIA Portal does it.
  const gap = (type: string) => `_${type.replace(/^Array.*/i, "array").replace(/[^\p{L}\d_]/gu, "").toLowerCase()}_`;
  const pins = [
    ...of("Input", "InOut").map((m) => [quoted(m.name), ":=", gap(m.type)]),
    ...of("Output").map((m) => [quoted(m.name), stl ? ":=" : "=>", gap(m.type)]),
    ...(stl ? back.map((m) => [quoted(m.name), ":=", gap(m.type)]) : []),
  ];
  if (stl) return [`CALL "${item.name}"${instance ? ` , ${instance}` : ""}`, ...pins.map((p, i) => `     ${p[0]} := ${i ? "" : "§"}${p[2]}`)].join("\n");
  const name = instance || `"${item.name}"`;
  return `${back.length ? "§ := " : ""}${name}(${pins.map((p, i) => `${p[0]} ${p[1]} ${i || back.length ? "" : "§"}${p[2]}`).join(",\n    ")});`;
}
