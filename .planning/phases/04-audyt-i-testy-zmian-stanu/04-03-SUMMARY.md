---
phase: 04-audyt-i-testy-zmian-stanu
plan: "03"
subsystem: testing
tags: [rust, tauri, mock-runtime, audit-trail, tokio-modbus, guard-test]

requires:
  - phase: 04-audyt-i-testy-zmian-stanu (plan 01)
    provides: "app, entries, fingerprint, operator i assert_refused w commands/tests.rs; testy ośmiu komend"
  - phase: 04-audyt-i-testy-zmian-stanu (plan 02)
    provides: "from_client i start_server w commands/tests.rs; free_port, connect i transact w modbus.rs"
provides:
  - "Strażnik every_registered_command_is_sorted: 23 komendy zmieniające stan i 18 pozostałych"
  - "Testy stanu, wpisu i odmowy pozostałych 15 komend zmieniających stan"
  - "Test świeżości raportu z eksportu audytu (D-21)"
  - "start_simulation generyczna po tauri::Runtime"
affects: [04-04]

actuals:
  tokens: 6500
  tasks: 2
  commits: 3
plan_head_before: 1e0ae0076118e274e490920b3ff0d08ccbfb4ff3
plan_head_after: 7d25572373605e96a85b7b4ef2f6a63c86b459a1

tech-stack:
  added: []
  patterns:
    - "Strażnik czyta listę z generate_handler! przez include_str! i porównuje ją z podziałem w testach"
    - "Na skan silnika test czeka odpytywaniem z limitem 10 s; w RUN porównuje tylko wartości, których program nie pisze (fingerprint_in_run)"

key-files:
  created: []
  modified:
    - src-tauri/src/commands/tests.rs
    - src-tauri/src/commands.rs

key-decisions:
  - "Nowa komenda musi trafić do STATE_CHANGING albo OTHER w commands/tests.rs; element generate_handler! spoza commands:: kończy test błędem"
  - "Gałąź START_SIMULATION_FAILED nie ma testu komendy, bo komendą nie da się wymusić nieudanego utworzenia wątku; awarię sprawdza test w engine.rs"

patterns-established:
  - "Test, który uruchomił silnik, kończy się stop_simulation; serwer Modbus startuje tylko na porcie z free_port i jest zatrzymywany"

requirements-completed: []  # TEST-01, TEST-02 i TEST-03 domyka plan 04-04

coverage:
  - id: D1
    description: "Komenda zarejestrowana w lib.rs bez przypisania do jednej z dwóch list psuje test"
    requirement: "TEST-01"
    verification:
      - kind: unit
        ref: "cargo test --lib commands::tests::every_registered_command_is_sorted"
        status: pass
    human_judgment: false
  - id: D2
    description: "Każda z 23 komend zmieniających stan ma test zmiany stanu i dokładnego wpisu"
    requirement: "TEST-01"
    verification:
      - kind: unit
        ref: "cargo test --lib commands:: (23 testy *_is_recorded, KOMENDY-TESTY-OK)"
        status: pass
    human_judgment: false
  - id: D3
    description: "Każda z 15 komend, które mogą odmówić, ma test błędu i niezmienionego stanu"
    requirement: "TEST-02"
    verification:
      - kind: unit
        ref: "cargo test --lib commands:: (14 testów *_refusal_changes_nothing i start_modbus_on_a_busy_port_only_reports_the_error)"
        status: pass
    human_judgment: false
  - id: D4
    description: "Raport z eksportu audytu zawiera wpis o tym eksporcie jako ostatni"
    requirement: "TEST-03"
    verification:
      - kind: unit
        ref: "cargo test --lib commands::tests::export_audit_report_answers_with_its_own_entry"
        status: pass
    human_judgment: false

duration: 6min
completed: 2026-12-25
status: complete
---

# Phase 4 Plan 03: Testy komend zmieniających stan i strażnik listy komend Summary

**Wszystkie 23 komendy zmieniające stan mają test zmiany stanu i dokładnego wpisu, 15 z nich także test odmowy, a strażnik nie przepuszcza nowej komendy bez decyzji, do której grupy należy.**

## Performance

- **Duration:** około 6 min
- **Started:** 2026-12-25T14:36Z (ledger i pierwsze zmiany od 14:38:40Z)
- **Completed:** 2026-12-25T14:41Z
- **Tasks:** 2
- **Files modified:** 2

