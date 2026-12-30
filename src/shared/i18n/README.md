# Texts in Polish and English

The text in the code is the key, so the code stays readable and tests check what the code says.

```ts
import { t } from "../../shared/i18n/index.svelte";
t("Zapisano {0}", name);        // values go into {0}, {1}…
```

- Every text of the window goes through `t("…")` with a plain string, never a variable or a template.
- Its translation goes to the file of the area in `dictionary/`: `english` for a Polish text, `polish` for an
  English one. A text that reads the same in both languages goes to `dictionary/same.ts`.
- `dictionary.test.ts` fails for a missing, unused or repeated text and for a wrong `{0}`.
- A table with texts at the top of a module is made with `perLanguage(() => …)` and read as `TABLE()`,
  because the module runs once and the language can change. Object properties can use a getter.
- Dates and numbers use `localeTag()`.
- Not translated: names of TIA Portal (`Retain`, `Setpoint`), data that is saved in a project, and messages that
  come from the Rust core, which are shown as they are.
- In tests there is no window, so `t` returns the text of the code. `localStorage["plc-sim-language"] = "source"`
  does the same in a browser; the end-to-end test uses it.

The language changes without building the window anew, so the focus and open dialogs stay. A constant of a component with `t(...)` in it
is therefore a `$derived`, and a table at the top of a module goes through `perLanguage`; `scripts/check-language.test.ts` looks for others.
Errors of the backend with a code get their words in `src/shared/ipc/faults.ts`.
