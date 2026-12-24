---
phase: 02-zerowanie-q-przy-fault-i-stop
plan: 03
subsystem: engine
tags: [rust, compiler, validation, timers, counters, fuzz]

requires:
  - phase: 02-zerowanie-q-przy-fault-i-stop
    provides: stan silnika i testy z planu 02-01 (engine.rs)
provides:
  - błąd kompilacji dla adresu z bitem w operandzie MOVE, MATH lub CMP
  - błąd kompilacji dla dwóch timerów albo dwóch liczników o tym samym numerze
  - komunikaty z numerem sieci z nagłówka schematu i identyfikatorem elementu
  - generatory fuzz budujące tylko poprawne programy, bez cichego pomijania odrzuconych
affects: [02-04, dokumentacja adresowania i numerów T/C, import starych programów]

actuals:
  tokens: 6200
  tasks: 2
  commits: 4
commits: 4
plan_head_before: 4e11c89badc9e71f20fafa4b07208d80fdd30a67
plan_head_after: 53830dc4a77c5e04ffe8cc39c423239214722cb0

tech-stack:
  added: []
  patterns:
    - "Reguły poprawności programu siedzą w compile(), przez które przechodzą edycja, import JSON i import bytecode"
    - "Jeden CompileContext na cały program, przekazywany także do gałęzi OR i grup równoległych"

key-files:
  created: []
  modified:
    - src-tauri/src/plc/compiler.rs
    - src-tauri/src/plc/engine.rs

key-decisions:
  - "Warianty błędów: CompileError::BitAddressAsWord i CompileError::DuplicateInstance; komunikaty zaczynają się od istoty błędu, bez przedrostka rung {id}"
  - "Numery T/C zajmują tylko włączone sieci; pula TON/TOF/RTO jest osobna od CTU/CTD, a zakres numeru nadal sprawdza skan"

patterns-established:
  - "Operand słowny przechodzi przez word_ref, a numer timera lub licznika przez claim_instance, zanim powstanie instrukcja"

requirements-completed: [EXEC-01, EXEC-02]

coverage:
  - id: D1
    description: "Adres z bitem jako którykolwiek z siedmiu operandów MOVE, MATH i CMP nie kompiluje się, a komunikat wskazuje sieć, element i operand"
    requirement: EXEC-01
    verification:
      - kind: unit
        ref: "src-tauri/src/plc/compiler.rs#word_operand_with_bit_is_rejected"
        status: pass
      - kind: unit
        ref: "src-tauri/src/plc/compiler.rs#word_operand_with_bit_in_branches_is_rejected"
        status: pass
      - kind: unit
        ref: "src-tauri/src/plc/compiler.rs#word_operand_error_counts_disabled_networks"
        status: pass
      - kind: unit
        ref: "src-tauri/src/plc/compiler.rs#bit_addresses_outside_word_operands_still_compile"
        status: pass
    human_judgment: false
  - id: D2
    description: "Dwa timery albo dwa liczniki o tym samym numerze nie kompilują się, a komunikat wskazuje oba elementy"
    requirement: EXEC-02
    verification:
      - kind: unit
        ref: "src-tauri/src/plc/compiler.rs#duplicate_timer_instance_is_rejected"
        status: pass
      - kind: unit
        ref: "src-tauri/src/plc/compiler.rs#duplicate_counter_instance_is_rejected"
        status: pass
      - kind: unit
        ref: "src-tauri/src/plc/compiler.rs#same_instance_number_for_timer_and_counter_compiles"
        status: pass
      - kind: unit
        ref: "src-tauri/src/plc/compiler.rs#instance_in_disabled_network_is_ignored"
        status: pass
      - kind: unit
        ref: "src-tauri/src/plc/compiler.rs#instance_numbers_at_the_limit"
        status: pass
    human_judgment: false
  - id: D3
    description: "Programy Demo i Water Tank kompilują się nadal, a oba testy fuzz sprawdzają to co przedtem"
    verification:
      - kind: unit
        ref: "src-tauri/src/plc/compiler.rs#compile_demo"
        status: pass
      - kind: unit
        ref: "src-tauri/src/plc/compiler.rs#water_tank_program_compiles"
        status: pass
      - kind: unit
        ref: "src-tauri/src/plc/compiler.rs#fuzz_random_programs_never_panic_and_roundtrip"
        status: pass
      - kind: unit
        ref: "src-tauri/src/plc/engine.rs#fuzz_scan_never_panics"
        status: pass
    human_judgment: false
  - id: D4
    description: "Kompilator nie zmienia po cichu znaczenia programu: nie pomija numeru bitu i nie przenumerowuje bloków"
    verification: []
    human_judgment: true
    rationale: "Zakaz z planu z weryfikacją typu judgment; testy pokazują, że oba przypadki kończą się błędem, a ocenę zostawiono przeglądowi fazy"

duration: 3min
completed: 2026-12-24
status: complete
---

# Phase 2 Plan 03: Błędy kompilacji dla bitu w operandzie słownym i powtórzonych numerów T/C Summary

