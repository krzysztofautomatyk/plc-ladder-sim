---
phase: 02-zerowanie-q-przy-fault-i-stop
plan: 02
subsystem: ui
tags: [svelte, typescript, vitest, scan-events, fault, stop, memory-refresh, timers, counters]

requires:
  - phase: 02-zerowanie-q-przy-fault-i-stop
    provides: końcowe zdarzenia scan_tick, memory i fault z 02-01 (ten sam scan_count co ostatni skan, puste listy aktywnych)
provides:
  - RUN nie woła startu, gdy program się nie ładuje, a komunikaty RUN, STOP, FAULT i importu mówią skutek i następny krok
  - stan okna odporny na kolejność odpowiedzi i zdarzeń (spóźniony run odrzucany po scan_count)
  - obraz pamięci czytany co 500 ms poza RUN
  - pierwszy wolny numer dla nowego TON, TOF, RTO, CTU i CTD
affects: [02-03, 02-04]

actuals:
  tokens: 10400
  tasks: 3
  commits: 6
commits: 6
plan_head_before: d46b3434d3b99db7407161b51218bfc4231e95d1
plan_head_after: 0a267f5aa11b637e648028c46c1d6c9c5c8fab98

tech-stack:
  added: []
  patterns:
    - "Stan silnika z odpowiedzi, ticku i obrazu pamięci trafia do statusu jedną metodą; running wynika z run_state"
    - "Odpowiedź odświeżenia jest używana tylko, gdy memory i status to nadal te same obiekty co przy wysłaniu"
    - "Test store przechwytuje handlery listen* i podaje zdarzenia w wybranej kolejności"

key-files:
  created:
    - src/features/ladder/lib/instanceNumbers.ts
    - src/features/ladder/lib/instanceNumbers.test.ts
    - src/shared/stores/plc.runState.test.ts
  modified:
    - src/shared/stores/plc.svelte.ts
    - src/shared/lib/api.ts
    - src/shared/lib/api.test.ts
    - src/shared/stores/plc.svelte.test.ts
    - src/shared/stores/plc.modbus.test.ts
    - src/shared/stores/plc.loadFallback.test.ts

key-decisions:
  - "Zdarzenie run jest spóźnione, gdy pokazany status nie jest run, a jego scan_count nie jest większy niż w statusie; start() nie ustawia żadnej blokady"
  - "Błąd widziany w zdarzeniu podczas startu ma pierwszeństwo przed odpowiedzią komendy start"
  - "Mock przeglądarkowy odpowiada błędem na get_memory_snapshot i nie loguje tego wywołania, bo store pyta dwa razy na sekundę"

patterns-established:
  - "Każda zmiana statusu silnika w oknie idzie przez applyEngineState"

requirements-completed: [SAFE-06, SAFE-08, SAFE-09, EXEC-02]

coverage:
  - id: D1
    description: "RUN z programem, który się nie ładuje, nie woła startu i zostawia błąd z następnym krokiem"
    requirement: SAFE-09
    verification:
      - kind: unit
        ref: "src/shared/stores/plc.runState.test.ts#does not start and keeps the compile error when the program does not compile"
        status: pass
    human_judgment: false
  - id: D2
    description: "Błąd w pierwszym skanie i spóźnione zdarzenia kończą się w store prawdziwym stanem STOP albo FAULT przy każdej testowanej kolejności"
    requirement: SAFE-08
    verification:
      - kind: unit
        ref: "src/shared/stores/plc.runState.test.ts#ends in FAULT whatever the order of start reply and fault events"
        status: pass
      - kind: unit
        ref: "src/shared/stores/plc.runState.test.ts#ignores a late run tick and image after the STOP reply"
        status: pass
    human_judgment: true
    rationale: "Testy podają zdarzenia ręcznie; kolejności w prawdziwym WebView nikt nie sprawdził (plan 02-04)"
  - id: D3
    description: "Komunikaty RUN, STOP, FAULT i nieczytelnego importu mają teksty z UI-SPEC"
    requirement: SAFE-06
    verification:
      - kind: unit
        ref: "src/shared/stores/plc.runState.test.ts#names the next step when RUN or STOP is refused"
        status: pass
      - kind: unit
        ref: "src/shared/stores/plc.runState.test.ts#tells how to recover from a runtime failure"
        status: pass
    human_judgment: true
    rationale: "Czytelność paska przy 1024x700 (pozycja backstop) wymaga prawdziwego okna"
  - id: D4
    description: "Poza RUN obraz pamięci jest czytany co 500 ms, najwyżej jedno żądanie naraz, i nie cofa nowszych danych"
    requirement: SAFE-08
    verification:
      - kind: unit
        ref: "src/shared/stores/plc.runState.test.ts#reads the memory image every 500 ms while the engine is stopped"
        status: pass
      - kind: unit
        ref: "src/shared/stores/plc.runState.test.ts#does not undo a force made while a read was in flight"
        status: pass
      - kind: unit
        ref: "src/shared/lib/api.test.ts#answers get_memory_snapshot with an error"
        status: pass
    human_judgment: true
    rationale: "Zapisu przez TCP przy STOP i wpisywania w pola R/MR podczas odświeżania nikt nie sprawdził w oknie (plan 02-04)"
  - id: D5
    description: "Nowy timer lub licznik wstawiony dowolną z czterech dróg dostaje pierwszy wolny numer"
    requirement: EXEC-02
    verification:
      - kind: unit
        ref: "src/shared/stores/plc.svelte.test.ts#gives inserted timers different numbers"
        status: pass
      - kind: unit
        ref: "src/features/ladder/lib/instanceNumbers.test.ts#withFreeInstanceNumber"
        status: pass
    human_judgment: false

