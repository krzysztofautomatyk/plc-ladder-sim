/**
 * "Why is it off?": what keeps the power from an element, read from the program
 * and the live process image. It mirrors `execute_scan` in
 * `src-tauri/src/plc/engine.rs`: contacts and compares pass the power on, blocks
 * with Q give their own, and a parallel group passes when one branch does.
 */
import type {
  Address,
  CmpOp,
  ForceRecord,
  LadderElement,
  MemorySnapshot,
  PlcProgramUnit,
  PlcRunState,
  PlcSymbol,
  Rung,
  RungNode,
} from "../../../shared/lib/types";
import { validateProgramGraph } from "../../../shared/lib/projectPrograms";
import { formatAddress } from "./addressFormat";
import { bankOf, writesOf } from "./addressMap";
import { COIL_TYPES, symbolAt, timeText, TYPE_NAMES } from "./elementFields";
import { COMPARE_OPS } from "./elementHelp";
import { isRightRailElement } from "./ladderLayout";
import { rungElements } from "./ladderPlace";
import { readCounterCv, readCounterQ, readMemoryBit, readMemoryValue, readTimerEt, readTimerQ } from "./memoryRead";
import { forceForAddress } from "./simulation";

export interface WhyContext {
  programs: PlcProgramUnit[];
  mainProgramId: string;
  symbols: PlcSymbol[];
  memory: MemorySnapshot;
  forces: ForceRecord[];
  runState: PlcRunState;
  /** The diagram has edits that the PLC does not run yet. */
  behind: boolean;
  /** Elements with power in the last scan. */
  active: (id: string) => boolean;
}

/** An element that the user can go to. */
export interface WhyPlace {
  programId: string;
  elementId: string;
  text: string;
}

export interface WhyReason {
  elementId: string;
  title: string;
  text: string;
  /** Works by itself as soon as it gets power, so it is not what blocks. */
  waits: boolean;
  /** What writes the bit or the value. */
  places: WhyPlace[];
}

export type WhyStep = WhyReason | { branches: WhyStep[][] };

export interface WhyNote {
  text: string;
  action?: "load" | "release";
  places?: WhyPlace[];
}

export interface WhyAnswer {
  programId: string;
  rungId: string;
  elementId: string;
  title: string;
  where: string;
  /** The element does what it is there for. */
  works: boolean;
  summary: string;
  /** Reasons outside the network: STOP, a force, another coil. */
  notes: WhyNote[];
  steps: WhyStep[];
}

interface Spot {
  unit: PlcProgramUnit;
  rung: Rung;
  network: number;
  el: LadderElement;
}

export function findElement(programs: PlcProgramUnit[], id: string): Spot | null {
  for (const unit of programs) {
    for (const [i, rung] of unit.program.rungs.entries()) {
      const el = rungElements(rung).find((e) => e.id === id);
      if (el) return { unit, rung, network: i + 1, el };
    }
  }
  return null;
}

/** Everything between the left rail and the element, and the element itself. */
export function pathTo(rung: Rung, id: string): RungNode[] {
  const or = rung.or_branches ?? [];
  const cut = (branch: LadderElement[]) => {
    const at = branch.findIndex((e) => e.id === id);
    return at < 0 ? null : branch.slice(0, at + 1);
  };
  for (const branch of or) {
    const part = cut(branch);
    if (part) return part;
  }
  const path: RungNode[] = or.length ? [{ type: "parallel", id: `${rung.id}:or`, branches: or }] : [];
  for (const node of rung.elements) {
    if (node.type === "parallel") {
      const part = node.branches.map(cut).find((p) => p !== null);
      if (part) return [...path, ...part];
      path.push(node);
    } else if (node.id === id) {
      return [...path, node];
    } else if (!isRightRailElement(node)) {
      // Coils pass the power on as it came.
      path.push(node);
    }
  }
  return path;
}

/** Whether the live image of the window carries the address at all. */
function shown(memory: MemorySnapshot, a: Address): boolean {
  if (bankOf(a) || a.area === "constant") return true;
  const area = {
    coil: memory.coils,
    discrete: memory.discrete_inputs,
    holding: memory.holding_registers,
    input_reg: memory.input_registers,
    memory_bit: memory.memory_bits,
    memory_word: memory.memory_words,
  }[a.area];
  return a.index < (area?.length ?? 0);
}

const sameBit = (a: Address, b: Address) =>
  a.area === b.area && a.index === b.index && (a.bit == null || b.bit == null || a.bit === b.bit);

