---
status: complete
date: 2026-12-30
---

# Audyt 360°, Faza 5: testy, dokumentacja, IEC, ćwiczenia i edytor S7

| Punkt | Zmiana | Gdzie |
| --- | --- | --- |
| 5.1 | przejście okna w obu językach i test prawdziwej aplikacji na komputerze właściciela | `e2e-languages.mjs`, `desktop.mjs` |
| 5.2 | angielskie odpowiedniki siedmiu dokumentów w `docs/en/`, `GITHUB.md` rozdzielony; test pilnuje tych samych części i odnośników | `docs/en/`, `scripts/docs.test.ts` |
| 5.3 | SR, RS, P_TRIG, N_TRIG, operacje bitowe, LIMIT, SEL, MUX, NORM_X, SCALE_X; import i eksport PLCopen XML | `plc/`, `plcopen/` |
| 5.4 | rysunek maszyny w każdym z 27 ćwiczeń, trzy poziomy, próby i data w pliku aplikacji, tabela CSV dla prowadzącego | `features/exercises/` |
| 5.4 | instalacja w tabelach zamiast JSON; zmiana nazwy toru lub napędu idzie do wszystkich miejsc; JSON zostaje jako karta | `PlanEditor.svelte`, `planForm.ts` |
| 5.5 | w SCL zwijanie, ostrzeżenia o typach w przypisaniach i wywołaniach, wartość zmiennej pod myszą i pod kursorem | `step7/text/{fold,types}.ts`, `LiveValue.svelte` |

## Czego nie wdrożono i dlaczego

- **GitHub Actions (5.1).** `AGENTS.md`: nic nie działa na maszynach GitHuba.
- **Klucze i18n po angielsku (5.2).** 49 angielskich tekstów odpowiada kilku różnym polskim („usunięto”, „usunięty”). Angielski klucz zgubiłby polskie formy.
- **WASM (5.4, „rozważ”).** Projekt nie ma wersji WWW, więc korzystałby tylko tryb deweloperski. Eksport funkcji do WASM wymaga `unsafe`, zakazanego w całej aplikacji, a `plc/`
  używa wątków i `Instant`, których przeglądarka nie ma: trzeba by wydzielić osobny crate. Warto do tego wrócić, gdy powstanie strona z demo.
- **Nowe instrukcje w transferze do TIA.** Transfer wymienia je z nazwy i odmawia, zamiast wysłać coś niesprawdzonego.
- **`UInt := Int` i inne pary tej samej szerokości.** Edytor milczy: wynik zależy od ustawienia *IEC check* bloku.

## Weryfikacja (2026-12-30, Windows 11)

- `node scripts/checks.mjs`: wszystkie 10 kontroli przeszło.
- `npm run test:desktop`: prawdziwa aplikacja, 12 z 12 (skan, FAULT, Modbus, przykład S7, dziennik audytu po restarcie). Dwa błędne programy w samym teście zostały poprawione.

## Nie sprawdzono

PLCopen w CODESYS i OpenPLC, wartości w edytorze przy prawdziwej symulacji (w przeglądarce były podstawione). Kroki: `docs/WINDOWS_HANDOFF.md`, 6b.
