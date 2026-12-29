/** The words of SCL and STL that the simulator understands, with what they do. */
import { perLanguage, t } from "../../../shared/i18n/index.svelte";

/** What stands behind an instruction of STL. */
export type Arg = "bit" | "bit?" | "none" | "value" | "value?" | "label" | "db" | "call";

export const STL = perLanguage((): Map<string, [arg: Arg, about: string]> => {
  const all = new Map<string, [Arg, string]>();
  const add = (names: string, arg: Arg, about: string) => {
    for (const name of names.split(" ")) all.set(name, [arg, about]);
  };
  add("A", "bit", t("AND z bitem"));
  add("AN", "bit", t("AND z negacją bitu"));
  add("O", "bit?", t("OR z bitem; samo O łączy grupy AND"));
  add("ON", "bit", t("OR z negacją bitu"));
  add("X XN", "bit", t("XOR z bitem"));
  add("A( AN( O( ON( X( XN(", "none", t("Otwiera nawias"));
  add(")", "none", t("Zamyka nawias"));
  add("=", "bit", t("Bit dostaje wynik logiczny"));
  add("S", "bit", t("Ustawia bit"));
  add("R", "bit", t("Kasuje bit, licznik albo timer"));
  add("FP", "bit", t("Zbocze narastające"));
  add("FN", "bit", t("Zbocze opadające"));
  add("NOT", "none", t("Odwraca wynik logiczny"));
  add("SET", "none", t("Wynik logiczny na 1"));
  add("CLR", "none", t("Wynik logiczny na 0"));
  add("SAVE", "none", t("Wynik logiczny do ENO"));
  add("L LC", "value", t("Ładuje wartość do akumulatora 1"));
  add("T", "value", t("Zapisuje akumulator 1 do zmiennej"));
  add("OPN AUF OPNDI", "db", t("Otwiera blok danych"));
  add("LAR1 LAR2 TAR1 TAR2 CAR +AR1 +AR2", "value?", t("Rejestr adresowy"));
  add("+I +D +R", "none", t("Dodaje akumulatory"));
  add("-I -D -R", "none", t("Odejmuje akumulatory"));
  add("*I *D *R", "none", t("Mnoży akumulatory"));
  add("/I /D /R", "none", t("Dzieli akumulatory"));
  add("MOD", "none", t("Reszta z dzielenia"));
  add("+", "value", t("Dodaje stałą"));
  for (const type of ["I", "D", "R"]) {
    add(`==${type} <>${type} >${type} <${type} >=${type} <=${type}`, "none", t("Porównuje akumulator 2 z akumulatorem 1"));
  }
  add("AW OW XOW AD OD XOD", "value?", t("Operacja na słowach"));
  add("SLW SRW SLD SRD SSI SSD RLD RRD", "value?", t("Przesuwa bity akumulatora 1"));
  add("TAK PUSH POP", "none", t("Zamienia albo kopiuje akumulatory"));
  add("INC DEC", "value", t("Zwiększa albo zmniejsza młodszy bajt"));
  add("ITD DTR RND TRUNC RND+ RND- BTI BTD ITB DTB CAW CAD", "none", t("Zmienia typ wartości"));
  add("INVI INVD NEGI NEGD NEGR", "none", t("Negacja wartości"));
  add("ABS SQR SQRT LN EXP SIN COS TAN", "none", t("Funkcja liczby Real"));
  add("SP SE SD SS SF", "bit", t("Uruchamia timer S5"));
  add("CU CD", "bit", t("Liczy w górę albo w dół"));
  add("CALL", "call", t("Wywołuje blok z parametrami"));
  add("UC CC", "call", t("Wywołuje blok bez parametrów"));
  add("BE BEU BEC", "none", t("Kończy blok"));
  add("NOP BLD", "value?", t("Nic nie robi"));
  add("JU", "label", t("Skok zawsze"));
  add("JC JCB JBI", "label", t("Skok, gdy wynik ma 1"));
  add("JCN JNB JNBI", "label", t("Skok, gdy wynik ma 0"));
  add("JZ JN JP JM JPZ JMZ JO JOS JUO", "label", t("Skok zależny od wyniku działania"));
  add("LOOP", "label", t("Pętla: zmniejsza licznik i skacze"));
  add("JL", "label", t("Skok według listy"));
  return all;
});

export const SCL_WORDS = "IF THEN ELSIF ELSE END_IF CASE OF END_CASE FOR TO BY DO END_FOR WHILE END_WHILE REPEAT UNTIL END_REPEAT CONTINUE EXIT RETURN GOTO REGION END_REGION AND OR XOR NOT MOD DIV TRUE FALSE ENO".split(" ");
export const SCL_FUNCTIONS = (
  "ABS NEG SQR SQRT LN EXP SIN COS TAN ASIN ACOS ATAN FRAC ROUND TRUNC CEIL FLOOR MIN MAX LIMIT EXPT NORM_X SCALE_X INC DEC INV SHL SHR ROL ROR SWAP ENCO DECO BITSUM SEL MUX " +
  "LEN CONCAT LEFT RIGHT MID DELETE INSERT REPLACE FIND S_CONV CONVERT MOVE_BLK UMOVE_BLK FILL_BLK UFILL_BLK MOVE_BLK_VARIANT SERIALIZE DESERIALIZE RD_SYS_T RD_LOC_T " +
  "INT_TO_REAL REAL_TO_INT DINT_TO_REAL REAL_TO_DINT INT_TO_DINT DINT_TO_INT INT_TO_WORD WORD_TO_INT BOOL_TO_INT TIME_TO_DINT DINT_TO_TIME"
).split(" ");

/** What can be put in with one click. `§` is where one writes first. */
export const SNIPPETS: [name: string, text: string][] = [
  ["IF", "IF § THEN\n    ;\nEND_IF;"],
  ["IF … ELSE", "IF § THEN\n    ;\nELSE\n    ;\nEND_IF;"],
  ["CASE", "CASE § OF\n    1:\n        ;\n    ELSE\n        ;\nEND_CASE;"],
  ["FOR", "FOR § := 1 TO 10 DO\n    ;\nEND_FOR;"],
  ["WHILE", "WHILE § DO\n    ;\nEND_WHILE;"],
  ["REPEAT", "REPEAT\n    ;\nUNTIL § END_REPEAT;"],
  ["REGION", "REGION §\n    ;\nEND_REGION"],
  ["(* *)", "(* § *)"],
];
