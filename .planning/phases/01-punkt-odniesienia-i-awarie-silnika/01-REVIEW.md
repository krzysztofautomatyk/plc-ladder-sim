---
phase: 01-punkt-odniesienia-i-awarie-silnika
reviewed: 2026-12-24T06:20:50Z
depth: standard
files_reviewed: 5
files_reviewed_list:
  - src-tauri/src/plc/engine.rs
  - src-tauri/src/plc/memory.rs
  - src-tauri/src/plc/compiler.rs
  - src/features/ladder/components/LadderElementHost.svelte
  - src/features/ladder/components/LadderNetwork.svelte
findings:
  critical: 1
  warning: 3
  info: 5
  total: 9
  necessity: 0
status: issues_found
---

# Faza 1: raport z przeglądu kodu

**Przejrzano:** 2026-12-24T06:20:50Z
**Głębokość:** standard
**Liczba plików:** 5
**Status:** issues_found

## Summary

Przegląd objął zmiany fazy (`git diff 64820c2 HEAD`) i pełną treść pięciu plików. Dla cyklu życia wątku skanu sprawdziłem też wywołujących w `commands.rs`, `plc.svelte.ts` i `App.svelte`.

Nie znalazłem regresji w kodzie produkcyjnym wprowadzonym przez fazę:

- Seam `ScanEvents` zachowuje nazwy zdarzeń, ładunki i ich kolejność.
- Zwolnienie `running` po nieudanym spawnie i po wyjściu z pętli jest w dobrej kolejności.
- Czekanie do 500 ms na głównym wątku nie zakleszcza się z `emit` ze skanu: `tauri-runtime-wry` z wątku innego niż główny tylko kolejkuje wiadomość (`send_user_message`).
- W `memory.rs` i `compiler.rs` doszły wyłącznie atrybuty lintów. W obu komponentach Svelte zmieniły się wyłącznie komentarze `svelte-ignore`.

Najpoważniejszy problem jest zastany, nie pochodzi z tej fazy: po STOP interfejs zwykle zostaje w stanie "działa" (CR-01). W testach część nowych gwarancji cyklu życia nie jest chroniona: trzy celowe regresje w kodzie silnika przeszły przez wszystkie testy (WR-01).

Testy mutacyjne i próby uruchamiałem na kopii repozytorium w katalogu tymczasowym (`cargo test --lib -- engine::`, 33 testy bazowe). Plików źródłowych w repozytorium nie zmieniałem. Aplikacji z interfejsem nie uruchamiałem.

## Narrative Findings (AI reviewer)

## Critical Issues

### CR-01: Po STOP interfejs dostaje `running: true` i nie dostaje już żadnej aktualizacji

**File:** `src-tauri/src/plc/engine.rs:144-164`, `src-tauri/src/plc/engine.rs:248-253` (skutek: `src-tauri/src/commands.rs:157-167`, `src/app/App.svelte:29`, `src/shared/stores/plc.svelte.ts:230-235`)

**Issue:** Błąd zastany (zachowanie po STOP było takie samo w `64820c2`). `stop()` tylko ustawia flagę. Wątek skanu śpi jeszcze do końca cyklu (do 100 ms), a `stop_simulation` od razu buduje odpowiedź przez `current_status`, więc zwraca `running: true` razem z `run_state: stop`.

Próba na silniku (cykl 20 ms, `stop()` w trakcie uśpienia) dała: `running=true state=Stop restart=Err(AlreadyRunning) ticks_after_stop=0`.

Po wyjściu z pętli nie jest wysyłane żadne zdarzenie, a `get_status` jest wołane tylko w `init()`. Skutki, wynikające z kodu interfejsu:

- `App.svelte:29` liczy `running` jako `runState === "run" || status.running === true`, więc przycisk RUN zostaje wyłączony, a STOP włączony.
- `LadderEditor` nadal rysuje szyny zasilania jako aktywne (`online`), choć symulacja stoi.
- Odblokowuje to dopiero drugie kliknięcie STOP.

Zdarza się to zawsze, gdy wątek nie zdąży wyjść między `stop()` a odczytem `running`. SAFE-05 (faza 2) opisuje tylko odrzucone RUN, nie ten zawieszony stan interfejsu.

**Fix:** Czekać (z tym samym limitem) także na wątek, któremu kazano się zatrzymać. Sprawdziłem na kopii: z tą zmianą przechodzą wszystkie dotychczasowe testy i test `assert!(!eng.is_running())` zaraz po `stop()`, który bez niej nie przechodzi.

```rust
fn wait_for_exiting_thread(&self) {
    let deadline = Instant::now() + FAULT_EXIT_LIMIT;
    while self.running.load(Ordering::SeqCst)
        && (self.stop_flag.load(Ordering::SeqCst)
            || self.memory.run_state() == PlcRunState::Fault)
        && Instant::now() < deadline
    {
        std::thread::sleep(Duration::from_millis(1));
    }
}
```

Trzeba przy tym poprawić komentarz "Only FAULT is waited for" i nazwę stałej. Zmiana zamyka również SAFE-05.

