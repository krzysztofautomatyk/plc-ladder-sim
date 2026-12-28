/** Parameters of modules and drives with words that one can read. */
const NAMES: [RegExp, string][] = [
  [/InputDelay/i, "Opóźnienie wejścia (filtr)"],
  [/WireBreak/i, "Diagnostyka przerwania przewodu"],
  [/ShortCircuit/i, "Diagnostyka zwarcia"],
  [/SupplyVoltage|NoSupply/i, "Diagnostyka napięcia zasilania"],
  [/ReactionToCpuStop|SubstituteValue/i, "Zachowanie przy STOP CPU"],
  [/RisingEdge/i, "Alarm od zbocza narastającego"],
  [/FallingEdge/i, "Alarm od zbocza opadającego"],
  [/PotentialGroup/i, "Grupa potencjałów"],
  [/MeasurementType|OutputType/i, "Rodzaj pomiaru lub wyjścia"],
  [/Range/i, "Zakres"],
  [/Smoothing/i, "Wygładzanie"],
  [/FailsafeSourceAddress|FSourceAddress/i, "Adres źródłowy F"],
  [/FailsafeDestinationAddress|FDestinationAddress/i, "Adres docelowy F"],
  [/FMonitoringTime|WatchdogTime/i, "Czas monitorowania"],
  [/UpdateTime|SendClock/i, "Czas aktualizacji PROFINET"],
  [/Comment$/i, "Komentarz"],
  [/Author/i, "Autor"],
  [/FirmwareVersion/i, "Firmware"],
  [/PlantDesignation|LocationIdentifier/i, "Oznaczenie w zakładzie"],
];

/** Of no use to a reader. */
const DULL = /Guid|Uid|TypeId|Internal|^Id$|IsReadOnly|CustomIdentity|InterfaceOperatingMode/i;

export interface Parameter {
  key: string;
  name: string;
  value: string;
}

export function readable(params: Record<string, string> | undefined): Parameter[] {
  return Object.entries(params ?? {})
    .filter(([key, value]) => !DULL.test(key) && value !== "")
    .map(([key, value]) => ({
      key,
      name: NAMES.find(([pattern]) => pattern.test(key))?.[1] ?? key.replace(/([a-z])([A-Z])/g, "$1 $2"),
      value: value === "True" ? "tak" : value === "False" ? "nie" : value,
    }))
    .sort((a, b) => Number(a.name === a.key) - Number(b.name === b.key) || a.name.localeCompare(b.name));
}
