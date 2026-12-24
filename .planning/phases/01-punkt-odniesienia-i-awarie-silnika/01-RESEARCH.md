# Phase 1: Punkt odniesienia i awarie silnika - Research

**Researched:** 2026-12-24
**Domain:** silnik skanu w Rust (Tauri 2), testy błędów, lintowanie, odtworzenie kontroli CI lokalnie
**Confidence:** HIGH

<user_constraints>
## User Constraints (from CONTEXT.md)

### Locked Decisions

#### Punkt odniesienia
- **D-01:** Pierwszy plan fazy to wyłącznie punkt odniesienia; żadna zmiana kodu go nie wyprzedza.
- **D-02:** Drobne zastane błędy (formatowanie, lint, środowisko) są naprawiane od razu. Większe są spisywane, a o ich naprawie decyduje użytkownik.
- **D-03:** Punkt odniesienia to sześć kontroli z `AGENTS.md` oraz `cargo audit`, którego wynik jest spisany informacyjnie. Pokrycie (`cargo llvm-cov`) zostaje tylko w CI, bez instalowania narzędzia lokalnie.

#### Testowalność silnika
- **D-04:** Silnik wysyła zdarzenia przez własny interfejs zamiast zależeć bezpośrednio od `AppHandle`; w testach podstawiana jest atrapa. Zachowanie aplikacji się nie zmienia. Testowy runtime Tauri nie jest używany w tej fazie.

#### Wyjście z FAULT
- **D-05:** RUN nadal kasuje błąd i startuje skan, bez wymagania resetu. Pamięć zachowuje obecne zachowanie. Faza tylko zabezpiecza to testem; jeśli przyczyna błędu została, silnik wraca do FAULT.

#### Brak paniki
- **D-06:** Istniejący `fuzz_scan_never_panics` obejmuje wszystkie rodzaje elementów LAD, w tym TOF, RTO, CTD, zbocze opadające, cewkę zanegowaną, gałąź równoległą i `or_branches`.
- **D-07:** Clippy zabrania `unwrap`, `expect` i indeksowania w modułach ścieżki skanu. Kod testowy może mieć jawne wyjątki.

### Claude's Discretion
- Kształt i nazwa interfejsu zdarzeń oraz sposób wymuszenia błędu tworzenia wątku w teście ERR-04.
- Dokładna lista modułów objętych lintami (co najmniej `engine.rs` i `memory.rs`).
- Czy testy przejścia w FAULT uruchamiają prawdziwy wątek skanu, czy wywołują pętlę bezpośrednio, o ile są deterministyczne.

### Deferred Ideas (OUT OF SCOPE)
None — discussion stayed within phase scope

(Z sekcji `## Phase Boundary`: bez nowych funkcji; zerowanie Q przy FAULT i STOP należy do fazy 2.)
</user_constraints>

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|------------------|
| BASE-01 | Przed zmianami build, vitest, svelte-check, `cargo fmt`, clippy i `cargo test` przechodzą w tym środowisku, a zastane błędy są spisane | Sekcja "Próbny przebieg kontroli": jeden drobny błąd (7 ostrzeżeń svelte-check) z gotową poprawką, wynik `cargo audit` |
| ERR-01 | Każdy wariant `ScanError` ma test, który przechodzi przez silnik do FAULT z właściwym kodem i komunikatem | Wzorce 1 i 3: atrapa zdarzeń i prawdziwy wątek skanu |
| ERR-02 | Testy pokazują, że błędny program lub adres spoza zakresu nie powoduje paniki w ścieżce skanu | Wzorzec 4 (fuzz + test tabelaryczny), wzorzec 5 (linty) |
| ERR-03 | Ze stanu FAULT da się wyjść i uruchomić symulację ponownie, co potwierdza test | Wzorzec 3, pułapki 1 i 2 |
| ERR-04 | Gdy nie da się utworzyć wątku skanu, start zwraca błąd, silnik wraca do STOP i można spróbować ponownie | Wzorzec 2: wstrzykiwana funkcja tworząca wątek |
</phase_requirements>

## Summary

Faza jest mała i dobrze ograniczona: prawie cała praca Rust mieści się w `src-tauri/src/plc/engine.rs`. Na kopii `HEAD` (commit `7693f92`) w katalogu scratchpad wykonałem próbnie wszystkie kontrole. Build, vitest (104 testy), `cargo fmt`, clippy i `cargo test` (72 testy) przechodzą. Jedyne odstępstwo od definicji ukończenia to 7 ostrzeżeń svelte-check, które poprawia zmiana samych komentarzy `svelte-ignore`. `cargo audit` zgłasza 5 podatności (informacyjnie, D-03). [VERIFIED: próbny przebieg 2026-12-24]

