/**
 * Steps and transitions as each other's neighbours, from left to right. The branches of the file say
 * nothing more: several transitions behind a step are alternatives, several steps behind a transition
 * run at the same time.
 */
import type { MirrorSequence } from "../../../shared/types/mirror";

/** What follows, by key: `S1` gives `T1`, `T2`. */
export type Ways = Map<string, string[]>;

export const isStep = (key: string) => key.startsWith("S");
export const numberOf = (key: string) => Number(key.slice(1));

export function waysOf(q: MirrorSequence): Ways {
  const raw = new Map<string, string[]>();
  for (const [a, b] of q.links) raw.set(a, [...(raw.get(a) ?? []), b]);
  const next: Ways = new Map([...q.steps.map((s) => `S${s.number}`), ...q.transitions.map((t) => `T${t.number}`)].map((k) => [k, []]));
  for (const [key, out] of next) {
    const seen = new Set<string>();
    const look = (at: string) => {
      for (const to of raw.get(at) ?? []) {
        if (seen.has(to)) continue;
        seen.add(to);
        if (to.startsWith("B")) look(to);
        else if (next.has(to) && isStep(to) !== isStep(key)) out.push(to);
      }
    };
    look(key);
  }
  return next;
}

export function backOf(next: Ways): Ways {
  const back: Ways = new Map([...next.keys()].map((k) => [k, []]));
  for (const [from, all] of next) for (const to of all) back.get(to)?.push(from);
  return back;
}

/** Writes the ways back. The leftmost alternative is asked first, and the CPU goes by the order of the list. */
export function withWays(q: MirrorSequence, next: Ways): MirrorSequence {
  const steps = q.steps.map((s) => `S${s.number}`);
  let ways = q.transitions.map((t) => `T${t.number}`);
  for (const s of steps) {
    const own = next.get(s) ?? [];
    if (own.length < 2) continue;
    const places = ways.flatMap((t, i) => (own.includes(t) ? [i] : []));
    ways = [...ways];
    places.forEach((at, i) => (ways[at] = own[i]!));
  }
  const links = [...steps, ...ways].flatMap((from) => (next.get(from) ?? []).map((to): [string, string] => [from, to]));
  const byKey = new Map(q.transitions.map((t) => [`T${t.number}`, t]));
  return { ...q, transitions: ways.map((k) => byKey.get(k)!), links };
}

/** All that can be reached from the initial steps. */
export function reached(q: MirrorSequence, next = waysOf(q)): Set<string> {
  const seen = new Set<string>();
  const wait = q.steps.filter((s) => s.init).map((s) => `S${s.number}`);
  for (let key = wait.pop(); key; key = wait.pop()) {
    if (seen.has(key)) continue;
    seen.add(key);
    wait.push(...(next.get(key) ?? []));
  }
  return seen;
}
