/** What one can do with a variable of the simulated CPU, where it was clicked in a block. */
import type { MenuItem, MenuRequest } from "../../shared/components/menu";
import { t } from "../../shared/i18n/index.svelte";
import { api } from "../../shared/ipc/api";
import { dialogs } from "../../shared/stores/dialogs.svelte";
import { formats } from "../../shared/stores/formats.svelte";
import { plc } from "../../shared/stores/plc.svelte";
import type { S7Reading } from "../../shared/types/s7";
import { onTop } from "../step7/desk/desk.svelte";
import { mirror } from "../mirror/mirror.svelte";
import { isName } from "../step7/ladfbd/power";
import { callerOf, deed, meant, writes, type Meant } from "./click";
import { s7 } from "./s7.svelte";
import { why } from "./why.svelte";

export interface Asked {
  /** The variable as the block names it; empty for a box without one. */
  name: string;
  /** The name is whole already, not one of the block that is open. */
  full?: boolean;
  /** Of the element, for the head of the menu. */
  title?: string;
  /** Opens the block for writing with this element chosen. */
  edit?: () => void;
  uses?: () => void;
}

/** The variable that a name in the open block stands for, in the call that is looked at. */
export function meantNow(name: string): Meant {
  const way = s7.live.ways[s7.live.chosen];
  const own = mirror.items.get(mirror.current ?? 0);
  const parts = (way && mirror.item(way.item)?.body?.networks[way.network - 1]?.graph?.parts) || [];
  return meant(name, s7.instance, own ? callerOf(parts, own.name, s7.instance) : null);
}

const goalOf = ({ name, full }: Asked): Meant | null => (!name || !isName(name) ? null : full ? { name, via: "", fed: false } : meantNow(name));

/** Whether the program sets it in every cycle, so that a value written once would not stay. */
async function steady({ name, via, fed }: Meant, shown: string): Promise<boolean> {
  if (fed) return true;
  const asked = via || !shown.startsWith("#") ? name : shown;
  const res = await api.tiaMirrorUses(mirror.id, asked, asked.startsWith("#") ? mirror.current : null);
  return res.ok && writes(res.data ?? []);
}

/** Writes a value, and says so when the program has not left it there; then it gives `false`. */
export async function setOnce(name: string, value: string): Promise<boolean> {
  const old = s7.value(name)?.value;
  if (!(await s7.write(name, value))) return true;
  const before = s7.status;
  if (before?.state !== "run") return true;
  // Two cycles, however slow the clock of the CPU is; longer nobody waits for an answer.
  await new Promise((done) => setTimeout(done, Math.min(2000, 100 + (2 * before.cycleMs) / (before.speed || 1))));
  const now = (await api.s7Read([name])).data?.[0];
  const lost = !!now && !now.forced && (now.type === "Bool" ? now.value !== value : now.value === old && value !== old && Number(value) !== Number(old));
  if (lost) plc.message = t("Program nadpisał {0}. Aby utrzymać wartość, użyj Wymuś.", name);
  return !lost;
}

async function newValue(name: string, now: S7Reading, force: boolean) {
  const typed = await dialogs.prompt({
    title: force ? t("Wymuś {0}", name) : t("Zmień wartość {0}", name),
    subtitle: now.type,
    label: t("Nowa wartość"),
    value: formats.show(now.value, now.type, name),
    confirmLabel: t("Zastosuj"),
  });
  if (typed === null) return;
  const value = formats.read(typed, now.type, name);
  await (force ? s7.force(name, value) : setOnce(name, value));
}

/** Puts a variable on the list and shows the panel that has it. */
export async function addToWatch(name: string, whole = false) {
  const full = whole ? name : meantNow(name).name;
  if (!full) return void (plc.problem = t("Zmienna {0} istnieje tylko w czasie wywołania bloku, więc nie da się jej obserwować.", name));
  if (!(await s7.add(full))) return;
  if (plc.watchDock === "hidden") plc.setWatchDock("docked");
  onTop.showWatch();
  plc.message = t("Dodano do Watch: {0}", full);
}