Prototyp na tej samej kopii pokazał, że interfejs zdarzeń, wstrzykiwana funkcja tworząca wątek i testy FAULT na prawdziwym wątku skanu kompilują się, przechodzą clippy z `-D warnings` i nie zawiodły ani razu w 200 powtórzeniach. Nie są potrzebne żadne nowe zależności. [VERIFIED: prototyp 2026-12-24]

Linty z D-07 są tanie: w produkcyjnym kodzie `engine.rs`, `memory.rs` i `compiler.rs` nie ma ani jednego trafienia, są tylko w modułach testów. [VERIFIED: clippy `--lib` i `--all-targets` z `-W clippy::unwrap_used,expect_used,indexing_slicing`]

**Primary recommendation:** cztery plany wykonywane po kolei: (1) punkt odniesienia i poprawka komentarzy, (2) interfejs `ScanEvents` + naprawa `start()` z testem ERR-04, (3) testy ERR-01 i ERR-03 na prawdziwym wątku, (4) rozszerzony fuzz i linty (ERR-02).

## Project Constraints (from CLAUDE.md)

Źródła: `.claude/CLAUDE.md`, `AGENTS.md`, `.github/instructions/rust.instructions.md`, `~/.claude/CLAUDE.md`.

- Ścieżka skanu nigdy nie panikuje; błędy wracają jako `ScanError` i prowadzą do FAULT. Release ma `panic = "abort"`.
- Arytmetyka sprawdzana (`checked_add`, `checked_mul`), dostęp do pamięci tylko przez akcesory `PlcMemory` z kontrolą zakresu.
- `#![forbid(unsafe_code)]`; bez `unsafe`.
- Nie osłabiać domyślnych ustawień: Modbus na localhost, zapis wyłączony, CSP, minimalne uprawnienia Tauri.
- Każda zmiana semantyki wykonania ma test w Rust (`plc/engine.rs` lub `plc/compiler.rs`); testy deterministyczne (LCG), bez prawdziwego RNG.
- Definicja ukończenia: `npm run build`, `npm run test`, `npm run check` (0 błędów, 0 ostrzeżeń), `cargo fmt --all -- --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test --all-features`.
- Błędy przez `thiserror`, komendy zwracają `CommandResult<T>`; logowanie przez `tracing`.
- Bez zmiany stosu (Tauri 2, Rust, Svelte 5), bez nowych funkcji, zmiany chirurgiczne, bez reformatowania niezwiązanych plików.
- Edycje plików tylko w ramach przepływu GSD.
- Odpowiedzi dla użytkownika po polsku; kod, komendy i komunikaty w oryginale.

## Architectural Responsibility Map

| Capability | Primary Tier | Secondary Tier | Rationale |
|------------|-------------|----------------|-----------|
| Przejście w FAULT z kodem i komunikatem | Silnik skanu (`plc/engine.rs`, `scan_loop`) | Obraz procesu (`PlcMemory::raise_fault`) | `execute_scan` tylko zwraca błąd; stan zmienia pętla |
| Brak paniki przy błędnym programie | Silnik skanu | Kompilator, `PlcMemory` | Kompilator nie sprawdza zakresów adresów, więc robi to czas wykonania |
| Wyjście z FAULT | Silnik skanu (`start`) | UI (przycisk RUN) | `start` kasuje błąd; UI już pozwala kliknąć RUN po FAULT |
| Błąd utworzenia wątku | Silnik skanu (`start`) | Komenda `start_simulation`, store | Komenda i UI już obsługują `Err`; brakuje tylko cofnięcia stanu |
| Zdarzenia `plc://*` | Silnik przez nowy interfejs | Tauri `AppHandle` | D-04 |
| Punkt odniesienia | Narzędzia deweloperskie | `.planning/` | Zapis wyników, bez zmian w aplikacji |

## Standard Stack

### Core

| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| `std::sync::mpsc` | std (rustc 1.97.1) | Atrapa zdarzeń w testach | Bez zależności; `recv_timeout` daje deterministyczne czekanie |
| `std::thread::Builder` | std | Tworzenie wątku skanu (już używane) | `spawn` zwraca `io::Result`, łatwo podstawić błąd |
| clippy | 0.1.97 lokalnie | Linty `unwrap_used`, `expect_used`, `indexing_slicing` | Wbudowane, bez konfiguracji zewnętrznej |

Istniejące `tauri` 2.x, `parking_lot`, `tokio` bez zmian. **Nie dodawać zależności.**

### Alternatives Considered

| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| Wstrzykiwana funkcja tworząca wątek | `Builder::stack_size(ogromny)` | Zależne od platformy (CI to Linux, lokalnie macOS) |
| Własny `ScanEvents` | `tauri::test::mock_app` | Wykluczone przez D-04 |
| Atrybuty `#![deny]` w modułach | `[lints.clippy]` w `Cargo.toml` | Objęłoby cały crate, a `modbus.rs` i inne mają wiele trafień |
| Prawdziwy wątek w testach | Bezpośrednie wywołanie `scan_loop` | Wymaga runtime tokio w teście i omija ustawianie `running` w `start` |

## Package Legitimacy Audit

Faza nie instaluje nowych pakietów, więc bramka legitymacji nie ma zastosowania. `npm ci` i `cargo` pobierają wyłącznie wersje z istniejących lockfile.

**Packages removed due to [SLOP] verdict:** none
**Packages flagged as suspicious [SUS]:** none

## Próbny przebieg kontroli (informacyjnie, to nie jest zapis BASE-01)

Kopia `git archive HEAD` (commit `7693f92`) w scratchpadzie; repozytorium pozostało bez zmian, a kopię po badaniu usunąłem. Oficjalny zapis powstaje w planie 1. [VERIFIED: próbny przebieg 2026-12-24]

| Kontrola | Wynik | Uwagi |
|----------|-------|-------|
| `npm ci` | OK, 96 pakietów | npm 11 ostrzega o niezatwierdzonych skryptach instalacyjnych `esbuild` i `fsevents`; build mimo to działa |
| `npm run build` | OK | Wypisuje te same ostrzeżenia a11y co svelte-check |
| `npm run test` | OK, 12 plików / 104 testy | |
| `npm run check` | **0 błędów, 7 ostrzeżeń** (kod wyjścia 0) | Narusza wymóg 0/0 |
| `cargo fmt --all -- --check` | OK | |
| `cargo clippy --all-targets --all-features -- -D warnings` | OK | |
| `cargo test --all-features` | OK, 72 testy | Działa bez katalogu `dist` |
| `cargo audit` | **kod wyjścia 1**: 5 podatności, 15 ostrzeżeń | Informacyjnie (D-03) |

**Ostrzeżenia svelte-check (drobne, D-02).** Lokalizacje: `LadderElementHost.svelte:121`, `LadderNetwork.svelte:169`, `:247`, `:316`. Istniejące komentarze `svelte-ignore` rozdzielają kody spacją, a nie przecinkiem, lub nie wymieniają właściwego kodu. Po zmianie wyłącznie komentarzy na listę z przecinkami wynik to `0 ERRORS 0 WARNINGS`. Sprawdzone na kopii z listą: `a11y_no_static_element_interactions, a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions`. [VERIFIED: próba na kopii]

**Podatności z `cargo audit`:**

| Advisory | Crate (lock) | Naprawione w |
|----------|--------------|--------------|
| RUSTSEC-2026-0594 | `cookie` 0.18.1 | >= 0.18.3 |
| RUSTSEC-2026-0650 | `serde_json` 1.0.150 | >= 1.0.157 |
| RUSTSEC-2026-0649 | `serde_json` 1.0.150 | >= 1.0.157 |
| RUSTSEC-2026-0659 | `serde_json` 1.0.150 | >= 1.0.156 |
| RUSTSEC-2026-0592 | `url` 2.5.8 | >= 2.5.9 |

CI uruchamia `cargo audit` jako osobne zadanie (`.github/workflows/ci.yml`, job `supply-chain`), więc przy obecnym lockfile to zadanie powinno być czerwone [ASSUMED: nie sprawdzałem przebiegów CI]. Poza zakresem D-03 `npm ci` zgłasza też 9 podatności npm (5 moderate, 3 high, 1 critical). Obie sprawy należy zapisać i zostawić decyzję użytkownikowi.

## Architecture Patterns

### System Architecture Diagram

```
UI (RUN) ──> komenda start_simulation ──> PlcEngine::start(events)
                                             │  running.swap(true)?  ── tak ──> Err(AlreadyRunning)
                                             │  clear_fault, stan RUN
                                             v
                                   start_with(events, spawn)
                                             │  spawn() == Err ──> running=false, stan STOP ──> Err(Spawn)
                                             v
                                   wątek plc-scan-engine ──> scan_loop(events)
                                             │
                          ┌──────────> execute_scan ──> PlcMemory (akcesory z kontrolą zakresu)
                          │                  │
                          │         Ok ──> events.scan_tick + events.memory ──> sleep ──┐
                          │                  │                                          │
                          └──────────────────┼──────────────────────────────────────────┘
                                    Err(ScanError) ──> raise_fault(code, msg)
                                             │          events.scan_tick + events.fault
                                             v
                                   koniec pętli ──> running=false (dopiero teraz)

events: AppHandle (aplikacja, plc://*)  albo  atrapa z kanałem mpsc (testy)
```

### Component Responsibilities

