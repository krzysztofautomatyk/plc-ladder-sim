---
phase: 02-zerowanie-q-przy-fault-i-stop
verified: 2026-12-25T03:49:49Z
status: passed
score: 39/39 must-haves verified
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
  - "programs/water_tank_dual_pump.json"
  - "src-tauri/src/close_guard.rs"
  - "src-tauri/src/commands.rs"
  - "src-tauri/src/lib.rs"
  - "src-tauri/src/plc/compiler.rs"
  - "src-tauri/src/plc/engine.rs"
  - "src-tauri/src/plc/memory.rs"
  - "src-tauri/src/plc/modbus.rs"
  - "src/app/App.svelte"
  - "src/app/app.css"
  - "src/app/closeGuard.ts"
  - "src/features/ladder/components/ElementPropertiesDialog.svelte"
  - "src/features/ladder/components/LadderEditor.svelte"
  - "src/features/ladder/components/LadderNetwork.svelte"
  - "src/features/ladder/lib/addressFormat.test.ts"
  - "src/features/ladder/lib/addressFormat.ts"
  - "src/features/ladder/lib/instanceNumbers.test.ts"
  - "src/features/ladder/lib/instanceNumbers.ts"
  - "src/features/memory/MemoryView.svelte"
  - "src/features/memory/MemoryView.test.ts"
  - "src/features/modbus/ModbusConfigView.svelte"
  - "src/features/modbus/modbusDraft.svelte.ts"
  - "src/features/modbus/modbusDraft.test.ts"
  - "src/shared/lib/api.test.ts"
  - "src/shared/lib/api.ts"
  - "src/shared/stores/plc.loadFallback.test.ts"
  - "src/shared/stores/plc.modbus.test.ts"
  - "src/shared/stores/plc.runState.test.ts"
  - "src/shared/stores/plc.svelte.test.ts"
  - "src/shared/stores/plc.svelte.ts"
  - "src/shared/stores/unsaved.svelte.ts"
  - "vitest.config.ts"
covered_digest: "v4:sha256:05fc2381b0a8f4ed27e8af127c649abd4b449a635ee2008498ee3a87e30dea58"
behavior_unverified: 0
overrides_applied: 0
human_verification:
  - test: "UAT 12: w działającym oknie 1024x700 zaimportuj program z dzieleniem przez zero, naciśnij RUN i obejrzyj czerwony pasek nad widokiem; przełącz na Process image i Modbus TCP, potem uruchom program bez błędu."
    expected: "Pełny tekst FAULT 3 jest widoczny i czytelny nad każdym widokiem, nie zasłania treści; po udanym RUN pasek znika."
    why_human: "Czytelności nie da się ocenić programowo. Test czeka w 02-UAT.md (result: pending); treść i obecność paska sprawdzone tylko w DOM."
---

# Phase 2: Zerowanie Q przy FAULT i STOP — raport weryfikacji

**Cel fazy:** Gdy silnik przestaje pracować, wyjścia Q są w znanym stanie: wszystkie wyzerowane, dopóki użytkownik świadomie ich nie wymusi. Aplikacja pokazuje ten stan zgodnie z prawdą i nie wykonuje po cichu czegoś innego niż załadowany program.
**Zweryfikowano:** 2026-12-25T03:49:49Z (HEAD `c803222`, baza `a9dc2fe`)
**Status:** passed (raport weryfikatora: human_needed; jedyną otwartą pozycję, UAT 12, użytkownik potwierdził 2026-12-25, zob. `02-UAT.md`)
**Weryfikacja ponowna:** tak, pełna, po zmianach `3a0cfb1..27b22e2` (stan bloków T/C, ochrona niezapisanych edycji, szkic mapy Modbus, pasek i szerokość okna, czas cyklu), a potem przyrostowa dla `27b22e2..c803222` (dwa testy i poprawki dokumentów). Poprzedni raport nie miał sekcji `gaps:`.

Luk w kodzie nie znaleziono. Kryteria sukcesu 1-11 i wymagania SAFE-01..09, EXEC-01..02 są spełnione na końcowym kodzie, a zintegrowane zmiany niczego z nich nie cofnęły. Zostaje UAT 12. Luka w testach stanu bloków z wcześniejszego przebiegu jest zamknięta w `c803222`.