## Warnings

### WR-01: Testy nie wykrywają usunięcia części nowych gwarancji cyklu życia

**File:** `src-tauri/src/plc/engine.rs:1198-1248` (chroniony kod: `engine.rs:158-159`, `engine.rs:200`, `engine.rs:204`, `engine.rs:229-234`)

**Issue:** Cztery celowe regresje przeszły przez wszystkie 33 testy `engine::`:

| Mutacja | Wynik |
|---|---|
| Usunięte czekanie w `is_running` | wykryta (`start_right_after_fault_event_returns_to_run`) |
| Usunięte czekanie w `start_with` (linia 200) | **niewykryta** |
| Czekanie w każdym stanie, nie tylko FAULT | **niewykryta** |
| `running` zwalniane przed ustawieniem STOP | **niewykryta** |
| `start` nie zeruje `stop_flag` (kod zastany) | **niewykryta** |

Linii 200 nie chroni żaden test, bo `start_right_after_fault_event_returns_to_run` woła najpierw `is_running()`, które czeka za nią, a `start_after_fault_is_rejected_when_thread_hangs` oczekuje odrzucenia również bez czekania. Brak zerowania `stop_flag` oznaczałby, że RUN po STOP zwraca sukces i natychmiast się kończy; żaden test nie robi sekwencji start, stop, start.

**Fix:** Dodać dwa testy. Sprawdziłem, że przechodzą na obecnym kodzie i że każdy z nich wykrywa swoją mutację.

```rust
#[test]
fn start_alone_waits_for_faulted_thread() {
    let (mem, eng, release) = held_in_fault();
    mem.set_holding(1, 2).unwrap();
    let releaser = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(50));
        release.send(()).unwrap();
    });

    let (tx, rx) = channel();
    eng.start(Sink(tx)).unwrap();
    releaser.join().unwrap();
    assert_eq!(next_tick(&rx).run_state, PlcRunState::Run);

    eng.stop();
    wait_idle(&eng);
}

#[test]
fn run_after_stop_scans_again() {
    let (mem, eng) = divide_by_zero_engine();
    let (tx, rx) = channel();
    eng.start(Sink(tx)).unwrap();
    next_tick(&rx);
    eng.stop();
    wait_idle(&eng);

    let (tx, rx) = channel();
    eng.start(Sink(tx)).unwrap();
    let first = next_tick(&rx).scan_count;
    assert!(next_tick(&rx).scan_count > first);
    assert_eq!(mem.run_state(), PlcRunState::Run);
    eng.stop();
    wait_idle(&eng);
}
```

Warunek "tylko FAULT" przestaje obowiązywać po poprawce CR-01. Kolejność z linii 229-234 ma znaczenie wyłącznie w wąskim wyścigu z `stop()`, więc bez dodatkowego seamu nie da się jej sprawdzić deterministycznie; wtedy warto to zapisać w komentarzu zamiast uznawać za pokryte.

Osobna uwaga o czasie: `start_right_after_fault_event_returns_to_run` opiera się na oknie 50 ms (linia 1221). Gdyby wątek restartujący został wstrzymany na dłużej między `entered_tx.send` a `is_running`, test przejdzie mimo regresji. Ryzyko jest małe i dotyczy tylko fałszywego sukcesu.

### WR-02: Błąd budowy runtime przechodzi w FAULT bez żadnego zdarzenia

**File:** `src-tauri/src/plc/engine.rs:215-226`

**Issue:** Błąd zastany, teraz w przebudowanym `job`. `start()` zwraca już `Ok`, audyt zapisuje `START_SIMULATION`, a wątek może potem wywołać `raise_fault(100, ...)` i wyjść bez `scan_tick` i `fault`. Jeśli odpowiedź komendy zdążyła powstać wcześniej, interfejs pokazuje RUN, choć silnik jest w FAULT i nic już nie zaktualizuje stanu. To przeczy zasadzie, że błąd nie przechodzi po cichu.

**Fix:** `events` jest dostępne w domknięciu, więc wysłać te same zdarzenia co przy błędzie skanu:

```rust
Err(e) => {
    error!(error = %e, "failed to build engine runtime");
    let message = format!("runtime: {e}");
    engine.memory.raise_fault(100, message.clone());
    let tick = ScanTickEvent {
        scan_count: engine.memory.scan_count(),
        last_scan_us: engine.memory.last_scan_us(),
        cycle_ms: engine.memory.cycle_ms(),
        run_state: PlcRunState::Fault,
        active_elements: Vec::new(),
        active_rungs: Vec::new(),
        fault_code: 100,
        fault_message: message,
    };
    events.scan_tick(&tick);
    events.fault(&tick);
    engine.running.store(false, Ordering::SeqCst);
    return;
}
```

### WR-03: `stop()` może nadpisać FAULT stanem STOP

**File:** `src-tauri/src/plc/engine.rs:248-253`