| Plik | Zmiana |
|------|--------|
| `src-tauri/src/plc/engine.rs` | trait `ScanEvents`, `impl` dla `AppHandle`, `start_with`, cofnięcie stanu, testy, `#![deny]` |
| `src-tauri/src/plc/memory.rs` | `#![deny]` + `#[allow]` na `mod tests` |
| `src-tauri/src/plc/compiler.rs` | jak wyżej (zalecane) |
| `src-tauri/src/commands.rs` | bez zmian (`state.engine.start(app)` nadal się kompiluje) |
| `src/features/ladder/components/*.svelte` | tylko komentarze `svelte-ignore` (plan 1) |

**Lista modułów dla D-07 (zalecenie):** `engine.rs`, `memory.rs`, `compiler.rs`. Ostatni nie jest wykonywany co cykl, ale obsługuje błędny program i nie ma trafień poza testami. `modbus*.rs`, `symbols.rs`, `logbuf.rs` nie należą do ścieżki skanu.

### Pattern 1: Interfejs zdarzeń (D-04)

Obecne wywołania do zastąpienia (`engine.rs:204-223`): `app.emit("plc://scan-tick", &tick)`, `app.emit("plc://memory", &snap)`, `app.emit("plc://fault", &tick)`. Nazwy i kolejność zachować (przy błędzie: najpierw `scan-tick`, potem `fault`).

```rust
// Source: prototyp skompilowany i przetestowany 2026-12-24
pub trait ScanEvents: Send + Sync + 'static {
    fn scan_tick(&self, tick: &ScanTickEvent);
    fn memory(&self, snapshot: &MemorySnapshot);
    fn fault(&self, tick: &ScanTickEvent);
}

impl<R: tauri::Runtime> ScanEvents for AppHandle<R> {
    fn scan_tick(&self, tick: &ScanTickEvent) {
        let _ = self.emit("plc://scan-tick", tick);
    }
    fn memory(&self, snapshot: &MemorySnapshot) {
        let _ = self.emit("plc://memory", snapshot);
    }
    fn fault(&self, tick: &ScanTickEvent) {
        let _ = self.emit("plc://fault", tick);
    }
}
```

`scan_loop(self: Arc<Self>, events: impl ScanEvents)`. Import `MemorySnapshot` z `super::memory`.

### Pattern 2: Wstrzykiwane tworzenie wątku (ERR-04)

Dziś (`engine.rs:133-138` i `:169`) `start()` ustawia `running` i RUN przed `spawn`, a `?` po `map_err` niczego nie cofa.

```rust
// Source: prototyp 2026-12-24
type ScanJob = Box<dyn FnOnce() + Send + 'static>;

pub fn start(self: &Arc<Self>, events: impl ScanEvents) -> Result<(), EngineError> {
    self.start_with(events, |job| {
        std::thread::Builder::new()
            .name("plc-scan-engine".into())
            .spawn(job)
            .map(drop)
    })
}

fn start_with(
    self: &Arc<Self>,
    events: impl ScanEvents,
    spawn: impl FnOnce(ScanJob) -> std::io::Result<()>,
) -> Result<(), EngineError> {
    // ... dotychczasowe: swap(running), stop_flag, clear_fault, RUN, budowa `job`
    if let Err(e) = spawn(job) {
        self.running.store(false, Ordering::SeqCst);
        self.memory.set_run_state(PlcRunState::Stop);
        return Err(EngineError::Spawn(e.to_string()));
    }
    info!("PLC scan engine started");
    Ok(())
}
```

Test: `eng.start_with(sink, |_| Err(std::io::Error::other("boom")))`, potem asercje: `Err(EngineError::Spawn(_))`, `!is_running()`, stan `Stop`, a zwykły `start` działa i daje tick. Warto dodać wariant startu ze stanu FAULT.

Użytkownik już dostaje błąd: `commands.rs:143-150` zwraca `CommandResult::err` i wpisuje `START_SIMULATION_FAILED`, a `plc.svelte.ts:226` ustawia `this.message = res.error ?? "start failed"`. Zmiany w UI nie są potrzebne. [VERIFIED: odczyt kodu]

### Pattern 3: Testy FAULT i restartu na prawdziwym wątku (ERR-01, ERR-03)

Definicja błędów, dosłownie (`engine.rs:876-894`): [VERIFIED: src-tauri/src/plc/engine.rs:876-894]

```rust
pub enum ScanError {
    #[error("memory error: {0}")]
    Memory(String),
    #[error("arithmetic overflow")]
    ArithmeticOverflow,
    #[error("divide by zero")]
    DivideByZero,
}
// code(): Memory => 1, ArithmeticOverflow => 2, DivideByZero => 3
```

