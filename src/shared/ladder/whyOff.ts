/**
 * "Why is it off?": what keeps the power from an element, read from the program
 * and the live process image. It mirrors `execute_scan` in
 * `src-tauri/src/plc/engine.rs`: contacts and compares pass the power on, blocks
 * with Q give their own, and a parallel group passes when one branch does.
 */
import { t } from "../i18n/index.svelte";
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
} from "../types";
import { validateProgramGraph } from "../project/projectPrograms";
import { formatAddress } from "./address/addressFormat";
import { writesOf } from "./address/addressMap";
import { bankOf } from "./address/banks";
import { COIL_TYPES, symbolAt, timeText, TYPE_NAMES } from "./elementFields";
import { COMPARE_OPS } from "./elementHelp";
import { isRightRailElement } from "./ladderLayout";
import { numberText, operandText, readNumber } from "./numberTypes";
import { rungElements } from "./ladderPlace";
import {
  readCount,
  readCounterQ,
  readMemoryBit,
  readTimerEt,
  readTimerQ,
} from "./memoryRead";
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
const elapsedText = (ms: number) => (ms >= 65_535 ? t("ponad 65 s") : timeText(ms));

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
    text: t("{0} · Network {1} · {2}{3}", s.unit.name, s.network, TYPE_NAMES()[s.el.type], extra),
  });

  const spots: Spot[] = ctx.programs.flatMap((u) =>
    u.program.rungs.flatMap((r, i) => rungElements(r).map((e) => ({ unit: u, rung: r, network: i + 1, el: e }))),
  );
  const idle = (s: Spot) =>
    !called.has(s.unit.id) ? t(" (program niewywoływany)") : s.rung.enabled === false ? t(" (sieć wyłączona)") : "";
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
    if (a.area === "discrete") return t(" To wejście: przełącz je w Watch albo w symulacji.");
    if (a.area === "input_reg") return t(" To rejestr wejściowy: jego wartość przychodzi z zewnątrz.");
    return t(" Żadna sieć nie zapisuje {0}.", formatAddress(a));
  };
  const reason = (e: LadderElement, text: string, of: Address[] = [], waits = false): WhyReason => ({
    elementId: e.id,
    title: "address" in e ? `${TYPE_NAMES()[e.type]} ${named(e.address)}` : blockTitle(e),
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
      const type = e.data_type ?? "word";
      const [a, b] = [readNumber(memory, e.a, type), readNumber(memory, e.b, type)];
      const [aText, bText] = [operandText(e.a, type), operandText(e.b, type)];
      if (known ? COMPARE[e.op](a, b) : !scanned) return scanned ? reason(e, brief(e.a), [e.a, e.b]) : null;
      const sign = COMPARE_OPS().find((o) => o.op === e.op)!.sign;
      const now = known ? t(" Teraz {0} = {1}, a {2} = {3}.", aText, numberText(type, a), bText, numberText(type, b)) : "";
      return reason(
        e,
        t("Warunek {0} {1} {2} nie jest spełniony.{3}{4}", aText, sign, bText, now, origin(e.a)),
        [e.a, e.b],
      );
    }
    if (e.type === "contact_rising" || e.type === "contact_falling") {
      const change = e.type === "contact_rising" ? t("z 0 na 1") : t("z 1 na 0");
      return reason(
        e,
        t("Czeka na zmianę {0} {1} i przewodzi tylko przez jeden skan.{2}", formatAddress(e.address), change, origin(e.address)),
        [e.address],
      );
    }
    if (e.type === "edge") {
      return reason(e, e.op === "p" ? t("Przewodzi przez jeden skan, gdy zasilanie przed nim się pojawi.") : t("Przewodzi przez jeden skan, gdy zasilanie przed nim zaniknie."), [], true);
    }
    if (e.type === "bistable") {
      if (!scanned && readMemoryBit(memory, e.address)) return null;
      const other = readMemoryBit(memory, e.other_address);
      const text = e.op === "sr"
        ? other
          ? t("{0} = 0: wejście R1 ({1}) = 1 kasuje i wygrywa.", formatAddress(e.address), named(e.other_address))
          : t("{0} = 0: ustawi go zasilanie przed SR.", formatAddress(e.address))
        : t("{0} = 0: ustawi go wejście S1 ({1}).", formatAddress(e.address), named(e.other_address));
      return reason(e, text, [e.address, e.other_address]);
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
      t("{0} = {1}, a ten styk przewodzi przy {2}.{3}", formatAddress(e.address), value, 1 - value, origin(e.address)),
      [e.address],
    );
  }
  /** The image after the scan says otherwise than the scan itself. */
  const brief = (a: Address) =>
    t("{0} zmienia się w trakcie skanu: w chwili wykonania tej sieci wartość była inna niż teraz.", formatAddress(a));

  type Block = Extract<LadderElement, { timer_index: number } | { counter_index: number }>;
  const givesQ = (e: Block) => {
    if (runs) return ctx.active(e.id);
    return "timer_index" in e ? readTimerQ(memory, e.timer_index) : readCounterQ(memory, e.counter_index);
  };

  function blockStep(e: Block, powered: boolean): WhyReason {
    const held = "reset_address" in e ? e.reset_address : e.type === "ctd" ? e.load_address : null;
    if (held && readMemoryBit(memory, held)) {
      const [input, what] = e.type === "ctd" ? ["LD", t("wczytuje wartość początkową i")] : ["R", t("kasuje blok i")];
      return reason(e, t("Wejście {0} ({1}) = 1 {2} trzyma Q = 0.", input, named(held), what), [held]);
    }
    if ("timer_index" in e) {
      const et = readTimerEt(memory, e.timer_index);
      const of = `${elapsedText(et)} z ${timeText(e.preset_ms)}`;
      if (e.type === "tof") return reason(e, t("Załączy się od razu, gdy dostanie zasilanie."), [], true);
      if (e.type === "tp") {
        return powered && runs && et > 0
          ? reason(e, t("Impuls się skończył. Następny da dopiero ponowne załączenie zasilania."))
          : reason(e, t("Gdy dostanie zasilanie, da impuls o długości {0}.", timeText(e.preset_ms)), [], true);
      }
      if (powered && runs) return reason(e, t("Odmierza czas: {0}.", of));
      if (e.type === "rto" && et > 0) return reason(e, t("Odmierzył {0} i czeka na zasilanie.", of), [], true);
      return reason(e, t("Gdy dostanie zasilanie, odliczy {0}.", timeText(e.preset_ms)), [], true);
    }
    const cv = readCount(memory, e.counter_index, e.preset);
    if (e.type === "ctu") {
      return reason(e, t("Zliczył {0} z {1}. Każde załączenie zasilania przed licznikiem dodaje 1.", cv, e.preset));
    }
    if (e.type === "ctud") {
      const down = e.down_address;
      const text = down
        ? t("Zliczył {0} z {1}. Załączenie zasilania dodaje 1, {2} odejmuje 1.", cv, e.preset, named(down))
        : t("Zliczył {0} z {1}. Każde załączenie zasilania przed licznikiem dodaje 1.", cv, e.preset);
      return reason(e, text, down ? [down] : []);
    }
    if (cv <= 0) {
      const load = e.load_address;
      return reason(
        e,
        load
          ? t("Nie wczytał jeszcze wartości początkowej: {0} (LD) musi na chwilę dać 1.{1}", named(load), origin(load))
          : t("Nie ma adresu na wejściu LD, więc nigdy nie wczyta wartości początkowej."),
        load ? [load] : [],
      );
    }
    return reason(e, t("Zostało {0} z {1}. Każde załączenie zasilania przed licznikiem odejmuje 1.", cv, e.preset));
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
    notes.push({ text: t("PLC jest w błędzie i nie wykonuje programu: {0}.", memory.fault_message || t("sprawdź diagnostykę")) });
  } else if (ctx.runState !== "run") {
    notes.push({ text: t("PLC stoi, więc program się nie wykonuje. Naciśnij Start PLC.") });
  }
  if (ctx.behind) {
    notes.push({ text: t("Zmiany na schemacie nie są jeszcze wgrane, PLC wykonuje poprzednią wersję."), action: "load" });
  }
  if (!called.has(unit.id)) {
    notes.push({ text: t("Programu {0} nic nie wywołuje, więc się nie wykonuje. Dodaj go w „Wywołania” programu Main.", unit.name) });
  }
  if (rung.enabled === false) notes.push({ text: t("Ta sieć jest wyłączona.") });

  const coil = (COIL_TYPES as readonly string[]).includes(el.type) && "address" in el ? el.address : null;
  let works = powered;
  let summary: string;
  if (coil) {
    const known = shown(memory, coil);
    const on = readMemoryBit(memory, coil);
    const text = formatAddress(coil);
    const force = forceForAddress(ctx.forces, coil);
    if (force) {
      notes.push({ text: t("{0} jest wymuszone na {1}. Program tego nie zmieni.", text, force.value ? 1 : 0), action: "release" });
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
        !runs || s.el.type === "coil_set" ? "" : ctx.active(s.el.id) ? t(" (ma zasilanie)") : t(" (bez zasilania)");
      notes.push({
        text:
          powered && runs
            ? t("Ta cewka ma zasilanie, ale {0} = {1}, bo zmienia je też inne miejsce. Wygrywa sieć wykonana później.", text, on ? 1 : 0)
            : t("{0} zapisuje też:", text),
        places: rivals.map((s) => place(s, state(s))),
      });
    }
    const value = known ? `${text} = ${on ? 1 : 0}. ` : "";
    if (el.type === "coil_negated") {
      summary = t("{0}Cewka zanegowana daje 1 bez zasilania, a 0 z zasilaniem.", value);
    } else if (works) {
      summary =
        el.type === "coil_set" && !powered
          ? t("{0}Bit jest zapamiętany i czeka na RESET.", value)
          : t("{0}Cewka ma zasilanie i działa.", value);
    } else if (powered) {
      summary = t("{0}Droga do cewki przewodzi.", value);
    } else {
      summary = t("{0}Do cewki nie dochodzi zasilanie.", value);
    }
  } else if (powered) {
    summary = runs ? t("Działa: zasilanie przechodzi przez ten element.") : t("Droga do tego elementu przewodzi.");
    works = runs;
  } else {
    summary = t("Zasilanie nie przechodzi przez ten element.");
  }

  return {
    programId: unit.id,
    rungId: rung.id,
    elementId: id,
    title: "address" in el ? `${TYPE_NAMES()[el.type]} ${named(el.address)}` : blockTitle(el),
    where: t("{0} · Network {1}", unit.name, network),
    works,
    summary,
    notes,
    steps,
  };
}

function blockTitle(e: LadderElement): string {
  if ("timer_index" in e) return `${TYPE_NAMES()[e.type]} T${e.timer_index}`;
  if ("counter_index" in e) return `${TYPE_NAMES()[e.type]} C${e.counter_index}`;
  return TYPE_NAMES()[e.type];
}

/** Elements that the user should look at; those that only wait are left out. */
export function blockingIds(steps: WhyStep[]): string[] {
  return steps.flatMap((s) => ("branches" in s ? s.branches.flatMap(blockingIds) : s.waits ? [] : [s.elementId]));
}