duration: 5min
completed: 2026-12-24
status: complete
---

# Phase 2 Plan 02: Okno mówi prawdę o silniku Summary

**Store przyjmuje stan silnika z odpowiedzi, zdarzeń i obrazu pamięci jedną metodą, odrzuca spóźnione zdarzenia run po `scan_count`, czyta obraz co 500 ms poza RUN i nadaje nowym blokom T/C wolny numer**

## Performance

- **Duration:** ok. 5 min
- **Started:** 2026-12-24T17:31:07Z
- **Completed:** 2026-12-24T17:35:02Z
- **Tasks:** 3
- **Files modified:** 9

## Accomplishments

- `start()` kończy się przed `api.start`, gdy `pushProgram()` nie zwróci `ok`; poprzedni program nie jest uruchamiany (SAFE-09).
- FAULT w pierwszym skanie wygrywa z odpowiedzią `run`; STOP i FAULT nie są cofane przez spóźniony tick ani obraz (SAFE-06, SAFE-08 po stronie okna).
- Poza RUN obraz pamięci i stan są odświeżane co 500 ms (D-07).
- Nowy TON/TOF/RTO i CTU/CTD dostaje pierwszy wolny numer ze swojej puli (EXEC-02, część o palecie).

## Task Commits

1. **Task 1: RUN, STOP, FAULT i import** - `36c62ee` (test), `3a4a945` (feat)
2. **Task 2: odświeżanie poza RUN** - `9e57866` (test), `e49e31a` (feat)
3. **Task 3: wolny numer T/C** - `9f82f44` (test), `0a267f5` (feat)

## Wyniki testów

| Zestaw | Wynik |
|--------|-------|
| `npm run test` | 235 passed, 20 plików (przed planem 186, 18 plików) |
| `npm run build` | zbudowane |
| `npm run check -- --fail-on-warnings` | 0 errors / 0 warnings |

### RED przed implementacją

- **Task 1:** testy późnego ticku (`the STOP reply`, `the final STOP tick`, `the FAULT events`) padły przed zmianą store na asercji stanu (`running: true`). Padły też testy kolejności, komunikatów, resetu i błędu kompilacji oraz po jednym zmienionym oczekiwaniu w `plc.modbus.test.ts` (4 warianty) i `plc.loadFallback.test.ts`. Od razu przeszły trzy testy zachowania, które już było i którego nowy filtr nie może zepsuć: `clears the previous fault on a successful RUN`, `shows a run that the store did not start`, `stays in RUN when the old stop tick arrives after the reply to a new start`.
- **Task 2:** dziewięć testów z planu padło. `does not read in RUN and drops a reply that arrives after RUN` w pierwszej wersji przeszedł bez implementacji; po dodaniu asercji, że żądanie wyszło, padł.
- **Task 3:** cztery testy store padły (`0,0` zamiast `0,1`). `instanceNumbers.test.ts` padł tylko na braku modułu, więc to nie był RED na asercji.
- `gsd_run check tdd-red-evidence` zwrócił `RED_EVIDENCE_OK` dla jednego testu na zadanie: `tells how to recover from a runtime failure`, `answers get_memory_snapshot with an error`, `gives inserted timers different numbers: series`. Klasyfikator odrzuca raport TAP z Vitest, gdy asercja pokazuje obiekt w wielu liniach, więc dla testów późnego ticku dowodem jest wynik Vitest, nie klasyfikator.

