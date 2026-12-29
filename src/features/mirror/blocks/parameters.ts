/** Parameters of modules and drives with words that one can read. */
import { perLanguage, t } from "../../../shared/i18n/index.svelte";

const NAMES = perLanguage((): [RegExp, string][] => [
  [/^(Failsafe_)?InputDelay/, t("Filtr wejścia (opóźnienie)")],
  [/^ChannelActivated$|^Failsafe_Activated$/, t("Kanał włączony")],
  [/^DiagnosticsWireBreak/, t("Diagnostyka przerwania przewodu")],
  [/^DiagnosticsShortCircuitToGround/, t("Diagnostyka zwarcia do masy")],
  [/^DiagnosticsShortCircuitToLplus/, t("Diagnostyka zwarcia do L+")],
  [/^DiagnosticsNoSupplyVoltage/, t("Diagnostyka braku napięcia")],
  [/^DiagnosticsRedundantPowerSupply/, t("Zasilanie redundantne")],
  [/^HardwareInterruptRisingEdge/, t("Przerwanie od zbocza narastającego")],
  [/^HardwareInterruptFallingEdge/, t("Przerwanie od zbocza opadającego")],
  [/^PulseStretching/, t("Wydłużanie impulsu")],
  [/^ParameterSettings/, t("Ustawienia kanału")],
  [/^ChannelTypeForIO/, t("Rodzaj kanału")],
  [/^ReactionToCpuStop/, t("Zachowanie przy STOP CPU")],
  [/^ReactionToError/, t("Zachowanie przy błędzie")],
  [/^PotentialGroup/, t("Podstawka (grupa potencjałów)")],
  [/^EnableValueStatus/, t("Status wartości (QI)")],
  [/^Failsafe_SensorEvaluation/, t("Ocena czujnika")],
  [/^Failsafe_SensorSupply/, t("Zasilanie czujnika")],
  [/^Failsafe_DiscrepancyBehavior/, t("Przy rozbieżności")],
  [/^Failsafe_DiscrepancyTime$/, t("Czas rozbieżności")],
  [/^Failsafe_ReintegrationAfterDiscrepancy/, t("Powrót po rozbieżności")],
  [/^Failsafe_ChatterMonitoring/, t("Nadzór drgań")],
  [/^Failsafe_FSourceAddress/, t("Adres F źródłowy")],
  [/^Failsafe_FDestinationAddress/, t("Adres F docelowy")],
  [/^Failsafe_FMonitoringtime/i, t("Czas nadzoru F")],
  [/^Failsafe_FIODBName/, t("DB modułu F")],
  [/^Failsafe_FIODBNumber/, t("Numer DB modułu F")],
  [/^Failsafe_BehaviorAfterChannelFault/, t("Po błędzie kanału F")],
  [/^Telegram MainTelegram/, t("Telegram główny")],
  [/^Telegram SafetyTelegram/, t("Telegram Safety")],
  [/^Telegram (\w+)/, "Telegram"],
  [/^CycleMaximumCycleTime/, t("Maksymalny czas cyklu")],
  [/^CycleMinimumCycleTime/, t("Minimalny czas cyklu")],
  [/^CycleCommunicationLoad/, t("Obciążenie komunikacją")],
  [/^ClockMemoryByteAddress/, t("Bajt zegara %MB")],
  [/^SystemMemoryByteAddress/, t("Bajt systemowy %MB")],
  [/^StartupActionAfterPowerOn/, t("Po włączeniu zasilania")],
  [/^ProtectionEnablePutGet/, t("Dostęp PUT/GET")],
  [/^WebserverActivate/, t("Serwer WWW")],
  [/^OpcUaServer/, t("Serwer OPC UA")],
  [/^MediaRedundancyRole/, t("Rola w pierścieniu (MRP)")],
  [/^TimeSynchronizationServer(\d)/, t("Serwer czasu NTP")],
  [/^TransmissionRateAndDuplex/, t("Prędkość portu")],
  [/^FirmwareVersion/, "Firmware"],
  [/^PnDeviceNumber/, t("Numer urządzenia PROFINET")],
  [/^StartupComparisonPreset/, t("Zgodność modułu przy starcie")],
  [/^PrioritizedStartup/, t("Szybki start")],
  [/^OptionalIoDevice/, t("Urządzenie opcjonalne")],
  [/^PortMonitoring/, t("Nadzór portu")],
  [/^RingPort/, t("Port pierścienia")],
  [/^Author$/, t("Autor")],
  [/^Comment$/, t("Komentarz")],
]);

