---
phase: 01-punkt-odniesienia-i-awarie-silnika
plan: 02
subsystem: testing
tags: [rust, scan-engine, fault, tauri-events, threading]

requires:
  - phase: 01-punkt-odniesienia-i-awarie-silnika
    provides: punkt odniesienia z planu 01-01 (BASE-01)
provides:
  - Trait ScanEvents oddzielający silnik skanu od AppHandle
  - start_with z cofnięciem stanu po nieudanym utworzeniu wątku
  - RUN tuż po FAULT czeka na koniec wątku skanu (najwyżej 500 ms)
  - Testy wejścia w FAULT i wyjścia z niego na prawdziwym wątku skanu
affects: [01-03, faza 2]

estimate:
  tokens: 65000
  tasks: 3

actuals:
  tokens: 6071
  tasks: 3
  commits: 6

commits: 6
plan_head_before: e5c6b395f87e10ca89075389686b3c37958d6c68
plan_head_after: bdcd868385c2b3aad9896d5fade4c4b88ff4f156

tech-stack:
  added: []
  patterns:
    - "Testy silnika uruchamiają prawdziwy wątek skanu z atrapą ScanEvents na kanale mpsc, bez czekania przez sleep na wynik"
    - "running jest zwalniane jako ostatnie, po ustawieniu stanu"

key-files:
  created: []
  modified:
    - src-tauri/src/plc/engine.rs

key-decisions:
  - "is_running i start_with czekają po FAULT na koniec wątku skanu, najwyżej 500 ms; po STOP nie czekają"
  - "Nieudany start kończy się w STOP i nie przywraca poprzedniego błędu"

patterns-established:
  - "Implementacja ScanEvents nie może wołać is_running z wątku skanu"

requirements-completed: [ERR-01, ERR-03, ERR-04]

coverage:
  - id: D1
    description: "Każdy wariant ScanError przełącza działający silnik w FAULT z właściwym kodem i komunikatem"
    requirement: "ERR-01"
    verification:
      - kind: integration
        ref: "src-tauri/src/plc/engine.rs#divide_by_zero_faults_engine, out_of_range_address_faults_engine, arithmetic_overflow_faults_engine"
        status: pass
    human_judgment: false
  - id: D2
    description: "RUN wyprowadza z FAULT, także tuż po błędzie; przy pozostawionej przyczynie silnik wraca do FAULT i nigdy nie wznawia się sam"
    requirement: "ERR-03"
    verification:
      - kind: integration
        ref: "src-tauri/src/plc/engine.rs#restart_after_fault_returns_to_run, restart_after_program_fix_returns_to_run, restart_with_cause_present_faults_again, start_right_after_fault_event_returns_to_run, start_after_fault_is_rejected_when_thread_hangs, fault_does_not_resume_by_itself"
        status: pass
    human_judgment: false
  - id: D3
    description: "Nieudane utworzenie wątku daje EngineError::Spawn, stan STOP i możliwość ponownego startu"
    requirement: "ERR-04"
    verification:
      - kind: integration
        ref: "src-tauri/src/plc/engine.rs#spawn_failure_leaves_engine_stopped_and_restartable, spawn_failure_after_fault_ends_in_stop, start_while_running_is_rejected_without_stopping"
        status: pass
    human_judgment: false
  - id: D4
    description: "Uruchomiona aplikacja nadal dostaje plc://scan-tick, plc://memory i plc://fault (human-check z zadania 2)"
    verification: []
    human_judgment: true
    rationale: "Testy używają atrapy, a testowy runtime Tauri jest wykluczony (D-04). Sprawdzenie nie zostało wykonane; plan odkłada je na koniec fazy."

duration: 6min
completed: 2026-12-24
status: complete
---

# Phase 1 Plan 02: Awarie silnika Summary

**Silnik skanu wysyła zdarzenia przez trait ScanEvents, nieudane utworzenie wątku zostawia go w STOP, RUN działa tuż po FAULT, a zachowanie potwierdza 12 testów, z czego 11 na prawdziwym lub odmówionym wątku skanu i jeden na odrzuconym drugim starcie**

## Performance

- **Duration:** ok. 6 min
- **Started:** 2026-12-24T05:56:35Z
- **Completed:** 2026-12-24T06:01:34Z
- **Tasks:** 3
- **Files modified:** 1

## Accomplishments

- `ScanEvents` z implementacją dla `AppHandle<R>`; nazwy, ładunek i kolejność zdarzeń bez zmian, `commands.rs`, `Cargo.toml` i `Cargo.lock` identyczne jak w `64820c2`
- Nieudane `spawn` ustawia STOP, potem zwalnia `running` i zwraca `EngineError::Spawn`
- Okno, w którym RUN po FAULT dawał "simulation already running", zamknięte czekaniem z limitem 500 ms
- 12 nowych testów; `cargo test --all-features` przechodzi 84 testy (wcześniej 72), testy `plc::engine` przeszły 20 razy z rzędu

## Task Commits

1. **Task 1: interfejs zdarzeń i FAULT od dzielenia przez zero** - `08b6123` (refactor)
2. **Task 2: nieudane utworzenie wątku** - `8b4351a` (test, RED), `2600c37` (fix, GREEN)
3. **Task 3: pozostałe błędy i restart z FAULT** - `5d10200` (test, RED), `034c228` (fix, GREEN), `bdcd868` (test)

## Wyniki testów czerwonych