**Issue:** Błąd zastany. `run_state() == Run` i `set_run_state(Stop)` to dwie osobne blokady. Jeśli wątek skanu wykona `raise_fault` między nimi, FAULT znika: stan to STOP, a `fault_code` i komunikat zostają. Interfejs mógł już dostać zdarzenie FAULT, a `is_running` przestaje czekać na ten wątek. Okno jest bardzo wąskie; wniosek z analizy kodu, nie odtworzyłem go.

**Fix:** Zrobić przejście atomowo w `PlcMemory`. Blokadę `run_state` trzeba zwolnić przed zapisem IR0, bo `snapshot()` trzyma `input_registers` i dopiero wtedy czyta `run_state` (odwrotna kolejność groziłaby zakleszczeniem).

```rust
pub fn stop_if_running(&self) {
    {
        let mut state = self.run_state.write();
        if *state != PlcRunState::Run {
            return;
        }
        *state = PlcRunState::Stop;
    }
    let _ = self.set_input_reg(0, 0);
}
```

Tej samej metody użyć w liniach 231-233. IR0 może wtedy jeszcze chwilowo rozminąć się ze stanem; pełne domknięcie wymaga aktualizowania obu pod jedną, spójną kolejnością blokad.

## Info

### IN-01: Przekroczenie limitu czekania jest ciche, a ostrzeżenie w `ScanEvents` jest niepełne

**File:** `src-tauri/src/plc/engine.rs:40-41`, `src-tauri/src/plc/engine.rs:156-164`, `src-tauri/src/plc/engine.rs:200-203`

**Issue:** Gdy wątek po FAULT nie wyjdzie w 500 ms, nie powstaje żaden wpis w logu, a RUN zwraca "already running" przy stanie FAULT. Komentarz traitu zabrania tylko `is_running`, tymczasem `start` też czeka: wywołany z `fault()` zablokowałby wątek na 500 ms i zwrócił `AlreadyRunning`.

**Fix:** Dodać `warn!` po upływie limitu i wymienić w komentarzu również `start`.

### IN-02: Nieudany start po FAULT kasuje diagnostykę błędu, a interfejs dalej pokazuje FAULT

**File:** `src-tauri/src/plc/engine.rs:204-206`, `src-tauri/src/plc/engine.rs:237-242` (test: `engine.rs:1121-1140`)

**Issue:** `clear_fault()` działa przed próbą utworzenia wątku, więc po nieudanym spawnie znikają kod i komunikat poprzedniego błędu. Test utrwala to zachowanie. `plc.start()` przy porażce nie odświeża `status`, więc interfejs nadal pokazuje FAULT, a backend jest w STOP.

**Fix:** Do decyzji: albo zachować i przywrócić poprzedni błąd w ścieżce nieudanego spawnu, albo odświeżać status w `plc.start()` po błędzie.

### IN-03: Komentarz testu zepsutego bytecode opisuje nieistniejącą ścieżkę

**File:** `src-tauri/src/plc/engine.rs:2807-2808`, `src-tauri/src/plc/engine.rs:2856`

**Issue:** Komentarze twierdzą, że instrukcje z pliku użytkownika trafiają do silnika w dowolnej kolejności ("The same way a user's file gets in"). Komenda `import_program_bytecode` kompiluje program od nowa ze źródła (`commands.rs:328-329`) i odrzuca instrukcje z pliku. Test ma wartość jako obrona w głąb, ale uzasadnienie wprowadza w błąd.

**Fix:** Napisać, że test sprawdza odporność publicznego API `import_bytecode` i `load_program`, a aplikacja rekompiluje źródło.

### IN-04: Wyciszone ostrzeżenia a11y zasłaniają brak obsługi klawiaturą, część wyciszeń jest martwa

**File:** `src/features/ladder/components/LadderNetwork.svelte:246-259`, `src/features/ladder/components/LadderNetwork.svelte:315-324`, `src/features/ladder/components/LadderElementHost.svelte:96`, `src/features/ladder/components/LadderElementHost.svelte:120`

**Issue:** Gałąź OR i gałąź grupy równoległej da się wybrać jako cel wstawiania tylko myszą (luka zastana, faza rozszerzyła wyciszenia). W `LadderElementHost.svelte:96` komentarz bez przecinków stoi nad elementem z `role="button"` i `onkeydown`, więc nie ma czego wyciszać. W linii 120 kod `a11y_no_static_element_interactions` jest zbędny, bo element ma `role="group"`.

**Fix:** Dodać do wierszy gałęzi przycisk wyboru lub `tabindex` z obsługą Enter/Space i usunąć zbędne wyciszenia.

### IN-05: Nieużywany prop `onChange` w `LadderElementHost`

**File:** `src/features/ladder/components/LadderElementHost.svelte:30`

**Issue:** `onChange` jest wymagany w `Props`, przekazywany z trzech miejsc w `LadderNetwork.svelte`, ale nie jest destrukturyzowany ani wywoływany. Kod zastany.

**Fix:** Usunąć prop i jego przekazywanie (oraz `onChangeElement`/`onChangeOrElement`, jeśli nie mają innego użycia).

---

_Reviewed: 2026-12-24T06:20:50Z_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: standard_
