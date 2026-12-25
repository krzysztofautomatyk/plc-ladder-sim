---
phase: 02-zerowanie-q-przy-fault-i-stop
verified: 2026-12-25T00:31:48Z
status: human_needed
score: 37/37 must-haves verified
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
  - "src/app/App.svelte"
  - "src/app/app.css"
  - "src/features/ladder/components/ElementPropertiesDialog.svelte"
  - "src/features/ladder/components/LadderEditor.svelte"
  - "src/features/ladder/components/LadderNetwork.svelte"
  - "src/features/ladder/lib/addressFormat.test.ts"
  - "src/features/ladder/lib/addressFormat.ts"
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
covered_digest: "v4:sha256:d49115b09d83ba7e1db71185777edfd3efec50e5421ee4a8837929371d047c28"
behavior_unverified: 0
overrides_applied: 0
human_verification:
  - test: "W działającym oknie (także przy 1024x700) uruchom program z dzieleniem przez zero i obejrzyj czerwony pasek nad widokiem; przełącz na Process image i Modbus TCP."
    expected: "Pełny tekst FAULT 3 jest widoczny i czytelny nad każdym widokiem, nie zasłania treści; po udanym RUN pasek znika."
    why_human: "Poprawka 5145693 powstała po zgłoszeniu o nieczytelnym komunikacie, a 02-UAT.md nie zapisuje, że użytkownik ją potem obejrzał. Treść i obecność paska sprawdzone w DOM; czytelności nie da się ocenić programowo."
---

# Phase 2: Zerowanie Q przy FAULT i STOP — raport weryfikacji

**Cel fazy:** Gdy silnik przestaje pracować, wyjścia Q są w znanym stanie: wszystkie wyzerowane, dopóki użytkownik świadomie ich nie wymusi. Aplikacja pokazuje ten stan zgodnie z prawdą i nie wykonuje po cichu czegoś innego niż załadowany program.
**Zweryfikowano:** 2026-12-25T00:31:48Z (HEAD `3a0cfb1`, baza `a9dc2fe`)
**Status:** human_needed
**Weryfikacja ponowna:** tak, po poprawkach z testów ludzkich (`be8ea36`, `bff0bd0`, `3125635`, `5145693`, `e7ca092`). Poprzedni raport nie miał sekcji `gaps:`, więc przebieg jest pełny.

Luk w kodzie nie znaleziono. Cel fazy jest osiągnięty. Zostaje jedna pozycja wizualna: obejrzenie paska FAULT dodanego po teście 4.

## Goal Achievement

### Observable Truths

