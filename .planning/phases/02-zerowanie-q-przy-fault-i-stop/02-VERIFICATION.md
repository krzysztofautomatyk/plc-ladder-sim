---
phase: 02-zerowanie-q-przy-fault-i-stop
verified: 2026-12-24T18:01:48Z
status: human_needed
score: 29/33 must-haves verified
covered_files:
  - ".github/instructions/frontend.instructions.md"
  - ".planning/phases/02-zerowanie-q-przy-fault-i-stop/02-01-PLAN.md"
  - ".planning/phases/02-zerowanie-q-przy-fault-i-stop/02-01-SUMMARY.md"
  - ".planning/phases/02-zerowanie-q-przy-fault-i-stop/02-02-PLAN.md"
  - ".planning/phases/02-zerowanie-q-przy-fault-i-stop/02-02-SUMMARY.md"
  - ".planning/phases/02-zerowanie-q-przy-fault-i-stop/02-03-PLAN.md"
  - ".planning/phases/02-zerowanie-q-przy-fault-i-stop/02-03-SUMMARY.md"
  - ".planning/phases/02-zerowanie-q-przy-fault-i-stop/02-04-PLAN.md"
  - ".planning/phases/02-zerowanie-q-przy-fault-i-stop/02-04-SUMMARY.md"
  - "docs/ARCHITECTURE.md"
  - "docs/MODBUS.md"
  - "docs/WATER_TANK_MODBUS_MAP.md"
  - "src-tauri/src/plc/compiler.rs"
  - "src-tauri/src/plc/engine.rs"
  - "src-tauri/src/plc/memory.rs"
  - "src-tauri/src/plc/modbus.rs"
  - "src/features/ladder/lib/instanceNumbers.test.ts"
  - "src/features/ladder/lib/instanceNumbers.ts"
  - "src/features/memory/MemoryView.svelte"
  - "src/features/memory/MemoryView.test.ts"
  - "src/shared/lib/api.test.ts"
  - "src/shared/lib/api.ts"
  - "src/shared/stores/plc.loadFallback.test.ts"
  - "src/shared/stores/plc.modbus.test.ts"
  - "src/shared/stores/plc.runState.test.ts"
  - "src/shared/stores/plc.svelte.test.ts"
  - "src/shared/stores/plc.svelte.ts"
  - "vitest.config.ts"
covered_digest: "v4:sha256:64e900b36cfb597221f53ed075a03c0f0177ebe76f198b6fbee2f5ceb97bda37"
behavior_unverified: 2
overrides_applied: 0
behavior_unverified_items:
  - truth: "W działającym oknie po jednym STOP badge pokazuje STOP, a RUN jest aktywny; RUN zaraz po STOP działa"
    test: "npm run tauri:dev: RUN, jeden STOP, od razu RUN; powtórzyć kilka razy."
    expected: "Po STOP badge STOP i aktywny RUN bez drugiego kliknięcia; RUN zaraz po STOP daje Simulation RUN i rosnący licznik Scan."
    why_human: "Testy store podają zdarzenia z atrapy; kolejności zdarzeń w prawdziwym WebView weryfikator nie obserwował (aplikacji nie uruchamiano)."
  - truth: "W działającym oknie błąd w pierwszym skanie kończy się stanem FAULT z komunikatem, a Q zapisane przez klienta Modbus przy STOP widać w widoku Memory w ciągu 1 s"
    test: "RUN programu z dzieleniem przez zero; potem przy STOP, z mapą pozwalającą pisać Q i włączonym zapisem, wysłać FC05 na adres 5."
    expected: "Badge FAULT i pasek FAULT 3: divide by zero...; po FC05 Q5 = 1 w widoku Memory w ciągu 1 s."
    why_human: "Obserwował to tylko wykonawca planu 02-04 przez ui_eval, a w części przebiegu ktoś fizycznie klikał w okno testowe."
