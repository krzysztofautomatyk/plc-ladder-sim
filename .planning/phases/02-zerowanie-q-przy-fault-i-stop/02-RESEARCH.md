# Phase 2: Zerowanie Q przy FAULT i STOP - Research

**Researched:** 2026-12-24
**Domain:** cykl życia silnika skanu w Rust (Tauri 2), kompilator LAD, store Svelte 5
**Confidence:** HIGH dla stanu kodu; MEDIUM dla kolejności dostarczania zdarzeń i odpowiedzi IPC

<user_constraints>
## User Constraints (from CONTEXT.md)

### Locked Decisions

#### Wymuszanie Q przez Modbus (SAFE-03)
- **D-01:** Mapa Water Tank się nie zmienia: cewki 0–15 (Q0–Q15) i HR101 zostają tylko do odczytu, zapisywalne są nadal wyłącznie rejestry HR R/W.
- **D-02:** Klient Modbus może wymusić Q tylko wtedy, gdy zapis jest włączony **i** aktywna mapa pozwala pisać dane Q (domyślna mapa albo mapa zmieniona przez użytkownika w widoku Modbus). Przy wyłączonym zapisie lub mapie z Q tylko do odczytu klient dostaje odmowę i Q się nie zmienia. Dokumentacja mówi to wprost, także to, że przy mapie Water Tank wymuszenie Q przez Modbus nie jest możliwe.
- **D-03:** Domyślne zabezpieczenia (localhost, zapis wyłączony) bez zmian. Faza nie dodaje reguły "zapis zależny od stanu silnika".

#### Wymuszanie Q z aplikacji (SAFE-03)
- **D-04:** Bit Q w widoku Memory jest klikalny przy STOP i FAULT (tak jak M: "click = force", przez istniejącą komendę `set_coil`). W RUN pozostaje tylko do odczytu.
- **D-05:** Widok Watch zostaje bez zmian (Q tylko do odczytu).

#### RUN po wymuszeniu
- **D-06:** RUN nie zeruje Q przed pierwszym skanem. Wymuszona wartość Q, którego program nie steruje, trwa w RUN do kolejnej zmiany, STOP albo FAULT.
- **D-07:** Okno pokazuje rzeczywisty stan Q także przy STOP i FAULT, niezależnie od tego, kto pisał (klik w oknie, klient Modbus, zerowanie).

#### Kiedy zerować
- **D-08:** Zerowane są wszystkie wyjścia Q (cały obszar cewek, także załączone przez `coil_set`). I, M, R, MR i obraz timerów oraz liczników zachowują wartości.
- **D-09:** Zerowanie następuje przy przejściu z pracy w STOP albo w FAULT. Kliknięcie STOP, gdy silnik już stoi, nie kasuje ręcznego wymuszenia. (Odczytane z brzmienia SAFE-01/02 "przejście w ...", nie pytane osobno.)

#### Numery timerów i liczników (CR-04)
- **D-10:** Kompilator odrzuca powtórzony numer timera (wspólna pula TON/TOF/RTO) i powtórzony numer licznika (wspólna pula CTU/CTD), z komunikatem wskazującym element. Para CTU+CTD na jednym liczniku też jest odrzucana.
- **D-11:** Paleta nadaje nowemu timerowi i licznikowi pierwszy wolny numer. Programy zapisane z powtórką trzeba przenumerować ręcznie.

#### Adres z bitem jako słowo (CR-03)
- **D-12:** Adres z bitem (np. `R1.3`) jako operand słowny MOVE, MATH lub CMP jest błędem kompilacji ze wskazaniem elementu. Okno edycji elementu nie dostaje osobnej blokady.

#### Błąd `start()`
- **D-13:** Po nieudanej kompilacji RUN nie uruchamia symulacji (ani poprzedniego programu), a komunikat błędu kompilacji zostaje widoczny. (Wynika z wartości rdzeniowej projektu, nie pytane.)

### Claude's Discretion
- Sposób, w jaki zerowanie przy STOP nie może zostać nadpisane przez trwający skan, a spóźnione zerowanie nie kasuje ręcznego wymuszenia.
- Mechanizm odświeżania okna przy zatrzymanym silniku (D-07).
- Konkretna poprawka SAFE-05/06 (czekanie na wątek z ustawionym `stop_flag`) i SAFE-07; propozycje są w `01-REVIEW.md` (CR-01, WR-02).
- Czy nieudane utworzenie wątku skanu (RUN ustawiony i od razu cofnięty) zeruje Q. Silnik wtedy nie pracował.
- WR-03 (`stop()` może nadpisać FAULT) nie jest w zakresie jako osobny punkt; jeśli atomowe przejście potrzebne dla SAFE-01/02 go zamyka, odnotować to w planie.

### Deferred Ideas (OUT OF SCOPE)
- Para CTU+CTD na wspólnym liczniku (liczenie góra/dół) — nowa funkcja, odrzucona w tej fazie (D-10).
- Pozostałe ostrzeżenia z `01-REVIEW.md` (WR-01, WR-04..WR-12) — poza zakresem fazy 2.
</user_constraints>

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|------------------|
| SAFE-01 | Przejście w FAULT zeruje wszystkie Q | Wzorzec 1: `leave_run` pod `scan_gate` |
| SAFE-02 | Przejście w STOP zeruje Q, bez nadpisania przez trwający skan | Wzorzec 1 i test wyścigu (Code Examples) |
| SAFE-03 | Wymuszenie Q z widoku Memory i przez Modbus | `toggleCoil`, sekcja "Jak użytkownik dochodzi do mapy z zapisem Q" |
| SAFE-04 | Dokumentacja Q przy FAULT i STOP | Sekcja "Dokumentacja" (uwaga na retencję T/C) |
| SAFE-05 | RUN tuż po STOP działa | Wzorzec 2 |
| SAFE-06 | Po STOP status nie zgłasza `running` | Wzorzec 2 i końcowe zdarzenia z wątku skanu |
| SAFE-07 | Błąd budowy runtime jest zgłaszany | Wzorzec 3 |
| SAFE-08 | Okno pokazuje rzeczywisty obraz Q i stan silnika | Wzorce 3 i 4 |
| SAFE-09 | Nieudana kompilacja nie uruchamia RUN | Wzorzec 6 |
| EXEC-01 | Bit w operandzie słownym to błąd kompilacji | Wzorzec 5, poprawka generatorów fuzz |
| EXEC-02 | Unikalne numery T/C, wolny numer z palety | Wzorzec 5, `instanceNumbers.ts` |
</phase_requirements>