## Accomplishments

- `every_registered_command_is_sorted` porównuje 41 komend z `lib.rs` z listami `STATE_CHANGING` (23) i `OTHER` (18).
- 27 nowych testów w `commands/tests.rs`: razem 47 testów komend i 282 testy Rust.
- W `commands.rs` zmieniła się tylko sygnatura `start_simulation`; zachowanie aplikacji jest takie samo, `lib.rs` bez zmian.
- Testy nie znalazły błędu: komendy działają tak, jak opisuje 04-RESEARCH.md §2.

## Task Commits

1. **Task 1 (tracer):** `297bd20` (test, RED), `dc6a0fa` (refactor, GREEN)
2. **Task 2:** `7d25572` (test)

## RED i GREEN

| Etap | Wynik |
|------|-------|
| Task 1 RED, `cargo test --lib commands::` | błąd kompilacji `E0308` w pomocniku `run`: oczekiwany `AppHandle`, podany `AppHandle<MockRuntime>` |
| Task 1 GREEN | 34 testy komend, 269 testów Rust |
| Task 2, `cargo test --lib commands::` | 47 przeszło od razu |
| Po zadaniu 2 | 282 testy Rust, 466 Vitest, svelte-check 0/0, build zielony |

Jedyną zmianą kodu produkcyjnego jest sygnatura, więc RED zadania 1 to błąd kompilacji, a commit `297bd20` sam się nie kompiluje. Pozostałe testy obu zadań opisują zachowanie, które już było, i przeszły od razu; ich wartość pokazują próby kontrolne.

## Próby kontrolne

Każda mutacja przywrócona z zapisanej kopii; po każdej `cmp` zgodne, a od HEAD nie różniło się nic poza testami danego zadania.

| Zadanie | Mutacja | Wynik |
|---------|---------|-------|
| 1 | usunięta linia `commands::clear_logs` z `lib.rs` | strażnik: `in a list but not registered in lib.rs: ["clear_logs"]` (33/1) |
| 1 | ta sama komenda drugi raz | strażnik: `named twice in lib.rs` (33/1) |
| 1 | element `crate::commands::get_logs` | strażnik: `is not a plain commands::name` (33/1) |
| 1 | nowa komenda `probe` w `commands.rs` i `lib.rs` | strażnik: `registered in lib.rs but in neither list: ["probe"]` (33/1) |
| 1 | usunięty wpis `RESET_MEMORY` | `reset_memory_is_recorded` nie przechodzi (33/1) |
| 2 | usunięty wpis w `set_modbus_map` | `set_modbus_map_is_recorded` nie przechodzi (46/1) |
| 2 | `export_audit_report` odpowiada raportem sprzed wpisu | `export_audit_report_answers_with_its_own_entry` nie przechodzi (46/1) |
| 2 | alokacja zapisana przed sprawdzeniem (`MemoryConfigStore::set`) | `set_memory_config_refusal_changes_nothing` nie przechodzi (46/1) |

Zapis alokacji jest w `plc/memconfig.rs`, więc trzecia próba zadania 2 zmieniła ten plik tymczasowo; w commitach go nie ma.

## Komendy zmieniające stan