human_verification:
  - test: "Uruchom `npm run tauri:dev`. W widoku Memory przy STOP kliknij Q5, wciśnij RUN, potem STOP, i patrz na kolumnę Value w sekcji Outputs Q."
    expected: "Q5 zmienia się na zielone 1 i zostaje w RUN, a po STOP wszystkie Q pokazują 0. Wiersze nie skaczą przy przejściu między przyciskiem a tekstem, a RUN jest aktywny po jednym STOP."
    why_human: "Wyglądu wierszy i wygody klikania nie sprawdza żaden test; `ui_eval` widzi tylko DOM."
  - test: "Zmniejsz okno do 1024x700. Wstaw drugi TON, w jego właściwościach wpisz numer pierwszego i zatwierdź. Potem najedź na komunikat w pasku."
    expected: "W pasku widać rodzaj błędu i numer timera, a tooltip pokazuje cały tekst z numerami sieci, elementami i następnym krokiem."
    why_human: "Czytelność obciętego tekstu przy najmniejszym oknie to pozycja backstop z UI-SPEC."
  - test: "Przy STOP w widoku Memory wpisz z klawiatury wartość w pole R i odczekaj kilka sekund przed zatwierdzeniem. Powtórz dla pola MR."
    expected: "Wpis i kursor zostają na miejscu, a po Enter wartość się zapisuje."
    why_human: "Prawdziwe pisanie z klawiatury podczas odświeżania co 500 ms to pozycja backstop z UI-SPEC; `ui_eval` je tylko naśladuje."
  - test: "W oknie: RUN programu z dzieleniem przez zero; potem przy STOP zapis Q5 klientem Modbus (mapa z zapisem Q, zapis włączony)."
    expected: "FAULT z komunikatem, Q = 0; po zapisie Modbus Q5 = 1 w widoku Memory w ciągu 1 s."
    why_human: "Kolejność zdarzeń w WebView i zapis przez TCP nie są objęte testami."
  - test: "Zakaz (02-01): zatrzymany silnik nie może sam załączyć Q ani przywrócić wartości sprzed STOP lub FAULT. Werdykt LLM (niewiążący): dotrzymany."
    expected: "Potwierdzenie albo odrzucenie przez człowieka."
    why_human: "unverified-prohibition: poziom judgment."
  - test: "Zakaz (02-01): spóźnione zerowanie nie może skasować wyjścia wymuszonego po zatrzymaniu. Werdykt LLM (niewiążący): dotrzymany."
    expected: "Potwierdzenie albo odrzucenie przez człowieka."
    why_human: "unverified-prohibition: poziom judgment."
  - test: "Zakaz (02-02): okno nie może pokazywać symulacji jako działającej, gdy silnik stoi. Werdykt LLM (niewiążący): dotrzymany w testowanych kolejnościach, z wąskim zastrzeżeniem o kolejności w init()."
    expected: "Potwierdzenie albo odrzucenie przez człowieka."
    why_human: "unverified-prohibition: poziom judgment."
  - test: "Zakaz (02-02): RUN po nieudanej kompilacji nie może po cichu wykonać poprzedniego programu. Werdykt LLM (niewiążący): dotrzymany."
    expected: "Potwierdzenie albo odrzucenie przez człowieka."
    why_human: "unverified-prohibition: poziom judgment."
  - test: "Zakaz (02-03): kompilator nie może po cichu zmienić znaczenia programu (pominąć bitu, przenumerować bloku). Werdykt LLM (niewiążący): dotrzymany."
    expected: "Potwierdzenie albo odrzucenie przez człowieka."
    why_human: "unverified-prohibition: poziom judgment."
  - test: "Zakaz (02-04): dokumentacja nie może obiecywać retencji timerów i liczników ani bezpieczeństwa Q wobec klienta z zapisem. Werdykt LLM (niewiążący): dotrzymany."
    expected: "Potwierdzenie albo odrzucenie przez człowieka po przeczytaniu trzech dokumentów."
    why_human: "unverified-prohibition: poziom judgment."
  - test: "Zakaz (02-04): kontrola nieuruchomiona lub nieudana nie może być opisana w SUMMARY jako zielona. Werdykt LLM (niewiążący): dotrzymany dla sześciu kontroli (odtworzone); obserwacji z testu dymnego weryfikator nie mógł odtworzyć."
    expected: "Potwierdzenie albo odrzucenie przez człowieka."
    why_human: "unverified-prohibition: poziom judgment."
