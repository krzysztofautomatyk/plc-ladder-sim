/**
 * Changes of a sequence. Each one takes the block and gives the new one with what is chosen then, or
 * says in `why` what is in the way. Steps and transitions always follow each other.
 */
import { t } from "../../../shared/i18n/index.svelte";
import type { MirrorBody, MirrorGraph, MirrorMember, MirrorSequence } from "../../../shared/types/mirror";
import { localsOf } from "../model/operands";
import { renameIn } from "../model/rename";
import { backOf, isStep, numberOf, reached, waysOf, withWays, type Ways } from "./chain";
import { layoutChart } from "./chart";

export type Done = { body: MirrorBody; chosen: string[] } | { why: string };
type Step = MirrorSequence["steps"][number];
type Transition = MirrorSequence["transitions"][number];

const condition = (coil: string): MirrorGraph => ({ parts: [{ id: 21, name: coil, open: ["in"] }], wires: [] });

/** Steps and transitions have a place each in the instance. What was there stays as it is. */
function withPlaces(body: MirrorBody, sequence: MirrorSequence): MirrorBody {
  const wanted = new Map<string, string>([
    ...sequence.transitions.map((x): [string, string] => [x.name.toLowerCase(), "G7_TransitionPlus"]),
    ...sequence.steps.map((x): [string, string] => [x.name.toLowerCase(), "G7_StepPlus"]),
  ]);
  const names = new Map([...sequence.transitions, ...sequence.steps].map((x) => [x.name.toLowerCase(), x.name]));
  const own = (m: MirrorMember) => /^G7_(Step|Transition)/.test(m.type);
  return {
    ...body,
    sequence,
    sections: body.sections.map((s) => {
      if (s.name !== "Static") return s;
      const kept = s.members.filter((m) => !own(m) || wanted.has(m.name.toLowerCase()));
      const there = new Set(kept.map((m) => m.name.toLowerCase()));
      const fresh = [...wanted].filter(([k]) => !there.has(k)).map(([k, type]) => ({ name: names.get(k)!, type }));
      return kept.length === s.members.length && !fresh.length ? s : { ...s, members: [...kept, ...fresh] };
    }),
  };
}

/** The work on a copy of the ways; new steps and transitions are made on it. */
class Work {
  steps: Step[];
  transitions: Transition[];
  next: Ways;
  private taken: Set<string>;
  readonly body: MirrorBody;

  constructor(body: MirrorBody) {
    this.body = body;
    const q = body.sequence!;
    this.steps = [...q.steps];
    this.transitions = [...q.transitions];
    this.next = waysOf(q);
    this.taken = new Set([...localsOf(body), ...q.steps, ...q.transitions].map((x) => x.name.toLowerCase()));
  }
  get back(): Ways {
    return backOf(this.next);
  }
  free(name: string): string {
    let now = name;
    for (let n = 1; this.taken.has(now.toLowerCase()); n += 1) now = `${name}_${n}`;
    this.taken.add(now.toLowerCase());
    return now;
  }
  step(from?: Step): string {
    const number = Math.max(0, ...this.steps.map((s) => s.number)) + 1;
    const fresh: Step = from
      ? { ...from, number, init: false, name: this.free(from.name) }
      : { number, name: this.free(`Step${number}`), init: false, actions: [], conditions: [["Supervision", condition("SvCoil")], ["Interlock", condition("IlCoil")]] };
    this.steps.push(fresh);
    this.next.set(`S${number}`, []);
    return `S${number}`;
  }
  transition(from?: Transition): string {
    const number = Math.max(0, ...this.transitions.map((x) => x.number)) + 1;
    const language = this.transitions[0]?.language ?? "LAD";
    this.transitions.push(from ? { ...from, number, name: this.free(from.name) } : { number, name: this.free(`Trans${number}`), language, graph: condition("TrCoil") });
    this.next.set(`T${number}`, []);
    return `T${number}`;
  }
  make = (key: string) => (isStep(key) ? this.transition() : this.step());
  swap(from: string, old: string, now: string[]) {
    const all = this.next.get(from)!.flatMap((k) => (k === old ? now : [k]));
    this.next.set(from, [...new Set(all)]);
  }
  drop(key: string) {
    this.next.delete(key);
    for (const [k, all] of this.next) if (all.includes(key)) this.next.set(k, all.filter((x) => x !== key));
    if (isStep(key)) this.steps = this.steps.filter((s) => `S${s.number}` !== key);
    else this.transitions = this.transitions.filter((x) => `T${x.number}` !== key);
  }
  /** Puts a chain in behind `at`, or into the line from `at` to `to`. */
  splice(at: string, first: string, last: string, to?: string) {
    if (to) {
      this.swap(at, to, [first]);
      this.next.set(last, [...this.next.get(last)!, to]);
    } else {
      this.next.set(last, [...this.next.get(last)!, ...this.next.get(at)!]);
      this.next.set(at, [first]);
    }
  }
  done(...chosen: string[]): Done {
    const q = withWays({ ...this.body.sequence!, steps: this.steps, transitions: this.transitions }, this.next);
    return { body: withPlaces(this.body, q), chosen };
  }
}

