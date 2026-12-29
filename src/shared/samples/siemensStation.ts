/**
 * The sewage pumping station that a new project for Siemens can start from. The
 * program is written and tested in `src-tauri/src/tia/station.rs`.
 */
import station from "../../../programs/przepompownia_siemens.json";
import type { TiaProject, WatchAccess, WatchTable } from "../types";
import { createWatchTable } from "../project/watchTables";

export const STATION_NAME = "Przepompownia_sciekow";

export function stationContent(): TiaProject {
  // A copy: the editor changes what it gets.
  return structuredClone(station) as unknown as TiaProject;
}

const SECTIONS: { name: string; access: WatchAccess; tags: string[] }[] = [
  { name: "Zbiornik", access: "rw", tags: ["Poziom_cm", "Doplyw", "Wydajnosc", "Symulacja"] },
  { name: "Pompy", access: "ro", tags: ["Pompa_1", "Pompa_2", "Kolej_P2", "Druga_zgoda", "Liczba_startow_P1", "Liczba_startow_P2"] },
  { name: "Obsługa", access: "rw", tags: ["Tryb_auto", "P1_recznie", "P2_recznie", "Reset"] },
  { name: "Usterki do wypróbowania", access: "rw", tags: ["P1_termik_OK", "P2_termik_OK", "Suchobieg_OK", "Plywak_max"] },
  { name: "Alarmy", access: "ro", tags: ["P1_awaria", "P2_awaria", "Alarm_poziom", "Lampa_awaria"] },
  { name: "Nastawy (cm)", access: "rw", tags: ["Prog_stop", "Prog_start", "Prog_druga", "Prog_alarm"] },
];

export function stationWatchTable(): WatchTable {
  const { tags } = stationContent();
  return createWatchTable(
    "Przepompownia",
    2,
    SECTIONS.map((section, s) => ({
      id: `station_ws_${s}`,
      name: section.name,
      items: section.tags.map((name) => {
        const tag = tags.find((t) => t.name === name)!;
        return { id: `station_wi_${name}`, address: tag.address_display, tagId: tag.id, access: section.access };
      }),
    })),
  );
}
