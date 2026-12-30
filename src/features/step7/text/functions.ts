/**
 * The functions of SCL that the simulator runs, with their parameters: for the names at the caret, the help
 * in the brackets and the check. The same list as `worked.rs` and `SILENT` in `src-tauri/src/s7/lib.rs`.
 */
import { perLanguage, t } from "../../../shared/i18n/index.svelte";

export interface Fun {
  name: string;
  /** Names of the parameters; one with `?` can be left out, one with `=>` is an output, and `…` stands for more of them. */
  params: string[];
  about: string;
}

const TYPES = "BOOL BYTE WORD DWORD LWORD SINT INT DINT LINT USINT UINT UDINT ULINT REAL LREAL CHAR WCHAR TIME LTIME S5TIME DATE TOD LTOD DT LDT".split(" ");
/** Those that the list at the caret offers first. */
const USUAL = ["BOOL", "INT", "DINT", "REAL", "WORD", "DWORD", "BYTE", "TIME"];

const table = perLanguage((): Map<string, Fun> => {
  const all = new Map<string, Fun>();
  const add = (names: string, params: string, about: string) => {
    for (const name of names.split(" ")) all.set(name, { name, params: params ? params.split(" ") : [], about });
  };
  add("ABS", "IN", t("Wartość bez znaku"));
  add("NEG", "IN", t("Zmienia znak"));
  add("SQR", "IN", t("Kwadrat"));
  add("SQRT", "IN", t("Pierwiastek"));
  add("LN", "IN", t("Logarytm naturalny"));
  add("EXP", "IN", t("Potęga liczby e"));
  add("SIN COS TAN ASIN ACOS ATAN", "IN", t("Funkcja kąta w radianach"));
  add("FRAC", "IN", t("Część ułamkowa"));
  add("ROUND", "IN", t("Zaokrągla do liczby całkowitej"));
  add("TRUNC", "IN", t("Odcina część ułamkową"));
  add("CEIL", "IN", t("Zaokrągla w górę"));
  add("FLOOR", "IN", t("Zaokrągla w dół"));
  add("EXPT", "IN1 IN2", t("IN1 do potęgi IN2"));
  add("MIN", "IN1 IN2 …", t("Najmniejsza z wartości"));
  add("MAX", "IN1 IN2 …", t("Największa z wartości"));
  add("LIMIT", "MN IN MX", t("Ogranicza IN do zakresu od MN do MX"));
  add("NORM_X", "MIN VALUE MAX", t("Zakres MIN…MAX na 0,0…1,0"));
  add("SCALE_X", "MIN VALUE MAX", t("0,0…1,0 na zakres MIN…MAX"));
  add("SHL SHR", "IN N", t("Przesuwa bity o N miejsc"));
  add("ROL ROR", "IN N", t("Obraca bity o N miejsc"));
  add("SWAP", "IN", t("Zamienia kolejność bajtów"));
  add("ENCO", "IN", t("Numer najniższego bitu z wartością 1"));
  add("DECO", "IN", t("Ustawia bit o numerze IN"));
  add("BITSUM", "IN", t("Liczba bitów z wartością 1"));
  add("SEL", "G IN0 IN1", t("IN0, gdy G = 0, a IN1, gdy G = 1"));
  add("MUX", "K IN0 IN1 …", t("Wejście o numerze K"));
  add("LEN", "IN", t("Długość tekstu"));
  add("MAX_LEN", "IN", t("Największa długość tekstu"));
  add("CONCAT", "IN1 IN2 …", t("Łączy teksty"));
  add("LEFT RIGHT", "IN L", t("L znaków z początku albo z końca tekstu"));
  add("MID", "IN L P", t("L znaków od miejsca P"));
  add("DELETE", "IN L P", t("Usuwa L znaków od miejsca P"));
  add("INSERT", "IN1 IN2 P", t("Wstawia IN2 do IN1 za miejscem P"));
  add("REPLACE", "IN1 IN2 L P", t("Zastępuje L znaków od miejsca P"));
  add("FIND", "IN1 IN2", t("Miejsce IN2 w IN1"));
  add("S_CONV", "IN OUT=>", t("Zamienia tekst na liczbę albo liczbę na tekst"));
  add("CONVERT", "IN OUT=>", t("Zmienia typ wartości"));
  add("MOVE_BLK UMOVE_BLK", "IN COUNT OUT=>", t("Kopiuje COUNT elementów tablicy"));
  add("FILL_BLK UFILL_BLK", "IN COUNT OUT=>", t("Wypełnia COUNT elementów tablicy"));
  add("MOVE_BLK_VARIANT", "SRC COUNT SRC_INDEX DEST_INDEX DEST=>", t("Kopiuje COUNT elementów tablicy"));
  add("SERIALIZE", "SRC_VARIABLE DEST_ARRAY=> POS", t("Zmienna do tablicy bajtów"));
  add("DESERIALIZE", "SRC_ARRAY DEST_VARIABLE=> POS", t("Tablica bajtów do zmiennej"));
  add("RD_SYS_T RD_LOC_T", "OUT=>", t("Czyta zegar sterownika"));
  add("T_ADD T_SUB T_DIFF", "IN1 IN2", t("Działanie na czasie"));
  add("T_COMBINE", "IN1 IN2", t("Łączy datę i godzinę"));
  add("TIME_TCK", "", t("Milisekundy od startu"));
  add("PEEK PEEK_BYTE PEEK_WORD PEEK_DWORD", "area dbNumber byteOffset", t("Czyta pamięć według numeru"));
  add("POKE", "area dbNumber byteOffset value", t("Zapisuje pamięć według numeru"));
  for (const from of TYPES) for (const to of [...TYPES, "STRING", "WSTRING"]) if (from !== to) add(`${from}_TO_${to}`, "IN", t("Zamienia {0} na {1}", from, to));
  for (const to of TYPES) add(`STRING_TO_${to}`, "IN", t("Zamienia {0} na {1}", "STRING", to));
  return all;
});