Komunikat dla adresu spoza zakresu pochodzi z `memory.rs:556-560` (`#[error("address out of range in {area}: {addr}")]`). Dla cewki 5000 prototyp dał: `memory error: address out of range in coil: 5000`, kod 1. [VERIFIED: prototyp]

Stany (`memory.rs:42-47`): `Stop`, `Run`, `Fault`; kody w IR0 to 0, 1, 2 (`memory.rs:360-364`); kod błędu trafia też do IR5 (`memory.rs:416`).

```rust
// Source: prototyp 2026-12-24, w `mod tests` w engine.rs
enum Ev {
    Tick(ScanTickEvent),
    Fault(ScanTickEvent),
}
struct Sink(Sender<Ev>);
impl ScanEvents for Sink {
    fn scan_tick(&self, t: &ScanTickEvent) {
        let _ = self.0.send(Ev::Tick(t.clone()));
    }
    fn memory(&self, _: &MemorySnapshot) {}
    fn fault(&self, t: &ScanTickEvent) {
        let _ = self.0.send(Ev::Fault(t.clone()));
    }
}

const WAIT: Duration = Duration::from_secs(5);

fn next_fault(rx: &Receiver<Ev>) -> ScanTickEvent {
    loop {
        if let Ev::Fault(t) = rx.recv_timeout(WAIT).expect("fault event") {
            return t;
        }
    }
}

fn wait_idle(e: &PlcEngine) {
    let end = Instant::now() + WAIT;
    while e.is_running() {
        assert!(Instant::now() < end, "scan thread did not exit");
        std::thread::yield_now();
    }
}
```

Scenariusz "działający silnik" (kryterium 2): styk `I0` przed elementem powodującym błąd. Start, czekaj na tick ze stanem `Run`, ustaw `I0`, czekaj na zdarzenie fault, sprawdź kod, komunikat, `memory.run_state()`, `memory.fault_code()`. Osobny test dla każdego z trzech wariantów.

Restart (ERR-03): `wait_idle`, zapamiętaj `scan_count`, usuń przyczynę (dzielnik różny od 0, inny operand, albo `load_program` z poprawnym adresem), `start`, sprawdź tick: `run_state == Run`, `fault_code == 0`, `scan_count` większy niż zapamiętany; `stop`, `wait_idle`. Drugi test (D-05): bez usuwania przyczyny silnik wraca do FAULT.

### Pattern 4: Fuzz obejmujący wszystkie elementy (ERR-02, D-06)

`LadderElement` ma 18 wariantów (`compiler.rs:75-178`): `ContactNo`, `ContactNc`, `ContactRising`, `ContactFalling`, `Coil`, `CoilNegated`, `CoilSet`, `CoilReset`, `Ton`, `Tof`, `Rto`, `Ctu`, `Ctd`, `Math`, `Move`, `Compare`, `Wire`, `ParallelGroup`. Obecny fuzz (`engine.rs:1639-1704`) generuje 12; brakuje `ContactFalling`, `CoilNegated`, `Tof`, `Rto`, `Ctd`, `ParallelGroup`, a `or_branches` jest zawsze puste. [VERIFIED: compiler.rs:75-178, engine.rs:1639-1719]

Dodatkowe słabości obecnego testu, które plan powinien usunąć:

- `timer_index` i `counter_index` to `% 40`, więc błąd zakresu T/C (limit 256, `memory.rs:36-37`) nigdy nie występuje.
- `CmpOp` jest zawsze `Lt`.
- `let Ok(compiled) = compile(prog) else { continue; }` po cichu pomija programy.
- Losowane adresy często wypadają poza zakres, a pierwszy błąd przerywa skan (`?`), więc dalsze elementy często się nie wykonują.

Zalecana budowa:

1. `fn kind_index(el: &LadderElement) -> usize` z `match` **bez** ramienia `_`: nowy wariant przestanie się kompilować w teście.
2. Generator `% 18`; `ParallelGroup` rekurencyjnie z limitem głębokości (np. 2) i niepustymi gałęziami; `or_branches` 0-3 niepustych gałęzi.
3. Adresy głównie w zakresie, plus granice: ostatni poprawny, pierwszy niepoprawny, `u16::MAX`. Zakresy: 4096 (Q, I, R, M, MR), 1024 (IR). `bit` także powyżej 15, `preset` także 0.
4. Zmieniać wejścia między skanami (zbocza i liczniki).
5. Asercje końcowe (ziarno stałe, więc stabilne): każdy rodzaj elementu wystąpił w programie, którego skan zwrócił `Ok`; każdy z trzech wariantów `ScanError` wystąpił; żaden program nie został pominięty.

