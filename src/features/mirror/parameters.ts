/** Parameters of modules and drives with words that one can read. */
const NAMES: [RegExp, string][] = [
  [/^(Failsafe_)?InputDelay/, "Filtr wejścia (opóźnienie)"],
  [/^ChannelActivated$|^Failsafe_Activated$/, "Kanał włączony"],
  [/^DiagnosticsWireBreak/, "Diagnostyka przerwania przewodu"],
  [/^DiagnosticsShortCircuitToGround/, "Diagnostyka zwarcia do masy"],
  [/^DiagnosticsShortCircuitToLplus/, "Diagnostyka zwarcia do L+"],
  [/^DiagnosticsNoSupplyVoltage/, "Diagnostyka braku napięcia"],
  [/^DiagnosticsRedundantPowerSupply/, "Zasilanie redundantne"],
  [/^HardwareInterruptRisingEdge/, "Przerwanie od zbocza narastającego"],
  [/^HardwareInterruptFallingEdge/, "Przerwanie od zbocza opadającego"],
  [/^PulseStretching/, "Wydłużanie impulsu"],
  [/^ParameterSettings/, "Ustawienia kanału"],
  [/^ChannelTypeForIO/, "Rodzaj kanału"],
  [/^ReactionToCpuStop/, "Zachowanie przy STOP CPU"],
  [/^ReactionToError/, "Zachowanie przy błędzie"],
  [/^PotentialGroup/, "Podstawka (grupa potencjałów)"],
  [/^EnableValueStatus/, "Status wartości (QI)"],
  [/^Failsafe_SensorEvaluation/, "Ocena czujnika"],
  [/^Failsafe_SensorSupply/, "Zasilanie czujnika"],
  [/^Failsafe_DiscrepancyBehavior/, "Przy rozbieżności"],
  [/^Failsafe_DiscrepancyTime$/, "Czas rozbieżności"],
  [/^Failsafe_ReintegrationAfterDiscrepancy/, "Powrót po rozbieżności"],
  [/^Failsafe_ChatterMonitoring/, "Nadzór drgań"],
  [/^Failsafe_FSourceAddress/, "Adres F źródłowy"],
  [/^Failsafe_FDestinationAddress/, "Adres F docelowy"],
  [/^Failsafe_FMonitoringtime/i, "Czas nadzoru F"],
  [/^Failsafe_FIODBName/, "DB modułu F"],
  [/^Failsafe_FIODBNumber/, "Numer DB modułu F"],
  [/^Failsafe_BehaviorAfterChannelFault/, "Po błędzie kanału F"],
  [/^Telegram MainTelegram/, "Telegram główny"],
  [/^Telegram SafetyTelegram/, "Telegram Safety"],
  [/^Telegram (\w+)/, "Telegram"],
  [/^CycleMaximumCycleTime/, "Maksymalny czas cyklu"],
  [/^CycleMinimumCycleTime/, "Minimalny czas cyklu"],
  [/^CycleCommunicationLoad/, "Obciążenie komunikacją"],
  [/^ClockMemoryByteAddress/, "Bajt zegara %MB"],
  [/^SystemMemoryByteAddress/, "Bajt systemowy %MB"],
  [/^StartupActionAfterPowerOn/, "Po włączeniu zasilania"],
  [/^ProtectionEnablePutGet/, "Dostęp PUT/GET"],
  [/^WebserverActivate/, "Serwer WWW"],
  [/^OpcUaServer/, "Serwer OPC UA"],
  [/^MediaRedundancyRole/, "Rola w pierścieniu (MRP)"],
  [/^TimeSynchronizationServer(\d)/, "Serwer czasu NTP"],
  [/^TransmissionRateAndDuplex/, "Prędkość portu"],
  [/^FirmwareVersion/, "Firmware"],
  [/^PnDeviceNumber/, "Numer urządzenia PROFINET"],
  [/^StartupComparisonPreset/, "Zgodność modułu przy starcie"],
  [/^PrioritizedStartup/, "Szybki start"],
  [/^OptionalIoDevice/, "Urządzenie opcjonalne"],
  [/^PortMonitoring/, "Nadzór portu"],
  [/^RingPort/, "Port pierścienia"],
  [/^Author$/, "Autor"],
  [/^Comment$/, "Komentarz"],
];

/** Of no use to a reader, or told elsewhere. */
const DULL =
  /Guid|Uid|TypeIdentifier|Internal|^Id$|IsReadOnly|CustomIdentity|InterfaceOperatingMode|InterfaceType|^Channel(Address|Width)$|^IoType$|^Number$|^Type$|License|InstallationDate|ShortDesignation|^Label$|InterfaceLabel|^Gsd|^IsProfi|SharedDevice|CableName|CableLength|SignalDelay|MediumAttachment|^EndOf|LLDP|AlternativePartner|AlternativeRedundancy|CRC|Signature|ParVersion|CheckSeqNr|CheckiPar|FBlockID|ManualAssignment|StartupTimeOfSensor|TimeForShortCircuit|ShortCircuitTest_|MonitoringWindow|NumberOfSignalChanges|Fragment|DisplayTime|DisplayUpdate|TimeOfDay(Standard|Daylight)|PortActivation|AutoNegotiation|Bandwidth/;

