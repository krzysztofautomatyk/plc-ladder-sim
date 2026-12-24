# Phase 2: Zerowanie Q przy FAULT i STOP - Context

**Gathered:** 2026-12-24
**Status:** Ready for planning

<domain>
## Phase Boundary

Gdy silnik przestaje pracować, wszystkie wyjścia Q są wyzerowane, dopóki użytkownik świadomie ich nie wymusi, a okno pokazuje rzeczywisty stan. Do fazy dochodzą cztery zastane błędy po cichu fałszujące wykonanie lub obraz: CR-03, CR-04, CR-05 z `01-REVIEW.md` i błąd `start()` w `plc.svelte.ts`.

Wymagania: SAFE-01..SAFE-09, EXEC-01, EXEC-02.

Bez nowych funkcji poza tym, czego wymaga SAFE-03 (wymuszenie Q z okna).

</domain>

<decisions>
## Implementation Decisions

### Wymuszanie Q przez Modbus (SAFE-03)
- **D-01:** Mapa Water Tank się nie zmienia: cewki 0–15 (Q0–Q15) i HR101 zostają tylko do odczytu, zapisywalne są nadal wyłącznie rejestry HR R/W.
- **D-02:** Klient Modbus może wymusić Q tylko wtedy, gdy zapis jest włączony **i** aktywna mapa pozwala pisać dane Q (domyślna mapa albo mapa zmieniona przez użytkownika w widoku Modbus). Przy wyłączonym zapisie lub mapie z Q tylko do odczytu klient dostaje odmowę i Q się nie zmienia. Dokumentacja mówi to wprost, także to, że przy mapie Water Tank wymuszenie Q przez Modbus nie jest możliwe.
- **D-03:** Domyślne zabezpieczenia (localhost, zapis wyłączony) bez zmian. Faza nie dodaje reguły "zapis zależny od stanu silnika".

### Wymuszanie Q z aplikacji (SAFE-03)
- **D-04:** Bit Q w widoku Memory jest klikalny przy STOP i FAULT (tak jak M: "click = force", przez istniejącą komendę `set_coil`). W RUN pozostaje tylko do odczytu.
- **D-05:** Widok Watch zostaje bez zmian (Q tylko do odczytu).

### RUN po wymuszeniu
- **D-06:** RUN nie zeruje Q przed pierwszym skanem. Wymuszona wartość Q, którego program nie steruje, trwa w RUN do kolejnej zmiany, STOP albo FAULT.
- **D-07:** Okno pokazuje rzeczywisty stan Q także przy STOP i FAULT, niezależnie od tego, kto pisał (klik w oknie, klient Modbus, zerowanie).

### Kiedy zerować
- **D-08:** Zerowane są wszystkie wyjścia Q (cały obszar cewek, także załączone przez `coil_set`). I, M, R, MR i obraz timerów oraz liczników zachowują wartości.
- **D-09:** Zerowanie następuje przy przejściu z pracy w STOP albo w FAULT. Kliknięcie STOP, gdy silnik już stoi, nie kasuje ręcznego wymuszenia. (Odczytane z brzmienia SAFE-01/02 "przejście w ...", nie pytane osobno.)

### Numery timerów i liczników (CR-04)
- **D-10:** Kompilator odrzuca powtórzony numer timera (wspólna pula TON/TOF/RTO) i powtórzony numer licznika (wspólna pula CTU/CTD), z komunikatem wskazującym element. Para CTU+CTD na jednym liczniku też jest odrzucana.
- **D-11:** Paleta nadaje nowemu timerowi i licznikowi pierwszy wolny numer. Programy zapisane z powtórką trzeba przenumerować ręcznie.

### Adres z bitem jako słowo (CR-03)
- **D-12:** Adres z bitem (np. `R1.3`) jako operand słowny MOVE, MATH lub CMP jest błędem kompilacji ze wskazaniem elementu. Okno edycji elementu nie dostaje osobnej blokady.

### Błąd `start()`
- **D-13:** Po nieudanej kompilacji RUN nie uruchamia symulacji (ani poprzedniego programu), a komunikat błędu kompilacji zostaje widoczny. (Wynika z wartości rdzeniowej projektu, nie pytane.)

