---
phase: 04-audyt-i-testy-zmian-stanu
plan: "02"
subsystem: audit
tags: [rust, modbus, tokio-modbus, audit-trail, parking_lot, tauri, state-machine]

requires:
  - phase: 04-audyt-i-testy-zmian-stanu (plan 01)
    provides: "address_text, commands/tests.rs (app, entries, fingerprint) na prawdziwym AppState"
provides:
  - "Wpisy MODBUS_WRITE, MODBUS_WRITE_COUNT, MODBUS_WRITE_REFUSED i MODBUS_WRITE_REFUSED_COUNT autora modbus"
  - "plc/write_log.rs: Tally (czas w argumencie) i WriteLog (jedna blokada przed dziennikiem)"
  - "ModbusController::new z dziennikiem, set_write_enabled, shut_down"
  - "on_exit w lib.rs na RunEvent::Exit"
affects: [04-03, 04-04]

actuals:
  tokens: 19182
  tasks: 3
  commits: 7
plan_head_before: be27becca2e466f705513a9b3f33365f656a811b
plan_head_after: 44a5605cf612faa07a1901c96d0d6058dcf81f62

tech-stack:
  added: []
  patterns:
    - "Reguła zależna od czasu jako maszyna stanów z Instant w argumencie, testowana bez czekania"
    - "Obsługa żądania, liczenie i record pod jedną blokadą; kolejność: lifecycle, licznik, obraz procesu, dziennik"

key-files:
  created:
    - src-tauri/src/plc/write_log.rs
  modified:
    - src-tauri/src/plc/modbus.rs
    - src-tauri/src/plc/mod.rs
    - src-tauri/src/lib.rs
    - src-tauri/src/commands.rs
    - src-tauri/src/commands/tests.rs

key-decisions:
  - "Powód odmowy jest nadawany tam, gdzie zapada odmowa (Refused { reason, exception }); From<ExceptionCode> oznacza wszystkie pozostałe błędy planowania zapisu jako unmapped"
  - "Zgodę na zapis zmienia w kodzie produkcyjnym tylko ModbusController::set_write_enabled, pod blokadą licznika: zmiana zgody, liczby, wpis komendy"
  - "Ilość qty w MODBUS_WRITE pojawia się tylko przy więcej niż jednej wartości; odmowy podają qty zawsze, FC21 samą funkcję"
  - "Zamknięcie aplikacji czeka na lifecycle najwyżej 500 ms; gdy trwa zmiana portu, tylko zapisuje liczby"

patterns-established:
  - "Nowa funkcja Modbus, która pisze, musi trafić do is_write_request i dostać WriteReport"

requirements-completed: []  # AUDIT-05, TEST-01 i TEST-03 domykają plany 04-03 i 04-04

coverage:
  - id: D1
    description: "Pierwszy przyjęty zapis ma od razu wpis z funkcją, adresami i wartościami; następne są liczbą wspólną dla wszystkich połączeń, odczyty nie zostawiają nic"
    requirement: "AUDIT-05"
    verification:
      - kind: integration
        ref: "cargo test --lib plc::modbus::tests (first_write_is_recorded_with_its_target, writes_over_new_connections_share_one_series, reads_leave_no_entry, empty_accepted_write_leaves_no_entry)"
        status: pass
      - kind: unit
        ref: "cargo test --lib plc::write_log::tests"
        status: pass
    human_judgment: false
  - id: D2
    description: "Odmowy mają osobną serię dla każdego z pięciu powodów; kody wyjątków i pamięć bez zmian"
    requirement: "AUDIT-05"
    verification:
      - kind: integration
        ref: "cargo test --lib plc::modbus::tests (each_refusal_is_recorded_once_over_new_connections, all_write_functions_are_counted_as_refusals, silent_drop_counts_dropped_values, partly_dropped_*, diagnostics_leave_no_entry)"
        status: pass
    human_judgment: false
  - id: D3
    description: "Liczba trafia do dziennika co okres, przy zatrzymaniu, zmianie portu i przełączeniu zgody, przed wpisem o tym zdarzeniu"
    requirement: "AUDIT-05"
    verification:
      - kind: integration
        ref: "cargo test --lib (count_is_recorded_while_the_server_runs, gate_change_and_writes_keep_their_order, stop_records_the_count_before_itself, port_change_records_the_count_before_itself, gate_change_records_the_count_before_itself)"
        status: pass
    human_judgment: false
  - id: D4
    description: "Zwykłe zamknięcie aplikacji nie gubi liczby"
    requirement: "AUDIT-05"
    verification:
      - kind: unit
        ref: "cargo test --lib (exit_records_the_count, exit_without_app_state_does_nothing, shut_down_records_the_count, shut_down_does_not_wait_for_a_port_change)"
        status: pass
    human_judgment: true
    rationale: "Testy wołają on_exit na atrapie. Czy RunEvent::Exit przychodzi przy zamknięciu okna i Quit prawdziwej aplikacji, sprawdza dopiero plan 04-04."