| Test | Przed poprawką | Po poprawce |
|------|----------------|-------------|
| `spawn_failure_leaves_engine_stopped_and_restartable` | FAILED: `failed start must not look running` | ok |
| `spawn_failure_after_fault_ends_in_stop` | FAILED: stan `Run` zamiast `Stop` | ok |
| `start_right_after_fault_event_returns_to_run` | FAILED: `restart rejected: Err(AlreadyRunning)`, 30 na 30 przebiegów | ok, 30 na 30 przebiegów |

`start_while_running_is_rejected_without_stopping` i `start_after_fault_is_rejected_when_thread_hangs` przechodziły już przed poprawkami, bo opisują istniejące zachowanie.

**Synchronizacja testu restartu (uwaga z weryfikacji planów):** w wersji z planu (sam `sleep` 50 ms) test też nie przechodził 30 na 30 razy. Na wolnej maszynie mógłby jednak przejść bez poprawki, gdyby wątek restartu nie zdążył wystartować przed zwolnieniem atrapy. Dodałem sygnał od tego wątku tuż przed `is_running()`, na który test czeka przed opóźnieniem. Z sygnałem wynik przed poprawką to nadal 30 na 30 FAILED. Sygnał nie wyklucza wywłaszczenia wątku na ponad 50 ms między wysłaniem a wywołaniem `is_running()`.

## Czy testy wykrywają regresję

Cztery tymczasowe zmiany na zatwierdzonym `bdcd868`, każda cofnięta; po nich `git diff --quiet -- src-tauri/src/plc/engine.rs` kończy się kodem 0.

| Tymczasowa zmiana | Testy, które nie przeszły |
|-------------------|---------------------------|
| `code()` dla `ArithmeticOverflow` zwraca 1 | `arithmetic_overflow_faults_engine` |
| `start_with` nie woła `clear_fault` | `restart_after_fault_returns_to_run`, `restart_after_program_fix_returns_to_run`, `start_right_after_fault_event_returns_to_run`, `spawn_failure_after_fault_ends_in_stop` |
| cofnięcie w `start_with` nie ustawia STOP | `spawn_failure_leaves_engine_stopped_and_restartable`, `spawn_failure_after_fault_ends_in_stop` |
| po zdarzeniu `fault` pętla kasuje błąd i działa dalej | 10 testów, w tym `fault_does_not_resume_by_itself` |

## Files Created/Modified

- `src-tauri/src/plc/engine.rs` - trait `ScanEvents`, `start_with`, `wait_for_faulted_thread`, kolejność zwalniania `running`, testy i atrapy

## Decisions Made

- Jak w planie. Kończący się wątek skanu ustawia STOP przed zwolnieniem `running`. Ta zmiana wynika z analizy kodu: okna nie da się trafić deterministycznie bez dodatkowego szwu, a testy restartu obejmują je tylko pośrednio.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] `next_fault` dodany w zadaniu 2 zamiast w zadaniu 1**
- **Found during:** Task 1
- **Issue:** test z zadania 1 zbiera zdarzenia ręcznie, więc nieużyty `next_fault` przerywał clippy z `-D warnings` (dead_code)
- **Fix:** funkcja dodana przy pierwszym użyciu
- **Files modified:** src-tauri/src/plc/engine.rs
- **Committed in:** `8b4351a`

**2. [Rule 1 - Bug] Wzmocniona synchronizacja testu restartu**
- Opis w sekcji "Wyniki testów czerwonych". Commit: `5d10200`.

---

**Total deviations:** 2 (1 blocking, 1 test hardening). **Impact on plan:** zakres bez zmian.

Pozostałe różnice:

- Testy mają więcej pomocników, niż wymienia plan (`divide_by_zero_engine`, `held_in_fault`, `assert_faults_running_engine`, `fault_and_wait`, `assert_fault_cleared`, `move_r0_to`, `refuse_spawn`).
- Klasyfikatora `gsd_run check tdd-red-evidence` nie uruchomiłem: dokumentacja `tdd.md` nie wymienia adaptera dla wyjścia `cargo test`, a `workflow.tdd_mode` jest `false`. Czerwone wyniki oceniłem po komunikatach asercji z tabeli wyżej.
- Strażnik gałęzi traktuje `main` jako chronioną. Commity powstały na `main` zgodnie ze zleceniem orkiestratora (`branching_strategy: none`); nic nie wypchnięto.

## Otwarte punkty do decyzji użytkownika

- **RUN tuż po STOP** może zwrócić "simulation already running": po STOP wątek skanu śpi do końca cyklu (najwyżej 100 ms). Tego zachowania nie zmieniałem. SAFE-02 dotyczy STOP w trakcie skanu i sam tego nie zamyka.

## Uwagi

- `is_running()` po FAULT może teraz trwać do 500 ms, jeśli wątek skanu się zawiesi. Dotyczy to też `current_status` i `reset_memory` w `commands.rs`, które działają w głównym wątku aplikacji.

## Issues Encountered

None

## Not Run

- Human-check z zadania 2 (`npm run tauri:dev`: DIV przez zero, FAULT, zmiana na ADD, RUN, STOP). Plan odkłada go na koniec fazy.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- Plan 01-03 może ruszać. Po zmianach przechodzą: `npm run build`, `npm run test` (104), `svelte-check` 0/0, `cargo fmt`, `clippy -D warnings`, `cargo test --all-features` (84).
- `cargo audit` nie uruchamiałem ponownie; zależności się nie zmieniły (faza 1.1).

## Self-Check: PASSED

`src-tauri/src/plc/engine.rs` istnieje; commity `08b6123`, `8b4351a`, `2600c37`, `5d10200`, `034c228`, `bdcd868` są przodkami `HEAD`.

---
*Phase: 01-punkt-odniesienia-i-awarie-silnika*
*Completed: 2026-12-24*