/** They run too, but one seldom writes them by hand: no parameters are told. */
const OTHERS = new Set(
  (
    "ADD SUB MUL DIV MOD AND OR XOR INC DEC INV INVERT RL RR CHARS_TO_STRG STRG_TO_CHARS CONV T_CONV BLKMOV UBLKMOV FILL MOVEBLOCKI MOVEBLOCKU FILLBLOCKI FILLBLOCKU " +
    "VARIANTGET VARIANTPUT COUNTOFELEMENTS LOWER_BOUND UPPER_BOUND WR_SYS_T WR_LOC_T RUNTIME RT_INFO T_COMP S_COMP POKE_BOOL S_ODT S_ODTS S_PULSE S_PEXT S_OFFDT " +
    "DPRD_DAT DPWR_DAT RESET_TIMER PRESET_TIMER S_CU S_CD S_CUD LED GEO2LOG LOG2GEO DEVICESTATES MODULESTATES GETINSTANCEPATH GETINSTANCENAME GETSYMBOLPATH GETSYMBOLNAME " +
    "D_ACT_DP SET_TIMEZONE SNC_RTCB GEN_DIAG GET_DIAG GETBLOCKNAME GETCHECKSUM RE_TRIGR PRODIAG GEN_USRMSG EN_AIRT DIS_AIRT EN_IRT DIS_IRT IO2MOD RD_ADDR T_CONFIG " +
    "QRY_CINT SET_CINT ATTACH DETACH SRT_DINT CAN_DINT QRY_DINT WAIT SYNC_PI SYNC_PO UPDAT_PI UPDAT_PO READ_DBL WRIT_DBL CREATE_DB DELETE_DB ATTR_DB GET_ERROR GET_ERR_ID " +
    "RECIPEEXPORT RECIPEIMPORT CTRL_PWM PORT_CFG GET_IM_DATA ASI_CTRL DPNRM_DG DPSYC_FR"
  ).split(" "),
);
const PATTERNS = /^(ROUND|TRUNC|CEIL|FLOOR|PEEK)_\w+$|^CONCAT_DATE_\w+$|^\w+_TO_\w+$/;
const PARTS = new Set([...TYPES, "STRING", "WSTRING", "DTL", "TIME_OF_DAY", "LTIME_OF_DAY", "DATE_AND_TIME", "DATE_AND_LTIME"]);