---

# Phase 2: Zerowanie Q przy FAULT i STOP — raport weryfikacji

**Cel fazy:** Gdy silnik przestaje pracować, wyjścia Q są w znanym stanie: wszystkie wyzerowane, dopóki użytkownik świadomie ich nie wymusi. Aplikacja pokazuje ten stan zgodnie z prawdą i nie wykonuje po cichu czegoś innego niż załadowany program.
**Zweryfikowano:** 2026-12-24T18:01:48Z (HEAD `04fab5f`, baza `a9dc2fe`)
**Status:** human_needed
**Weryfikacja ponowna:** nie, pierwsza

Luk w kodzie nie znaleziono. Status wynika z pozycji, których nie da się potwierdzić bez człowieka i prawdziwego okna. Niezmiennik kolejności w `leave_run`, początkowo bez testu, pokrywa commit `04fab5f` (tylko kod testowy).

## Goal Achievement

### Observable Truths

Pozycje 1-11 to kryteria sukcesu z ROADMAP, 12-33 to dodatkowe prawdy z planów (bez duplikatów). Proceduralna prawda z 02-04 ("SAFE-06/08 uznane tylko przy PASS kroków") jest warunkiem wykonania, nie zachowaniem produktu, i nie jest liczona.

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | FAULT: wszystkie Q = 0 w aplikacji i przez Modbus | VERIFIED | `leave_run` woła `clear_coils()`; `fault_clears_every_output_and_keeps_other_areas`, `fault_events_carry_cleared_outputs`, `outputs_read_zero_after_stop_and_fault` |
| 2 | STOP: wszystkie Q = 0, także w środku skanu | VERIFIED | `scan_gate`; `stop_during_scan_clears_outputs` (pada po usunięciu blokady ze `stop()`) |
| 3 | Wymuszenie Q przy STOP/FAULT z widoku Memory i przez Modbus; trwałość; odmowy Modbus | VERIFIED | `MemoryView.test.ts`, `output_forced_after_stop_survives_second_stop_and_run`, `client_forces_output_after_stop_with_writable_map`, `client_cannot_force_output_after_stop_without_permission`; `onclick` sprawdzony w kodzie |
| 4 | Dokumentacja opisuje Q przy FAULT/STOP, retencję i wymuszanie | VERIFIED | Sekcje w `docs/ARCHITECTURE.md`, `docs/MODBUS.md`, `docs/WATER_TANK_MODBUS_MAP.md`, porównane z `engine.rs` i `modbus.rs` |
| 5 | RUN zaraz po STOP uruchamia symulację | VERIFIED | `wait_for_exiting_thread`; `start_right_after_stop_returns_to_run` |
| 6 | Po STOP status nie zgłasza running, RUN aktywny, jeden STOP | VERIFIED | `is_running_is_false_right_after_stop`, testy store; `App.svelte` `disabled={running \|\| plc.busy}` |
| 7 | Nieudana budowa runtime to widoczny FAULT | VERIFIED | `run_scan_thread`; `runtime_build_failure_faults_and_clears_outputs` |
| 8 | Aplikacja pokazuje rzeczywisty stan po FAULT i przy STOP, także po zapisie Modbus; obraz po FAULT po zerowaniu | VERIFIED | `send_final_events`; odświeżanie co 500 ms; `reads the memory image every 500 ms...` |
| 9 | Nieudana kompilacja przed RUN: brak startu, błąd widoczny | VERIFIED | `if (!pushed.ok) return;`; test pada po usunięciu tej linii |
| 10 | Adres z bitem jako operand MOVE/MATH/CMP to błąd kompilacji ze wskazaniem elementu | VERIFIED | `word_ref` dla siedmiu operandów; testy `word_operand_*`; okno właściwości nie dopisuje bitu |
| 11 | Powtórzony numer T/C to błąd; paleta daje wolny numer; Demo i Water Tank się kompilują | VERIFIED | `claim_instance`; `withFreeInstanceNumber` w trzech miejscach; wersje TS obu programów skompilowane przez weryfikatora (hashe `bfba235db3ff`, `5638be212b4f`) |
| 12 | Zerowany cały obszar cewek; I, M, R, MR i obraz T/C zostają (D-08) | VERIFIED | `clear_coils_resets_only_outputs`, `fault_clears_every_output_and_keeps_other_areas` |
| 13 | Spóźniony wątek nie kasuje Q wymuszonego po STOP (D-09) | VERIFIED | `late_scan_thread_keeps_output_forced_after_stop` |
| 14 | Pierwsze przejście z RUN wygrywa | VERIFIED | `stop_after_fault_keeps_fault_and_forced_output`, `stop_before_runtime_build_failure_keeps_stop` |
| 15 | Cewki zerowane przed publikacją STOP/FAULT (stan silnika i IR0) | VERIFIED | `stop_clears_outputs_before_publishing_the_state`, `fault_clears_outputs_before_publishing_the_state` (commit `04fab5f`); oba padają po zamianie kolejności |
| 16 | STOP zeruje Q także bez programu i bez sieci | VERIFIED | `stop_without_program_clears_outputs` |
| 17 | Mapa Water Tank, domyślne zabezpieczenia, CSP, uprawnienia, zależności, Watch bez zmian (D-01, D-03, D-05) | VERIFIED | `git diff a9dc2fe` pusty dla tych plików; produkcyjna część `modbus.rs` identyczna |
| 18 | Stany tabeli Outputs Q (empty, loading, error, populated, partial, overflow, zero-one-many) | VERIFIED | `MemoryView.test.ts` i kod widoku (`MAX_SHOW_BITS = 64`, `rangeNote`) |
| 19 | Spóźnione zdarzenie `run` nie przywraca running ani starych Q | VERIFIED | `isLateRunEvent`; trzy testy `ignores a late run tick...` |
| 20 | Nowy RUN widoczny także spoza store, po Reset I/O i przy starym ticku STOP | VERIFIED | testy `shows a run...`, `stays in RUN when the old stop tick arrives...` |
| 21 | STOP z odpowiedzią FAULT zostawia komunikat FAULT | VERIFIED | `keeps the fault message when STOP finds the engine in FAULT` |
| 22 | Odświeżanie co 500 ms, jedno żądanie naraz, nie w RUN | VERIFIED | testy `keeps one memory read in flight`, `does not read in RUN...`, `stops reading after destroy` |
| 23 | Przestarzała odpowiedź odświeżenia odrzucana | VERIFIED | testy `does not undo a force...`, `drops a memory reply...` |
| 24 | Odświeżanie nie pisze komunikatów i nie zeruje przełączeń w przeglądarce | VERIFIED | `refreshIdleMemory`, `answers get_memory_snapshot with an error` |
| 25 | Odrzucony import: `Import failed:` i poprzedni program | VERIFIED | `plc.loadFallback.test.ts` |
| 26 | Błąd kompilacji przy edycji w RUN mówi, że działa poprzedni program | VERIFIED | `says that the previous program keeps running...` |
| 27 | Stany RUN/STOP/badge/paska (busy, FAULT, wielokropek i title) | VERIFIED | `App.svelte`, `.msg-bar` w `app.css` |
| 28 | Kompilator nie panikuje; fuzz z niezmienionym pokryciem | VERIFIED | `fuzz_scan_never_panics`, `fuzz_random_programs_never_panic_and_roundtrip` |
| 29 | Sześć kontroli z AGENTS.md przechodzi | VERIFIED | Uruchomione przez weryfikatora, patrz niżej |
| 30 | Prawdziwe okno: STOP i RUN zaraz po STOP | PRESENT_BEHAVIOR_UNVERIFIED | Tylko obserwacja wykonawcy przez `ui_eval`; dziennik testowy potwierdza akcje, nie stan okna |
| 31 | Prawdziwe okno: FAULT w pierwszym skanie i zapis Modbus widoczny w 1 s | PRESENT_BEHAVIOR_UNVERIFIED | jak wyżej |
| 32 | 1024x700: rodzaj błędu i numer widoczne w pasku (backstop) | UNCERTAIN (insufficient_spec) | Brak dowodu; `.msg-bar` ma 320 px z wielokropkiem |
| 33 | Wpis w R/MR nie jest kasowany przez odświeżanie (backstop) | UNCERTAIN (insufficient_spec) | Smoke test sprawdził tylko R, bez klawiatury |