Obok fuzz warto dać test tabelaryczny: dla każdego elementu z adresem, dla każdego pola adresu (`address`, `done_address`, `reset_address`, `load_address`, `a`, `b`, `dest`, `source`) wartość spoza zakresu daje `ScanError::Memory`. Element musi mieć zasilanie: `Math`, `Move` i `CoilReset` bez zasilania w ogóle nie dotykają adresu i skan kończy się `Ok` (`engine.rs:382-390`, `:553`, `:582`). To nie jest błąd do naprawy w tej fazie, ale test musi to uwzględnić. [VERIFIED: odczyt kodu]

### Pattern 5: Linty w modułach (D-07)

```rust
// po nagłówku //! modułu
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]
mod tests { /* ... */ }
```

`deny` (nie `forbid`), żeby `allow` w testach działał. Nadpisanie sprawdzone `clippy-driver` na małym pliku. Egzekwuje to istniejąca komenda clippy (lokalnie i w CI), bez zmian w CI. [VERIFIED: clippy-driver 2026-12-24]

Te linty nie wykrywają wszystkich źródeł paniki (np. dzielenia przez zero, przepełnienia, `panic!`). Arytmetykę nadal pilnują `checked_*`, a fuzz działa w profilu z włączoną kontrolą przepełnień [ASSUMED: domyślne `overflow-checks` profilu dev/test].

### Anti-Patterns to Avoid

- **`sleep` w testach zamiast `recv_timeout`:** niestabilne i wolne.
- **Testy w `src-tauri/tests/`:** `mod plc;` jest prywatne (`lib.rs:9`), więc się nie skompilują. Testy muszą być w `mod tests` w module. Nie upubliczniać modułu tylko dla testów. [VERIFIED: próba, błąd E0603]
- **`catch_unwind` jako zabezpieczenie:** release ma `panic = "abort"`.
- **Przenoszenie `clear_fault` za `spawn`:** wątek mógłby zgłosić FAULT, zanim `start` go skasuje.
- **Zmiana zachowania Q przy FAULT/STOP:** faza 2.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Atrapa Tauri | Udawany `AppHandle` | Trait `ScanEvents` | D-04; trzy metody wystarczą |
| Czekanie na zdarzenie | Własna pętla z flagami | `mpsc` + `recv_timeout` | Gotowy limit czasu |
| Losowość w fuzz | Nowy crate (`proptest`, `rand`) | Istniejący LCG | Reguła o testach deterministycznych, brak nowych zależności |
| Wykrywanie `unwrap`/indeksowania | grep w CI | Linty clippy | Działa już w istniejącej kontroli |

**Key insight:** wszystkie potrzebne narzędzia są w std i clippy; problemem jest tylko brak szwu w `start`/`scan_loop`.

## Common Pitfalls

### Pitfall 1: `running` jest jeszcze `true` po zdarzeniu fault
**What goes wrong:** natychmiastowy `start` w teście zwraca `AlreadyRunning`, test bywa niestabilny.
**Why it happens:** `running.store(false)` następuje po wyjściu z `scan_loop` (`engine.rs:162-163`), a stan FAULT i zdarzenia są wysyłane wcześniej.
**How to avoid:** `wait_idle` przed restartem. Koniec kanału (rozłączenie) też nie wystarcza, bo atrapa jest usuwana przed `store`.
**Warning signs:** `engine already running` w sporadycznych przebiegach.

### Pitfall 2: Licznik skanów
**What goes wrong:** asercja `scan_count > 0` po restarcie przechodzi nawet bez nowego skanu.
**Why it happens:** `start` nie zeruje `scan_count`, a nieudany skan go nie zwiększa (`?` przed `increment_scan`).
**How to avoid:** porównywać z wartością zapamiętaną po FAULT.

### Pitfall 3: `npm run check` kończy się kodem 0 mimo ostrzeżeń
**What goes wrong:** weryfikacja po kodzie wyjścia uzna BASE-01 za zielony.
**How to avoid:** sprawdzać w wyjściu `0 ERRORS 0 WARNINGS`. CI też tego dziś nie wymusza.

### Pitfall 4: `cargo audit` kończy się kodem 1
**What goes wrong:** skrypt z `set -e` przerwie zbieranie wyników.
**How to avoid:** uruchamiać osobno i zapisać wynik; to informacja (D-03).

### Pitfall 5: Nieudany start kasuje wcześniejszy błąd
**What goes wrong:** po FAULT i nieudanym starcie stan to STOP z kodem 0; informacja o poprzednim błędzie znika z pamięci (zostaje w logach).
**How to avoid:** przyjąć to (kryterium 5 wymaga STOP) i ewentualnie sprawdzić w teście jako zachowanie zamierzone. Patrz Open Questions.