/** Of no use to a reader, or told elsewhere. */
const DULL =
  /Guid|Uid|TypeIdentifier|Internal|^Id$|IsReadOnly|CustomIdentity|InterfaceOperatingMode|InterfaceType|^Channel(Address|Width)$|^IoType$|^Number$|^Type$|License|InstallationDate|ShortDesignation|^Label$|InterfaceLabel|^Gsd|^IsProfi|SharedDevice|CableName|CableLength|SignalDelay|MediumAttachment|^EndOf|LLDP|AlternativePartner|AlternativeRedundancy|CRC|Signature|ParVersion|CheckSeqNr|CheckiPar|FBlockID|ManualAssignment|StartupTimeOfSensor|TimeForShortCircuit|ShortCircuitTest_|MonitoringWindow|NumberOfSignalChanges|Fragment|DisplayTime|DisplayUpdate|TimeOfDay(Standard|Daylight)|PortActivation|AutoNegotiation|Bandwidth/;

/** Values as the library of Siemens names them (`Siemens.Engineering.HW`). */
const DELAY = perLanguage(() => t("0,05 ms|0,1 ms|0,5 ms|0,4 ms|0,8 ms|1,6 ms|3,2 ms|6,4 ms|wyłączony|12,8 ms|20 ms|15 ms|3 ms|0,2 µs|0,4 µs|brak|0,2 ms|10 ms|30 ms|40 ms|50 ms|60 ms|70 ms|80 ms").split("|"));
const F_DELAY = perLanguage((): Record<string, string> => ({ 0: "0 ms", 1: t("0,4 ms"), 2: t("0,8 ms"), 3: t("1,6 ms"), 4: t("3,2 ms"), 5: t("0,5 ms"), 6: t("6,4 ms"), 7: "3 ms", 12: t("12,8 ms") }));
const VALUES: Record<string, (value: string) => string | undefined> = {
  InputDelay: (v) => DELAY()[Number(v)],
  Failsafe_InputDelay: (v) => F_DELAY()[v] ?? `${v} ms`,
  PulseStretching: (v) => t("brak|0,5 s|1 s|2 s|0,05 s|0,1 s|0,2 s").split("|")[Number(v)],
  ParameterSettings: (v) => [t("ręczne"), t("z szablonu")][Number(v)],
  ChannelTypeForIO: (v) => [t("wejście"), t("wyjście")][Number(v)],
  PotentialGroup: (v) => [t("ciemna, potencjał z lewej"), t("jasna, nowa grupa")][Number(v)],
  ReactionToCpuStop: (v) => ({ 0: t("bez napięcia"), 1: t("ostatnia wartość"), 2: t("wartość zastępcza"), 3: "stop", 4: t("praca dalej"), 6: t("wyłączenie") })[v],
  ReactionToError: (v) => [t("wartość zastępcza"), t("ostatnia wartość"), t("wartość zastępcza 0")][Number(v)],
  DiagnosticsRedundantPowerSupply: (v) => ({ 0: t("nie"), 1: t("tak"), 3: t("wymagane") })[v],
  StartupActionAfterPowerOn: (v) =>
    [t("pozostaje w STOP"), t("gorący restart do RUN"), t("zimny restart"), t("tryb sprzed wyłączenia"), t("ciepły restart"), t("gorący restart")][Number(v)],
  StartupComparisonPresetToActualModule: (v) => [t("jak w CPU"), t("tylko zgodny moduł"), t("także inny moduł")][Number(v)],
  Failsafe_SensorEvaluation: (v) => ["1oo1", t("1oo2, zgodne"), t("1oo2, przeciwne"), t("1oo2, 3 przewody"), t("1oo2, 4 przewody")][Number(v)],
  Failsafe_SensorSupply: (v) => (Number(v) < 8 ? `VS${v}` : { 8: t("zewnętrzne"), 9: t("zewnętrzne"), 10: t("wewnętrzne") }[v]),
  Failsafe_DiscrepancyBehavior: (v) => [t("ostatnia ważna wartość"), t("wartość 0")][Number(v)],
  Failsafe_DiscrepancyTime: (v) => `${v} ms`,
  Failsafe_ReintegrationAfterDiscrepancyError: (v) => [t("bez testu sygnałem 0"), t("po teście sygnałem 0")][Number(v)],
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
      name: NAMES().find(([pattern]) => pattern.test(key))?.[1] ?? key.replace("Failsafe_", "F: ").replace(/([a-z])([A-Z])/g, "$1 $2"),
      value: VALUES[key]?.(value) ?? (value === "True" ? t("tak") : value === "False" ? t("nie") : value),
    }))
    .sort((a, b) => Number(!NAMES().some(([p]) => p.test(a.key))) - Number(!NAMES().some(([p]) => p.test(b.key))) || a.name.localeCompare(b.name));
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