`git diff 27b22e2..c803222` nie zmienia kodu poza testami: w `engine.rs` część przed `mod tests` jest identyczna, a poza nim zmieniono tylko dokumenty (`ARCHITECTURE.md`, `REQUIREMENTS.md`, `ROADMAP.md`, `02-UAT.md`, `02-VALIDATION.md`). Kontrole Rust powtórzono na eksporcie `c803222`. Kontrole frontendu pochodzą z eksportu `4a9afc5`; od tego czasu `src/` się nie zmienił.

## Goal Achievement

### Observable Truths

Pozycje 1-11 to kryteria sukcesu z ROADMAP, 12-33 to dodatkowe prawdy z planów, 34-37 to poprawki po testach ludzkich, 38-39 to zmiany stanu bloków po przeglądach kodu. Proceduralna prawda z 02-04 ("SAFE-06/08 uznane tylko przy PASS kroków") nie jest liczona. "UAT n" oznacza test n z `02-UAT.md`; obserwacje ludzkie pochodzą z wcześniejszych wersji kodu i nie były tu powtarzane w oknie.

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | FAULT: wszystkie Q = 0 w aplikacji i przez Modbus | VERIFIED | `leave_run` woła `clear_coils()`; `fault_clears_every_output_and_keeps_other_areas`, `outputs_read_zero_after_stop_and_fault`. Usunięcie `clear_coils` wykrywa co najmniej 8 testów |
| 2 | STOP: wszystkie Q = 0, także w środku skanu | VERIFIED | `scan_gate`; `stop_during_scan_clears_outputs`, `stop_request_alone_prevents_the_next_scan` |
| 3 | Wymuszenie Q przy STOP/FAULT z widoku Process image i przez Modbus; trwałość; odmowy Modbus | VERIFIED | `MemoryView.test.ts`, `output_forced_after_stop_survives_second_stop_and_run`, `client_forces_output_after_stop_with_writable_map`, `client_cannot_force_output_after_stop_without_permission`; klik w oknie: UAT 1 |
| 4 | Dokumentacja opisuje Q przy FAULT/STOP, retencję i wymuszanie | VERIFIED | `ARCHITECTURE.md` "Outputs on STOP and FAULT", `MODBUS.md`, `WATER_TANK_MODBUS_MAP.md` porównane z kodem; UAT 10 |
| 5 | RUN zaraz po STOP uruchamia symulację | VERIFIED | `start_right_after_stop_returns_to_run` |
| 6 | Po STOP status nie zgłasza running, RUN aktywny, jeden STOP | VERIFIED | `is_running_is_false_right_after_stop`, testy store; UAT 1 |
| 7 | Nieudana budowa runtime to widoczny FAULT | VERIFIED | `runtime_build_failure_faults_and_clears_outputs` |
| 8 | Aplikacja pokazuje rzeczywisty stan po FAULT i przy STOP, także po zapisie Modbus | VERIFIED | Testy odświeżania w `plc.runState.test.ts`; UAT 4 |
| 9 | Nieudana kompilacja przed RUN: brak startu, błąd widoczny | VERIFIED | `if (!pushed.ok) return;` w `start()` bez zmian, test `does not start and keeps the compile error...` |
| 10 | Adres z bitem jako operand MOVE/MATH/CMP to błąd kompilacji ze wskazaniem elementu | VERIFIED | testy `word_operand_*` (4) |
| 11 | Powtórzony numer T/C to błąd; paleta daje wolny numer; Demo i Water Tank się kompilują | VERIFIED | `duplicate_*_instance_is_rejected`, `instanceNumbers.test.ts`, `compile_demo`, `water_tank_program_compiles`. Próba tymczasowa: programy zbudowane przez TypeScript kompilują się w Rust i przechodzą po 2000 skanów bez błędu |
| 12 | Zerowany cały obszar cewek; I, M, R, MR i obraz T/C zostają (D-08) | VERIFIED | `clear_coils`, test jak w 1 |
| 13 | Spóźniony wątek nie kasuje Q wymuszonego po STOP (D-09) | VERIFIED | `late_scan_thread_keeps_output_forced_after_stop` |
| 14 | Pierwsze przejście z RUN wygrywa | VERIFIED | `stop_after_fault_keeps_fault_and_forced_output`, `stop_before_runtime_build_failure_keeps_stop` |
| 15 | Cewki zerowane przed publikacją STOP/FAULT | VERIFIED | `*_clears_outputs_before_publishing_the_state` |
| 16 | STOP zeruje Q także bez programu i bez sieci | VERIFIED | `stop_without_program_clears_outputs` |
| 17 | Mapa Water Tank, domyślne zabezpieczenia, CSP, uprawnienia, zależności, komponent Watch bez zmian | VERIFIED | `git diff a9dc2fe..HEAD` dla `capabilities/`, `tauri.conf.json`, `modbus_map.rs`, mapy Water Tank, plików `package*.json` i `Cargo.*`, `features/watch` pusty |
| 18 | Stany tabeli Outputs Q | VERIFIED | `MemoryView.test.ts` i kod widoku |
| 19 | Spóźnione zdarzenie `run` nie przywraca running ani starych Q | VERIFIED | testy `ignores a late run tick...` |
| 20 | Nowy RUN widoczny także spoza store, po Reset I/O i przy starym ticku STOP | VERIFIED | testy w `plc.runState.test.ts` |
| 21 | STOP z odpowiedzią FAULT zostawia komunikat FAULT | VERIFIED | `keeps the fault message when STOP finds the engine in FAULT` |
| 22 | Odświeżanie co 500 ms, jedno żądanie naraz, nie w RUN | VERIFIED | `keeps one memory read in flight`, `does not read in RUN...` |
| 23 | Przestarzała odpowiedź odświeżenia odrzucana | VERIFIED | `does not undo a force...`, `drops a memory reply...` |
| 24 | Odświeżanie nie pisze komunikatów i nie zeruje przełączeń w przeglądarce | VERIFIED | `keeps reading after a failed memory read`, `api.test.ts` |
| 25 | Odrzucony import: `Import failed:` i poprzedni program | VERIFIED | `plc.loadFallback.test.ts`; `importJsonFile` |
| 26 | Błąd kompilacji przy edycji w RUN mówi, że działa poprzedni program | VERIFIED | `says that the previous program keeps running...` |
| 27 | Stany RUN/STOP/badge/paska | VERIFIED | `App.svelte` (te fragmenty bez zmian), `.msg-bar` w `app.css` |
| 28 | Kompilator nie panikuje; fuzz z niezmienionym pokryciem | VERIFIED | `fuzz_scan_never_panics`, `fuzz_random_programs_never_panic_and_roundtrip` |
| 29 | Sześć kontroli z AGENTS.md przechodzi | VERIFIED | Patrz Behavioral Spot-Checks |
| 30 | Prawdziwe okno: po jednym STOP badge STOP i aktywny RUN; RUN zaraz po STOP działa | VERIFIED | UAT 1 (człowiek) i test z pozycji 5 |
| 31 | Prawdziwe okno: FAULT w pierwszym skanie; zapis Modbus przy STOP widoczny w 1 s | VERIFIED | UAT 4 (człowiek): FAULT i Q5 = 0, zapis sprawdzony przez człowieka zastępczo na R100. Zapis Q5 w oknie opisuje `agent_check` w UAT 4; tu go nie powtórzono |
| 32 | 1024x700: rodzaj błędu i numer w pasku, pełny tekst w tooltipie (backstop) | VERIFIED | UAT 2; `title={plc.message}` w `App.svelte` |
| 33 | Wpis w R/MR nie jest kasowany przez odświeżanie (backstop) | VERIFIED | UAT 3 (prawdziwa klawiatura); `MemoryView.svelte` bez zmian |
| 34 | Błąd odrzuconego programu widoczny na wskazanych sieciach | VERIFIED | testy `compile error on the networks`; render `LadderEditor` w DOM (2 z 3 sieci); UAT 2 |
| 35 | Okno właściwości odrzuca zajęty numer timera lub licznika | VERIFIED | klik `Zastosuj` w DOM dla TON, TOF, RTO, CTU, CTD |
| 36 | Okno właściwości odrzuca adres bitowy jako operand MATH/MOVE/CMP | VERIFIED | klik `Zastosuj` w DOM dla każdego z siedmiu pól |
| 37 | W FAULT pełny tekst stoi w pasku nad każdym widokiem i znika poza FAULT | VERIFIED | test `fault banner`; render `App` w DOM dla dziesięciu widoków. Czytelność: UAT 12 |
| 38 | Blok bez własnego stanu startuje od zera przed pierwszą instrukcją: obraz T/C, bit done i adres done; nowy blok nie dziedziczy stanu zastąpionego | VERIFIED | `claim_block_states`; testy `done_bit_*` (timer i licznik), `done_address_*`, `new_block_does_not_inherit_*` (licznik), `new_timer_does_not_inherit_*` |
| 39 | Przy ładowaniu programu w RUN blok o tym samym id i numerze trzyma stan; usunięty, wyłączony lub przenumerowany go traci | VERIFIED | `edited_block_keeps_its_state_*`, `kept_block_holds_*`, `removed_or_renumbered_*`; zgodne z `ARCHITECTURE.md` |