duration: 13min
completed: 2026-12-25
status: complete
---

# Phase 4 Plan 02: Audyt zapisów i odmów Modbus Summary

**Zapisy i odmowy zapisu klienta Modbus zostawiają wpisy autora `modbus`: pierwszy od razu, następne jako liczba co 60 s i przy zdarzeniu, które kończy serię, także przy zamknięciu aplikacji.**

## Performance

- **Duration:** około 13 min
- **Started:** 2026-12-25T14:22:15Z
- **Completed:** 2026-12-25T14:35Z
- **Tasks:** 3
- **Files modified:** 6 (1 nowy)

## Accomplishments

- `plc/write_log.rs`: `Tally` bez zegara i dziennika, `WriteLog` pod jedną blokadą, moduł z lintem zabraniającym paniki.
- Sześć rodzajów zdarzeń: przyjęty zapis oraz `write_disabled`, `protected`, `unmapped`, `unsupported`, `silent_drop`. Ciągły klient dostaje najwyżej jeden wpis z liczbą na minutę dla rodzaju.
- Odpowiedzi protokołu, kody wyjątków i kolejność sprawdzeń są bez zmian; istniejące asercje w `modbus.rs` nietknięte (`ASERCJE-OK` względem `21b7fb7`).
- `engine.rs`, `memory.rs`, `audit.rs`, `compiler.rs`, manifesty i pliki lock bez zmian; lista w `generate_handler!` bez zmian (41 komend).

## Task Commits

1. **Task 1 (tracer):** `cdb44a2` (test, RED), `4f8612d` (feat, GREEN)
2. **Task 2:** `259d512` (test, RED), `b76012c` (feat, GREEN)
3. **Task 3:** `3f42058` (test, RED), `15edb1f` (feat, GREEN), `44a5605` (test, mocniejszy test kolejności)

## RED i GREEN

| Etap | Wynik |
|------|-------|
| Task 1 RED, `cargo test --lib` | 11 nieudanych, 228 przeszło |
| Task 1 GREEN | 239 testów Rust |
| Task 2 RED, `cargo test --lib plc::` | 8 nieudanych, 166 przeszło |
| Task 2 GREEN | 248 testów Rust |
| Task 3 RED, `cargo test --lib` | 6 nieudanych, 249 przeszło |
| Task 3 GREEN | 255 testów Rust, 466 Vitest, svelte-check 0/0, build zielony |

**Asercje RED:**

- Task 1: testy `Tally` dostawały `first: false` i puste liczby, teksty były `""`, listy wpisów z gniazda były puste, a testy komend widziały tylko `MODBUS_STOP` i `MODBUS_SET_PORT`.
- Task 2: listy wpisów dla odmów i `silent_drop` były puste, `first_entry` dawał `("", "")`, częściowy zapis nie miał `written=2`.
- Task 3: brakowało `MODBUS_WRITE_COUNT` (zegar, przełączenie zgody, `shut_down`, `on_exit`); test wyścigu widział `MODBUS_WRITE_REFUSED_COUNT` przy włączonym zapisie.

**Testy, które przeszły już w RED:** `reads_leave_no_entry` i `exit_without_app_state_does_nothing` (opisują zachowanie, które miało zostać), `diagnostics_leave_no_entry` (jak wyżej, pilnuje go próba kontrolna) i `each_refusal_reason_has_its_own_series` (`Tally` nie zależy od rodzaju, więc wystarczyło dodać warianty; pilnuje go próba kontrolna).

Commity RED zawierają zaślepki, żeby testy się kompilowały. Kompilują się z ostrzeżeniami o nieużywanym kodzie, więc `clippy -D warnings` na nich by nie przeszedł.

## Próby kontrolne

Każda mutacja przywrócona z zapisanej kopii; po każdej `cmp` zgodne i `git diff -- src-tauri` puste (przy ostatniej próbie tylko celowa zmiana `CHANGES`).

| Zadanie | Mutacja | Wynik |
|---------|---------|-------|
| 2 | wspólna seria dla wszystkich odmów | `each_refusal_reason_has_its_own_series` nie przechodzi (oraz `each_refusal_is_recorded_once_over_new_connections`) |
| 2 | pominięcia zgłaszane przed końcem żądania | `partly_dropped_write_that_is_refused_counts_once` nie przechodzi |
| 2 | liczona cała gałąź nieobsługiwanych funkcji | `diagnostics_leave_no_entry` nie przechodzi |
| 3 | liczby po wpisie komendy | `gate_change_records_the_count_before_itself` nie przechodzi |
| 3 | brak odliczania w pętli serwera | `count_is_recorded_while_the_server_runs` nie przechodzi |
| 3 | zmiana zgody poza blokadą licznika | `gate_change_and_writes_keep_their_order`: 13/30 nieudanych przy 200 przełączeniach, 50/50 przy 1000; poprawny kod 0/50 |