### Claude's Discretion
- Sposób, w jaki zerowanie przy STOP nie może zostać nadpisane przez trwający skan, a spóźnione zerowanie nie kasuje ręcznego wymuszenia.
- Mechanizm odświeżania okna przy zatrzymanym silniku (D-07).
- Konkretna poprawka SAFE-05/06 (czekanie na wątek z ustawionym `stop_flag`) i SAFE-07; propozycje są w `01-REVIEW.md` (CR-01, WR-02).
- Czy nieudane utworzenie wątku skanu (RUN ustawiony i od razu cofnięty) zeruje Q. Silnik wtedy nie pracował.
- WR-03 (`stop()` może nadpisać FAULT) nie jest w zakresie jako osobny punkt; jeśli atomowe przejście potrzebne dla SAFE-01/02 go zamyka, odnotować to w planie.

</decisions>

<canonical_refs>
## Canonical References

**Downstream agents MUST read these before planning or implementing.**

### Reguły projektu
- `AGENTS.md` — ścieżka skanu nigdy nie panikuje; definicja ukończenia
- `.github/instructions/rust.instructions.md` — reguły dla kodu Rust
- `.github/instructions/frontend.instructions.md` — reguły dla frontendu

### Zakres
- `.planning/ROADMAP.md` — kryteria sukcesu fazy 2
- `.planning/REQUIREMENTS.md` — SAFE-01..SAFE-09, EXEC-01, EXEC-02
- `.planning/phases/01-punkt-odniesienia-i-awarie-silnika/01-REVIEW.md` — CR-01, CR-03, CR-04, CR-05, WR-02, WR-03 i opis błędu `start()` (sekcja "Poza zakresem plików")
- `.planning/STATE.md` — "Blockers/Concerns", wpisy [Phase 2]

### Dokumentacja do aktualizacji (SAFE-04)
- `docs/ARCHITECTURE.md` — semantyka skanu i FAULT/STOP
- `docs/MODBUS.md` — ochrona zapisu, mapy, IR0
- `docs/WATER_TANK_MODBUS_MAP.md` — Q tylko do odczytu

</canonical_refs>

<code_context>
## Existing Code Insights

### Reusable Assets
- `commands.rs`: `set_coil` już istnieje; `api.setCoil` w `src/shared/lib/api.ts` nie ma dziś żadnego wywołującego.
- `MemoryView.svelte`: wzorzec "click = force" dla M (`plc.toggleMemoryBit`).
- `plc.svelte.ts`: `toggleDiscrete` / `toggleMemoryBit` aktualizują lokalny obraz po udanym zapisie.
- `engine.rs`: interfejs `ScanEvents` z fazy 1 i atrapy testowe (silnik testowalny bez Tauri); test "wstrzymanego wątku" (`held_in_fault`) nadaje się do wyścigu STOP.

### Established Patterns
- `stop()` tylko ustawia flagę i stan; wątek skanu kończy cykl później (do 100 ms).
- `plc://memory` jest wysyłane tylko po udanym skanie; w interfejsie nie ma odpytywania pamięci.
- `start_simulation` i `reset_memory` pytają `is_running()`, które czeka tylko na wątek po FAULT.
- Edycja w RUN przeładowuje program do działającego silnika.

### Integration Points
- `engine.rs`: `stop`, `scan_loop` (ścieżka błędu), `finish_scan_thread`, gałąź błędu budowy runtime.
- `memory.rs`: `set_run_state`, `raise_fault`, obszar cewek i jego blokada.
- `compiler.rs`: `compile` (walidacja numerów T/C i adresów słownych); generator fuzz w `engine.rs` i `compiler.rs` daje bity wszystkim adresom i losuje numery T/C, więc wymaga poprawki razem z CR-03/CR-04.
- `elements/*/definition.ts`: każdy TON dostaje `timer_index: 0`, każdy CTU `counter_index: 10`; tworzenie elementu przez `createElement` w sklepie i palecie.
- `waterTankModbusMap.ts`: `identity_fallback: false`, Q przez cewki 0–15 i HR101 (RO). Mapa jest instalowana przy starcie aplikacji (`loadWaterTank` w `init`), a wczytanie Water Tank przy wyłączonym zapisie zastępuje mapę użytkownika — istotne dla D-02.
- `waterTankProgram.ts`, `demoProgram.ts`, `demo_program()` muszą się nadal kompilować po D-10 i D-12.

</code_context>

<specifics>
## Specific Ideas

No specific requirements — open to standard approaches

</specifics>

<deferred>
## Deferred Ideas

- Para CTU+CTD na wspólnym liczniku (liczenie góra/dół) — nowa funkcja, odrzucona w tej fazie (D-10).
- Pozostałe ostrzeżenia z `01-REVIEW.md` (WR-01, WR-04..WR-12) — poza zakresem fazy 2.

</deferred>

---

*Phase: 2-Zerowanie Q przy FAULT i STOP*
*Context gathered: 2026-12-24*