### Pitfall 6: Wymuszanie błędu wątku sztuczkami
**What goes wrong:** nazwa wątku z bajtem NUL powoduje panikę zamiast `Err`, a ogromny stos zachowuje się różnie na platformach. [ASSUMED]
**How to avoid:** wstrzykiwana funkcja (wzorzec 2).

## Code Examples

Zweryfikowane przykłady są w sekcji Architecture Patterns (wzorce 1-3 pochodzą z prototypu, 5 sprawdzony `clippy-driver`). Wzorzec 4 to projekt testu, nie był prototypowany.

## State of the Art

Nie dotyczy: faza korzysta wyłącznie ze stabilnych elementów std i istniejących narzędzi.

## Assumptions Log

| # | Claim | Section | Risk if Wrong |
|---|-------|---------|---------------|
| A1 | Zadanie CI `supply-chain` jest czerwone przy obecnym lockfile (przebiegów nie sprawdzałem) | Próbny przebieg | Niskie, informacyjne |
| A2 | Profil testowy ma włączone `overflow-checks` | Pattern 5 | Niskie; `Cargo.toml` tego nie wyłącza |
| A3 | NUL w nazwie wątku daje panikę, a ogromny stos zależy od platformy | Pitfall 6 | Brak; zalecane rozwiązanie tego unika |
| A4 | Wynik lokalny na Node 26.15.1 jest taki sam jak w CI na Node 20 | Environment | Średnie; CI może pokazać różnicę |
| A5 | Tauri IPC parsuje argumenty do `serde_json::Value` wyłącznie z danych własnego frontendu | Security Domain | Niskie; dotyczy poza zakresem |

## Open Questions (RESOLVED)

1. **Czy aktualizować zależności zgłoszone przez `cargo audit` (i npm)?**
   - What we know: 5 podatności z dostępnymi poprawkami; D-03 każe tylko spisać.
   - What's unclear: czy użytkownik uzna to za większy błąd do naprawy w tej fazie (D-02).
   - Recommendation: plan 1 zapisuje listę i pyta użytkownika; domyślnie bez aktualizacji.
   - **RESOLVED:** w tej fazie bez aktualizacji zależności (D-03: wynik `cargo audit` jest informacyjny). Zapis BASE-01 wymienia podatności i podaje je użytkownikowi do rozstrzygnięcia (D-02).

2. **Czy po nieudanym starcie ze stanu FAULT przywracać poprzedni błąd?**
   - What we know: kryterium 5 mówi "STOP (nie w RUN)".
   - Recommendation: nie przywracać; zostawić STOP.
   - **RESOLVED:** przyjęta rekomendacja: STOP, bez przywracania poprzedniego błędu (kryterium 5).

3. **Błąd budowy runtime tokio w wątku (`engine.rs:149-160`, kod 100).**
   - What we know: to osobna ścieżka po udanym `spawn`, nie wysyła zdarzeń do UI, nie jest wariantem `ScanError`.
   - Recommendation: poza ERR-01..04; nie testować, ewentualnie odnotować.
   - **RESOLVED:** poza zakresem fazy 1.

4. **`stop()` i natychmiastowy `start()`** może dać `simulation already running`, bo wątek śpi do końca cyklu (maks. 100 ms). Poza zakresem fazy 1; istotne przy fazie 2 (SAFE-02).
   - **RESOLVED:** odłożone do fazy 2.

## Environment Availability

| Dependency | Required By | Available | Version | Fallback |
|------------|------------|-----------|---------|----------|
| Node.js | build, vitest, svelte-check | ✓ | 26.15.1 (nvm ma też 24.x; brak 20 z CI) | — |
| npm | `npm ci` | ✓ | 11.21.3 | — |
| rustc / cargo | testy Rust | ✓ | 1.97.1 (CI: stable) | — |
| clippy / rustfmt | kontrole | ✓ | 0.1.97 / 1.9.0 | — |
| cargo-audit | BASE-01 | ✓ | 0.22.2 | — |
| cargo-llvm-cov | tylko CI | ✗ | — | nie instalować (D-03) |
| Xcode CLT | kompilacja Tauri | ✓ | `/Library/Developer/CommandLineTools` | — |
| `node_modules`, `src-tauri/target`, `dist` | kontrole | ✗ | — | `npm ci` i pierwsza kompilacja w planie 1 |
| Miejsce na dysku | `target` | ✓ | 34 GB wolne; próbny `target` zajął 2,7 GB | — |

**Missing dependencies with no fallback:** brak.

## Validation Architecture

### Test Framework
| Property | Value |
|----------|-------|
| Framework | wbudowany `cargo test` (testy w modułach); Vitest 4.1.10 dla frontendu |
| Config file | `src-tauri/Cargo.toml`, `vitest.config.ts` |
| Quick run command | `cd src-tauri && cargo test --all-features plc::engine` |
| Full suite command | `npm run build && npm run test && npm run check && cd src-tauri && cargo fmt --all -- --check && cargo clippy --all-targets --all-features -- -D warnings && cargo test --all-features` |