/** A step and a transition behind what is chosen, or in the line between two. */
export function insertPair(body: MirrorBody, at: string, to?: string): Done {
  const w = new Work(body);
  if (!w.next.has(at)) return { why: t("Zaznacz krok albo przejście.") };
  const first = w.make(at);
  const last = w.make(first);
  w.next.set(first, [last]);
  w.splice(at, first, last, to);
  return w.done(isStep(first) ? first : last);
}

/** Only a step or only a transition, at an open end. */
export function insertOne(body: MirrorBody, at: string): Done {
  const w = new Work(body);
  if (!w.next.has(at)) return { why: t("Zaznacz krok albo przejście.") };
  if (w.next.get(at)!.length) return { why: t("Dalej już coś jest. Wstaw krok razem z przejściem.") };
  const fresh = w.make(at);
  w.next.set(at, [fresh]);
  return w.done(fresh);
}

/** One more way: behind a step an alternative, behind a transition one that runs at the same time. */
export function openBranch(body: MirrorBody, at: string): Done {
  const w = new Work(body);
  const now = w.next.get(at);
  if (!now) return { why: t("Zaznacz krok albo przejście.") };
  if (!isStep(at)) {
    const plan = layoutChart(body.sequence!);
    if (now.some((s) => plan.jumps.some((j) => j.from === at && j.to === s))) return { why: t("Za skokiem nie można otworzyć gałęzi równoległej. Wstaw najpierw krok.") };
    if (!now.length) w.next.set(at, [w.step()]);
  }
  const fresh = w.make(at);
  w.next.set(at, [...w.next.get(at)!, fresh]);
  return w.done(fresh);
}

/** Leads an end to a place that is there: a jump, a loop, or the end of a branch. */
export function lead(body: MirrorBody, from: string, to: string): Done {
  const w = new Work(body);
  const now = w.next.get(from);
  if (!now || !w.next.has(to) || from === to) return { why: t("Tych dwóch miejsc nie można połączyć.") };
  if (now.includes(to)) return { why: t("To połączenie już jest.") };
  let end = from;
  if (now.length > 1 || (now.length && isStep(from))) return { why: t("Stąd droga prowadzi już dalej.") };
  if (isStep(from) === isStep(to)) {
    // What has to be between is made.
    end = w.make(from);
    w.next.set(from, [end]);
  }
  w.next.set(end, [to]);
  return w.done(end);
}

/** The sequence ends behind this transition. */
export function finish(body: MirrorBody, at: string): Done {
  const w = new Work(body);
  if (isStep(at)) {
    if (w.next.get(at)?.length) return { why: t("Stąd droga prowadzi już dalej.") };
    const fresh = w.transition();
    w.next.set(at, [fresh]);
    return w.done(fresh);
  }
  w.next.set(at, []);
  return w.done(at);
}