Pozycje 1-11 to kryteria sukcesu z ROADMAP, 12-33 to dodatkowe prawdy z planów, 34-37 to poprawki po testach ludzkich. Proceduralna prawda z 02-04 ("SAFE-06/08 uznane tylko przy PASS kroków") nie jest liczona. "UAT n" oznacza test n z `02-UAT.md`.

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | FAULT: wszystkie Q = 0 w aplikacji i przez Modbus | VERIFIED | `leave_run` woła `clear_coils()`; `fault_clears_every_output_and_keeps_other_areas`, `outputs_read_zero_after_stop_and_fault` |
| 2 | STOP: wszystkie Q = 0, także w środku skanu | VERIFIED | `scan_gate`; `stop_during_scan_clears_outputs` |
| 3 | Wymuszenie Q przy STOP/FAULT z widoku Process image i przez Modbus; trwałość; odmowy Modbus | VERIFIED | `MemoryView.test.ts`, `output_forced_after_stop_survives_second_stop_and_run`, `client_forces_output_after_stop_with_writable_map`, `client_cannot_force_output_after_stop_without_permission`; klik w oknie: UAT 1 |
| 4 | Dokumentacja opisuje Q przy FAULT/STOP, retencję i wymuszanie | VERIFIED | Sekcje w trzech dokumentach; nazwa widoku zgodna z drzewem projektu (`e7ca092`); UAT 10 |
| 5 | RUN zaraz po STOP uruchamia symulację | VERIFIED | `start_right_after_stop_returns_to_run` |
| 6 | Po STOP status nie zgłasza running, RUN aktywny, jeden STOP | VERIFIED | `is_running_is_false_right_after_stop`, testy store; UAT 1 |
| 7 | Nieudana budowa runtime to widoczny FAULT | VERIFIED | `runtime_build_failure_faults_and_clears_outputs` |
| 8 | Aplikacja pokazuje rzeczywisty stan po FAULT i przy STOP, także po zapisie Modbus | VERIFIED | Testy odświeżania w `plc.runState.test.ts`; UAT 4 |
| 9 | Nieudana kompilacja przed RUN: brak startu, błąd widoczny | VERIFIED | `if (!pushed.ok) return;`, test `does not start and keeps the compile error...` |
| 10 | Adres z bitem jako operand MOVE/MATH/CMP to błąd kompilacji ze wskazaniem elementu | VERIFIED | testy `word_operand_*` |
| 11 | Powtórzony numer T/C to błąd; paleta daje wolny numer; Demo i Water Tank się kompilują | VERIFIED | `duplicate_*_instance_is_rejected`, `instanceNumbers.test.ts` |
| 12 | Zerowany cały obszar cewek; I, M, R, MR i obraz T/C zostają (D-08) | VERIFIED | `clear_coils`, test jak w 1 |
| 13 | Spóźniony wątek nie kasuje Q wymuszonego po STOP (D-09) | VERIFIED | `late_scan_thread_keeps_output_forced_after_stop` |
| 14 | Pierwsze przejście z RUN wygrywa | VERIFIED | `stop_after_fault_keeps_fault_and_forced_output`, `stop_before_runtime_build_failure_keeps_stop` |
| 15 | Cewki zerowane przed publikacją STOP/FAULT | VERIFIED | `*_clears_outputs_before_publishing_the_state` |
| 16 | STOP zeruje Q także bez programu i bez sieci | VERIFIED | `stop_without_program_clears_outputs` |
| 17 | Mapa Water Tank, domyślne zabezpieczenia, CSP, uprawnienia, zależności, Watch bez zmian | VERIFIED | `git diff a9dc2fe..HEAD` dla tych plików pusty |
| 18 | Stany tabeli Outputs Q | VERIFIED | `MemoryView.test.ts` i kod widoku |
| 19 | Spóźnione zdarzenie `run` nie przywraca running ani starych Q | VERIFIED | testy `ignores a late run tick...` |
| 20 | Nowy RUN widoczny także spoza store, po Reset I/O i przy starym ticku STOP | VERIFIED | testy w `plc.runState.test.ts` |
| 21 | STOP z odpowiedzią FAULT zostawia komunikat FAULT | VERIFIED | `keeps the fault message when STOP finds the engine in FAULT` |
| 22 | Odświeżanie co 500 ms, jedno żądanie naraz, nie w RUN | VERIFIED | `keeps one memory read in flight`, `does not read in RUN...` |
| 23 | Przestarzała odpowiedź odświeżenia odrzucana | VERIFIED | `does not undo a force...`, `drops a memory reply...` |
| 24 | Odświeżanie nie pisze komunikatów i nie zeruje przełączeń w przeglądarce | VERIFIED | `keeps reading after a failed memory read`, `api.test.ts` |
| 25 | Odrzucony import: `Import failed:` i poprzedni program | VERIFIED | `plc.loadFallback.test.ts` |
| 26 | Błąd kompilacji przy edycji w RUN mówi, że działa poprzedni program | VERIFIED | `says that the previous program keeps running...` |
| 27 | Stany RUN/STOP/badge/paska | VERIFIED | `App.svelte`, `.msg-bar` w `app.css` |
| 28 | Kompilator nie panikuje; fuzz z niezmienionym pokryciem | VERIFIED | `fuzz_scan_never_panics`, `fuzz_random_programs_never_panic_and_roundtrip` |
| 29 | Sześć kontroli z AGENTS.md przechodzi | VERIFIED | Uruchomione na `3a0cfb1`, patrz niżej |
| 30 | Prawdziwe okno: po jednym STOP badge STOP i aktywny RUN; RUN zaraz po STOP działa | VERIFIED | UAT 1 (człowiek) i test z pozycji 5 |
| 31 | Prawdziwe okno: FAULT w pierwszym skanie; zapis Modbus przy STOP widoczny w 1 s | VERIFIED | UAT 4: FAULT i Q5 = 0 w oknie. Zapis Modbus w oknie sprawdzony **zastępczo na R100**, nie na Q5. Dla Q: test Rust (Modbus do pamięci), test store (odświeżenie przenosi cewki), `MemoryView.test.ts` (store do widoku) |
| 32 | 1024x700: rodzaj błędu i numer w pasku, pełny tekst w tooltipie (backstop) | VERIFIED | UAT 2: użytkownik przytoczył pełny komunikat z uruchomionej aplikacji, z rodzajem i numerem. Uznał jednak sam pasek za słabo widoczny, stąd `be8ea36` i `bff0bd0`; `title={plc.message}` w `App.svelte` |
| 33 | Wpis w R/MR nie jest kasowany przez odświeżanie (backstop) | VERIFIED | UAT 3 (prawdziwa klawiatura) |
| 34 | Błąd odrzuconego programu widoczny na wskazanych sieciach (`be8ea36`) | VERIFIED | testy `compile error on the networks`; render `LadderEditor` w DOM; potwierdzone przez użytkownika (UAT 2) |
| 35 | Okno właściwości odrzuca zajęty numer timera lub licznika (`bff0bd0`) | VERIFIED | `instanceNumberError`; klik `Zastosuj` w DOM dla TON, TOF, RTO, CTU, CTD: `onApply` nie jest wołane, z wolnym numerem jest; potwierdzone przez użytkownika |
| 36 | Okno właściwości odrzuca adres bitowy jako operand MATH/MOVE/CMP (`3125635`) | VERIFIED | `wordOperandError`; klik `Zastosuj` w DOM dla każdego z siedmiu pól |
| 37 | W FAULT pełny tekst stoi w pasku nad każdym widokiem i znika poza FAULT (`5145693`) | VERIFIED | test `fault banner`; render `App` w DOM dla dziewięciu widoków. Czytelność: patrz Human Verification |