### Phase Requirements → Test Map
| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| BASE-01 | sześć kontroli zielonych, zapis wyników | smoke | full suite + `cargo audit` osobno | komendy ✅, zapis ❌ (np. `01-BASELINE.md` w katalogu fazy) |
| ERR-01 | FAULT z kodem 1 / 2 / 3 i komunikatem | integracja w module (wątek) | `cargo test --all-features faults_engine` | ❌ nowe testy w `engine.rs` |
| ERR-02 | brak paniki dla 18 rodzajów elementów | fuzz + tabelaryczny | `cargo test --all-features -- fuzz_scan out_of_range` | ⚠️ fuzz istnieje, niepełny |
| ERR-03 | restart z FAULT; powrót do FAULT, gdy przyczyna została | integracja w module | `cargo test --all-features restart` | ❌ |
| ERR-04 | błąd spawn daje `Err`, STOP, kolejny start działa | jednostkowy | `cargo test --all-features spawn` | ❌ |

Filtry nazw są propozycją; planner ustala nazwy testów i dopasowuje komendy. Komendy `cargo` uruchamiać w `src-tauri/`.

### Sampling Rate
- **Per task commit:** quick run + clippy
- **Per wave merge:** full suite
- **Phase gate:** full suite zielony (svelte-check `0 ERRORS 0 WARNINGS`) przed `/gsd:verify-work`

### Wave 0 Gaps
- [ ] Trait `ScanEvents` i `start_with` w `engine.rs`: bez nich testów ERR-01, ERR-03, ERR-04 nie da się napisać (plan 2, po BASE-01)
- [ ] Pomocniki `Sink`, `next_tick`, `next_fault`, `wait_idle` w `mod tests`
- Instalacja frameworka: niepotrzebna (tylko `npm ci`)

## Security Domain

### Applicable ASVS Categories

| ASVS Category | Applies | Standard Control |
|---------------|---------|-----------------|
| V2 Authentication | no | aplikacja lokalna |
| V3 Session Management | no | — |
| V4 Access Control | no (bez zmian) | bramka zapisu Modbus zostaje |
| V5 Input Validation | yes | typowany `serde`, kompilator, akcesory `PlcMemory` z kontrolą zakresu |
| V6 Cryptography | no | hash programu i łańcuch audytu bez zmian |

### Known Threat Patterns for Rust/Tauri scan engine

| Pattern | STRIDE | Standard Mitigation |
|---------|--------|---------------------|
| Program z adresem lub indeksem T/C spoza zakresu | Denial of Service | `ScanError::Memory` → FAULT; test tabelaryczny i fuzz |
| Przepełnienie, dzielenie przez zero | Denial of Service | `checked_*`, `ScanError` |
| Głęboko zagnieżdżony JSON programu | Denial of Service | limit rekurcji serde_json: 5000 zagnieżdżonych grup dało `recursion limit exceeded` |
| Panika od indeksowania dodana w przyszłości | Denial of Service | linty D-07 |

Sprawdziłem też payload z RUSTSEC-2026-0650 (funkcja `raw_value` jest w drzewie zależności włączona): parsowanie do typowanego `LadderProgram`, czyli droga `import_program_json`, nie przepełniło stosu dla payloadu umieszczonego w nieznanym polu i w `metadata`. To próba trzech miejsc, nie dowód, że aplikacja nie jest podatna. [VERIFIED: próba na kopii]

## Sources

### Primary (HIGH confidence)
- Kod repozytorium na `7693f92`: `plc/engine.rs`, `plc/memory.rs`, `plc/compiler.rs` (linie 1-760), `commands.rs` (1-380), `lib.rs`, `tauri.conf.json`, `ci.yml`, fragmenty store i `App.svelte`
- Próbne przebiegi kontroli i prototyp na kopii w scratchpadzie, 2026-12-24
- RustSec advisory-db, `RUSTSEC-2026-0650` (https://github.com/rustsec/advisory-db)

### Secondary (MEDIUM confidence)
- brak

### Tertiary (LOW confidence)
- pozycje z Assumptions Log

Badanie nie wymagało wyszukiwania w sieci ani dokumentacji bibliotek; fakty sprawdzone kompilacją i uruchomieniem.

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH - bez nowych zależności
- Architecture: HIGH - szew i testy sprawdzone prototypem (poza projektem fuzz)
- Pitfalls: HIGH - wynikają z odczytu kodu i przebiegów

**Research date:** 2026-12-24
**Valid until:** 2027-01-23 (wynik `cargo audit` może się zmienić w każdej chwili)