## Kontrole

- Wszystkie polecenia `<verify>` trzech zadań uruchomione dosłownie, po kolei: `TESTY-OK` (trzy razy), `ASERCJE-OK`, `WYJSCIE-OK`, `FRONTEND-OK`, fmt, clippy i `cargo test --all-features` zielone. Po `44a5605` powtórzone fmt, clippy, testy Rust i `ASERCJE-OK`.
- Dodatkowo `cargo clippy --lib -- -D warnings` bez cech: czysto.
- Bramka tracera: tryb `end-of-phase`, samo `<automated>`; po commicie `4f8612d` całe `<verify>` przeszło ponownie.
- Zamknięcie prawdziwej aplikacji i minutowy wpis bez skróconego okresu sprawdza dopiero plan 04-04. Aplikacji i serwera deweloperskiego nie uruchamiałem.
- Obciążenie maszyny sięgało load 250 (buildy i testy innych projektów). Żaden test z tego powodu nie padł.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Test wyścigu wykrywał błąd w mniej niż połowie uruchomień**
- **Found during:** Task 3, trzecia próba kontrolna
- **Issue:** przy 200 przełączeniach `gate_change_and_writes_keep_their_order` nie przechodził z mutacją tylko w 13 z 30 uruchomień.
- **Fix:** 1000 przełączeń; asercje bez zmian, test trwa około 1 s.
- **Committed in:** `44a5605`

### Nazwy wewnętrzne (plan pozwala je zmienić)

- `WriteReport { function, span: Option<(adres, ilość)>, outcome: Outcome::{Done, Refused} }`, `Kind`, `Noted`, `Target`, `Write`.
- `WriteLog::handle`, `tick`, `flush`, `end_series(change, record)`, `with_period` (tylko `cfg(test)`).
- Odczyty i nieobsługiwane funkcje z dawnego `handle_request` są w `answer_other`.

### Zmiany w istniejących testach (bez zmian asercji)

Wywołania `run_server`, `PlcModbusService { .. }` i `ModbusController::new` dostały nowy argument lub pole. Poza pomocnikami z planu `pub(crate)` dostał też `transact`, bo test komendy potrzebuje odpowiedzi z wyjątkiem.

---

**Total deviations:** 1 (test)
**Impact on plan:** Bez rozszerzenia zakresu. Zmienione są tylko pliki z `files_modified`; nazwy akcji, powodów i teksty są zgodne z planem.

## Zauważone, nie poprawione

- `tokio-modbus` 0.16.1 liczy w dekoderze FC16 i FC23 `quantity * 2` w `u16`. Z czytania kodu (nie uruchamiałem): przy ilości od 32768 build deweloperski przerwie zadanie połączenia paniką przepełnienia, a release (bez `overflow-checks`) zawinie wartość. To ten sam dekoder co przy panice FC15, którą naprawia inna sesja.
- Każda odmowa nadal daje `warn!` w logach (tak było przed planem), więc widok Logs przy zalewie odmów się zapełnia, choć dziennik audytu nie.
- Gdy zamknięcie trafi na trwającą zmianę portu, zapisy przyjęte przez nowy serwer po `flush`, a przed końcem procesu, nie dostaną liczby. Mieści się to w D-12 (ostatnia minuta).
- `set_modbus_write_enabled` jest synchroniczna i może teraz chwilę czekać na blokadę licznika, czyli na trwający zapis wpisu na dysk.

## Nie sprawdzone

- `RunEvent::Exit` przy zamknięciu okna, Quit i Quit z Docka (plan 04-04).
- Linux i Windows oraz `cargo llvm-cov` (dopiero CI).

## Known Stubs

Brak.

## Issues Encountered

None.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

Plan 04-03 ma `start_server`, `write_three_times` i `from_client` w `commands/tests.rs`, a `ModbusController::new` w `app()` dostaje ten sam dziennik co `AppState`. Plan 04-04 opisuje w dokumentacji teksty wpisów i to, co ginie przy zabiciu procesu. Blokad brak.

## Self-Check: PASSED

Wszystkie wymienione pliki istnieją, a commity `cdb44a2`, `4f8612d`, `259d512`, `b76012c`, `3f42058`, `15edb1f` i `44a5605` są w historii gałęzi.

---
*Phase: 04-audyt-i-testy-zmian-stanu*
*Completed: 2026-12-25*