/** Values as the library of Siemens names them (`Siemens.Engineering.HW`). */
const DELAY = "0,05 ms|0,1 ms|0,5 ms|0,4 ms|0,8 ms|1,6 ms|3,2 ms|6,4 ms|wyłączony|12,8 ms|20 ms|15 ms|3 ms|0,2 µs|0,4 µs|brak|0,2 ms|10 ms|30 ms|40 ms|50 ms|60 ms|70 ms|80 ms".split("|");
const F_DELAY: Record<string, string> = { 0: "0 ms", 1: "0,4 ms", 2: "0,8 ms", 3: "1,6 ms", 4: "3,2 ms", 5: "0,5 ms", 6: "6,4 ms", 7: "3 ms", 12: "12,8 ms" };
const VALUES: Record<string, (value: string) => string | undefined> = {
  InputDelay: (v) => DELAY[Number(v)],
  Failsafe_InputDelay: (v) => F_DELAY[v] ?? `${v} ms`,
  PulseStretching: (v) => ["brak", "0,5 s", "1 s", "2 s", "0,05 s", "0,1 s", "0,2 s"][Number(v)],
  ParameterSettings: (v) => ["ręczne", "z szablonu"][Number(v)],
  ChannelTypeForIO: (v) => ["wejście", "wyjście"][Number(v)],
  PotentialGroup: (v) => ["ciemna, potencjał z lewej", "jasna, nowa grupa"][Number(v)],
  ReactionToCpuStop: (v) => ({ 0: "bez napięcia", 1: "ostatnia wartość", 2: "wartość zastępcza", 3: "stop", 4: "praca dalej", 6: "wyłączenie" })[v],
  ReactionToError: (v) => ["wartość zastępcza", "ostatnia wartość", "wartość zastępcza 0"][Number(v)],
  DiagnosticsRedundantPowerSupply: (v) => ({ 0: "nie", 1: "tak", 3: "wymagane" })[v],
  StartupActionAfterPowerOn: (v) =>
    ["pozostaje w STOP", "gorący restart do RUN", "zimny restart", "tryb sprzed wyłączenia", "ciepły restart", "gorący restart"][Number(v)],
  StartupComparisonPresetToActualModule: (v) => ["jak w CPU", "tylko zgodny moduł", "także inny moduł"][Number(v)],
  Failsafe_SensorEvaluation: (v) => ["1oo1", "1oo2, zgodne", "1oo2, przeciwne", "1oo2, 3 przewody", "1oo2, 4 przewody"][Number(v)],
  Failsafe_SensorSupply: (v) => (Number(v) < 8 ? `VS${v}` : { 8: "zewnętrzne", 9: "zewnętrzne", 10: "wewnętrzne" }[v]),
  Failsafe_DiscrepancyBehavior: (v) => ["ostatnia ważna wartość", "wartość 0"][Number(v)],
  Failsafe_DiscrepancyTime: (v) => `${v} ms`,
  Failsafe_ReintegrationAfterDiscrepancyError: (v) => ["bez testu sygnałem 0", "po teście sygnałem 0"][Number(v)],
  Failsafe_FMonitoringtime: (v) => `${v} ms`,
  CycleMaximumCycleTime: (v) => `${v} ms`,
  CycleMinimumCycleTime: (v) => `${v} ms`,
  CycleCommunicationLoad: (v) => `${v} %`,
};

export interface Parameter {
  key: string;
  name: string;
  value: string;
}

export function readable(params: Record<string, string> | undefined): Parameter[] {
  return Object.entries(params ?? {})
    .filter(([key, value]) => !DULL.test(key) && value !== "" && value !== "0.0.0.0")
    .map(([key, value]) => ({
      key,
      name: NAMES.find(([pattern]) => pattern.test(key))?.[1] ?? key.replace("Failsafe_", "F: ").replace(/([a-z])([A-Z])/g, "$1 $2"),
      value: VALUES[key]?.(value) ?? (value === "True" ? "tak" : value === "False" ? "nie" : value),
    }))
    .sort((a, b) => Number(!NAMES.some(([p]) => p.test(a.key))) - Number(!NAMES.some(([p]) => p.test(b.key))) || a.name.localeCompare(b.name));
}

/** Channels with the same settings stand in one row: `0–7`. */
export function sameSettings(channels: { io: string; number: number; params: Parameter[] }[]): { channels: string; io: string; params: Parameter[] }[] {
  const all = new Map<string, { numbers: number[]; io: string; params: Parameter[] }>();
  for (const c of channels) {
    if (!c.params.length) continue;
    const key = `${c.io}\n${c.params.map((p) => `${p.key}=${p.value}`).join("\n")}`;
    if (!all.has(key)) all.set(key, { numbers: [], io: c.io, params: c.params });
    all.get(key)!.numbers.push(c.number);
  }
  const ranges = (numbers: number[]) => {
    const out: [number, number][] = [];
    for (const n of numbers.sort((a, b) => a - b)) {
      const last = out.at(-1);
      if (last && last[1] === n - 1) last[1] = n;
      else out.push([n, n]);
    }
    return out.map(([a, b]) => (a === b ? `${a}` : `${a}–${b}`)).join(", ");
  };
  return [...all.values()].map(({ numbers, io, params }) => ({ channels: ranges(numbers), io, params }));
}