/** Takes a step with its transition out and joins what was around it. False when that is not clear. */
function takeOut(w: Work, step: string): string | null {
  const [way, other] = w.next.get(step)!;
  if (!way || other || w.back.get(way)!.length !== 1) return null;
  const behind = w.next.get(way)!.filter((k) => k !== step);
  for (const p of w.back.get(step)!) if (p !== way) w.swap(p, step, behind);
  return way;
}

export function remove(body: MirrorBody, keys: Iterable<string>): Done {
  const w = new Work(body);
  const chosen = new Set(keys);
  // A transition goes with the step behind it when both are chosen, and only then the steps with theirs.
  const pair = (k: string) => !isStep(k) && w.next.get(k)?.length === 1 && chosen.has(w.next.get(k)![0]!);
  const all = [...chosen].sort((a, b) => Number(pair(b)) - Number(pair(a)) || a.localeCompare(b));
  const before = reached(body.sequence!, w.next);
  const inits = new Set(w.steps.filter((s) => s.init).map((s) => `S${s.number}`));
  let near = "";
  for (const key of all) {
    if (!w.next.has(key)) continue;
    const back = w.back.get(key)!;
    near = back[0] ?? near;
    if (isStep(key)) {
      if (w.steps.length === 1) return { why: t("Sekwencja musi mieć choć jeden krok.") };
      const after = w.next.get(key)!;
      const heir = after.flatMap((k) => w.next.get(k) ?? []).find((k) => k !== key);
      const way = takeOut(w, key);
      if (way) w.drop(way);
      else if (after.length > 1) {
        // The alternatives go up to the step before, when it had only this way.
        const [p] = back;
        const up = back.length === 1 ? w.back.get(p!)! : [];
        if (up.length !== 1 || w.next.get(up[0]!)!.length !== 1 || w.next.get(p!)!.length !== 1) return { why: t("Za tym krokiem rozchodzą się gałęzie. Usuń najpierw gałęzie.") };
        w.next.set(up[0]!, after);
        w.drop(p!);
        near = up[0]!;
      }
      w.drop(key);
      if (inits.delete(key) && !inits.size) {
        const now = heir && w.next.has(heir) ? heir : `S${Math.min(...w.steps.map((s) => s.number))}`;
        w.steps = w.steps.map((s) => (`S${s.number}` === now ? { ...s, init: true } : s));
        inits.add(now);
      }
    } else {
      const [step, other] = w.next.get(key)!;
      const alone = back.every((s) => w.next.get(s)!.length === 1);
      const full = step && !other && alone && w.back.get(step)!.length === 1 && !inits.has(step) ? w.steps.find((s) => `S${s.number}` === step) : undefined;
      if (full) {
        const blank = !full.actions.length && full.conditions.every(([, g]) => g.parts.length < 2 && !Object.keys(g.parts[0]?.reads ?? {}).length);
        if (!blank && !all.includes(step!)) return { why: t("Między krokami musi zostać przejście. Zaznacz także krok {0} i usuń oba.", full.name) };
        for (const s of back) w.next.set(s, w.next.get(step!)!);
        w.drop(step!);
      }
      w.drop(key);
    }
  }
  // What hung only on it goes along.
  const q = { ...body.sequence!, steps: w.steps };
  const now = reached(q, w.next);
  for (const key of before) if (w.next.has(key) && !now.has(key)) w.drop(key);
  return w.done(...(w.next.has(near) ? [near] : []));
}

