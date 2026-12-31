/** Errors of the backend in the language of the window. The code and its values come from `src-tauri/src/fault.rs`. */
import { perLanguage, t } from "../i18n/index.svelte";

export interface Fault {
  code: string;
  params?: Record<string, string>;
}

/** `{name}` stands for a value of the error. */
const WORDS = perLanguage((): Record<string, string> => ({
  COMPILE_EMPTY_NETWORK: t("Sieć jest pusta: nie ma elementów ani gałęzi"),
  COMPILE_EMPTY_BRANCH: t("W sieci jest pusta gałąź równoległa"),
  COMPILE_BIT_AS_WORD: t("{address} to bit, a w tym miejscu potrzebne jest słowo ({operand}): Network {network}"),
  COMPILE_USED_TWICE: t("{instance} jest użyty dwa razy: Network {network}, a przedtem Network {firstNetwork}"),
  COMPILE_NOT_TWO_WORDS: t("{address} nie pomieści liczby 32-bitowej ({operand}): Network {network}. Potrzebne są dwa rejestry R, MR albo IW"),
  COMPILE_CONSTANT: t("Stała {value} nie może stać w tym miejscu: Network {network}"),
  COMPILE_READ_ONLY: t("Do {address} nie można zapisywać: Network {network}"),
  COMPILE_COIL_IN_BRANCH: t("Cewka stoi w gałęzi równoległej, a jej miejsce jest na końcu sieci: Network {network}"),
  COMPILE_BAD_TYPE: t("{name} nie działa na liczbach REAL: Network {network}. Wybierz WORD, INT albo DINT"),
  COMPILE_SERIALIZE: t("Nie zapisano programu: {reason}"),
  ALREADY_RUNNING: t("Symulacja już działa"),
  ENGINE_THREAD: t("System nie uruchomił wątku skanu: {reason}"),
  OUT_OF_RANGE: t("Adres poza pamięcią: {area} {index}"),
  BAD_FORCE_VALUE: t("Tej wartości nie można wymusić: {value} ({area})"),
  BAD_FORCE_BIT: t("Tego bitu nie można wymusić: {bit} ({area})"),
  TRIAL_DIVIDE_BY_ZERO: t("Próba na kopii: program zatrzymałby sterownik dzieleniem przez zero"),
  TRIAL_OVERFLOW: t("Próba na kopii: program zatrzymałby sterownik przepełnieniem w obliczeniu"),
  TRIAL_MEMORY: t("Próba na kopii: program zatrzymałby sterownik błędem pamięci ({reason})"),
  NOT_MEMORY: t("Stała nie leży w pamięci"),
}));

/** The sentence for a fault, or null for a code that this window does not know. */
export function faultWords(fault: Fault | null | undefined): string | null {
  const words = fault ? WORDS()[fault.code] : undefined;
  return words ? words.replace(/\{(\w+)\}/g, (hole, name: string) => fault?.params?.[name] ?? hole) : null;
}