const COMPARE: Record<CmpOp, (a: number, b: number) => boolean> = {
  eq: (a, b) => a === b,
  ne: (a, b) => a !== b,
  gt: (a, b) => a > b,
  ge: (a, b) => a >= b,
  lt: (a, b) => a < b,
  le: (a, b) => a <= b,
};

/** The measured time is kept in 16 bits. */
const elapsedText = (ms: number) => (ms >= 65_535 ? "ponad 65 s" : timeText(ms));

export function whyOff(id: string, ctx: WhyContext): WhyAnswer | null {
  const spot = findElement(ctx.programs, id);
  if (!spot) return null;
  const { el, rung, unit, network } = spot;
  const { memory } = ctx;
  const called = new Set(validateProgramGraph(ctx.programs, ctx.mainProgramId).order);
  const runs = ctx.runState === "run" && !ctx.behind && called.has(unit.id) && rung.enabled !== false;

  const named = (a: Address) => {
    const tag = symbolAt(ctx.symbols, a)?.name;
    return tag ? `${formatAddress(a)} ${tag}` : formatAddress(a);
  };
  const place = (s: Spot, extra = ""): WhyPlace => ({
    programId: s.unit.id,
    elementId: s.el.id,
    text: `${s.unit.name} · Network ${s.network} · ${TYPE_NAMES[s.el.type]}${extra}`,
  });

  const spots: Spot[] = ctx.programs.flatMap((u) =>
    u.program.rungs.flatMap((r, i) => rungElements(r).map((e) => ({ unit: u, rung: r, network: i + 1, el: e }))),
  );
  const idle = (s: Spot) =>
    !called.has(s.unit.id) ? " (program niewywoływany)" : s.rung.enabled === false ? " (sieć wyłączona)" : "";
  /** Elements that write a bit or a value. */
  const writers = (a: Address): Spot[] => {
    const bank = bankOf(a);
    if (!bank) return spots.filter((s) => writesOf(s.el).some((w) => sameBit(w, a)));
    return spots.filter((s) =>
      bank.kind === "timer"
        ? "timer_index" in s.el && s.el.timer_index === bank.number
        : "counter_index" in s.el && s.el.counter_index === bank.number,
    );
  };
  const placesOf = (a: Address) =>
    writers(a).filter((s) => s.el.id !== id).map((s) => place(s, idle(s)));
  /** Said when the program itself has nothing that could change the bit. */
  const origin = (a: Address): string => {
    if (writers(a).length) return "";
    if (a.area === "discrete") return " To wejście: przełącz je w Watch albo w symulacji.";
    if (a.area === "input_reg") return " To rejestr wejściowy: jego wartość przychodzi z zewnątrz.";
    return ` Żadna sieć nie zapisuje ${formatAddress(a)}.`;
  };
  const reason = (e: LadderElement, text: string, of: Address[] = [], waits = false): WhyReason => ({
    elementId: e.id,
    title: "address" in e ? `${TYPE_NAMES[e.type]} ${named(e.address)}` : blockTitle(e),
    text,
    waits,
    places: of.flatMap(placesOf).filter((p, i, all) => all.findIndex((q) => q.elementId === p.elementId) === i),
  });

  /** Why a contact or a compare does not pass the power on, else null. */
  function broken(e: LadderElement, powered: boolean): WhyReason | null {
    const scanned = runs && powered;
    if (scanned && ctx.active(e.id)) return null;
    if (e.type === "compare") {
      const known = shown(memory, e.a) && shown(memory, e.b);
      const [a, b] = [readMemoryValue(memory, e.a), readMemoryValue(memory, e.b)];
      if (known ? COMPARE[e.op](a, b) : !scanned) return scanned ? reason(e, brief(e.a), [e.a, e.b]) : null;
      const sign = COMPARE_OPS.find((o) => o.op === e.op)!.sign;
      const now = known ? ` Teraz ${formatAddress(e.a)} = ${a}, a ${formatAddress(e.b)} = ${b}.` : "";
      return reason(
        e,
        `Warunek ${formatAddress(e.a)} ${sign} ${formatAddress(e.b)} nie jest spełniony.${now}${origin(e.a)}`,
        [e.a, e.b],
      );
    }
    if (e.type === "contact_rising" || e.type === "contact_falling") {
      const change = e.type === "contact_rising" ? "z 0 na 1" : "z 1 na 0";
      return reason(
        e,
        `Czeka na zmianę ${formatAddress(e.address)} ${change} i przewodzi tylko przez jeden skan.${origin(e.address)}`,
        [e.address],
      );
    }
    if (e.type !== "contact_no" && e.type !== "contact_nc") return null;
    const known = shown(memory, e.address);
    const need = e.type === "contact_no";
    if (known ? readMemoryBit(memory, e.address) === need : !scanned) {
      return scanned ? reason(e, brief(e.address), [e.address]) : null;
    }
    const value = need ? 0 : 1;
    return reason(
      e,
      `${formatAddress(e.address)} = ${value}, a ten styk przewodzi przy ${1 - value}.${origin(e.address)}`,
      [e.address],
    );
  }
  /** The image after the scan says otherwise than the scan itself. */
  const brief = (a: Address) =>
    `${formatAddress(a)} zmienia się w trakcie skanu: w chwili wykonania tej sieci wartość była inna niż teraz.`;

  type Block = Extract<LadderElement, { timer_index: number } | { counter_index: number }>;
  const givesQ = (e: Block) => {
    if (runs) return ctx.active(e.id);
    return "timer_index" in e ? readTimerQ(memory, e.timer_index) : readCounterQ(memory, e.counter_index);
  };

  function blockStep(e: Block, powered: boolean): WhyReason {
    const held = "reset_address" in e ? e.reset_address : "load_address" in e ? e.load_address : null;
    if (held && readMemoryBit(memory, held)) {
      const [input, what] = e.type === "ctd" ? ["LD", "wczytuje wartość początkową i"] : ["R", "kasuje blok i"];
      return reason(e, `Wejście ${input} (${named(held)}) = 1 ${what} trzyma Q = 0.`, [held]);
    }
    if ("timer_index" in e) {
      const et = readTimerEt(memory, e.timer_index);
      const of = `${elapsedText(et)} z ${timeText(e.preset_ms)}`;
      if (e.type === "tof") return reason(e, "Załączy się od razu, gdy dostanie zasilanie.", [], true);
      if (powered && runs) return reason(e, `Odmierza czas: ${of}.`);
      if (e.type === "rto" && et > 0) return reason(e, `Odmierzył ${of} i czeka na zasilanie.`, [], true);
      return reason(e, `Gdy dostanie zasilanie, odliczy ${timeText(e.preset_ms)}.`, [], true);
    }
    const cv = readCounterCv(memory, e.counter_index);
    if (e.type === "ctu") {
      return reason(e, `Zliczył ${cv} z ${e.preset}. Każde załączenie zasilania przed licznikiem dodaje 1.`);
    }
    if (cv === 0) {
      const load = e.load_address;
      return reason(
        e,
        load
          ? `Nie wczytał jeszcze wartości początkowej: ${named(load)} (LD) musi na chwilę dać 1.${origin(load)}`
          : "Nie ma adresu na wejściu LD, więc nigdy nie wczyta wartości początkowej.",
        load ? [load] : [],
      );
    }
    return reason(e, `Zostało ${cv} z ${e.preset}. Każde załączenie zasilania przed licznikiem odejmuje 1.`);
  }

  /** `held`: a block gives the power itself, so nothing before it matters. */
  function walk(nodes: RungNode[], fed: boolean): { steps: WhyStep[]; held: boolean } {
    const last = nodes.at(-1);
    if (!last) return { steps: [], held: false };
    const before = () => walk(nodes.slice(0, -1), fed);
    if (last.type !== "parallel" && ("timer_index" in last || "counter_index" in last)) {
      if (givesQ(last)) return { steps: [], held: true };
      const pre = before();
      const step = blockStep(last, fed && pre.steps.length === 0);
      // A counter needs pulses: a contact that is off now is no fault.
      return { steps: "counter_index" in last ? [step] : [...pre.steps, step], held: false };
    }
    const pre = before();
    const powered = fed && pre.steps.length === 0;
    if (last.type === "parallel") {
      const branches = last.branches.map((b) => walk(b, powered));
      if (branches.some((b) => b.held && b.steps.length === 0)) return { steps: [], held: true };
      if (branches.some((b) => b.steps.length === 0)) return pre;
      return { steps: [...pre.steps, { branches: branches.map((b) => b.steps) }], held: false };
    }
    const own = broken(last, powered);
    return own ? { steps: [...pre.steps, own], held: false } : pre;
  }

  const { steps } = walk(pathTo(rung, id), true);
  const powered = steps.length === 0;
  const notes: WhyNote[] = [];

  if (ctx.runState === "fault") {
    notes.push({ text: `PLC jest w błędzie i nie wykonuje programu: ${memory.fault_message || "sprawdź diagnostykę"}.` });
  } else if (ctx.runState !== "run") {
    notes.push({ text: "PLC stoi, więc program się nie wykonuje. Naciśnij Start PLC." });
  }
  if (ctx.behind) {
    notes.push({ text: "Zmiany na schemacie nie są jeszcze wgrane, PLC wykonuje poprzednią wersję.", action: "load" });
  }
  if (!called.has(unit.id)) {
    notes.push({ text: `Programu ${unit.name} nic nie wywołuje, więc się nie wykonuje. Dodaj go w „Wywołania” programu Main.` });
  }
  if (rung.enabled === false) notes.push({ text: "Ta sieć jest wyłączona." });

  const coil = (COIL_TYPES as readonly string[]).includes(el.type) && "address" in el ? el.address : null;
  let works = powered;
  let summary: string;
  if (coil) {
    const known = shown(memory, coil);
    const on = readMemoryBit(memory, coil);
    const text = formatAddress(coil);
    const force = forceForAddress(ctx.forces, coil);
    if (force) {
      notes.push({ text: `${text} jest wymuszone na ${force.value ? 1 : 0}. Program tego nie zmieni.`, action: "release" });
    }
    const wanted = el.type === "coil_reset" ? false : el.type === "coil_negated" ? !powered : true;
    const others = writers(coil).filter((s) => s.el.id !== id && called.has(s.unit.id) && s.rung.enabled !== false);
    // SET and RESET share their bit on purpose: only a lost one needs the others.
    const pair = el.type === "coil_set" || el.type === "coil_reset";
    const rivals = pair && !powered ? [] : others;
    works = known ? on === wanted && (powered || el.type !== "coil") && runs : runs && powered;
    if (el.type === "coil_set" && on) works = true;
    if (el.type === "coil_reset") works = powered && !on;
    if (rivals.length && !force && !works) {
      const state = (s: Spot) =>
        !runs || s.el.type === "coil_set" ? "" : ctx.active(s.el.id) ? " (ma zasilanie)" : " (bez zasilania)";
      notes.push({
        text:
          powered && runs
            ? `Ta cewka ma zasilanie, ale ${text} = ${on ? 1 : 0}, bo zmienia je też inne miejsce. Wygrywa sieć wykonana później.`
            : `${text} zapisuje też:`,
        places: rivals.map((s) => place(s, state(s))),
      });
    }
    const value = known ? `${text} = ${on ? 1 : 0}. ` : "";
    if (el.type === "coil_negated") {
      summary = `${value}Cewka zanegowana daje 1 bez zasilania, a 0 z zasilaniem.`;
    } else if (works) {
      summary =
        el.type === "coil_set" && !powered
          ? `${value}Bit jest zapamiętany i czeka na RESET.`
          : `${value}Cewka ma zasilanie i działa.`;
    } else if (powered) {
      summary = `${value}Droga do cewki przewodzi.`;
    } else {
      summary = `${value}Do cewki nie dochodzi zasilanie.`;
    }
  } else if (powered) {
    summary = runs ? "Działa: zasilanie przechodzi przez ten element." : "Droga do tego elementu przewodzi.";
    works = runs;
  } else {
    summary = "Zasilanie nie przechodzi przez ten element.";
  }

  return {
    programId: unit.id,
    rungId: rung.id,
    elementId: id,
    title: "address" in el ? `${TYPE_NAMES[el.type]} ${named(el.address)}` : blockTitle(el),
    where: `${unit.name} · Network ${network}`,
    works,
    summary,
    notes,
    steps,
  };
}

function blockTitle(e: LadderElement): string {
  if ("timer_index" in e) return `${TYPE_NAMES[e.type]} T${e.timer_index}`;
  if ("counter_index" in e) return `${TYPE_NAMES[e.type]} C${e.counter_index}`;
  return TYPE_NAMES[e.type];
}

/** Elements that the user should look at; those that only wait are left out. */
export function blockingIds(steps: WhyStep[]): string[] {
  return steps.flatMap((s) => ("branches" in s ? s.branches.flatMap(blockingIds) : s.waits ? [] : [s.elementId]));
}