function valueItems(name: string, now: S7Reading): MenuItem[] {
  const passing = t("Program może ją zmienić już w następnym cyklu. Wymuszenie trzyma wartość.");
  const held = s7.forceOf(name)?.name ?? (now.forced ? name : "");
  const release: MenuItem[] = held ? [{ label: t("Zwolnij wymuszenie"), icon: "lock", run: () => s7.force(held, null) }] : [];
  if (now.type !== "Bool") {
    return [
      { label: t("Zmień wartość…"), icon: "edit", keys: formats.show(now.value, now.type, name), title: passing, run: () => newValue(name, now, false) },
      { label: t("Wymuś wartość…"), icon: "lock", run: () => newValue(name, now, true) },
      ...release,
    ];
  }
  const on = now.value === "TRUE";
  return [
    { label: t("Ustaw 1"), checked: on, title: passing, run: () => setOnce(name, "TRUE") },
    { label: t("Ustaw 0"), checked: !on, title: passing, run: () => setOnce(name, "FALSE") },
    { label: t("Wymuś 1"), icon: "lock", run: () => s7.force(name, "TRUE") },
    { label: t("Wymuś 0"), icon: "lock", run: () => s7.force(name, "FALSE") },
    ...release,
  ];
}

class ValueMenu {
  request = $state.raw<MenuRequest | null>(null);
  private asked = 0;

  /**
   * A left click changes the value at once, and what it did can be seen: a bit turns over, one that the program
   * writes is forced, a forced one is let go, a number is asked for. Everything else opens the menu.
   */
  async act(e: MouseEvent, asked: Asked) {
    const goal = goalOf(asked);
    const name = goal?.name;
    if (e.type === "contextmenu" || !goal || !name || !s7.on) return this.open(e, asked);
    e.preventDefault();
    e.stopPropagation();
    const turn = ++this.asked;
    const [res, holds] = await Promise.all([api.s7Read([name]), steady(goal, asked.name)]);
    if (turn !== this.asked) return;
    const now = res.ok ? res.data?.[0] : null;
    if (!now) return this.open(e, asked);
    const force = s7.forceOf(name);
    const forced = !!force || now.forced;
    if (now.type !== "Bool") return newValue(force?.name ?? name, now, forced || holds);
    const next = now.value === "TRUE" ? "FALSE" : "TRUE";
    const says = goal.via ? `${goal.via} ← ${name}` : name;
    const what = deed({ forced }, holds);
    if (what === "release") {
      await s7.force(force?.name ?? name, null);
      plc.message = t("{0}: wymuszenie zwolnione.", says);
    } else if (what === "force") {
      if (await s7.force(name, next)) plc.message = t("{0} = {1}, wymuszone: tę zmienną zapisuje program. Następne kliknięcie zwalnia.", says, next);
    } else {
      const stays = await setOnce(name, next);
      // Something else writes it, such as the plant: then only a force helps, and it is offered.
      if (!stays && turn === this.asked) await this.open(e, asked);
      else if (stays && goal.via) plc.message = `${says} = ${next}`;
    }
  }

  async open(e: MouseEvent, asked: Asked) {
    const { name, title, edit, uses, full: whole } = asked;
    e.preventDefault();
    e.stopPropagation();
    // From the keyboard there is no pointer: the menu opens at the element.
    const box = (e.target as Element | null)?.getBoundingClientRect?.();
    const x = e.clientX || (box?.left ?? 0);
    const y = e.clientY || (box?.bottom ?? 0);
    const turn = ++this.asked;
    const goal = goalOf(asked);
    const full = goal?.name ?? "";
    // Without an instance the values of a call are gone when it ends.
    if (goal && !full && s7.on) plc.message = t("Zmienna {0} istnieje tylko w czasie wywołania bloku, więc nie da się jej zmienić.", name);
    const res = full && s7.on ? await api.s7Read([full]) : null;
    // Only the last click counts.
    if (turn !== this.asked) return;
    const now = res?.ok ? (res.data?.[0] ?? null) : null;
    const values = now ? valueItems(full, now) : [];
    const split = now?.type === "Bool" ? 2 : values.length;
    this.request = {
      x,
      y,
      label: title || name || t("Element"),
      sections: [
        { title: [title, name, goal?.via && `← ${full}`].filter(Boolean).join(" "), items: values.slice(0, split) },
        { items: values.slice(split) },
        {
          items: [
            ...(goal ? [{ label: t("Dodaj do Watch"), icon: "eye" as const, run: () => addToWatch(name, whole) }] : []),
            ...(now && full.startsWith('"') ? [{ label: t("Skąd ta wartość?"), icon: "help" as const, title: t("Co ustawia tę zmienną i którego warunku brakuje"), run: () => why.ask(full, now) }] : []),
            ...(edit ? [{ label: t("Zmień element…"), icon: "edit" as const, title: t("Otwiera blok do edycji z tym elementem zaznaczonym"), run: edit }] : []),
            ...(uses ? [{ label: t("Pokaż użycia {0}", name), icon: "search" as const, run: uses }] : []),
          ],
        },
      ],
    };
  }
  close = () => (this.request = null);
}
export const valueMenu = new ValueMenu();