## Files Created/Modified

- `src/shared/stores/plc.svelte.ts` - komunikaty, stan silnika, odświeżanie, numery T/C
- `src/shared/stores/plc.runState.test.ts` - kolejność zdarzeń, komunikaty, odświeżanie
- `src/shared/lib/api.ts` - mock `get_memory_snapshot` zwraca błąd; eksporty bez zmian
- `src/features/ladder/lib/instanceNumbers.ts` - `withFreeInstanceNumber`
- `src/features/ladder/lib/instanceNumbers.test.ts` - pule numerów, programy Demo i Water Tank
- `src/shared/lib/api.test.ts`, `src/shared/stores/plc.svelte.test.ts` - nowe testy
- `src/shared/stores/plc.modbus.test.ts`, `src/shared/stores/plc.loadFallback.test.ts` - po jednej oczekiwanej treści

## Nazwy prywatne

- W `plc.svelte.ts`: typ `EngineState`, stałe `RUNTIME_FAULT_CODE` i `IDLE_REFRESH_MS`, funkcje `faultText` i `errorDetail`.
- W `PlcStore`: `inRun`, `applyEngineState`, `isLateRunEvent`, `applyScanEvent`, `loadErrorText`, `refreshIdleMemory`, pola `faultSeen` i `refreshInFlight`.

## Decisions Made

Zgodnie z planem (`<planning_facts>`). Gdy błąd pochodzi ze zdarzenia, `start()` nakłada cały stan zdarzenia, razem z `scan_count`, a nie tylko kod i treść.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Odświeżanie zalewałoby konsolę w `npm run dev`**
- **Found during:** Task 2
- **Issue:** `mockInvoke` loguje każde wywołanie przez `console.warn`; przy odświeżaniu co 500 ms dałoby to dwie linie na sekundę przez cały czas w STOP.
- **Fix:** gałąź `get_memory_snapshot` jest przed `console.warn`; test w `api.test.ts` sprawdza, że nie ma logu.
- **Files modified:** `src/shared/lib/api.ts`, `src/shared/lib/api.test.ts`
- **Committed in:** `e49e31a`, `9e57866`

### Różnice w sposobie wykonania

- Tytuły `it.each` używają `%s` z krotkami, bo `$nazwa` dodaje cudzysłowy, a polecenia `verify` szukają nazw bez nich.
- `plc.runState.test.ts` używa `vi.resetAllMocks`, żeby odpowiedzi ustawione w jednym teście nie przechodziły do następnego.

**Total deviations:** 1 auto-fixed (Rule 1). **Impact on plan:** bez zmiany zakresu.

## Issues Encountered

None.

## Known Stubs

None.

## Czego nie sprawdzono

- Nic nie było uruchamiane w oknie Tauri ani ręcznie w przeglądarce. Kolejność zdarzeń w WebView, czytelność paska przy 1024x700, wpisywanie w R/MR podczas odświeżania i zapis klienta Modbus przy STOP sprawdza plan 02-04.
- Testów Rust, `cargo fmt` i `clippy` nie uruchamiano, bo plan nie zmienia plików w `src-tauri/`. Nie uruchamiano też pokrycia Vitest.
- Gdy końcowy tick poprzedniego STOP przyjdzie po odpowiedzi na nowy start, badge może pokazać STOP do pierwszego ticku nowego przebiegu (założenie z planu).

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- 02-03 (kompilator odrzuca powtórzone numery) może liczyć na to, że Demo i Water Tank nie mają powtórek w żadnej puli (test w `instanceNumbers.test.ts`).
- 02-04 sprawdza okno: punkty z sekcji "Czego nie sprawdzono".

---
*Phase: 02-zerowanie-q-przy-fault-i-stop*
*Completed: 2026-12-24*

## Self-Check: PASSED

Pliki i 6 commitów zadań sprawdzone na gałęzi `gsd/phase-02-zerowanie-q-przy-fault-i-stop`.
