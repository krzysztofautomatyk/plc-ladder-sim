/** What a click on an element does while the program is only simulated. */
import { t } from "../../../shared/i18n/index.svelte";
import type { MenuItem } from "../../../shared/components/menu";
import { formatAddress } from "../../../shared/ladder/address/addressFormat";
import { readMemoryValue } from "../../../shared/ladder/memoryRead";
import { elementForceMatches, forceForAddress, forceTarget, quickBitField, simulationFields, type SimulationField } from "../../../shared/ladder/simulation";
import { plc } from "../../../shared/stores/plc.svelte";
import type { Address, LadderElement } from "../../../shared/types";

/** Only these take a value from outside once; everything else is held by a force. */
const once = (address: Address) => (address.area === "discrete" || address.area === "memory_bit") && address.bit == null;

const force = (field: SimulationField, on: boolean) => {
  const { area, index, bit } = forceTarget(field.address);
  return plc.setForce(area, index, on ? 1 : 0, bit);
};

/** Cycles and a reading of the window: then it is known whether the value has stayed. */
const later = () => new Promise((done) => setTimeout(done, 3 * plc.cycleMs + 250));

export async function setBit(field: SimulationField, on: boolean) {
  const { address } = field;
  if (forceForAddress(plc.forces, address)) return void (await force(field, on));
  if (!once(address)) {
    // The program writes it in every scan.
    if (await force(field, on)) plc.message = t("{0} = {1}, wymuszone: tę zmienną zapisuje program. Następne kliknięcie zwalnia.", formatAddress(address), on ? 1 : 0);
    return;
  }
  if (address.area === "discrete") await plc.setDiscreteValue(address.index, on);
  else await plc.setMemoryBitValue(address.index, on);
  if (plc.status?.run_state !== "run") return;
  await later();
  if ((readMemoryValue(plc.memory, address) !== 0) !== on && !forceForAddress(plc.forces, address)) {
    plc.message = t("Program nadpisał {0}. Aby utrzymać wartość, użyj Wymuś.", formatAddress(address));
  }
}

/** Turns the bit of a contact or coil over; false when the element has more than one value. */
export function turn(el: LadderElement): boolean {
  const field = quickBitField(el);
  if (field && forceForAddress(plc.forces, field.address)) void release(el);
  else if (field) void setBit(field, readMemoryValue(plc.memory, field.address) === 0);
  return !!field;
}

export async function release(el: LadderElement) {
  for (const { area, index, bit } of elementForceMatches(el, plc.forces)) await plc.releaseForce(area, index, bit ?? null);
}

/** The values of an element for the menu under the right mouse button. */
export function valueItems(el: LadderElement, dialog: () => void): MenuItem[] {
  const forced = elementForceMatches(el, plc.forces).length > 0;
  const free: MenuItem[] = forced ? [{ label: t("Zwolnij wymuszenie"), icon: "lock", keys: "F", run: () => void release(el) }] : [];
  const field = quickBitField(el);
  if (!field) return simulationFields(el).length ? [{ label: t("Zmień wartość…"), icon: "edit", run: dialog }, ...free] : [];
  const on = readMemoryValue(plc.memory, field.address) !== 0;
  const passing = t("Program może ją zmienić już w następnym cyklu. Wymuszenie trzyma wartość.");
  return [
    ...(once(field.address) && !forced
      ? [
          { label: t("Ustaw 1"), checked: on, title: passing, run: () => void setBit(field, true) },
          { label: t("Ustaw 0"), checked: !on, title: passing, run: () => void setBit(field, false) },
        ]
      : []),
    { label: t("Wymuś 1"), icon: "lock", run: () => void force(field, true) },
    { label: t("Wymuś 0"), icon: "lock", run: () => void force(field, false) },
    ...free,
  ];
}