**Score:** 39/39 (0 behavior-unverified)

### `claim_block_states` — ocena

Funkcja działa przed pierwszą instrukcją, pod `scan_gate`, na mapach lokalnych dla wątku skanu. Po RUN wszystkie bloki startują od zera, także RTO. Numery powyżej limitu i powtórzone numery nie docierają do silnika: `update_program` i `import_program_bytecode` przechodzą przez `compile`. Warunek sprzątania `len() > used` jest poprawny przy unikalnych numerach. Zerowanie adresu done może skasować Q wymuszone przy STOP tylko wtedy, gdy to Q jest adresem done bloku, czyli program nim steruje (zgodne z kryterium 3). Obraz numeru usuniętego z programu nie jest zerowany (znana reszta WR-07 z fazy 1).

Próby mutacyjne na kopii `c803222` (`cargo test --lib plc::engine`): 12 mutacji, wszystkie wykryte. Dwie wcześniej niewykryte łapią teraz `new_timer_does_not_inherit_the_state_of_the_one_it_replaced` (timer bez porównania `owner`) i rozszerzony `done_bit_of_an_earlier_run_is_not_seen_by_the_first_scan` (brak `write_counter_regs`).

### Utrata niezapisanych zmian Modbus (ostrzeżenie z poprzedniego raportu)

