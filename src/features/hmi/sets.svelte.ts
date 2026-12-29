/** The sets of values in the window: writes them, takes them back, and keeps them in the project. */
import { api } from "../../shared/lib/api";
import { dialogs } from "../../shared/stores/dialogs.svelte";
import { plc } from "../../shared/stores/plc.svelte";
import type { Origin, PlantSet } from "../sim7/plant";
import { closed, MOST_SETS, refusedText, safetyOf, setWrong, withSet, type Done } from "../sim7/sets";
import { s7 } from "../sim7/s7.svelte";
import { freeId } from "./hmi";
import { keyOf, sureOf } from "./signals";
import { signs } from "./signs.svelte";

class Sets {
  readonly all = $derived(s7.plan?.sets ?? []);
  done = $state.raw<Done | null>(null);
  busy = $state(false);

  one(id: string | undefined): PlantSet | undefined {
    return this.all.find((s) => s.id === id);
  }

  /** Why its button does nothing now; empty: it works. */
  closed(id: string | undefined): string {
    return closed(this.one(id), s7.on, s7.status?.state);
  }

  readonly safety = (set: PlantSet) =>
    safetyOf(set, s7.plan, signs.all, (name) => ["confirmed", "stale"].includes(sureOf(signs.signal(name), signs.spots.get(keyOf(name))?.mark)));

  /** Every time and by name: what stands for safety is not changed by one careless click. */
  private async agreed(set: PlantSet, back: boolean): Promise<boolean> {
    const found = this.safety(set);
    const blind = !signs.all.length;
    if (!found.length && !blind) return true;
    return dialogs.confirm({
      title: back ? "Przywrócić także sygnały safety?" : "Ustawić także sygnały safety?",
      text: blind && !found.length ? "Lista sygnałów programu nie jest wczytana, więc nie wiadomo, czy w zestawie są sygnały safety." : `Zestaw „${set.name || set.id}” zmienia w symulacji sygnały safety. Wynik nic nie mówi o działaniu funkcji bezpieczeństwa.`,
      items: found.map((s) => `${s.to} (${s.why})`),
      confirmLabel: back ? "Przywróć" : "Ustaw",
      danger: true,
    });
  }

  async apply(id: string) {
    const set = this.one(id);
    const why = this.closed(id);
    if (!set || why || this.busy) {
      if (why) plc.message = why;
      if (set) signs.openSet(id);
      return;
    }
    this.busy = true;
    try {
      if (!(await this.agreed(set, false))) return;
      const res = await api.s7ApplySet(set);
      if (!res.ok || !res.data) return s7.refuse(res.error);
      const { refused, values } = res.data;
      if (refused.length) {
        plc.message = refusedText(refused);
        signs.openSet(id);
        return;
      }
      this.done = { id, after: new Map(values.map(([to, , after]) => [to, after])), scans: s7.status?.scans ?? 0 };
      const changed = values.filter(([, before, after]) => before !== after).length;
      plc.message = `„${set.name || id}”: ustawiono ${values.length}, zmieniło się ${changed}.${s7.status?.state === "pause" ? " Program zobaczy je w następnym cyklu." : ""}`;
    } finally {
      this.busy = false;
      s7.soon();
    }
  }

  /** Writes the values from before the last set; the program itself does not go back. */
  async back() {
    const id = s7.status?.set;
    if (!id || this.busy) return;
    this.busy = true;
    try {
      // What has been written counts and not what the set says by now.
      const values = (s7.status?.written ?? []).map(([to, origin]) => ({ to, value: "", origin: origin as Origin }));
      if (!(await this.agreed({ id, name: this.one(id)?.name, values }, true))) return;
      const res = await api.s7SetBack();
      if (!res.ok || !res.data) return s7.refuse(res.error);
      if (res.data.refused.length) plc.message = refusedText(res.data.refused);
      else {
        this.done = null;
        plc.message = `Przywrócono poprzednie wartości: ${res.data.values.length}. To, co program zrobił w międzyczasie, zostaje.`;
      }
    } finally {
      this.busy = false;
      s7.soon();
    }
  }

  // -- in the project ------------------------------------------------------------------

  save(id: string, set: PlantSet | null, kind = ""): boolean {
    const wrong = set ? setWrong(set) : "";
    if (wrong) {
      plc.message = wrong;
      return false;
    }
    if (this.done?.id === id) this.done = null;
    void s7.setPlan(withSet(s7.plan, id, set), kind);
    return true;
  }

  /** A new set without values; empty: there is no room for one more. */
  create(name: string): string {
    if (this.all.length >= MOST_SETS) {
      plc.message = `Projekt ma najwyżej ${MOST_SETS} zestawów.`;
      return "";
    }
    const id = freeId("zestaw", this.all.map((s) => s.id));
    return this.save(id, { id, name, values: [] }) ? id : "";
  }

  async approve(id: string) {
    const set = this.one(id);
    if (!set?.proposed) return;
    const { proposed: _, ...own } = set;
    const res = await api.s7SetApproved(set);
    if (!res.ok) return s7.refuse(res.error);
    // Somebody may have changed it in the meantime; that is another set.
    if (JSON.stringify(this.one(id)) !== JSON.stringify(set)) return;
    this.save(id, own);
  }

  async remove(id: string, buttons: number) {
    const set = this.one(id);
    if (!set) return;
    const text = `„${set.name || id}” ma zmiennych: ${set.values?.length ?? 0}.${buttons ? ` Przyciski na wizualizacji, które przestaną działać: ${buttons}.` : ""}`;
    if (await dialogs.confirm({ title: "Usunąć zestaw?", text, confirmLabel: "Usuń", danger: true })) {
      this.save(id, null);
      if (signs.set === id) signs.set = "";
    }
  }
}

export const sets = new Sets();
