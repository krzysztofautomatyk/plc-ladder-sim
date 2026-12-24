---
phase: quick-261224-mfq
plan: 01
subsystem: ui
tags: [svelte-store, vitest, error-handling, import, demo]

requires: []
provides:
  - "Fallbacki importJsonFile() i loadDemo() podmieniają program w edytorze dopiero po akceptacji przez backend"
  - "Prywatna metoda PlcStore.replaceProgram()"
affects: [02-zerowanie-q-przy-fault-i-stop]

actuals:
  tokens: 1440
  tasks: 1
  commits: 2
commits: 2
plan_head_before: f010e1b3fea6d9e79dc6da73b8a88959bfc403c6
plan_head_after: ba9814e2e8274900dfb7b587c68794700f2157ba

tech-stack:
  added: []
  patterns: ["Program-kandydat trafia do this.program dopiero po res.ok z api.updateProgram"]

key-files:
  created:
    - src/shared/stores/plc.loadFallback.test.ts
  modified:
    - src/shared/stores/plc.svelte.ts
    - src/shared/stores/plc.modbus.test.ts

key-decisions:
  - "res.ok oznacza akceptację; res.data może być null w trybie przeglądarkowym"
  - "Błąd parsowania pliku pozostaje bez prefiksu 'Import failed: '"

requirements-completed: [QUICK-261224-mfq]

duration: 2min
completed: 2026-12-24
status: complete
---

# Quick 261224-mfq: odrzucony import i demo nie rozjeżdżają edytora z backendem

**Gdy backend dwukrotnie odrzuci importowany program lub demo, edytor zachowuje poprzedni program, stopka poprzedni hash i wersję, a pasek komunikatów pokazuje błąd z prefiksem `Import failed: ` lub `Demo load failed: `.**

## Zadania i commity

| Zadanie | Etap | Commit | Pliki |
| ------- | ---- | ------ | ----- |
| 1 | RED (testy) | `e5e40d3` `test(261224-mfq): cover refused import and demo fallbacks` | `plc.loadFallback.test.ts`, `plc.modbus.test.ts` |
| 1 | GREEN (poprawka) | `ba9814e` `fix(261224-mfq): keep the editor program until the backend accepts a new one` | `plc.svelte.ts` |

## Co się zmieniło

- Nowa metoda `replaceProgram(candidate)` pod `pushProgram()`: normalizuje program, wysyła go do backendu i przypisuje `this.program` tylko przy `res.ok`. Nie ustawia komunikatu.
- `loadDemo()`, gałąź błędu: komunikat `Demo program loaded` albo `Demo load failed: ...`.
- `importJsonFile()`, gałąź błędu: `try/catch` obejmuje tylko parsowanie i normalizację; komunikat `Imported program (client parse)` albo `Import failed: ...`.
- W `plc.modbus.test.ts` zmieniona jedna linia: oczekiwany komunikat w przypadku "Demo, backend error".

## Przebieg RED (przed poprawką)

`npm run test -- src/shared/stores/plc.loadFallback.test.ts src/shared/stores/plc.modbus.test.ts`: `Test Files 2 failed (2)`, `Tests 10 failed | 26 passed (36)`.

`plc.loadFallback.test.ts` (6 z 7; test z plikiem, który nie jest JSON, przechodzi):

| Test | Asercja |
| ---- | ------- |
| `'importJsonFile()' fallback > keeps the editor program and shows the error when the retry is refused` | `expected 'Imported_Program' to be 'Water_Tank_Dual_Pump'` |
| `'importJsonFile()' fallback > shows the first error when the refused retry has no error text` | `expected 'Imported program (client parse)' to be 'Import failed: first refusal'` |
| `'importJsonFile()' fallback > shows the program and its hash only after the backend accepts the retry` | `expected { Object (name, busy) } to deeply equal { name: 'Water_Tank_Dual_Pump', …(1) }` |
| `'loadDemo()' fallback > keeps the editor program and shows the error when the retry is refused` | `expected 'Demo_Start_Stop' to be 'Water_Tank_Dual_Pump'` |
| `'loadDemo()' fallback > shows the first error when the refused retry has no error text` | `expected 'update_program failed' to be 'Demo load failed: first refusal'` |
| `'loadDemo()' fallback > shows the program and its hash only after the backend accepts the retry` | `expected { name: 'Demo_Start_Stop', busy: true } to deeply equal { name: 'Water_Tank_Dual_Pump', …(1) }` |

`plc.modbus.test.ts` (4):

- `'Demo, backend error' > leaves running=false write_enabled=false`
- `'Demo, backend error' > leaves running=false write_enabled=true`
- `'Demo, backend error' > leaves running=true write_enabled=false`
- `'Demo, backend error' > leaves running=true write_enabled=true`

Wszystkie cztery: `expected 'Program loaded · 3 instr · 0123456789…' to match /^Demo program loaded$/`.

## Weryfikacja po poprawce

Pełne polecenie z planu, uruchomione na treści, która weszła do commitów:

- Vitest dla dwóch plików: 36/36; całość: 179/179 w 17 plikach
- `npm run build`: ok
- `svelte-check --fail-on-warnings`: 0 błędów, 0 ostrzeżeń
- `cargo fmt --check`, `cargo clippy -D warnings`: ok
- `cargo test --all-features`: 131 przeszło, 0 nieudanych
- `grep -cF 'this.replaceProgram('`: 2

Bramka tracer: weryfikacja jest w pełni automatyczna i przeszła, a zadań rozszerzających nie ma.

## Odstępstwa od planu

W kodzie brak: plan wykonany zgodnie z opisem.

Uwaga do procesu: strażnik przed commitem (`git.base-branch --is-protected main`) zwraca `true`, a `.planning/config.json` nie ma `git.allow_default_branch_commits`. Commity trafiły na `main` na wyraźne polecenie orkiestratora ("committing on main is expected for this task"). Konfiguracji nie zmieniałem. Nic nie zostało wypchnięte.

## Poza zakresem tego zadania

- `start()` uruchamia poprzedni program po nieudanej kompilacji. Obejmuje to Faza 2 (`02-02-PLAN.md`).
- `loadWaterTank()` przypisuje program, zanim backend go zaakceptuje, a wywołujący `pushProgram()`, np. `updateElement()`, zostawiają w edytorze odrzuconą zmianę.
- `02-02-PLAN.md`, zadanie 1, opisuje fallback importu jako wywołanie `pushProgram()` i bierze tekst błędu z `02-UI-SPEC.md`. Po tej poprawce fallback używa `replaceProgram()` z prefiksem `Import failed: `. Plan Fazy 2 trzeba uzgodnić przed wykonaniem. Nie edytowałem go, bo należy do innej sesji.

## Known Stubs

Brak.

## Self-Check: PASSED

- FOUND: `src/shared/stores/plc.loadFallback.test.ts`
- FOUND: `e5e40d3`, `ba9814e` (oba są przodkami `HEAD`)