**Score:** 37/37 (0 behavior-unverified)

Testy w DOM (pozycje 34-37) weryfikator napisał tymczasowo na kopii repozytorium w scratchpadzie z `happy-dom` (11/11 przeszło). Nie są w repozytorium.

### Required Artifacts

`verify.artifacts` dla czterech planów: 5/5, 4/4, 2/2, 4/4. Pliki z poprawek (`addressFormat.ts`, `instanceNumbers.ts`, `ElementPropertiesDialog.svelte`, `LadderEditor.svelte`, `LadderNetwork.svelte`, `App.svelte`) istnieją, mają treść i są podłączone.

### Key Link Verification

`verify.key-links`: 4/4, 3/3, 2/2, 2/2, wszystkie WIRED. Nowe połączenia:

| From | To | Via | Status |
|------|----|-----|--------|
| `plc.svelte.ts` `pushProgram` | `LadderNetwork.svelte` | `compileError` przez prop `error` w `LadderEditor` | WIRED |
| `ElementPropertiesDialog.svelte` | `instanceNumbers.ts`, `addressFormat.ts` | `instanceNumberError`, `mustParseWord` w `apply()` | WIRED |
| `App.svelte` | `plc.svelte.ts` | `plc.faultBanner` | WIRED |

### Data-Flow Trace (Level 4)