## Summary

Faza nie potrzebuje żadnej nowej zależności. Całość to zmiany w `engine.rs`, `memory.rs`, `compiler.rs`, `plc.svelte.ts`, `MemoryView.svelte`, jednej nowej czystej funkcji TS i dokumentacji. Stan wyjściowy jest zielony: 131 testów Rust i 179 testów Vitest (17 plików) przechodzi [VERIFIED: `cargo test --all-features` i `npm run test` na `2d642bf`, po quick 261224-mfq; przy researchu testów Vitest było 172].

Sedno fazy to jedno przejście "wyjście z RUN", wykonywane dokładnie raz i pod jedną blokadą, którą wątek skanu trzyma przez cały skan. Kto pierwszy dostanie blokadę (`stop()` albo wątek skanu), zeruje cewki i publikuje STOP lub FAULT; drugi widzi, że stan to już nie RUN, i nic nie robi. To jednocześnie daje brak nadpisania przez skan (SAFE-02), brak spóźnionego kasowania wymuszeń (D-06, D-09) i zamyka WR-03.

Dla D-07 sama strona backendu nie wystarczy: zapisy Modbus przy zatrzymanym silniku nie generują żadnego zdarzenia. Najprostsze rozwiązanie to odpytywanie `get_memory_snapshot` przez store tylko wtedy, gdy silnik nie jest w RUN. Po STOP i FAULT wątek skanu powinien dodatkowo sam wysłać końcowe `scan_tick` i `memory`, bo inaczej spóźniony tick z `run_state: run` może przywrócić w oknie stan "działa".

**Primary recommendation:** dodaj w `PlcEngine` blokadę `scan_gate` i jedną funkcję `leave_run` (najpierw zerowanie cewek, potem zmiana stanu); wszystkie zdarzenia wysyłaj poza blokadą i z wątku skanu.

## Project Constraints (from CLAUDE.md)

Źródła: `.claude/CLAUDE.md`, `AGENTS.md`, `.github/instructions/rust.instructions.md`, `.github/instructions/frontend.instructions.md` [VERIFIED: pliki przeczytane w tej sesji].

- Ścieżka skanu nigdy nie panikuje; błędy wracają jako `ScanError` (release ma `panic = "abort"`). `engine.rs` i `memory.rs` mają `#![deny(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]`.
- `#![forbid(unsafe_code)]`.
- Nie osłabiać domyślnych ustawień: localhost, zapis Modbus wyłączony, CSP, minimalne uprawnienia Tauri.
- Każda zmiana semantyki wykonania ma test w Rust.
- Definicja ukończenia: `npm run build`, `npm run test`, `npm run check` (0/0), `cargo fmt --all -- --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test --all-features`.
- Bez zmiany stosu (Tauri 2, Rust, Svelte 5); w tej fazie bez dodawania i aktualizacji zależności.
- Svelte: tylko runes; `definition.ts` to czyste fabryki, `glyph.svelte` bez logiki; `ElementType` nie obejmuje `"parallel"`.
- `PlcMemory::snapshot()` bierze wszystkie blokady razem i tak ma zostać.
- Zmiany chirurgiczne, bez reformatowania niezwiązanych plików.
- Na gałęzi `main` nie commitować (zadanie badawcze); edycje kodu przez komendy GSD.

## Architectural Responsibility Map

| Capability | Primary Tier | Secondary Tier | Rationale |
|------------|-------------|----------------|-----------|
| Zerowanie Q przy STOP/FAULT | Silnik skanu (Rust) | Obraz procesu (`PlcMemory`) | Tylko silnik zna koniec skanu; Modbus i UI czytają ten sam obraz |
| Odporność na wyścig STOP/skan | Silnik skanu | — | Blokada musi obejmować skan i przejście stanu |
| Status `running`, RUN po STOP | Silnik skanu | Komendy Tauri | `is_running()` zasila `current_status` i `start_simulation` |
| Obraz przy zatrzymanym silniku | Store (frontend) | Komenda `get_memory_snapshot` | Zapisy Modbus nie mają zdarzenia |
| Wymuszenie Q z okna | Widok Memory + store | Komenda `set_coil` (bez zmian) | D-04 to reguła interfejsu |
| Odmowa zapisu Q przez Modbus | `plc/modbus.rs` + mapa | — | Istnieje, bez zmian w kodzie |
| Walidacja T/C i operandów | Kompilator | Store (wolny numer) | Import JSON i bytecode omijają paletę |

## Standard Stack

Bez nowych bibliotek. Używane są już obecne: `parking_lot` 0.12.5 (nowy `Mutex<()>`), `tokio` 1.53.0, `tauri` 2.11.5 [VERIFIED: `src-tauri/Cargo.lock`], `vitest` 4.1.12 [VERIFIED: wyjście `vitest run`], `svelte` (w tym `svelte/server` do renderowania w testach).

| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| `Mutex` wokół skanu | Kanał komend do wątku skanu (stop jako wiadomość) | Czystsze, ale wymaga przebudowy pętli i nie działa dla FAULT bez dodatkowej synchronizacji |
| Odpytywanie z frontendu | `plc://memory` emitowane przez Modbus po każdym zapisie | Wymaga wstrzyknięcia odbiornika zdarzeń do `ModbusController`, obsługi limitu częstotliwości i nie pokrywa innych źródeł |

## Package Legitimacy Audit

Nie dotyczy: faza nie instaluje żadnych pakietów.

## Stan obecny (ustalenia z kodu)