**`compile` odrzuca teraz adres z bitem w MOVE, MATH i CMP oraz dwa bloki na jednym numerze timera lub licznika, z komunikatem wskazującym sieć i element**

## Performance

- **Duration:** ok. 3 min (od załadowania kontekstu)
- **Started:** 2026-12-24T17:36:39Z
- **Completed:** 2026-12-24T17:39:45Z
- **Tasks:** 2
- **Files modified:** 2

## Accomplishments

- `MOVE R0 → R1.3` nie kompiluje się: `bit address R1.3 used as word: network 0, element mv (MOVE dest)` (CR-03, EXEC-01).
- Dwa bloki nie mogą dzielić stanu: `timer T0 used twice: network 3, element ton_b (first: network 0, element ton_a)`, dla liczników `counter C10 used twice: …` (CR-04, EXEC-02).
- Poprawne programy dają te same instrukcje co przedtem, bo zmienia się tylko to, co jest odrzucane.
- Fuzz w kompilatorze wymaga teraz, żeby każdy z 500 programów się skompilował; asercje pokrycia fuzza skanu są bez zmian i nie trzeba było zwiększać liczby programów.

## Task Commits

1. **Task 1: adres z bitem jako operand słowny** - `c81bff3` (test), `3c09e50` (feat)
2. **Task 2: powtórzony numer timera lub licznika** - `c17ddca` (test), `53830dc` (feat)

## Wyniki testów

| Zestaw | Wynik |
|--------|-------|
| `cargo test --all-features` | 159 passed (przed planem 150) |
| `cargo fmt --check`, `clippy -D warnings` | czyste |
| `npm run test` | 235 passed, 20 plików (plan nie zmienia frontendu) |
| `npm run check` | 417 plików, 0 errors / 0 warnings |
| `npm run build` | zbudowane |

`cargo audit` i `cargo llvm-cov` nie były uruchamiane; plan nie zmienia zależności ani plików lock.

### RED przed implementacją

- **Task 1** (`cargo test --lib --all-features plc::compiler`): 3 testy padły na asercji `program compiled` (`word_operand_with_bit_is_rejected`, `…_in_branches_is_rejected`, `word_operand_error_counts_disabled_networks`). `bit_addresses_outside_word_operands_still_compile` przeszedł od razu, bo opisuje istniejące zachowanie.
- **Task 2** (to samo polecenie): 3 testy padły na tej samej asercji (`duplicate_timer_instance_is_rejected`, `duplicate_counter_instance_is_rejected`, `instance_numbers_at_the_limit`). `same_instance_number_for_timer_and_counter_compiles` i `instance_in_disabled_network_is_ignored` przeszły od razu.

## Files Created/Modified

- `src-tauri/src/plc/compiler.rs` - `CompileContext`, `InstancePool`, `claim_instance`, `word_ref`, `bit_address_label`, dwa warianty `CompileError`, testy i generator fuzz
- `src-tauri/src/plc/engine.rs` - tylko `mod tests`: `Fuzz::word_address`, `Fuzz::timer_index`, `Fuzz::counter_index`, `free_number`, zbiory zajętych numerów

## Decisions Made

- `DuplicateInstance` to jeden wariant dla obu pul; pole `pool` ma wartość `timer T` albo `counter C`.
- Komunikat o bicie zawsze ma postać `obszar numer . bit`, zgodnie z planem. Dla obszarów I, Q i M różni się to od schematu: `formatAddress` w interfejsie pomija tam bit (komunikat `Q0.1`, na bloku `Q0`).

## Deviations from Plan

Bez zmian zakresu i bez poprawek z reguł 1-3. Różnice w sposobie wykonania:

- Zadania `tdd="true"` mają osobne commity testów i implementacji; generatory fuzz poprawione w tym samym commicie co reguła, jak chciał plan.
- W zadaniu 1 przez `compile_elements` szedł sam numer sieci; strukturę `CompileContext` wprowadziło dopiero zadanie 2, razem z pulami numerów.

Żaden istniejący test w `engine.rs` nie zmienił numerów T/C. `programs/water_tank_dual_pump.json`, `waterTankProgram.ts` i `demoProgram.ts` są bez zmian.

## Issues Encountered

None.

## Known Stubs

Brak.

## Czego nie sprawdzono

- Wygląd nowych komunikatów w pasku prawdziwego okna Tauri (plan 02-04).
- Wersje TS programów Demo i Water Tank nie przeszły przez kompilator; sprawdzono tylko przez grep, że numery T/C się nie powtarzają i że ich adresy w drabinie nie mają bitów.
- Hash Water Tank (`5638be212b4f`) nie był porównywany; robi to plan 02-04.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- 02-04 może opisać obie reguły w dokumentacji i sprawdzić komunikaty w oknie.
- Programy zapisane z powtórzonym numerem albo z bitem w operandzie słownym przestają się ładować i wymagają ręcznej poprawki (D-11, zamierzone).

---
*Phase: 02-zerowanie-q-przy-fault-i-stop*
*Completed: 2026-12-24*

## Self-Check: PASSED

Pliki i 4 commity zadań sprawdzone na gałęzi `gsd/phase-02-zerowanie-q-przy-fault-i-stop`.
