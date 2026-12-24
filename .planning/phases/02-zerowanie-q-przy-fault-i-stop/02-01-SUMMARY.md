---
phase: 02-zerowanie-q-przy-fault-i-stop
plan: 01
subsystem: engine
tags: [rust, scan-engine, fault, stop, modbus, svelte, memory-view, concurrency]

requires:
  - phase: 01-punkt-odniesienia-i-awarie-silnika
    provides: interfejs ScanEvents, atrapy testowe silnika, czekanie na wątek po FAULT
provides:
  - jedno wyjście z RUN (leave_run) pod blokadą scan_gate, które najpierw zeruje wszystkie cewki
  - końcowe scan_tick, memory i (po błędzie) fault wysyłane przez wątek skanu
  - klikalny bit Q w widoku Memory przy STOP i FAULT (PlcStore.toggleCoil)
  - czekanie do 500 ms na wątek po STOP i FAULT, błąd budowy runtime jako FAULT 100
affects: [02-02, 02-04, komunikaty i odświeżanie przy zatrzymanym silniku, dokumentacja SAFE-04]

actuals:
  tokens: 13100
  tasks: 3
  commits: 6
commits: 6
plan_head_before: 2998c753fab90bb27681e4d884a9bcab298584bb
plan_head_after: 7e01f784470af5724be639208e0687383ebf907c

tech-stack:
  added: []
  patterns:
    - "Sprawdzenie flagi i stanu w tej samej sekcji scan_gate co skan; żadnych zdarzeń pod blokadą"
    - "Kolejność blokad: scan_gate, potem program, potem obszary pamięci"
    - "Test widoku przez render z svelte/server, importowany dynamicznie po vi.resetModules"

key-files:
  created:
    - src/features/memory/MemoryView.test.ts
  modified:
    - src-tauri/src/plc/engine.rs
    - src-tauri/src/plc/memory.rs
    - src-tauri/src/plc/modbus.rs
    - src/shared/stores/plc.svelte.ts
    - src/features/memory/MemoryView.svelte

key-decisions:
  - "Q jest zerowane przed publikacją STOP lub FAULT, a pierwsze przejście z RUN wygrywa (zamyka też WR-03)"
  - "Nieudane utworzenie wątku skanu nie zeruje Q; nieudana budowa runtime to przejście w FAULT, więc zeruje"
  - "Czekanie na wychodzący wątek po STOP i FAULT ma jeden limit 500 ms (THREAD_EXIT_LIMIT)"

patterns-established:
  - "Każde wyjście z RUN idzie przez leave_run z trzymaną scan_gate"

requirements-completed: [SAFE-01, SAFE-02, SAFE-03, SAFE-05, SAFE-06, SAFE-07, SAFE-08]