| Artifact | Data | Source | Status |
|----------|------|--------|--------|
| `MemoryView` sekcja Q | `plc.memory.coils` | zdarzenia `plc://memory` i `get_memory_snapshot` | FLOWING |
| Badge, RUN/STOP, pasek FAULT | `plc.status` | odpowiedzi komend, ticki, `fault`, odświeżanie | FLOWING |
| Błąd na sieci | `plc.compileError` | błąd z `update_program` | FLOWING |

### Behavioral Spot-Checks

Uruchomione na kopii `HEAD` w scratchpadzie z osobnym `CARGO_TARGET_DIR`, żeby nie dotykać działającej aplikacji.

| Behavior | Command | Result | Status |
|----------|---------|--------|--------|
| Build | `npm run build` | kod 0 | PASS |
| Testy frontendu | `npm run test` | 244 passed, 20 plików | PASS |
| Typy | `npm run check` | 417 plików, 0/0 | PASS |
| Format | `cargo fmt --all --check` | kod 0 | PASS |
| Lint | `cargo clippy --all-targets --all-features -- -D warnings` | kod 0 | PASS |
| Testy Rust | `cargo test --all-features` | 161 passed | PASS |
| Stabilność silnika | `cargo test --all-features --lib plc::engine` x20 | 0 porażek (59 testów) | PASS |

Próby mutacyjne z poprzedniego raportu dotyczyły kodu Rust, który od `04fab5f` się nie zmienił; nie powtarzano ich.

### Probe Execution

Brak skryptów `probe-*.sh` i deklaracji w planach.

### Requirements Coverage

Identyfikatory z frontmatter czterech planów to dokładnie SAFE-01..SAFE-09, EXEC-01, EXEC-02, czyli zestaw przypisany fazie 2 w `REQUIREMENTS.md`. Brak osieroconych.

| Requirement | Plany | Status | Pozycje |
|-------------|-------|--------|---------|
| SAFE-01 | 01 | SATISFIED | 1, 12 |
| SAFE-02 | 01 | SATISFIED | 2, 13, 14, 15, 16 |
| SAFE-03 | 01, 04 | SATISFIED (zapis Q5 przez TCP w oknie nie był sprawdzony przez człowieka) | 3, 31 |
| SAFE-04 | 04 | SATISFIED | 4 |
| SAFE-05 | 01 | SATISFIED | 5 |
| SAFE-06 | 01, 02, 04 | SATISFIED | 6, 30 |
| SAFE-07 | 01 | SATISFIED | 7 |
| SAFE-08 | 01, 02, 04 | SATISFIED | 8, 31, 37 |
| SAFE-09 | 02 | SATISFIED | 9, 34 |
| EXEC-01 | 03 | SATISFIED | 10, 36 |
| EXEC-02 | 02, 03 | SATISFIED | 11, 35 |

`REQUIREMENTS.md` i ROADMAP mówią o "widoku Memory"; w aplikacji ten widok nazywa się **Process image** (`MemoryView.svelte`).

### Prohibitions

Siedem zakazów poziomu judgment z planów (02-01: 2, 02-02: 2, 02-03: 1, 02-04: 2) człowiek potwierdził w UAT 5-11. Flaga `unverified-prohibition` zdjęta.

### Harvested human-check (02-04)

Trzy bloki `<human-check>` z planu 02-04 wykonał człowiek: UAT 1, 2 i 3. W bloku drugim kroki zmieniły się w trakcie (patrz pozycja 32). Nie są zgłaszane ponownie.

### Test Quality Audit

| Pliki testów | Wymagania | Pominięte | Cykliczne | Poziom asercji | Werdykt |
|--------------|-----------|-----------|-----------|----------------|---------|
| `engine.rs`, `modbus.rs`, `memory.rs` | SAFE-01/02/03/05/06/07/08 | 0 | nie | wartości i sekwencje zdarzeń | dobre |
| `compiler.rs` | EXEC-01/02 | 0 | nie | pełny tekst błędu | dobre |
| `plc.runState.test.ts`, `MemoryView.test.ts`, `instanceNumbers.test.ts`, `addressFormat.test.ts`, `plc.svelte.test.ts` | SAFE-03/06/08/09, EXEC-01/02 | 0 | nie | wartości i zachowanie | dobre |

