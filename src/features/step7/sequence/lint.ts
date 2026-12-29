/** What would go wrong in a sequence, told while one builds it. */
import { t } from "../../../shared/i18n/index.svelte";
import type { MirrorSequence } from "../../../shared/types/mirror";
import { headOf, KINDS, EVENTS } from "./actions";
import { backOf, reached, waysOf } from "./chain";

export interface Fault {
  key: string;
  text: string;
  /** It runs, but perhaps not as it is meant. */
  mild?: boolean;
}

export function lintSequence(q: MirrorSequence): Fault[] {
  const out: Fault[] = [];
  const next = waysOf(q);
  const back = backOf(next);
  const live = reached(q, next);
  const inits = q.steps.filter((s) => s.init);
  if (!inits.length) out.push({ key: "", text: t("Żaden krok nie jest początkowy, więc sekwencja nie ruszy.") });
  const names = new Map<string, string>();
  for (const [key, name] of [...q.steps.map((s) => [`S${s.number}`, s.name]), ...q.transitions.map((x) => [`T${x.number}`, x.name])] as [string, string][]) {
    const twin = names.get(name.toLowerCase());
    if (twin) out.push({ key, text: t("{0} ma tę samą nazwę co {1}.", key, twin) });
    names.set(name.toLowerCase(), key);
  }
  for (const s of q.steps) {
    const key = `S${s.number}`;
    if (!live.has(key) && inits.length) out.push({ key, text: t("Do kroku {0} nic nie prowadzi.", s.name), mild: true });
    if (!next.get(key)!.length) out.push({ key, text: t("Za krokiem {0} nie ma przejścia: sekwencja tu zostanie.", s.name), mild: true });
    const blank = !s.conditions.some(([kind, g]) => kind === "Interlock" && (g.parts.length > 1 || Object.keys(g.parts[0]?.reads ?? {}).length));
    s.actions.forEach(([head, text], i) => {
      const h = headOf(head);
      const what = KINDS()[h.kind];
      const say = (said: string, mild = false) => out.push({ key, text: `${s.name}, ${t("akcja {0}", i + 1)}: ${said}`, ...(mild ? { mild } : {}) });
      if (!what) return say(t("nieznany kwalifikator {0}", h.kind));
      if (!EVENTS().some(([e]) => e === h.event)) say(t("nieznane zdarzenie {0}", h.event));
      if (!text.trim()) return say(t("brakuje zmiennej"));
      if (what.event === "must" && !h.event) say(t("{0} potrzebuje zdarzenia, na przykład S1", h.kind));
      if (what.event === "never" && h.event) say(t("{0} działa bez zdarzenia", h.kind));
      if (h.interlock && ["S0", "V0", "L0", "L1"].includes(h.event)) say(t("z blokadą (C) działają tylko zdarzenia S1, V1 i A1"));
      if (what.time && !text.includes(",")) say(t("brakuje czasu, na przykład „, T#5s”"));
      if (/^O(N|FF)$/.test(h.kind) && !/^S_ALL$/i.test(text.trim()) && !q.steps.some((x) => [x.name.toLowerCase(), `s${x.number}`].includes(text.trim().replace(/^#/, "").toLowerCase()))) say(t("nie ma kroku {0}", text.trim()));
      if (h.interlock && blank) say(t("blokada (C) nie ma warunku"), true);
    });
  }
  for (const x of q.transitions) {
    const key = `T${x.number}`;
    if (!back.get(key)!.length) out.push({ key, text: t("Przed przejściem {0} nie ma kroku, więc nigdy nie zadziała.", x.name) });
    const open = !x.graph?.parts.length || (x.graph.parts.length === 1 && !Object.keys(x.graph.parts[0]!.reads ?? {}).length);
    if (x.graph?.parts.length && !x.graph.parts.some((p) => p.name === "TrCoil")) out.push({ key, text: t("Warunek {0} nie ma cewki przejścia.", x.name) });
    if (open) out.push({ key, text: t("Przejście {0} nie ma warunku: krok przed nim trwa jeden cykl.", x.name), mild: true });
    for (const s of back.get(key)!) {
      const all = next.get(s)!;
      if (open && all.length > 1 && all.indexOf(key) < all.length - 1) out.push({ key, text: t("Przejście {0} jest zawsze spełnione, więc gałęzie po jego prawej nigdy nie ruszą.", x.name) });
    }
    for (const s of next.get(key)!) if (back.get(key)!.includes(s)) out.push({ key, text: t("Przejście {0} wraca do kroku tuż przed nim. TIA Portal na to nie pozwala.", x.name) });
  }
  return out;
}