Naprawione. Szkic żyje w `modbusDraft.svelte.ts`, a `syncMap` podmienia go tylko, gdy zmienia się treść mapy w backendzie. Próba w DOM: odznaczone `WProt` na `DO_BITS` zostaje po **Allow SCADA writes**, **Enable Modbus**, ponownym odczycie mapy i przejściu do innego widoku; backend ma starą mapę do **Save map**. Po zepsuciu `syncMap` (zawsze przeładowuje) pada 10 testów repozytorium i próba w DOM.

### Required Artifacts

`verify.artifacts` dla czterech planów: 5/5, 4/4, 2/2, 4/4. Wszystkie mają treść i są podłączone.

### Key Link Verification

`verify.key-links`: 4/4, 3/3, 2/2, 2/2, wszystkie WIRED. Połączenia spoza planów:

| From | To | Via | Status |
|------|----|-----|--------|
| `plc.svelte.ts` `pushProgram` | `LadderNetwork.svelte` | `compileError` przez prop `error` w `LadderEditor` | WIRED |
| `ElementPropertiesDialog.svelte` | `instanceNumbers.ts`, `addressFormat.ts` | `instanceNumberError`, `mustParseWord` w `apply()` | WIRED |
| `App.svelte` | `plc.svelte.ts` | `plc.faultBanner` | WIRED |
| `engine.rs` `execute_scan` | `claim_block_states` | wywołanie przed pętlą instrukcji | WIRED |
| `ModbusConfigView.svelte` | `modbusDraft.svelte.ts` | `syncMap`, `syncPort` w osobnych `$effect` | WIRED |

### Data-Flow Trace (Level 4)

