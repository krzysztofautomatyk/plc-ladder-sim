/** What the instruction card and the empty box find: instructions and blocks of the project. */
import { mirror } from "../../mirror/mirror.svelte";
import type { MirrorItem } from "../../../shared/types/mirror";
import { INSTRUCTIONS, type Instruction } from "../model/instructions";

const fold = (text: string) => text.toLowerCase().normalize("NFD").replace(/\p{M}/gu, "").replace(/ł/g, "l");
/** Other names that people look for. */
const ALSO: Record<string, string> = { A: "and i", O: "or lub", X: "xor", Coil: "= cewka", NegCoil: "/= cewka", SCoil: "set s cewka", RCoil: "reset r cewka", Contact: "no nc styk", Eq: "=", Convert: "convert", Jump: "jump skok", Return: "return ret" };

export function instructions(ladder: boolean, text = ""): Instruction[] {
  const wanted = fold(text.trim());
  const fits = INSTRUCTIONS().filter((i) => !i.only || i.only === (ladder ? "LAD" : "FBD"));
  if (!wanted) return fits;
  const rank = (i: Instruction) => {
    const names = [i.title, i.name].map(fold);
    if (names.some((n) => n === wanted)) return 0;
    if (names.some((n) => n.startsWith(wanted))) return 1;
    if (`${ALSO[i.name] ?? ""} `.split(" ").some((w) => w && w.startsWith(wanted))) return 2;
    if (names.some((n) => n.includes(wanted)) || fold(i.about).includes(wanted)) return 3;
    return 9;
  };
  return fits.map((i) => ({ i, at: rank(i) })).filter(({ at }) => at < 9).sort((a, b) => a.at - b.at).map(({ i }) => i);
}

export function blocks(text = "", most = 200): MirrorItem[] {
  const wanted = fold(text.trim());
  return [...mirror.byName.values()]
    .filter((i) => (i.kind === "block" || i.kind === "system") && ["FB", "FC"].includes(i.class ?? "") && fold(i.name).includes(wanted))
    .sort((a, b) => a.name.localeCompare(b.name, undefined, { numeric: true }))
    .slice(0, most);
}

const LAD: Record<string, string> = { Not: "–|NOT|–", Coil: "–( )–", NegCoil: "–(/)–", SCoil: "–(S)–", RCoil: "–(R)–", PContact: "–|P|–", NContact: "–|N|–", PCoil: "–(P)–", NCoil: "–(N)–" };
const FBD: Record<string, string> = { A: "&", O: ">=1", X: "X", Coil: "=", NegCoil: "/=", SCoil: "S", RCoil: "R", PCoil: "P=", NCoil: "N=" };

/** An instruction in one line: its sign in the network, and its name when the sign is not the name. */
export function signOf(what: Instruction, ladder: boolean): { sign: string; name: string } {
  const drawn = what.name === "Contact" ? (what.negated ? "–|/|–" : "–| |–") : (ladder ? LAD : FBD)[what.name];
  // The title of a coil or gate repeats the sign in brackets.
  const name = what.title.replace(/\s*(\([^A-Z]*[SRPN]?\)|\|[PN]\|)$/, "").replace(/^(?:&|>=1|X) \((\w+)\)$/, "$1");
  return drawn ? { sign: drawn, name: name === drawn ? "" : name } : { sign: what.title, name: "" };
}