coverage:
  - id: D1
    description: "STOP zeruje wszystkie Q, także gdy trafi w środek skanu, i nie kasuje wymuszenia zrobionego po STOP"
    requirement: SAFE-02
    verification:
      - kind: unit
        ref: "src-tauri/src/plc/engine.rs#stop_during_scan_clears_outputs"
        status: pass
      - kind: unit
        ref: "src-tauri/src/plc/engine.rs#stop_before_scan_takes_the_gate_writes_no_output"
        status: pass
      - kind: unit
        ref: "src-tauri/src/plc/engine.rs#late_scan_thread_keeps_output_forced_after_stop"
        status: pass
    human_judgment: false
  - id: D2
    description: "FAULT zeruje wszystkie Q; I, M, R, MR oraz obraz timerów i liczników zostają"
    requirement: SAFE-01
    verification:
      - kind: unit
        ref: "src-tauri/src/plc/engine.rs#fault_clears_every_output_and_keeps_other_areas"
        status: pass
      - kind: unit
        ref: "src-tauri/src/plc/engine.rs#fault_events_carry_cleared_outputs"
        status: pass
    human_judgment: false
  - id: D3
    description: "Q można wymusić przy STOP i FAULT z widoku Memory oraz przez Modbus, gdy zapis i mapa na to pozwalają"
    requirement: SAFE-03
    verification:
      - kind: unit
        ref: "src/features/memory/MemoryView.test.ts#Outputs Q in the Memory view"
        status: pass
      - kind: unit
        ref: "src-tauri/src/plc/modbus.rs#client_forces_output_after_stop_with_writable_map"
        status: pass
      - kind: unit
        ref: "src-tauri/src/plc/modbus.rs#client_cannot_force_output_after_stop_without_permission"
        status: pass
    human_judgment: true
    rationale: "Test woła toggleCoil bezpośrednio; kliknięcia w prawdziwym oknie i zapisu przez TCP nikt nie sprawdził (plan 02-04)"
  - id: D4
    description: "RUN tuż po STOP uruchamia symulację, a is_running() zaraz po stop() zwraca false"
    requirement: SAFE-05
    verification:
      - kind: unit
        ref: "src-tauri/src/plc/engine.rs#start_right_after_stop_returns_to_run"
        status: pass
      - kind: unit
        ref: "src-tauri/src/plc/engine.rs#is_running_is_false_right_after_stop"
        status: pass
      - kind: unit
        ref: "src-tauri/src/plc/engine.rs#start_after_stop_is_rejected_when_thread_hangs"
        status: pass
    human_judgment: false
  - id: D5
    description: "Nieudana budowa runtime daje FAULT 100 z wyzerowanymi Q i zdarzeniami scan_tick, memory, fault"
    requirement: SAFE-07
    verification:
      - kind: unit
        ref: "src-tauri/src/plc/engine.rs#runtime_build_failure_faults_and_clears_outputs"
        status: pass
      - kind: unit
        ref: "src-tauri/src/plc/engine.rs#stop_before_runtime_build_failure_keeps_stop"
        status: pass
    human_judgment: false
  - id: D6
    description: "Okno dostaje stan końcowy po STOP i FAULT w kolejności po wszystkich zdarzeniach skanów"
    requirement: SAFE-08
    verification:
      - kind: unit
        ref: "src-tauri/src/plc/engine.rs#stop_sends_final_tick_and_memory"
        status: pass
    human_judgment: true
    rationale: "Kolejność dostarczania zdarzeń do webview (założenie A1) i brak zakleszczenia z głównym wątkiem widać tylko w prawdziwym oknie (plan 02-04)"
  - id: D7
    description: "Zatrzymany silnik sam nie załącza Q ani nie przywraca wartości sprzed STOP lub FAULT"
    verification: []
    human_judgment: true
    rationale: "Zakaz z planu z weryfikacją typu judgment; ocenia go przegląd na końcu fazy. Kolejność 'najpierw cewki, potem stan' nie ma osobnego testu"

duration: 7min
completed: 2026-12-24
status: complete
---

# Phase 2 Plan 01: Zerowanie Q przy FAULT i STOP (silnik i widok Memory) Summary

**STOP i FAULT wychodzą z RUN jedną drogą pod blokadą skanu, która najpierw zeruje wszystkie cewki, a bit Q w widoku Memory jest przy zatrzymanym silniku przyciskiem wołającym `set_coil`**

## Performance

- **Duration:** ok. 7 min
- **Started:** 2026-12-24T17:20:39Z
- **Completed:** 2026-12-24T17:27:53Z
- **Tasks:** 3
- **Files modified:** 6

## Accomplishments

- Q jest zerowane przy STOP i FAULT, także gdy STOP trafia w trwający skan; spóźniony wątek nie kasuje wymuszenia (SAFE-01, SAFE-02).
- Po STOP i FAULT wątek skanu wysyła stan końcowy: `scan_tick`, `memory` i po błędzie `fault` (SAFE-08 po stronie silnika).
- Widok Memory pozwala wymusić Q poza RUN, a klient Modbus tylko przy włączonym zapisie i mapie, która na to pozwala (SAFE-03).
- RUN tuż po STOP działa, a nieudana budowa runtime jest widocznym FAULT 100 (SAFE-05, SAFE-06, SAFE-07).

## Task Commits

1. **Task 1 (tracer): STOP od silnika do okna** - `a0c3e6f` (feat)
2. **Task 2: FAULT zeruje wszystkie Q** - `d74a2ca` (test), `da6445d` (feat)
3. **Task 3: RUN po STOP i błąd runtime** - `2405f10` (refactor), `32de952` (test), `7e01f78` (fix)

## Wyniki testów

| Zestaw | Wynik |
|--------|-------|
| `cargo test --all-features` | 150 passed (przed planem 131) |
| `npm run test` | 186 passed, 18 plików (przed planem 179) |
| `plc::engine` 20 razy z rzędu | `STABILNE-20` |
| `cargo fmt --check`, `clippy -D warnings` | czyste |
| `npm run build`, `npm run check` | zbudowane, 0 errors / 0 warnings |

`cargo audit` i `cargo llvm-cov` nie były uruchamiane; plan nie zmienia zależności ani plików lock.

### Próby kontrolne (Task 1, obie cofnięte)

| Próba | Zmiana | Wynik |
|-------|--------|-------|
| 1 | `stop()` woła `leave_run` bez `scan_gate` | `stop_during_scan_clears_outputs` FAILED (Q0 = 1) |
| 2 | `stop_flag` i stan sprawdzane przed pobraniem `scan_gate` | `stop_before_scan_takes_the_gate_writes_no_output` FAILED (Q0 = 1) |