| Fakt | Dowód |
|------|-------|
| Stany silnika | `Stop`, `Run`, `Fault` [VERIFIED: `src-tauri/src/plc/memory.rs:44-49`: `pub enum PlcRunState { #[default] Stop, Run, Fault, }`] |
| `stop()` tylko ustawia flagę i stan | [VERIFIED: `engine.rs:254-259`: `self.stop_flag.store(true, ...); if self.memory.run_state() == PlcRunState::Run { self.memory.set_run_state(PlcRunState::Stop); }`] |
| Pętla sprawdza flagę przed skanem, bez żadnej blokady obejmującej skan | [VERIFIED: `engine.rs:267-279`] |
| Czekanie tylko po FAULT | [VERIFIED: `engine.rs:63` i `158-160`: `const FAULT_EXIT_LIMIT: Duration = Duration::from_millis(500);`, warunek `self.memory.run_state() == PlcRunState::Fault`] |
| Ścieżka błędu nie wysyła `memory` | [VERIFIED: `engine.rs:288-304`: `events.scan_tick(&tick); events.fault(&tick);`] |
| Błąd budowy runtime: FAULT bez zdarzeń | [VERIFIED: `engine.rs:220-225`: `engine.memory.raise_fault(100, format!("runtime: {e}"));` i `return`] |
| Po wyjściu z pętli po STOP nie ma zdarzenia | [VERIFIED: `engine.rs:228-230`] |
| `execute_scan` zaczyna od `let program = self.program.read();` | [VERIFIED: `engine.rs:328`] (szew dla testu wyścigu) |
| Stany timerów i liczników są lokalne w `scan_loop` | [VERIFIED: `engine.rs:262-265`] |
| `set_coil` nie sprawdza stanu silnika | [VERIFIED: `commands.rs:226-232`] |
| Kody błędów | [VERIFIED: `engine.rs:967-973`: `ScanError::Memory(_) => 1, ScanError::ArithmeticOverflow => 2, ScanError::DivideByZero => 3`]; 100 dla runtime [VERIFIED: `engine.rs:222`] |
| Numery z palety | TON 0, TOF 1, RTO 2, CTU 10, CTD 12 [VERIFIED: `elements/*/definition.ts:15`: `timer_index: 0`, `timer_index: 1`, `timer_index: 2`, `counter_index: 10`, `counter_index: 12`] |
| Pule numerów | [VERIFIED: `memory.rs:38-39`: `TIMER_INSTANCE_COUNT: usize = 256; COUNTER_INSTANCE_COUNT: usize = 256;`] |
| Programy w repozytorium mają unikalne numery i brak bitów w operandach słownych | Water Tank TS: T 15, 14; C 0, 1 (sonda Vitest). Water Tank JSON: to samo (skrypt). Demo TS i `demo_program()`: T 0, C 10 [VERIFIED: `demoProgram.ts:34,50`, `compiler.rs:738,756`] |

## Architecture Patterns

### System Architecture Diagram

```
 RUN/STOP (przyciski)            klik Q (STOP/FAULT)        klient Modbus FC05/15/06/16
        |                               |                              |
   komendy Tauri (main thread)     set_coil                    bramka zapisu + mapa
        |                               |                              |
   PlcEngine::start / stop              |                              |
        |   stop_flag = true            v                              v
        |---> [scan_gate] ----> leave_run ----> PlcMemory (cewki Q, run_state, IR0/IR5)
        |          ^               ^                    ^
        |          |               | błąd skanu         |
   wątek skanu: [scan_gate: sprawdź flagę i stan, wykonaj skan]
                   |
          (po zwolnieniu blokady) scan_tick -> memory -> fault
                   |
             store (listen*) ----> widoki
                   ^
                   |  co 500 ms, tylko gdy stan != run
             get_memory_snapshot
```

### Pattern 1: jedno przejście "wyjście z RUN" pod `scan_gate` (SAFE-01, SAFE-02, D-09)

Reguły, z których każda jest konieczna:

1. `stop_flag` ustawiany **przed** pobraniem blokady (pętla przy przekroczeniu cyklu nie zagłodzi `stop()`).
2. `stop_flag` sprawdzany przez wątek skanu **wewnątrz** blokady, razem z wykonaniem skanu.
3. Przejście tylko wtedy, gdy stan to `Run`. STOP przy stojącym silniku i STOP po FAULT nic nie zmieniają.
4. Najpierw `clear_coils()`, potem `set_run_state` / `raise_fault`. Klient Modbus nie może zobaczyć IR0 = STOP przy starych Q, wymusić wyjścia i stracić go przez spóźnione zerowanie.
5. Wątek skanu, który zauważy flagę zanim `stop()` dostanie blokadę, sam wykonuje przejście. Bez tego `finish_scan_thread` ustawiłby STOP bez zerowania, a `stop()` uznałby, że nie ma co robić.
6. Żadne `events.*` nie jest wywoływane pod blokadą (`stop()` działa na głównym wątku; atrapa `HoldOnFault` blokuje w `fault`).

`finish_scan_thread` niech używa tego samego `leave_run` pod blokadą (zwolnionej przed `release()`); istniejący test `exiting_thread_does_not_overwrite_run_of_the_next_start` nadal przejdzie. Kolejność blokad: `scan_gate` -> `program` -> blokady obszarów pamięci; `load_program` i Modbus nie biorą `scan_gate`, więc nie ma cyklu.