| Artifact | Data | Source | Status |
|----------|------|--------|--------|
| `MemoryView` sekcja Q | `plc.memory.coils` | zdarzenia `plc://memory` i `get_memory_snapshot` | FLOWING |
| Badge, RUN/STOP, pasek FAULT | `plc.status` | odpowiedzi komend, ticki, `fault`, odświeżanie | FLOWING |
| Błąd na sieci | `plc.compileError` | błąd z `update_program` | FLOWING |

### Behavioral Spot-Checks

Eksport `git archive` w scratchpadzie z osobnym `CARGO_TARGET_DIR`; kontrole po kolei. Trzy kontrole Rust na `c803222`, trzy frontendowe na `4a9afc5`.

| Behavior | Command | Result | Status |
|----------|---------|--------|--------|
| Testy frontendu | `npm run test` | 363 passed, 27 plików | PASS |
| Typy | `npm run check` | 430 plików, 0/0 | PASS |
| Build | `npm run build` | kod 0 | PASS |
| Format | `cargo fmt --all -- --check` | kod 0 | PASS |
| Lint | `cargo clippy --all-targets --all-features -- -D warnings` | kod 0 | PASS |
| Testy Rust | `cargo test --all-features` | 180 passed | PASS |

Testy tymczasowe (DOM z `happy-dom` dla pozycji 34-37 i szkicu Modbus, programy wbudowane w silniku, dwie próby stanu bloków) przeszły na `4a9afc5`. Nie są w repozytorium; obie próby stanu bloków mają teraz odpowiedniki w testach repozytorium.

### Probe Execution

Brak skryptów `probe-*.sh` i deklaracji w planach.

### Requirements Coverage

Identyfikatory z frontmatter czterech planów to dokładnie SAFE-01..SAFE-09, EXEC-01, EXEC-02, czyli zestaw przypisany fazie 2 w `REQUIREMENTS.md`. Brak osieroconych.

| Requirement | Plany | Status | Pozycje |
|-------------|-------|--------|---------|
| SAFE-01 | 01 | SATISFIED | 1, 12 |
| SAFE-02 | 01 | SATISFIED | 2, 13, 14, 15, 16 |
| SAFE-03 | 01, 04 | SATISFIED | 3, 31 |
| SAFE-04 | 04 | SATISFIED | 4 |
| SAFE-05 | 01 | SATISFIED | 5 |
| SAFE-06 | 01, 02, 04 | SATISFIED | 6, 30 |
| SAFE-07 | 01 | SATISFIED | 7 |
| SAFE-08 | 01, 02, 04 | SATISFIED | 8, 31, 37 |
| SAFE-09 | 02 | SATISFIED | 9, 34 |
| EXEC-01 | 03 | SATISFIED | 10, 36 |
| EXEC-02 | 02, 03 | SATISFIED | 11, 35, 38 |

### Prohibitions

Siedem zakazów poziomu judgment z planów człowiek potwierdził w UAT 5-11. `ARCHITECTURE.md` zmienił się po UAT 10; nowy tekst o trzymaniu stanu bloku dotyczy ładowania w RUN, a o STOP i nowym RUN nadal mówi, że stan nie zostaje, więc zakaz z 02-04 jest dotrzymany.

### Harvested human-check (02-04)

Trzy bloki `<human-check>` z planu 02-04 wykonał człowiek: UAT 1, 2 i 3. Nie są zgłaszane ponownie.

### Test Quality Audit

| Pliki testów | Wymagania | Pominięte | Cykliczne | Poziom asercji | Werdykt |
|--------------|-----------|-----------|-----------|----------------|---------|
| `engine.rs`, `modbus.rs`, `memory.rs` | SAFE-01/02/03/05/06/07/08 | 0 | nie | wartości i sekwencje zdarzeń | dobre |
| `compiler.rs` | EXEC-01/02 | 0 | nie | pełny tekst błędu | dobre |
| `plc.runState.test.ts`, `MemoryView.test.ts`, `instanceNumbers.test.ts`, `addressFormat.test.ts`, `plc.svelte.test.ts`, `modbusDraft.test.ts` | SAFE-03/06/08/09, EXEC-01/02 | 0 | nie | wartości i zachowanie | dobre |