| Komenda | Test udanego wywołania | Test odmowy albo powód braku |
|---------|------------------------|------------------------------|
| `update_program` | `update_program_is_recorded` | `update_program_refusal_changes_nothing` |
| `load_demo_program` | `load_demo_program_is_recorded` | nie odmawia: program jest stały |
| `import_program_json` | `import_program_json_is_recorded` | `import_program_json_refusal_changes_nothing` |
| `import_program_bytecode` | `import_program_bytecode_is_recorded` | `import_program_bytecode_refusal_changes_nothing` |
| `start_simulation` | `start_simulation_is_recorded` | `start_simulation_refusal_changes_nothing` |
| `stop_simulation` | `stop_simulation_is_recorded` | nie odmawia: bez danych, działa też, gdy nic nie pracuje |
| `reset_memory` | `reset_memory_is_recorded` | `reset_memory_refusal_changes_nothing` |
| `set_cycle_ms` | `set_cycle_ms_is_recorded` | nie odmawia: przycina do 5..100 |
| `set_discrete_input` | `set_discrete_input_is_recorded` | `set_discrete_input_refusal_changes_nothing` |
| `set_coil` | `set_coil_is_recorded` | `set_coil_refusal_changes_nothing` |
| `set_holding_register` | `set_holding_register_is_recorded` | `set_holding_register_refusal_changes_nothing` |
| `set_memory_bit` | `set_memory_bit_is_recorded` | `set_memory_bit_refusal_changes_nothing` |
| `set_memory_word` | `set_memory_word_is_recorded` | `set_memory_word_refusal_changes_nothing` |
| `set_symbols` | `set_symbols_is_recorded` | nie odmawia: przyjmuje każdą tabelę tagów |
| `upsert_symbol` | `upsert_symbol_is_recorded` | nie odmawia: przyjmuje każdy tag |
| `remove_symbol` | `remove_symbol_is_recorded` | `remove_symbol_refusal_changes_nothing` |
| `start_modbus` | `start_modbus_is_recorded` | `start_modbus_on_a_busy_port_only_reports_the_error` |
| `stop_modbus` | `stop_modbus_is_recorded` | nie odmawia: bez danych, działa też przy zatrzymanym serwerze |
| `set_modbus_port` | `set_modbus_port_is_recorded` | `set_modbus_port_refusal_changes_nothing` |
| `set_modbus_write_enabled` | `set_modbus_write_enabled_is_recorded` | nie odmawia: tylko tak lub nie |
| `set_modbus_map` | `set_modbus_map_is_recorded` | `set_modbus_map_refusal_changes_nothing` |
| `set_memory_config` | `set_memory_config_is_recorded` | `set_memory_config_refusal_changes_nothing` |
| `clear_logs` | `clear_logs_is_recorded` | nie odmawia: bez danych |

Gałęzi `START_SIMULATION_FAILED` nie sprawdza test komendy: powstaje tylko, gdy system nie utworzy wątku skanu, czego komendą nie da się wymusić. Samą awarię sprawdza test w `plc/engine.rs`. Ta sama lista ośmiu komend i ta uwaga są w komentarzu w `commands/tests.rs`.

## Kontrole

- Wszystkie polecenia `<verify>` obu zadań uruchomione dosłownie, po kolei: `TESTY-OK`, `KOMENDY-TESTY-OK`, `POWTORZENIA-OK`, `FRONTEND-OK`, fmt, clippy i `cargo test --all-features` zielone.
- Dziesięć powtórzeń testów komend: 3 s łącznie, żadnej porażki.
- Bramka tracera: tryb `end-of-phase`, samo `<automated>`; po commicie `dc6a0fa` całe `<verify>` zadania 1 przeszło ponownie.
- W `commands/tests.rs` nie ma żadnego stałego numeru portu Modbus; dziennika użytkownika żaden test nie otwiera.
- Obciążenie maszyny podczas testów: load 10-30 w ostatniej minucie (średnie 15-minutowe około 60-70). Żaden test nie padł z tego powodu.

## Deviations from Plan

Bez automatycznych poprawek; kod produkcyjny zmieniony dokładnie tak, jak w planie. Dwie drobne różnice w wykonaniu:

- Strażnik najpierw usuwa komentarze `//`, a potem tnie do pierwszego `]` (plan podaje odwrotną kolejność). Dzięki temu `]` w komentarzu nie ucina listy.
- Próby kontrolne zadania 1 rozszerzone o nową nieprzypisaną komendę i element z inną ścieżką, bo to obiecują `must_haves`.

## Zauważone, nie poprawione

Brak nowych. Ograniczenia znane z planu zostają: strażnik nie sprawdza, że przypisana komenda ma test, a zajęty port przy zmianie portu działającego serwera zmienia stan mimo błędu.

## Nie sprawdzone

- Nazwy argumentów IPC i odrzucenie przez typ (testy wołają funkcje bezpośrednio).
- Linux i Windows oraz `cargo llvm-cov` (dopiero CI).
- Okno aplikacji; nie uruchamiałem aplikacji ani serwera deweloperskiego.

## Known Stubs

Brak.

## Issues Encountered

None.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

Plan 04-04 może oznaczyć TEST-01, TEST-02 i TEST-03 oraz sprawdzić kryteria w oknie. Blokad brak.

## Self-Check: PASSED

Oba zmienione pliki istnieją, commity `297bd20`, `dc6a0fa` i `7d25572` są w historii gałęzi, a testów `*_is_recorded` jest 23.