Uwaga: testy wyścigu w `engine.rs` trzymają okno stałym `sleep(50 ms)`; przy dużym obciążeniu mogłyby przejść bez sprawdzenia wyścigu.

### Anti-Patterns Found

W dodanych liniach brak znaczników TBD/FIXME/XXX/TODO/HACK/PLACEHOLDER i brak stubów. Żadna pozycja nie blokuje fazy.

| Miejsce | Uwaga | Severity |
|---------|-------|----------|
| `ModbusConfigView.svelte`, `$effect` (kod sprzed fazy) | Jeden efekt przepisuje `entries`, `writeMode`, `identity` i `port` przy każdej zmianie `plc.modbus` lub `plc.modbusMap`. Niezapisana edycja mapy znika po cichu po kliknięciu **Allow SCADA writes** albo **Enable Modbus**. Odtworzone w DOM: odznaczone `WProt` na `DO_BITS` wraca po włączeniu zapisu. To bardzo prawdopodobna przyczyna "niewyjaśnionej" odmowy zapisu Q5 z UAT 4. Kolejność z `MODBUS.md` (**Save map** przed włączeniem zapisu) działa. | Warning, poza zakresem fazy |
| Poprawki 34-37 | Podłączenie w komponentach Svelte (dialog, sieć, pasek) nie ma testu w repozytorium; testy obejmują tylko funkcje i store | Warning |
| `plc.svelte.ts`, `compileError` | Czyści się dopiero po udanym załadowaniu; tekst "previous program still running" przetrwałby STOP. Po `bff0bd0` i `3125635` trudno taki stan wywołać | Info |
| Pasek FAULT | "Outputs Q cleared" zostaje także po ręcznym wymuszeniu Q w FAULT; opisuje chwilę przejścia, a tabela pokazuje bieżące wartości | Info |
| `instanceNumberError` | Liczy też sieci wyłączone, a kompilator nie: przy numerze wspólnym z blokiem wyłączonym dialog odmówi nawet zmiany presetu, dopóki numer nie zostanie zmieniony | Info |
| `plc.svelte.ts`, przed `get faultBanner` | Osierocony komentarz `/** Currently selected network index... */` należy do `selectedRungIndex` | Info |
| `engine.rs`, `scan_loop` | Log "scan fault — entering STOP", choć stan to FAULT | Info |
| `plc.svelte.ts`, `init()` | Listenery rejestrowane po kilku `await` (układ sprzed fazy); przyjęte w UAT 7 | Info |

### Decision Coverage

13/13: All trackable CONTEXT.md decisions are honored by shipped artifacts.

### Human Verification Required

#### 1. Czytelność paska FAULT

**Test:** W działającym oknie (także przy 1024x700) uruchom program z dzieleniem przez zero; przełącz na Process image i Modbus TCP.
**Expected:** Pełny tekst `FAULT 3: divide by zero...` widoczny i czytelny nad każdym widokiem, bez zasłaniania treści; po udanym RUN pasek znika.
**Why human:** `02-UAT.md` nie zapisuje, że użytkownik obejrzał poprawkę `5145693`; czytelności nie da się ocenić programowo.

Jeżeli użytkownik już ten pasek widział i go przyjął, wystarczy to zapisać; innych otwartych pozycji nie ma.

### Gaps Summary

Brak luk. Jedna pozycja wizualna czeka na człowieka. Do decyzji poza tą fazą: cicha utrata niezapisanych zmian w widoku Modbus.

---

_Zweryfikowano: 2026-12-25T00:31:48Z_
_Weryfikator: Claude (gsd-verifier)_