/** Functions of STEP 7 that the simulator does not run. */
const ONLY_TIA = new Set(
  ("TYPEOF TYPEOFELEMENTS TYPEOFDB IS_ARRAY IS_NULL NOT_NULL REF STRG_VAL VAL_STRG ATH HTA GATHER SCATTER GATHER_BLK SCATTER_BLK BLOCK_DB_TO_WORD VARIANT_TO_DB_ANY DB_ANY_TO_VARIANT " +
    "BCD16_TO_INT BCD32_TO_DINT INT_TO_BCD16 DINT_TO_BCD32 JOIN SPLIT GETSYMBOLFORREFERENCE RUNTIMEMETER RTM READLITTLE WRITELITTLE READBIG WRITEBIG READ_LITTLE WRITE_LITTLE READ_BIG WRITE_BIG " +
    "READFROMARRAYDB WRITETOARRAYDB ASSIGNMENT_ATTEMPT CMP_EQ_TYPE SET_SW MODULE_STATE DB_ANY_TO_UINT UINT_TO_DB_ANY EQ_TYPE NE_TYPE").split(" "),
);

export const funOf = (name: string): Fun | undefined => table().get(name.toUpperCase());

export function standing(name: string): "runs" | "tia" | "unknown" {
  const upper = name.toUpperCase();
  if (table().has(upper) || OTHERS.has(upper)) return "runs";
  if (ONLY_TIA.has(upper)) return "tia";
  if (!PATTERNS.test(upper)) return "unknown";
  if (!upper.includes("_TO_")) return PARTS.has(upper.slice(upper.lastIndexOf("_") + 1)) || upper.startsWith("CONCAT_DATE_") ? "runs" : "unknown";
  const [from = "", to = ""] = upper.split("_TO_");
  return [from, to].every((x) => PARTS.has(x) || /^(BCD\d+|HW_|OB_|CONN_|BLOCK_|DB_)/.test(x)) ? "runs" : "unknown";
}

/** What a function gives, when its name tells it. */
export const resultOf = (name: string): string => {
  const to = standing(name) === "runs" ? (/_TO_(\w+)$/i.exec(name)?.[1]?.toUpperCase() ?? "") : "";
  return TYPES.includes(to) ? to : "";
};

/** For the list at the caret: names that begin so, then those that have it inside; what one uses most comes first. */
export function functionsFor(wanted: string): Fun[] {
  const upper = wanted.toUpperCase();
  const plain = upper.replaceAll("_", "");
  const seldom = (name: string) => (name.includes("_TO_") ? name.split("_TO_").filter((x) => !USUAL.includes(x)).length + 1 : 0);
  const rank = ({ name }: Fun) => (name.startsWith(upper) ? 0 : name.replaceAll("_", "").startsWith(plain) ? 1 : plain.length > 2 && name.includes(upper) ? 6 : -1);
  return [...table().values()]
    .map((fun) => ({ fun, at: rank(fun) }))
    .filter(({ at }) => at >= 0)
    .sort((a, b) => a.at + seldom(a.fun.name) - (b.at + seldom(b.fun.name)))
    .map(({ fun }) => fun);
}

/** How many letters have to change. */
function distance(a: string, b: string): number {
  let row = Array.from({ length: b.length + 1 }, (_, i) => i);
  for (let i = 1; i <= a.length; i++) {
    const next = [i];
    for (let k = 1; k <= b.length; k++) next.push(Math.min(row[k]! + 1, next[k - 1]! + 1, row[k - 1]! + (a[i - 1] === b[k - 1] ? 0 : 1)));
    row = next;
  }
  return row[b.length]!;
}

/** The function that was probably meant, or nothing. */
export function meant(name: string): string {
  const wanted = name.toUpperCase().replaceAll("_", "");
  let best = { name: "", far: Math.ceil(wanted.length * 0.4) + 0.5 };
  if (wanted.length < 3) return "";
  for (const fun of table().keys()) {
    const bare = fun.replaceAll("_", "");
    if (Math.abs(bare.length - wanted.length) >= best.far) continue;
    const far = distance(wanted, bare);
    if (far < best.far) best = { name: fun, far };
  }
  return best.name;
}

const nameOf = (param: string) => param.replace(/\?$|=>$/, "");
/** The call with its parameters; `§` is where one writes first. One parameter needs no name. */
export function callOf({ name, params }: Fun): string {
  const real = params.filter((p) => p !== "…");
  if (real.length < 2 && !real[0]?.endsWith("=>")) return `${name}(${real.length ? "§" : ""})`;
  return `${name}(${real.map((p, i) => `${nameOf(p)} ${p.endsWith("=>") ? "=>" : ":="} ${i ? "" : "§"}`.trimEnd()).join(", ")})`;
}