### RED przed implementacją

- **Task 1:** testy Rust nie kompilowały się (brak `scan_gate` i `leave_run`), więc to nie był RED na asercji; wartość testów wyścigu potwierdzają próby kontrolne. `MemoryView.test.ts`: brak dopisku `click = force` i `toggleCoil is not a function`.
- **Task 2** (`cargo test --lib --all-features plc::`, kod wyjścia niezerowy): 4 testy padły na planowanych asercjach (`fault_clears_every_output_and_keeps_other_areas`, `fault_events_carry_cleared_outputs`, `divide_by_zero_faults_engine`, `outputs_read_zero_after_stop_and_fault`).
- **Task 3** (`cargo test --lib --all-features plc::engine`, kod wyjścia niezerowy): 5 testów padło na planowanych asercjach (`is_running_is_false_right_after_stop`, `start_right_after_stop_returns_to_run`, `start_after_stop_is_rejected_when_thread_hangs`, `runtime_build_failure_faults_and_clears_outputs`, `stop_before_runtime_build_failure_keeps_stop`).
- Przeszły od razu, bo opisują zachowanie, które już było: `client_cannot_force_output_after_stop_without_permission` (kod Modbus bez zmian), `spawn_failure_keeps_forced_output`, a w Task 2 także testy wymuszeń i pustego programu, spełnione przez przejście z Task 1.

## Files Created/Modified

- `src-tauri/src/plc/engine.rs` - `scan_gate`, `leave_run`, `scan_step`, `send_final_events`, `run_scan_thread`, `wait_for_exiting_thread`, testy
- `src-tauri/src/plc/memory.rs` - `clear_coils` i test
- `src-tauri/src/plc/modbus.rs` - tylko `mod tests`: trzy testy z prawdziwym silnikiem
- `src/shared/stores/plc.svelte.ts` - `toggleCoil`
- `src/features/memory/MemoryView.svelte` - przycisk bitu Q poza RUN, dopisek w nagłówku, `font-size: inherit`
- `src/features/memory/MemoryView.test.ts` - droga zdarzenie → store → HTML widoku → `set_coil`

## Decisions Made

Zgodnie z planem (`<planning_facts>`): nieudane utworzenie wątku nie zeruje Q, błąd budowy runtime zeruje. Przejście pod jedną blokadą zamyka przy okazji WR-03 z `01-REVIEW.md`.

## Deviations from Plan

Bez zmian zakresu i bez poprawek z reguł 1-3. Różnice w sposobie wykonania:

- Zadania 2 i 3 (`tdd="true"`) mają osobne commity testów i implementacji. Commit testów Task 2 powstał przez odtworzenie stanu "same testy" już po napisaniu implementacji; RED był w nim sprawdzony ponownie.
- Task 3 ma dodatkowy commit `refactor` (`2405f10`): wydzielenie `run_scan_thread` bez zmiany zachowania, żeby testy RED się kompilowały.
- `gsd_run check tdd-red-evidence` nie był uruchamiany: klasyfikator nie obsługuje formatu `cargo test`, a `workflow.tdd_mode` nie jest włączony i plan ma `type: execute`.
- Nowe nazwy pomocnicze poza wymienionymi w planie: `ScanStep`, `send_final_events`.

## Issues Encountered

- `render` z `svelte/server` zaimportowany statycznie używał innego egzemplarza środowiska Svelte niż komponent po `vi.resetModules()`; import przeniesiony do `freshView()`.

## Known Stubs

Brak.

## Czego nie sprawdzono

- Nic nie było uruchamiane w oknie Tauri: klik w bit Q, kolejność zdarzeń w webview i przyciski RUN/STOP sprawdza plan 02-04.
- Modbus był testowany przez `handle_request`, bez połączenia TCP.
- Kolejność "najpierw cewki, potem stan" w `leave_run` potwierdza tylko przegląd kodu.
- SAFE-06 i SAFE-08 są gotowe po stronie silnika; stronę okna (spóźniony tick, odświeżanie przy zatrzymanym silniku, komunikaty) domyka plan 02-02.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- 02-02 może korzystać z końcowych zdarzeń: mają ten sam `scan_count` co ostatni skan i puste listy aktywnych elementów.
- `stop_simulation` czeka teraz na koniec cyklu wątku skanu (do ok. 100 ms na głównym wątku).

---
*Phase: 02-zerowanie-q-przy-fault-i-stop*
*Completed: 2026-12-24*

## Self-Check: PASSED

Pliki i 6 commitów zadań sprawdzone na gałęzi `gsd/phase-02-zerowanie-q-przy-fault-i-stop`.