**Nieudane utworzenie wątku (Claude's Discretion):** nie zerować. Silnik nie pracował, a zerowanie skasowałoby świadome wymuszenie. Obecna ścieżka (`set_run_state(Stop)`) zostaje. Błąd budowy runtime to przejście w FAULT, więc zeruje (SAFE-01).

### Pattern 2: czekanie na wychodzący wątek (SAFE-05, SAFE-06)

Zmień `wait_for_faulted_thread` w `wait_for_exiting_thread` z warunkiem `running && (stop_flag || run_state == Fault)` i przemianuj stałą (np. `THREAD_EXIT_LIMIT`), zaktualizuj komentarz (propozycja z CR-01). Wątek po STOP śpi najwyżej do końca cyklu (5–100 ms), więc mieści się w 500 ms. Skutek: `stop_simulation` może zająć do ok. 100 ms na głównym wątku; to akceptowalne i nie wymaga przerywalnego snu. `reset_memory` korzysta z tego samego.

### Pattern 3: końcowe zdarzenia z wątku skanu (SAFE-06, SAFE-07, SAFE-08, CR-05)

| Zakończenie | Zdarzenia (w tej kolejności, po zerowaniu) |
|-------------|---------------------------------------------|
| STOP | `scan_tick` (run_state Stop, puste listy aktywnych), `memory` |
| FAULT ze skanu | `scan_tick`, `memory`, `fault` |
| Błąd budowy runtime | `scan_tick` (kod 100), `memory`, `fault`, dopiero potem `running = false` |

Końcowe zdarzenia STOP **muszą** wychodzić z wątku skanu, nie z komendy. `tauri-runtime-wry` 2.11.4 wykonuje `eval` natychmiast, gdy wywołuje go główny wątek, a z innych wątków kolejkuje w pętli zdarzeń [VERIFIED: `tauri-runtime-wry-2.11.4/src/lib.rs:235-254`: `if current_thread().id() == context.main_thread_id { handle_user_message(...) } else { context.proxy.send_event(message) }`]. Zdarzenie wysłane z komendy wyprzedziłoby więc wcześniejsze ticki z `run_state: run`, a listener w store ustawia `running: t.run_state === "run"` [VERIFIED: `plc.svelte.ts:169-180`]. Wysłane z tego samego wątku zachowuje kolejność i zawsze jest ostatnie [ASSUMED co do FIFO pętli zdarzeń, A1].

**Uwaga o istniejącym teście:** `divide_by_zero_faults_engine` wymaga, by tuż przed `fault` był `Tick` [VERIFIED: `engine.rs:1086-1088`: `let Some(Ev::Tick(tick)) = before_fault else { panic!("fault event must follow a scan tick"); };`]. Przy kolejności `tick, memory, fault` trzeba ten test świadomie zmienić. Nie dawaj `memory` przed `scan_tick`, bo `restart_with_cause_present_faults_again` wymaga, by pierwsze zdarzenie było tickiem [VERIFIED: `engine.rs:1409-1411`].

**SAFE-07, szew testowy:** przenieś ciało zadania wątku do metody przyjmującej wynik budowy runtime, np. `run_scan_thread(self: Arc<Self>, events, runtime: std::io::Result<tokio::runtime::Runtime>)`. Test ustawia RUN przez `start_with(..., |_job| Ok(()))`, a potem woła metodę z `Err(...)` na własnym wątku: bez wątków i deterministycznie. Przejście w FAULT przez `leave_run` (jeśli STOP nastąpił wcześniej, FAULT nie nadpisuje STOP).

### Pattern 4: odświeżanie przy zatrzymanym silniku (D-07)

Store odpytuje `api.getMemory(true)` co 500 ms (A3), tylko gdy stan nie jest `run`:

- timer uruchamiany w `init()`, usuwany przez `this.unsubs` w `destroy()`,
- jedna prośba w locie naraz,
- odpowiedź odrzucana, jeśli w międzyczasie ruszył RUN,
- nie trzeba odpytywać `get_status`: Modbus nie zmienia stanu silnika,
- `snapshot_ui()` daje 256 cewek [VERIFIED: `memory.rs:25`: `COMPACT_BIT_COUNT: usize = 256`], widok pokazuje najwyżej 64 [VERIFIED: `MemoryView.svelte:11`: `MAX_SHOW_BITS = 64`], więc z okna da się wymusić Q0–Q63.

**Mock przeglądarki:** `get_memory_snapshot` w `mockInvoke` zwraca same zera [VERIFIED: `api.ts:96-119`], więc odpytywanie w `npm run dev` kasowałoby ręczne przełączenia co 500 ms. Zalecenie: mock zwraca dla tej komendy `{ ok: false, error: ... }` (początkowy obraz i tak jest zerowy z `emptyMemory()`); `api.test.ts` tej komendy nie sprawdza. Nie dodawaj nowego eksportu w `api.ts`: trzy pliki testów store mockują ten moduł z jawną listą eksportów.

### Pattern 5: walidacja w kompilatorze i wolny numer (EXEC-01, EXEC-02)

**D-10:** przez `compile_elements` przekazuj kontekst (numer i id sieci, zajęte numery timerów i liczników: numer -> id elementu). Zbieraj z włączonych rungów, także z `or_branches` i grup `parallel` (rekurencja już to obejmuje). Komunikat: zacznij od istoty, bo pasek pokazuje ok. 50 znaków [VERIFIED: `plc.svelte.ts:501`, komentarz "The toolbar shows about 50 characters"], np. `timer T0 used twice: network 3, element ton_x (first: ton_0)`. Obecny `InvalidElement` wypisuje pierwsze pole jako "rung" [VERIFIED: `compiler.rs:367-368`: `#[error("rung {0}: invalid element: {1}")]`], więc dodaj nowy wariant albo podawaj id rungu w pierwszym polu i id elementu w treści.

**D-12:** jedna funkcja `word_ref` dla `Math` (a, b, dest), `Move` (source, dest), `Compare` (a, b), błąd przy `bit.is_some()` [wzorzec z CR-03]. Interfejs nie tworzy bitu dla I/Q/M ani dla TV/CV/T/C [VERIFIED: `addressFormat.ts`, `parseVarString` i `formToAddress`], więc odrzucane są tylko świadome `R1.3`, `MR1.3`, `IW4.2` oraz ręcznie zapisany JSON. Hash poprawnych programów się nie zmienia.

**D-11:** nowy czysty moduł `src/features/ladder/lib/instanceNumbers.ts` (np. `withFreeInstanceNumber(element, program)`): przejdź **wszystkie** rungi (także wyłączone), `or_branches` i gałęzie `parallel`; osobne pule T i C; pierwszy wolny od 0. Użyj go w trzech miejscach wywołujących `createElement` dla dowolnego rodzaju [VERIFIED: `plc.svelte.ts:649, 703, 1026`]. Linie 1054-1055 i 1079 tworzą tylko styki. `definition.ts` zostają bez zmian.

### Pattern 6: `start()` (SAFE-09, D-13)

Patrz Code Examples. Sprawdzaj `pushed.ok`, nie `pushed.data` (mock zwraca `ok: true, data: null`). Dodatkowo, gdy odpowiedź `start_simulation` ma `run_state: "fault"`, nie pisz "Simulation RUN" (dotyczy SAFE-07 i błędu w pierwszym skanie).

### Anti-Patterns to Avoid

- **Zerowanie w wątku skanu po wyjściu z pętli:** wątek śpi do 100 ms po powrocie `stop()`, więc skasowałby wymuszenie.
- **Zerowanie w `stop()` bez blokady:** trwający skan przywróci Q.
- **Czekanie w `stop()` na zakończenie wątku zamiast blokady:** nie rozstrzyga, kto i kiedy zeruje, a zawieszone zdarzenie zamroziłoby okno.
- **Zerowanie Q w `start()`:** łamie D-06.
- **Sprawdzanie stanu silnika w `set_coil` lub w Modbus:** D-03 i D-04 tego nie wymagają.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Atomowość skan/STOP | Liczniki generacji, pary flag atomowych | `parking_lot::Mutex<()>` | Sprawdzenie i działanie muszą być jedną sekcją krytyczną |
| Zerowanie wyjść | Pętla po `set_coil` | `PlcMemory::clear_coils()` z `fill(false)` pod jedną blokadą | Spójny obraz dla `snapshot()` i odczytu Modbus |
| Test widoku | jsdom, testing-library | `render` z `svelte/server` | Działa w obecnym środowisku `node`, bez nowych zależności (sprawdzone) |

## Jak użytkownik dochodzi do mapy z zapisem Q (D-02)

1. Rust instaluje `default_map()` (Q0–Q15 zapisywalne) [VERIFIED: `modbus_map.rs`, reguły `map_q{i}` z `is_write_protected: false`], ale `init()` zaraz wywołuje `loadWaterTank()`, który przy wyłączonym zapisie instaluje mapę Water Tank [VERIFIED: `plc.svelte.ts:155, 485-498`]. Mapa Water Tank ma `identity_fallback: false`, `write_protect_mode: "strict"` i cewki Q z `is_write_protected: true` [VERIFIED: `waterTankModbusMap.ts:449-450`, `readOnlyRange`].
2. Widok Modbus nie ma przycisku przywracania domyślnej mapy (są tylko "+ Rule", "Save map", usuwanie reguły i edycja pól) [VERIFIED: `ModbusConfigView.svelte`, grep po `onclick`]. W praktyce jedyna droga to ręczna edycja: odznaczyć ochronę zapisu na regule cewek Q (`wt_coil0_q`) albo dodać regułę Q, zapisać, włączyć zapis, włączyć serwer.
3. Wczytanie Water Tank przy wyłączonym zapisie zastępuje tę edycję; przy włączonym mapa zostaje. Restart aplikacji przywraca Water Tank.
4. Włączenie identity fallback na mapie Water Tank otwiera zapis cewek od 16 wzwyż (Q16+), a Q0–Q15 nadal chroni reguła jawna [VERIFIED: `modbus_map.rs`, `resolve_bit`].
5. W trybie "Silent drop" klient dostaje potwierdzenie zamiast odmowy, a Q się nie zmienia [VERIFIED: `docs/MODBUS.md`, "Write protection"]. Dokumentacja powinna to nazwać, bo D-02 mówi o "odmowie".

Kod Modbus nie wymaga zmian. Odmowy przy Water Tank są już testowane (`water_tank_fc05_writes_no_coil`, `water_tank_fc06_reaches_only_the_six_rw_registers`) [VERIFIED: `modbus.rs:1592-1630`].

## Dokumentacja (SAFE-04)

| Plik | Co dopisać |
|------|------------|
| `docs/ARCHITECTURE.md` | Nowy akapit obok "Scan semantics": Q zerowane przy przejściu RUN -> STOP/FAULT; STOP przy stojącym silniku nic nie zmienia; RUN nie zeruje Q; kolejność zdarzeń |
| `docs/MODBUS.md` | Po zerowaniu klient może wymusić Q (zapis włączony i mapa pozwala); klient piszący cyklicznie załączy Q zaraz po STOP; Silent drop |
| `docs/WATER_TANK_MODBUS_MAP.md` | Przy tej mapie wymuszenie Q przez Modbus nie jest możliwe |

**Uwaga na prawdziwość opisu retencji:** I, M, R, MR i **obraz** timerów i liczników zostają przy STOP, ale wewnętrzne ET/CV powstają od zera przy każdym RUN (także dla "retentywnego" RTO), bo mapy stanów są lokalne w `scan_loop` (WR-07, poza zakresem). Dokumentacja nie może obiecywać retencji timerów przez STOP/RUN.

## Common Pitfalls

### Pitfall 1: flaga sprawdzona poza blokadą
**What goes wrong:** wątek sprawdza flagę, `stop()` zeruje, wątek wykonuje skan i przywraca Q.
**How to avoid:** sprawdzenie i skan w jednym zakresie `scan_gate`. Test wyścigu to wykrywa.

### Pitfall 2: spóźniony tick przywraca "running"
**What goes wrong:** po STOP przycisk RUN zostaje wyłączony mimo poprawnej odpowiedzi.
**How to avoid:** końcowy tick ze STOP z wątku skanu (Pattern 3) oraz test store, który po `stop()` podaje tick `run`, a potem końcowy tick `stop`.

### Pitfall 3: zwężanie typów w odpytywaniu
**What goes wrong:** po `if (this.status?.run_state === "run") return;` i `await` TypeScript nadal zakłada, że stan nie jest `run`, i drugie porównanie może dać błąd w `svelte-check` [ASSUMED, A5].
**How to avoid:** porównanie w metodzie pomocniczej (np. `private inRun()`).

### Pitfall 4: generatory fuzz (D-10, D-12)
**What goes wrong:** `fuzz_scan_never_panics` robi `panic!` na każdym odrzuconym programie, a generator daje bity wszystkim adresom i losuje numery z 0..8 [VERIFIED: `engine.rs:2484-2494, 2579-2605, 2696`]. `malformed_bytecode_scan_never_panics` nie używa tego generatora (mutuje skompilowany `demo_program()`), więc nie wymaga zmian [VERIFIED: `engine.rs:3062-3141`].
**How to avoid:** w `engine.rs` dodać `word_address()` z `bit: None` dla Math/Move/Compare oraz zbiory zajętych numerów zerowane w `program()`; przy kolizji brać następny wolny (`wrapping_add`, bo generator brzegowy daje też `count` i `u16::MAX`). Asercje pokrycia (`ran`, `powered`, `error_codes`) muszą nadal przechodzić. W `compiler.rs` `fuzz_random_programs_never_panic_and_roundtrip` toleruje `Err`, więc nie spadnie, ale po cichu przestanie pokrywać Math i Move: dać tam adresy słowne bez bitu i unikalne numery, najlepiej z asercją minimalnej liczby skompilowanych programów.

### Pitfall 5: klient Modbus w trakcie przejścia
**What goes wrong:** `write_coils` zapisuje cewki pojedynczo [VERIFIED: `modbus.rs:346-348`], więc FC15 trafiający w moment STOP może zostawić część Q załączoną; klient SCADA piszący cyklicznie załączy Q zaraz po STOP.
**How to avoid:** to zapis klienta, nie skanu, dozwolony przez D-02/D-03. Nie dodawać blokady; opisać w dokumentacji i przypomnieć w UAT.

### Pitfall 6: import programu z powtórzonym numerem
**What goes wrong:** po D-10/D-12 więcej importów zostanie odrzuconych przez backend, więc ta ścieżka przestaje być rzadka.
**Stan od `ba9814e` (quick 261224-mfq):** `importJsonFile()` ponawia przez prywatną `replaceProgram()`, edytor zmienia się tylko po `ok`, a odrzucenie pokazuje `Import failed: …` [VERIFIED: `plc.svelte.ts:220-231, 564-584`; `plc.loadFallback.test.ts`]. RUN wykonuje wtedy poprzedni, widoczny program.
**How to avoid:** nie zastępować `replaceProgram()` wywołaniem `pushProgram()`. Poprawka nie była uruchomiona w oknie Tauri; odrzucony import sprawdza test dymny (02-04, krok 5).

### Pitfall 7: STOP przy FAULT
`stop()` po FAULT zostawia stan FAULT, a store pisze "Simulation STOP" [VERIFIED: `plc.svelte.ts:244-254`]. Drobna poprawka: przy `run_state === "fault"` zachować komunikat FAULT.

## Code Examples

Szkice do planu, nie gotowy kod.

### Przejście i krok skanu (`engine.rs`)

```rust
/// Caller holds `scan_gate`. Leaves RUN at most once: clears Q first, then
/// publishes the new state.
fn leave_run(&self, fault: Option<(u16, String)>) {
    if self.memory.run_state() != PlcRunState::Run {
        return;
    }
    self.memory.clear_coils();
    match fault {
        Some((code, message)) => self.memory.raise_fault(code, message),
        None => self.memory.set_run_state(PlcRunState::Stop),
    }
}

pub fn stop(&self) {
    self.stop_flag.store(true, Ordering::SeqCst);
    let _gate = self.scan_gate.lock();
    self.leave_run(None);
}

// In the loop; events are emitted after this block returns.
let step = {
    let _gate = self.scan_gate.lock();
    if self.stop_flag.load(Ordering::SeqCst) || self.memory.run_state() != PlcRunState::Run {
        self.leave_run(None);
        Step::Stopped
    } else {
        match self.execute_scan(cycle_ms, &mut timers, &mut counters, &mut edges) {
            Ok(tick) => Step::Scanned(tick),
            Err(e) => {
                self.leave_run(Some((e.code(), e.to_string())));
                Step::Faulted(e)
            }
        }
    }
};
```

Wydzielenie kroku do metody (`scan_step`) daje dodatkowo test bez wątków: po `stop()` krok zwraca `Stopped` i nie zapisuje cewek.

### Deterministyczny test wyścigu (SAFE-02)

Szew bez haków produkcyjnych: test trzyma `eng.program.write()`, więc wątek skanu stoi **w środku** kroku, z zajętą `scan_gate`, przed pierwszym zapisem.

```rust
let (mem, eng) = loaded(vec![coil_q0()]);         // rung: coil Q0, zawsze zasilana
let program = eng.program.write();
eng.start(Sink(tx)).unwrap();
wait_until(|| eng.scan_gate.is_locked());          // skan w toku
let stopper = { let e = Arc::clone(&eng); std::thread::spawn(move || e.stop()) };
wait_until(|| eng.stop_flag.load(Ordering::SeqCst));
std::thread::sleep(Duration::from_millis(50));     // tylko trzyma okno otwarte
drop(program);                                     // skan zapisuje Q0
stopper.join().unwrap();
assert!(!mem.get_coil(0).unwrap());
assert_eq!(mem.run_state(), PlcRunState::Stop);
```

Przy błędnej implementacji (zerowanie bez blokady) `stop()` wraca od razu, skan potem ustawia Q0 i asercja pada. `is_locked` istnieje w używanym `lock_api` [VERIFIED: `lock_api-0.4.*/src/mutex.rs:248`: `pub fn is_locked(&self) -> bool`]. `is_locked` i pole `scan_gate` są dostępne, bo test leży w tym samym module.

Druga połowa (spóźnione zerowanie): atrapa `HoldOnTick` (jak `HoldOnFault`, ale blokuje w `scan_tick`), potem `stop()`, `set_coil(5, true)`, zwolnienie wątku, `wait_idle`, asercja, że Q5 nadal jest 1.

### Store (`plc.svelte.ts`)

```ts
async start() {
  const pushed = await this.pushProgram();
  if (!pushed.ok) return; // compile error stays visible
  const res = await api.start();
  if (!res.ok || !res.data) {
    this.message = res.error ?? "start failed";
    return;
  }
  this.status = res.data;
  this.message =
    res.data.run_state === "fault"
      ? `FAULT ${res.data.fault_code}: ${res.data.fault_message}`
      : "Simulation RUN";
}

async toggleCoil(addr: number) {
  if (this.status?.run_state === "run") return;
  const cur = this.memory.coils[addr] ?? false;
  const res = await api.setCoil(addr, !cur);
  if (res.ok) {
    const next = [...this.memory.coils];
    next[addr] = !cur;
    this.memory = { ...this.memory, coils: next };
  }
}
```

### Widok Memory (D-04)

W sekcji Q: gdy stan nie jest `run`, `<button type="button" class="bit" title="Click to force" onclick={() => plc.toggleCoil(i)}>`, inaczej obecny `<span class="bit">`; dopisek "click = force" w nagłówku tylko przy STOP/FAULT. Style `button.bit` już istnieją [VERIFIED: `MemoryView.svelte:327-346`]. Jeśli powstanie `02-UI-SPEC.md`, obowiązuje on (w chwili badania go nie było).

## State of the Art

Nie dotyczy (zmiany wewnętrzne, bez nowych API zewnętrznych).

## Assumptions Log

| # | Claim | Section | Risk if Wrong |
|---|-------|---------|---------------|
| A1 | Zdarzenia z jednego wątku docierają do JS w kolejności wysłania; odpowiedź synchronicznej komendy nie przestawia tego na niekorzyść końcowego ticku | Pattern 3 | Status w oknie mógłby zostać przy starej wartości; sprawdzić w UAT w prawdziwym oknie (STOP, start z błędem w pierwszym skanie) |
| A2 | Ponowne przypisanie `plc.memory` z tą samą wartością nie nadpisuje pola R/MR, w które użytkownik właśnie pisze | Pattern 4 | Utrudnione wpisywanie przy STOP; sprawdzić w UAT |
| A3 | 500 ms to wystarczające opóźnienie widoku | Pattern 4 | Tylko UX |
| A4 | Jeden skan trwa tak krótko, że czekanie `stop()` na `scan_gate` na głównym wątku jest niezauważalne (instrukcje wykonują się liniowo, bez pętli) | Pattern 1 | Przy ogromnym importowanym programie STOP zareaguje po zakończeniu skanu |
| A5 | TypeScript zachowuje zwężenie `this.status?.run_state` po `await` | Pitfall 3 | Brak: metoda pomocnicza działa w obu przypadkach |

## Open Questions (RESOLVED)

1. **"Domyślna mapa" w D-02 jest po starcie nieosiągalna.**
   - Wiemy: interfejs od razu instaluje Water Tank i nie ma przycisku przywracania.
   - RESOLVED: kod zostaje bez zmian. D-02 dopuszcza też mapę zmienioną przez użytkownika w widoku Modbus, a D-01 i D-03 zabraniają zmiany mapy Water Tank i zabezpieczeń. Drogę przez edycję reguły `wt_coil0_q` opisuje 02-04 zadanie 1 (`docs/MODBUS.md`) i sprawdza w oknie 02-04 zadanie 3, krok 6. Wymuszenie przy mapie domyślnej sprawdza w Rust 02-01 zadanie 2 (`client_forces_output_after_stop_with_writable_map`).
2. **Edycja w RUN z błędem kompilacji** (np. wpisanie zajętego numeru): komunikat się pokaże, a silnik dalej wykonuje poprzedni program, choć schemat pokazuje nowy.
   - RESOLVED: silnik zachowuje się jak dotąd, bo D-13 dotyczy tylko RUN przy starcie. Okno mówi o tym wprost tekstem z UI-SPEC (`previous program still running`); robi to i sprawdza testem 02-02 zadanie 1.

Oba rozstrzygnięcia wynikają z 02-CONTEXT.md, UI-SPEC i planów. Użytkownika nie pytano o te dwie kwestie osobno.

## Environment Availability

| Dependency | Required By | Available | Version | Fallback |
|------------|------------|-----------|---------|----------|
| cargo / rustc | testy i build | tak | 1.97.1 | — |
| Node.js / npm | testy, check, build | tak | v26.15.1 / 11.21.3 (CI: Node 20) | — |
| zależności offline | `--locked --offline` | tak | — | — |

Brak braków blokujących. UAT w prawdziwym oknie: `npm run tauri:dev`; opcjonalnie sterowanie przez funkcję `dev-mcp` (wymaga `PLC_MCP_TOKEN`).

## Validation Architecture

### Test Framework
| Property | Value |
|----------|-------|
| Framework | Rust test harness (131 testów, ok. 1 s po kompilacji); Vitest 4.1.12 (179 testów po `ba9814e`, poniżej 1 s), środowisko `node` |
| Config file | `vitest.config.ts`; testy Rust w modułach `#[cfg(test)]` |
| Quick run command | `cargo test --manifest-path src-tauri/Cargo.toml --lib plc::engine` / `npx vitest run <plik>` |
| Full suite command | `npm run build && npm run test && npm run check`, potem w `src-tauri/`: `cargo fmt --all -- --check && cargo clippy --all-targets --all-features -- -D warnings && cargo test --all-features` |

### Phase Requirements -> Test Map

| Req | Behavior | Type | Command | File |
|-----|----------|------|---------|------|
| SAFE-01 | Program z Q0 i dzieleniem przez zero: po FAULT wszystkie cewki 0 (także `coil_set`, także Q poza programem); odczyt FC01 przez `handle_request` też 0; M, R, MR bez zmian | unit | `cargo test --lib fault` | `engine.rs` / `modbus.rs`, nowe testy |
| SAFE-02 | STOP w środku skanu; spóźnione przejście nie kasuje wymuszenia | unit (wątki) | `cargo test --lib stop` | `engine.rs`, nowe |
| SAFE-03 / D-06, D-09 | Po STOP `set_coil` trwa przez drugi STOP i przez RUN; po FAULT STOP nie kasuje i nie zmienia FAULT | unit | `cargo test --lib forced` | `engine.rs`, nowe |
| SAFE-03 (Modbus) | Mapa z zapisem Q + zapis włączony: FC05 ustawia Q po STOP; zapis wyłączony: 0x04; Water Tank: 0x02 | unit | `cargo test --lib modbus` | częściowo istnieją |
| SAFE-03 (okno) | `toggleCoil` działa przy stop/fault, nic nie robi w run; widok renderuje 64 przyciski Q przy STOP i 0 w RUN | unit | `npx vitest run src/shared/stores src/features/memory` | nowe (Wave 0) |
| SAFE-04 | Treść dokumentacji | manual | przegląd | — |
| SAFE-05 | `stop()` i natychmiast `start()` przy cyklu 100 ms i wątku przytrzymanym w `scan_tick` | unit | `cargo test --lib after_stop` | `engine.rs`, nowy |
| SAFE-06 | Zaraz po `stop()` `is_running()` jest fałszem; wątek wysyła końcowy tick STOP i `memory` | unit | `cargo test --lib after_stop` | `engine.rs`, nowe |
| SAFE-07 | Błąd budowy runtime: tick kod 100, `memory`, `fault`, Q = 0, `running` wolne | unit | `cargo test --lib runtime` | `engine.rs`, nowy |
| SAFE-08 | `memory` po FAULT ma zerowe cewki i `run_state: fault`; store odpytuje tylko poza RUN i nie nadpisuje obrazu po starcie RUN (fake timers) | unit | `cargo test --lib fault`; `npx vitest run src/shared/stores` | nowe |
| SAFE-09 | `updateProgram` zwraca błąd: `api.start` nie wołane, komunikat błędu zostaje | unit | `npx vitest run src/shared/stores` | nowy |
| EXEC-01 | Bit w każdym z 7 operandów słownych daje błąd z id elementu, także w gałęzi | unit | `cargo test --lib word_operand` | `compiler.rs`, nowe |
| EXEC-02 | TON+TOF, CTU+CTD na jednym numerze: błąd; ten sam numer T i C: OK; wyłączony rung pomijany; Demo i Water Tank kompilują się; wolny numer z palety | unit | `cargo test --lib instance`; `npx vitest run instanceNumbers` | nowe (Wave 0) |

Tylko ręcznie: kliknięcie w widoku Memory i przyciski RUN/STOP w prawdziwym oknie (komponentów nie da się klikać w środowisku `node`), Q po zapisie klienta Modbus przy STOP widoczne w widoku, komunikat błędu kompilacji w pasku.

`render` z `svelte/server` sprawdziłem na kopii w scratchpad: `MemoryView.svelte` renderuje się w obecnej konfiguracji Vitest (64 elementy `span.bit` w sekcji Q, 0 przycisków).

### Sampling Rate
- **Per task commit:** szybka komenda dla dotkniętej warstwy.
- **Per wave merge:** pełne testy Rust i Vitest oraz `npm run check`.
- **Phase gate:** pełny zestaw z definicji ukończenia zielony.

### Wave 0 Gaps
- [ ] `engine.rs` (tests): atrapa zapisująca `MemorySnapshot` w `Ev::Memory` i atrapa `HoldOnTick`.
- [ ] `src/features/ladder/lib/instanceNumbers.test.ts`.
- [ ] Testy store dla STOP/RUN/odpytywania (nowy plik, np. `src/shared/stores/plc.runState.test.ts`, z mockiem przechwytującym listenery).
- [ ] `src/features/memory/MemoryView.test.ts` (SSR `render`).

Instalacji frameworka nie trzeba.

## Security Domain

### Applicable ASVS Categories

| ASVS Category | Applies | Standard Control |
|---------------|---------|-----------------|
| V2 Authentication | nie | Modbus TCP bez uwierzytelnienia; bind na localhost bez zmian |
| V3 Session Management | nie | — |
| V4 Access Control | tak | Istniejąca bramka `allow_modbus_write` i ochrona per reguła, bez zmian; CSP i capabilities bez zmian (odpytywanie używa istniejącej komendy) |
| V5 Input Validation | tak | Kompilator odrzuca powtórzone numery i bity w operandach słownych (import JSON i bytecode przechodzą przez `compile`) [VERIFIED: `commands.rs:290-297, 327-331`] |
| V6 Cryptography | nie | Hash programu bez zmian |

### Known Threat Patterns

| Pattern | STRIDE | Standard Mitigation |
|---------|--------|---------------------|
| Klient Modbus ponownie załącza Q po STOP | Tampering | Zaakceptowane (D-02/D-03): zapis domyślnie wyłączony, mapa Water Tank chroni Q; opisać |
| Wyjście zostaje załączone po awarii | Tampering / safety | Zerowanie przed publikacją FAULT/STOP |
| Okno pokazuje nieprawdziwy stan | Spoofing | Końcowe zdarzenia i odpytywanie |
| Zawieszenie okna przez czekanie na wątek | DoS | Limit 500 ms; brak zdarzeń pod `scan_gate` |

## Sources

### Primary (HIGH confidence)
- Kod repozytorium na `94f4b35`: `engine.rs`, `memory.rs`, `compiler.rs`, `commands.rs`, `modbus.rs`, `modbus_map.rs`, `plc.svelte.ts`, `api.ts`, `MemoryView.svelte`, `ElementPropertiesDialog.svelte`, `addressFormat.ts`, `waterTankModbusMap.ts`, `demoProgram.ts`, testy store, dokumentacja.
- Lokalne źródła zależności w `~/.cargo/registry`: `tauri-runtime-wry` 2.11.4, `lock_api`, `parking_lot` 0.12.5.
- `.planning/phases/01-punkt-odniesienia-i-awarie-silnika/01-REVIEW.md`.

### Secondary / Tertiary
- Brak; badanie nie wymagało źródeł sieciowych.

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH (bez nowych zależności)
- Architecture: HIGH dla blokady i przejść; MEDIUM dla kolejności zdarzeń w WebView (A1)
- Pitfalls: HIGH (z kodu); Pitfall 3 niesprawdzony

**Research date:** 2026-12-24
**Valid until:** do zmiany w `engine.rs`, `compiler.rs` lub `plc.svelte.ts`