**Score:** 29/33 (2 obecne, behawioralnie niepotwierdzone; 2 niewnioskowalne backstop)

### Required Artifacts

`verify.artifacts` dla czterech planów: 5/5, 4/4, 2/2, 4/4. Artefakty kodowe są też podłączone (importy i wywołania sprawdzone w diffie).

| Artifact | Status |
|----------|--------|
| `engine.rs` (`scan_gate`, `leave_run`, `run_scan_thread`), `memory.rs` (`clear_coils`), `compiler.rs` | VERIFIED |
| `plc.svelte.ts`, `MemoryView.svelte`, `instanceNumbers.ts`, `api.ts` | VERIFIED |
| Cztery pliki testów z planów | VERIFIED |
| Trzy dokumenty i `02-04-SUMMARY.md` | VERIFIED |

### Key Link Verification

`verify.key-links`: 4/4, 3/3, 2/2, 2/2 — wszystkie WIRED.

### Data-Flow Trace (Level 4)

| Artifact | Data | Source | Status |
|----------|------|--------|--------|
| `MemoryView` sekcja Q | `plc.memory.coils` | zdarzenia `plc://memory` oraz `get_memory_snapshot` z `PlcMemory` | FLOWING |
| Badge, RUN/STOP | `plc.status` | odpowiedzi komend, ticki, `fault`, odświeżanie (`applyEngineState`) | FLOWING |