/** Moves a step with its transition behind another place, or into a line. */
export function move(body: MirrorBody, key: string, at: string, to?: string): Done {
  const w = new Work(body);
  const no = { why: t("Tutaj nie można tego przenieść.") };
  const step = isStep(key) ? key : w.back.get(key)?.[0];
  if (!step || !w.next.has(at) || (to && !w.next.has(to))) return no;
  const way = w.next.get(step)![0];
  if ([at, to].some((k) => k === step || k === way)) return no;
  const reach = reached(body.sequence!, w.next).size;
  if (!takeOut(w, step)) return { why: t("Przenieść można krok, za którym jest jedno przejście.") };
  w.next.set(step, [way!]);
  w.next.set(way!, []);
  if (to && !w.next.get(at)!.includes(to)) return no;
  if (isStep(at)) {
    // The transition comes first here.
    w.next.set(step, []);
    w.next.set(way!, [step]);
    w.splice(at, way!, step, to);
  } else w.splice(at, step, way!, to);
  const done = w.done(step);
  if ("body" in done && reached(done.body.sequence!).size < reach) return no;
  return done;
}

/** One place to the left or right among its neighbours; the leftmost alternative is asked first. */
export function shift(body: MirrorBody, key: string, by: 1 | -1): Done {
  const w = new Work(body);
  for (const from of w.back.get(key) ?? []) {
    const all = [...w.next.get(from)!];
    const at = all.indexOf(key);
    if (all.length < 2 || at + by < 0 || at + by >= all.length) continue;
    [all[at], all[at + by]] = [all[at + by]!, all[at]!];
    w.next.set(from, all);
    return w.done(key);
  }
  return { why: t("Obok nie ma gałęzi, z którą można zamienić miejsce.") };
}

export interface Clip {
  steps: Step[];
  transitions: Transition[];
  next: [string, string[]][];
}
export function pick(body: MirrorBody, keys: ReadonlySet<string>): Clip | null {
  const q = body.sequence!;
  const next = waysOf(q);
  const clip = {
    steps: q.steps.filter((s) => keys.has(`S${s.number}`)),
    transitions: q.transitions.filter((x) => keys.has(`T${x.number}`)),
    next: [...keys].filter((k) => next.has(k)).map((k): [string, string[]] => [k, next.get(k)!.filter((n) => keys.has(n))]),
  };
  return clip.next.length ? clip : null;
}
export function paste(body: MirrorBody, clip: Clip, behind: string): Done {
  const w = new Work(body);
  if (!w.next.has(behind)) return { why: t("Zaznacz krok albo przejście.") };
  const now = new Map<string, string>();
  const names: [string, string][] = [];
  for (const s of clip.steps) {
    const key = w.step(s);
    now.set(`S${s.number}`, key);
    names.push([s.name, w.steps.at(-1)!.name]);
  }
  for (const x of clip.transitions) now.set(`T${x.number}`, w.transition(x));
  const ways = new Map(clip.next.map(([k, all]) => [now.get(k)!, all.map((n) => now.get(n)!)]));
  const targets = new Set([...ways.values()].flat());
  const firsts = [...ways.keys()].filter((k) => !targets.has(k));
  const lasts = [...ways.keys()].filter((k) => !ways.get(k)!.length);
  if (firsts.length !== 1 || lasts.length !== 1) return { why: t("Skopiowany kawałek musi mieć jeden początek i jeden koniec.") };
  for (const [k, all] of ways) w.next.set(k, all);
  let [first, last, at] = [firsts[0]!, lasts[0]!, behind];
  // It fits behind the other kind only.
  if (isStep(first) === isStep(at)) {
    const only = w.next.get(at)!;
    if (only.length === 1) at = only[0]!;
    else {
      const between = w.make(at);
      w.next.set(between, [first]);
      first = between;
    }
  }
  if (isStep(last) !== isStep(at)) {
    const end = w.make(last);
    w.next.set(last, [end]);
    last = end;
  }
  w.splice(at, first, last);
  // Inside the copy the steps mean each other.
  const fresh = new Set(clip.steps.map((s) => now.get(`S${s.number}`)));
  w.steps = w.steps.map((s) => (fresh.has(`S${s.number}`) ? { ...s, actions: s.actions.map(([h, a]): [string, string] => [h, names.find(([old]) => /\bO(N|FF)$/i.test(h) && old === a.trim())?.[1] ?? a]) } : s));
  return w.done(...now.values());
}

