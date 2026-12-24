# Phase 1: Punkt odniesienia i awarie silnika - Context

**Gathered:** 2026-12-24
**Status:** Ready for planning

<domain>
## Phase Boundary

Potwierdzenie, że obecny kod przechodzi kontrole, oraz udowodnienie testami zachowania silnika przy błędach: każdy `ScanError` prowadzi do FAULT, skan nie panikuje, z FAULT da się wyjść, a nieudany start zostawia silnik w STOP. Wymagania: BASE-01, ERR-01, ERR-02, ERR-03, ERR-04.

Bez nowych funkcji. Zerowanie Q przy FAULT i STOP należy do fazy 2.

</domain>

<decisions>
## Implementation Decisions

### Punkt odniesienia
- **D-01:** Pierwszy plan fazy to wyłącznie punkt odniesienia; żadna zmiana kodu go nie wyprzedza.
- **D-02:** Drobne zastane błędy (formatowanie, lint, środowisko) są naprawiane od razu. Większe są spisywane, a o ich naprawie decyduje użytkownik.
- **D-03:** Punkt odniesienia to sześć kontroli z `AGENTS.md` oraz `cargo audit`, którego wynik jest spisany informacyjnie. Pokrycie (`cargo llvm-cov`) zostaje tylko w CI, bez instalowania narzędzia lokalnie.

### Testowalność silnika
- **D-04:** Silnik wysyła zdarzenia przez własny interfejs zamiast zależeć bezpośrednio od `AppHandle`; w testach podstawiana jest atrapa. Zachowanie aplikacji się nie zmienia. Testowy runtime Tauri nie jest używany w tej fazie.

### Wyjście z FAULT
- **D-05:** RUN nadal kasuje błąd i startuje skan, bez wymagania resetu. Pamięć zachowuje obecne zachowanie. Faza tylko zabezpiecza to testem; jeśli przyczyna błędu została, silnik wraca do FAULT.

### Brak paniki
- **D-06:** Istniejący `fuzz_scan_never_panics` obejmuje wszystkie rodzaje elementów LAD, w tym TOF, RTO, CTD, zbocze opadające, cewkę zanegowaną, gałąź równoległą i `or_branches`.
- **D-07:** Clippy zabrania `unwrap`, `expect` i indeksowania w modułach ścieżki skanu. Kod testowy może mieć jawne wyjątki.

### Claude's Discretion
- Kształt i nazwa interfejsu zdarzeń oraz sposób wymuszenia błędu tworzenia wątku w teście ERR-04.
- Dokładna lista modułów objętych lintami (co najmniej `engine.rs` i `memory.rs`).
- Czy testy przejścia w FAULT uruchamiają prawdziwy wątek skanu, czy wywołują pętlę bezpośrednio, o ile są deterministyczne.

</decisions>

<canonical_refs>
## Canonical References

**Downstream agents MUST read these before planning or implementing.**

### Reguły projektu
- `AGENTS.md` — ścieżka skanu nigdy nie panikuje; definicja ukończenia
- `.github/instructions/rust.instructions.md` — reguły dla kodu Rust
- `.github/workflows/ci.yml` — kontrole, które trzeba odtworzyć lokalnie

### Zakres
- `.planning/ROADMAP.md` — kryteria sukcesu fazy 1
- `.planning/REQUIREMENTS.md` — BASE-01, ERR-01..ERR-04
- `docs/ARCHITECTURE.md` — semantyka skanu (opis pętli jako "Tokio interval" jest nieaktualny)

### Mapa codebase
- `.planning/codebase/TESTING.md` — obecne testy (napisane przez mały model, twierdzenia sprawdzać w kodzie)

</canonical_refs>

<code_context>
## Existing Code Insights

### Reusable Assets
- `src-tauri/src/plc/engine.rs`: `execute_scan` działa bez `AppHandle`; testy mają pomocniki (`run_n`, `single_rung_program`) i testy `divide_by_zero_faults`, `math_overflow_faults`.
- `src-tauri/src/plc/engine.rs`: `fuzz_scan_never_panics` — deterministyczny, bez zewnętrznych zależności.
- `ScanError::code()`: Memory = 1, ArithmeticOverflow = 2, DivideByZero = 3.

### Established Patterns
- Kompilator odrzuca puste szczeble i gałęzie, a nie sprawdza zakresu adresów, więc adres spoza zakresu dociera do skanu i daje FAULT z kodem 1.
- Przejście w FAULT robi `scan_loop`, nie `execute_scan`; testy ERR-01 muszą obejmować to przejście.
- Profil release ma `panic = "abort"`, więc `catch_unwind` nie jest zabezpieczeniem.

### Integration Points
- `PlcEngine::start` i `scan_loop` — jedyne miejsca użycia `AppHandle` w silniku (zdarzenia `plc://scan-tick`, `plc://memory`, `plc://fault`).
- `start()` ustawia `running` i RUN przed utworzeniem wątku i nie cofa tego przy błędzie (ERR-04).
- `src-tauri/src/commands.rs`: `start_simulation` przekazuje `AppHandle` do silnika.
- `timers`, `counters` i `edges` powstają od nowa przy każdym starcie.

</code_context>

<specifics>
## Specific Ideas

No specific requirements — open to standard approaches

</specifics>

<deferred>
## Deferred Ideas

None — discussion stayed within phase scope

</deferred>

---

*Phase: 1-Punkt odniesienia i awarie silnika*
*Context gathered: 2026-12-24*