### Behavioral Spot-Checks

| Behavior | Command | Result | Status |
|----------|---------|--------|--------|
| Build | `npm run build` | kod 0 | PASS |
| Testy frontendu | `npm run test` | 235 passed, 20 plików | PASS |
| Typy | `npm run check -- --fail-on-warnings` | 417 plików, 0/0 | PASS |
| Format i lint | `cargo fmt --check`, `clippy -D warnings` | kod 0 (na `04fab5f`) | PASS |
| Testy Rust | `cargo test --all-features` | 161 passed (na `04fab5f`) | PASS |
| Stabilność silnika | `cargo test --lib plc::engine` x20 | 0 porażek (59 testów, na `04fab5f`) | PASS |

Kontrole frontendu uruchomiono na `48890f2`; commit `04fab5f` zmienia tylko `engine.rs` i `memory.rs` (kod za `#[cfg(test)]`).

**Próby mutacyjne** (na kopii w scratchpadzie, usuniętej po pracy; kod projektu nietknięty):

| Mutacja | Wykryta |
|---------|---------|
| brak `clear_coils()` w `leave_run` | tak (8 testów) |
| `stop()` bez `scan_gate` | tak |
| flaga sprawdzana przed blokadą | tak |
| brak czekania na wątek po STOP | tak (3 testy) |
| brak końcowego `memory` | tak (5 testów) |
| publikacja stanu przed zerowaniem cewek: obie gałęzie / tylko STOP / tylko FAULT | tak (2 / 1 / 1 test); przed `04fab5f` niewykrywana |
| store: brak filtra spóźnionych zdarzeń / start po błędzie kompilacji / ignorowany `faultSeen` / przyjęta stara odpowiedź / nieusunięty interwał | tak, wszystkie |

### Probe Execution

Brak skryptów `probe-*.sh` i deklaracji w planach.

### Requirements Coverage

Identyfikatory z frontmatter czterech planów to dokładnie SAFE-01..SAFE-09, EXEC-01, EXEC-02, czyli zestaw przypisany fazie 2 w `REQUIREMENTS.md`. Brak osieroconych.

| Requirement | Plany | Status | Pozycje |
|-------------|-------|--------|---------|
| SAFE-01 | 01 | SATISFIED | 1, 12 |
| SAFE-02 | 01 | SATISFIED | 2, 13, 14, 15 |
| SAFE-03 | 01, 04 | SATISFIED | 3 |
| SAFE-04 | 04 | SATISFIED (treść do przeglądu) | 4 |
| SAFE-05 | 01 | SATISFIED | 5 |
| SAFE-06 | 01, 02, 04 | SATISFIED w testach; okno: NEEDS HUMAN | 6, 30 |
| SAFE-07 | 01 | SATISFIED | 7 |
| SAFE-08 | 01, 02, 04 | SATISFIED w testach; okno: NEEDS HUMAN | 8, 31 |
| SAFE-09 | 02 | SATISFIED | 9 |
| EXEC-01 | 03 | SATISFIED | 10 |
| EXEC-02 | 02, 03 | SATISFIED | 11 |