// -- one step, one transition ----------------------------------------------------------

export function edit(body: MirrorBody, key: string, more: Partial<Step> | Partial<Transition>): MirrorBody {
  const q = body.sequence!;
  const n = numberOf(key);
  return { ...body, sequence: isStep(key) ? { ...q, steps: q.steps.map((s) => (s.number === n ? { ...s, ...(more as Partial<Step>) } : s)) } : { ...q, transitions: q.transitions.map((x) => (x.number === n ? { ...x, ...(more as Partial<Transition>) } : x)) } };
}

export function rename(body: MirrorBody, key: string, wanted: string): Done {
  const q = body.sequence!;
  const name = wanted.trim();
  const old = [...(isStep(key) ? q.steps : q.transitions)].find((x) => x.number === numberOf(key))?.name;
  if (!name || !old) return { why: t("Nazwa nie może być pusta.") };
  if (name === old) return { body, chosen: [key] };
  const other = [...localsOf(body), ...q.steps, ...q.transitions].some((x) => x.name.toLowerCase() === name.toLowerCase() && x.name !== old);
  if (other) return { why: t("Nazwa {0} jest już zajęta w tym bloku.", name) };
  const named = edit(renameIn(body, old, name), key, { name });
  const sections = named.sections.map((s) => ({ ...s, members: s.members.map((m) => (m.name === old && /^G7_/.test(m.type) ? { ...m, name } : m)) }));
  const now = named.sequence!;
  const steps = isStep(key) ? now.steps.map((s) => ({ ...s, actions: s.actions.map(([h, a]): [string, string] => [h, /\bO(N|FF)$/i.test(h) && a.trim() === old ? name : a]) })) : now.steps;
  return { body: { ...named, sections, sequence: { ...now, steps } }, chosen: [key] };
}

/** New numbers in the order of the chart, from the top. */
export function renumber(body: MirrorBody): Done {
  const q = body.sequence!;
  const order = layoutChart(q).nodes.map((n) => n.key);
  const now = new Map<string, string>();
  for (const kind of ["S", "T"]) order.filter((k) => k.startsWith(kind)).forEach((k, i) => now.set(k, `${kind}${i + 1}`));
  const next: Ways = new Map([...waysOf(q)].map(([k, all]) => [now.get(k)!, all.map((n) => now.get(n)!)]));
  const steps = q.steps.map((s) => ({ ...s, number: numberOf(now.get(`S${s.number}`)!), actions: s.actions.map(([h, a]): [string, string] => [h, /\bO(N|FF)$/i.test(h) ? (now.get(a.trim()) ?? a) : a]) })).sort((a, b) => a.number - b.number);
  const transitions = q.transitions.map((x) => ({ ...x, number: numberOf(now.get(`T${x.number}`)!) })).sort((a, b) => a.number - b.number);
  return { body: { ...body, sequence: withWays({ ...q, steps, transitions }, next) }, chosen: [] };
}

export function setInit(body: MirrorBody, key: string, on: boolean): Done {
  const { steps } = body.sequence!;
  if (!on && steps.filter((s) => s.init).length < 2) return { why: t("Sekwencja musi od czegoś zaczynać. Zaznacz najpierw inny krok jako początkowy.") };
  return { body: edit(body, key, { init: on }), chosen: [key] };
}

/** The sequence of a new block: a step and a transition behind it, as in TIA Portal. */
export function begin(body: MirrorBody): MirrorBody {
  const w = new Work({ ...body, sequence: { steps: [], transitions: [], links: [] } });
  const s = w.step();
  w.steps = w.steps.map((x) => ({ ...x, init: true }));
  w.next.set(s, [w.transition()]);
  return (w.done() as { body: MirrorBody }).body;
}
