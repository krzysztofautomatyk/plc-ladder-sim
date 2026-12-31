/** What one can do with a variable of the simulated CPU, where it was clicked in a block. */
import type { MenuItem, MenuRequest } from "../../shared/components/menu";
import { t } from "../../shared/i18n/index.svelte";
import { api } from "../../shared/ipc/api";
import { dialogs } from "../../shared/stores/dialogs.svelte";
import { formats } from "../../shared/stores/formats.svelte";
import { plc } from "../../shared/stores/plc.svelte";
import type { S7Reading } from "../../shared/types/s7";
import { onTop } from "../step7/desk/desk.svelte";
import { within } from "./live";
import { s7 } from "./s7.svelte";

export interface Asked {
  /** The variable as the block names it; empty for a box without one. */
  name: string;
  /** Of the element, for the head of the menu. */
  title?: string;
  /** Opens the block for writing with this element chosen. */
  edit?: () => void;
  uses?: () => void;
}

/** Writes a value, and says so when the program has not left it there. */
export async function setOnce(name: string, value: string) {
  if (!(await s7.write(name, value))) return;
  const before = s7.status;
  if (before?.state !== "run") return;
  // Two cycles, however slow the clock of the CPU is; longer nobody waits for an answer.
  await new Promise((done) => setTimeout(done, Math.min(2000, 100 + (2 * before.cycleMs) / (before.speed || 1))));
  const now = (await api.s7Read([name])).data?.[0];
  if (now && !now.forced && now.type === "Bool" && now.value !== value) plc.message = t("Program nadpisał {0}. Aby utrzymać wartość, użyj Wymuś.", name);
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
  await (force ? s7.force(name, value) : s7.write(name, value));
}

/** Puts a variable on the list and shows the panel that has it. */
export async function addToWatch(name: string) {
  const full = within(name, s7.instance);
  if (!full) return void (plc.problem = t("Zmienna {0} istnieje tylko w czasie wywołania bloku, więc nie da się jej obserwować.", name));
  if (!(await s7.add(full))) return;
  if (plc.watchDock === "hidden") plc.setWatchDock("docked");
  onTop.showWatch();
  plc.message = t("Dodano do Watch: {0}", full);
}

function valueItems(name: string, now: S7Reading): MenuItem[] {
  const passing = t("Program może ją zmienić już w następnym cyklu. Wymuszenie trzyma wartość.");
  const release: MenuItem[] = now.forced ? [{ label: t("Zwolnij wymuszenie"), icon: "lock", run: () => s7.force(name, null) }] : [];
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

  /** A left click changes the value at once: a bit turns over, a number is asked for. Everything else opens the menu. */
  async act(e: MouseEvent, asked: Asked) {
    const full = asked.name ? within(asked.name, s7.instance) : "";
    if (e.type === "contextmenu" || !full || !s7.on) return this.open(e, asked);
    e.preventDefault();
    e.stopPropagation();
    const turn = ++this.asked;
    const res = await api.s7Read([full]);
    if (turn !== this.asked) return;
    const now = res.ok ? res.data?.[0] : null;
    if (!now) return this.open(e, asked);
    if (now.type === "Bool") await setOnce(full, now.value === "TRUE" ? "FALSE" : "TRUE");
    else await newValue(full, now, false);
  }

  async open(e: MouseEvent, { name, title, edit, uses }: Asked) {
    e.preventDefault();
    e.stopPropagation();
    // From the keyboard there is no pointer: the menu opens at the element.
    const box = (e.target as Element | null)?.getBoundingClientRect?.();
    const x = e.clientX || (box?.left ?? 0);
    const y = e.clientY || (box?.bottom ?? 0);
    const turn = ++this.asked;
    const full = name ? within(name, s7.instance) : "";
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
        { title: [title, name].filter(Boolean).join(" "), items: values.slice(0, split) },
        { items: values.slice(split) },
        {
          items: [
            ...(name ? [{ label: t("Dodaj do Watch"), icon: "eye" as const, run: () => addToWatch(name) }] : []),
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