### Test Quality Audit

| Pliki testów | Wymagania | Pominięte | Cykliczne | Poziom asercji | Werdykt |
|--------------|-----------|-----------|-----------|----------------|---------|
| `engine.rs`, `modbus.rs`, `memory.rs` | SAFE-01/02/03/05/06/07/08 | 0 | nie | wartości i sekwencje zdarzeń | dobre |
| `compiler.rs` | EXEC-01/02 | 0 | nie | pełny tekst błędu | dobre |
| `plc.runState.test.ts`, `MemoryView.test.ts`, `instanceNumbers.test.ts`, `plc.svelte.test.ts` | SAFE-03/06/08/09, EXEC-02 | 0 | nie | wartości i zachowanie | dobre |

Uwaga: `stop_before_scan_takes_the_gate_writes_no_output` i `stop_during_scan_clears_outputs` trzymają okno wyścigu stałym `sleep(50 ms)`. Przy dużym obciążeniu mogłyby przejść bez sprawdzenia wyścigu (nie dadzą jednak fałszywej porażki poprawnego kodu). Tak samo działają oba testy `*_clears_outputs_before_publishing_the_state`.

### Anti-Patterns Found

Brak znaczników TBD/FIXME/XXX/TODO/HACK/PLACEHOLDER w dodanych liniach, brak stubów. Pozycje informacyjne (żadna nie blokuje):

| Miejsce | Uwaga | Severity |
|---------|-------|----------|
| `engine.rs`, `scan_loop` | log "scan fault — entering STOP", choć stan to FAULT | Info |
| `plc.svelte.ts`, `start()` | odpowiedź komendy może na chwilę cofnąć licznik Scan o 1 | Info |
| `plc.svelte.ts`, `stop()` | przez kilka ms badge STOP obok tekstu "Simulation RUN" | Info |
| `plc.svelte.ts`, `init()` | listenery rejestrowane po `loadWaterTank` i kilku `await` (układ sprzed fazy); RUN z błędem w tym wąskim oknie mógłby zostać niezauważony, bo w RUN nie ma odświeżania | Info |
| Tryb Silent drop | klient Modbus dostaje potwierdzenie zamiast odmowy, Q się nie zmienia (zachowanie sprzed fazy, opisane w `MODBUS.md`) | Info |
| `02-VALIDATION.md` | frontmatter nadal `status: draft`, `nyquist_compliant: false` (ustawia osobny krok GSD) | Info |

### Decision Coverage

13/13: All trackable CONTEXT.md decisions are honored by shipped artifacts.

### Dowody z testu dymnego

Niezależnie sprawdzone: dziennik w `src-tauri/target/smoke-home-02` zawiera 24 `START_SIMULATION`, 14 `STOP_SIMULATION`, akcje Modbus i hash `5638be212b4f`; wszystkie siedem wierszy tabeli w SUMMARY ma PASS. Dziennik dowodzi, że akcje się odbyły, nie co pokazywało okno. Aplikacji Tauri weryfikator nie uruchamiał.

### Human Verification Required

Pełna lista w frontmatter (`human_verification`): trzy `<human-check>` z planu 02-04 (niewykonane), sprawdzenie FAULT i Modbus w oknie oraz siedem zakazów poziomu judgment (wszystkie z flagą `unverified-prohibition — human review recommended`).

### Gaps Summary

Brak luk blokujących. Cel fazy jest osiągnięty w kodzie i potwierdzony testami, z zastrzeżeniem pozycji wymagających człowieka: zachowanie w prawdziwym oknie, dwie pozycje backstop i zakazy poziomu judgment.

---

_Zweryfikowano: 2026-12-24T18:01:48Z_
_Weryfikator: Claude (gsd-verifier)_