Testy wyścigu w `engine.rs` trzymają okno stałym `sleep(50 ms)`; przy dużym obciążeniu mogłyby przejść bez sprawdzenia wyścigu.

### Anti-Patterns Found

W dodanych liniach brak znaczników TBD/FIXME/XXX/TODO/HACK/PLACEHOLDER i brak stubów. Żadna pozycja nie blokuje fazy.

| Miejsce | Uwaga | Severity |
|---------|-------|----------|
| Poprawki 34-37 | Podłączenie w komponentach Svelte (dialog, sieć, pasek) nadal nie ma testu w repozytorium | Warning |
| `plc.svelte.ts`, `compileError` | Czyści się dopiero po udanym załadowaniu; tekst "previous program still running" przetrwałby STOP | Info |
| Pasek FAULT | "Outputs Q cleared" zostaje po ręcznym wymuszeniu Q w FAULT | Info |
| `instanceNumberError` | Liczy też sieci wyłączone, a kompilator nie | Info |
| `plc.svelte.ts`, przed `get faultBanner` | Osierocony komentarz `/** Currently selected network index... */` należy do `selectedRungIndex` | Info |
| `engine.rs`, `scan_loop` | Log "scan fault — entering STOP", choć stan to FAULT | Info |

### Decision Coverage

13/13: All trackable CONTEXT.md decisions are honored by shipped artifacts.

### Poprawki do innych dokumentów fazy

Pięć poprawek z wcześniejszego przebiegu wprowadzono w `c803222` i sprawdzono: `--lib compile` wybiera `compile_demo` i `water_tank_program_compiles`; `--lib state` i `--lib earlier_run` wybierają testy stanu bloków; nazwa przycisku w `ARCHITECTURE.md` zgadza się z widokiem; notatka w UAT 4 i nazwa **Process image** w kryterium 3 oraz SAFE-03 są poprawne.

Zostają dwie drobne sprawy redakcyjne, bez wpływu na status:

| Dokument | Uwaga |
|----------|-------|
| `02-VALIDATION.md`, "Validation Audit" | Po zdaniu o trzech lukach z przeglądów "Dwie ostatnie wskazał weryfikator" czyta się jak dwie ostatnie z tych trzech, a chodzi o czwartą i piątą. Dla tych dwóch próba kontrolna to mutacja, nie "kod bez poprawki" |
| `ROADMAP.md`, opis planu 02-01 | Nadal "w widoku Memory" (historyczny opis planu) |

`02-SECURITY.md` i `02-REVIEW.md`: w sprawdzonych punktach (puste diffy zabezpieczeń, nazwane testy, `#![deny]`, bramki dev MCP, przekompilowanie bytecode) nie znaleziono zawyżeń.

### Nie sprawdzono

- Niczego w działającej aplikacji desktopowej (zakaz uruchamiania): UAT 12, obserwacje z UAT 1-4 na końcowym kodzie, zapis Modbus po TCP, układ 1024x700, pytanie przy zamykaniu i ⌘Q, eksport pliku w WKWebView, narzędzia dev MCP.
- Testy "na żywo" opisane w `02-SECURITY.md`, `agent_check` w UAT i teście dymnym 02-04.
- Windows, Linux, CI, `cargo audit`, `cargo llvm-cov`, `npm audit`.
- Próby mutacyjne objęły `claim_block_states`, `leave_run` i szkic mapy Modbus, nie resztę kodu. Powtórek testów silnika w pętli tym razem nie robiono.

### Human Verification Required

#### 1. Czytelność paska FAULT (UAT 12)

**Test:** W działającym oknie 1024x700 uruchom program z dzieleniem przez zero; przełącz na Process image i Modbus TCP; potem uruchom program bez błędu.
**Expected:** Pełny tekst `FAULT 3: divide by zero...` widoczny i czytelny nad każdym widokiem, bez zasłaniania treści; po udanym RUN pasek znika.
**Why human:** czytelność ocenia użytkownik.

### Gaps Summary

Brak luk. Czeka jedna pozycja ludzka (UAT 12).

---

_Zweryfikowano: 2026-12-25T03:49:49Z_
_Weryfikator: Claude (gsd-verifier)_
