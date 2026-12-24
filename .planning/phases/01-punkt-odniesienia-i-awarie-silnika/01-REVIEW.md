---
phase: 01-punkt-odniesienia-i-awarie-silnika
reviewed: 2026-12-24T13:30:06Z
depth: standard
files_reviewed: 5
files_reviewed_list:
  - src-tauri/src/plc/engine.rs
  - src-tauri/src/plc/compiler.rs
  - src-tauri/src/plc/memory.rs
  - src/features/ladder/components/LadderElementHost.svelte
  - src/features/ladder/components/LadderNetwork.svelte
findings:
  critical: 5
  warning: 12
  info: 9
  total: 26
  necessity: 0
status: issues_found
---

# Faza 1: raport z przeglądu kodu (ponowny)

**Przejrzano:** 2026-12-24T13:30:06Z
**Głębokość:** standard
**Liczba plików:** 5
**Status:** issues_found

## Summary

Przegląd objął pełną treść pięciu plików i wywołujących tam, gdzie zależało od nich zachowanie (`commands.rs`, `plc.svelte.ts`, `ladderEdit.ts`, `ladderMove.ts`, `ladderLayout.ts`, `memoryRead.ts`, definicje elementów).

Najpoważniejsze są cztery nowe znaleziska, których poprzedni przegląd nie zgłosił. Wszystkie dotyczą wykonania lub monitoringu i żadne nie kończy się błędem ani FAULT:

- bloki w gałęzi równoległej wykonują się przy fałszywym zasilaniu (CR-02),
- MOVE, MATH i CMP gubią numer bitu i nadpisują całe słowo (CR-03),
- dwa TON wstawione z palety dzielą jeden timer (CR-04),
- po FAULT interfejs pokazuje nieaktualne wyjścia (CR-05).

Żadne z nich nie wynika ze zmian od poprzedniego raportu.

Próby uruchamiałem na kopii `src-tauri` w katalogu tymczasowym (testy sondujące dopisane do `engine.rs`). Potwierdziły CR-01 do CR-05, WR-01, WR-04 i WR-06. Pozostałe znaleziska wynikają z czytania kodu. Aplikacji z interfejsem nie uruchamiałem. `npm run check` daje 0 błędów i 0 ostrzeżeń. Plików źródłowych nie zmieniałem.

### Status poprzednich znalezisk

| ID | Status | Uwagi |
|----|--------|-------|
| CR-01 | nadal występuje | odłożone do fazy 2 (SAFE-06) |
| WR-01 | częściowo naprawione | `267bcb4` pokrył kolejność zwalniania `running`; trzy inne mutacje nadal przechodzą |
| WR-02 | nadal występuje | odłożone do fazy 2 (SAFE-07) |
| WR-03 | nadal występuje | |
| IN-01 | nadal występuje | |
| IN-02 | nadal występuje | |
| IN-03 | nadal występuje | |
| IN-04 | **naprawione** | `2577ac3` dodał przyciski `.branch-sel` dla gałęzi OR i równoległych (`LadderNetwork.svelte:260-270`, `336-346`); `7eccfd3` usunął martwe wyciszenia a11y w `LadderElementHost.svelte` |
| IN-05 | nadal występuje | |

Od poprzedniego raportu zmienił się też `engine.rs` (`267bcb4`: wydzielone `finish_scan_thread` i nowy test). W `compiler.rs` i `memory.rs` zmieniły się tylko wyrażenia w testach (`is_multiple_of`).

### Poza zakresem plików (nie liczone)

`plc.svelte.ts:221-230`: `start()` ignoruje wynik `pushProgram()`. Gdy kompilacja się nie powiedzie (np. pusty network, `CompileError::EmptyRung` z `compiler.rs:395-397`), komunikat błędu zostaje nadpisany przez "Simulation RUN", a silnik wykonuje poprzedni program. To cichy błąd o skutkach porównywalnych z Critical i warto go zapisać osobno.

## Narrative Findings (AI reviewer)

## Critical Issues

### CR-01: Po STOP interfejs dostaje `running: true` i nie dostaje już żadnej aktualizacji

**File:** `src-tauri/src/plc/engine.rs:144-164`, `src-tauri/src/plc/engine.rs:254-259` (skutek: `src-tauri/src/commands.rs` `stop_simulation`, `src/app/App.svelte:29`, `src/shared/stores/plc.svelte.ts:232-242`)

**Issue:** `stop()` tylko ustawia flagę. Wątek skanu śpi jeszcze do końca cyklu (do 100 ms), a `stop_simulation` od razu buduje odpowiedź przez `current_status`, więc zwraca `running: true` razem z `run_state: stop`. Sonda na obecnym kodzie (cykle 5 i 20 ms): `run_state=Stop is_running=true`.

Po wyjściu z pętli nie ma żadnego zdarzenia, a `get_status` jest wołane tylko w `init()`. RUN zostaje wyłączony, a `LadderEditor` rysuje szyny jako aktywne do drugiego kliknięcia STOP.

**Fix:** Czekać (z tym samym limitem) także na wątek, któremu kazano się zatrzymać.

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

### CR-02: Bloki w gałęzi równoległej wykonują się, choć do grupy nie dochodzi zasilanie

**File:** `src-tauri/src/plc/engine.rs:368-382` (kompilacja: `src-tauri/src/plc/compiler.rs:616-632`)

**Issue:** `OrBegin` i `OrAlt` ustawiają `power = true`, a zasilanie wchodzące do grupy jest mnożone dopiero w `OrEnd`. Dla samych styków wynik jest ten sam. TON, TOF, RTO, CTU, CTD, MOVE i MATH w gałęzi działają jednak tak, jakby były podłączone wprost do lewej szyny.

Interfejs pozwala je tam umieścić (`plc.svelte.ts:1006-1018`, przesunięcie przez `ladderMove.ts` `enterParallel`).

Sonda: `I0 AND (MOVE R0→R1 ∥ TON→Q5)` przy `I0=0` dała `R1=77` i `Q5=true`. Wyjście załącza się przy otwartym styku blokującym.

Ten sam błąd fałszuje monitoring także dla samych styków: przy `I0=0, I1=1` silnik zgłasza `i1` jako aktywny, więc `nodeConducts` (`LadderNetwork.svelte:150-155`) rysuje zielone zasilanie za grupą aż do cewki, która jest wyłączona.

**Fix:** Gałąź ma startować z zasilaniem wchodzącym. Sprawdziłem na kopii: sonda daje `R1=0`, `Q5=false`, a `cargo test --all-features` przechodzi (128 testów razem z sondami).

```rust
Instruction::OrBegin => {
    or_stack.push((power, or_accum));
    or_accum = false;
}
Instruction::OrAlt => {
    or_accum |= power;
    power = or_stack.last().is_none_or(|&(incoming, _)| incoming);
}
Instruction::OrEnd => {
    or_accum |= power;
    let (_, outer_accum) = or_stack.pop().unwrap_or((true, false));
    power = or_accum;
    or_accum = outer_accum;
}
```

Do tego test w Rust z blokiem w gałęzi przy fałszywym zasilaniu.

### CR-03: MOVE, MATH i CMP po cichu gubią numer bitu i operują na całym słowie

**File:** `src-tauri/src/plc/compiler.rs:585-611` (typy instrukcji: `compiler.rs:322-339`)

**Issue:** Adresy tych bloków są obcinane do `(area, index)`. Parser w interfejsie przyjmuje `R1.3`, `MR1.3` i `IW4.2` także jako operandy słowne, a blok na ekranie pokazuje adres z bitem (i monitoring czyta ten bit).

Sonda: `MOVE R0 → R1.3` przy `R0=0` i `R1=0xFFFF` dała `R1=0x0000`. Skasowanych zostało 16 bitów zamiast jednego, bez błędu i bez FAULT. CMP z `R1.3` porównuje analogicznie całe słowo.

**Fix:** Odrzucać bit przy kompilacji (program demonstracyjny i Water Tank go tam nie używają):

```rust
fn word_ref(id: &str, a: &Address) -> Result<(MemArea, u16), CompileError> {
    if a.bit.is_some() {
        return Err(CompileError::InvalidElement(
            id.to_string(),
            "bit address is not allowed for a word operand".into(),
        ));
    }
    Ok((a.area, a.index))
}
```

Generator w `fuzz_scan_never_panics` daje bity wszystkim adresom, więc trzeba go jednocześnie poprawić.

### CR-04: Dwa bloki z tym samym numerem timera lub licznika niszczą sobie stan, a kompilator to przyjmuje

**File:** `src-tauri/src/plc/compiler.rs:374-433` (stan: `src-tauri/src/plc/engine.rs:476`, `503`, `533`, `567`, `599`)

**Issue:** Stan jest kluczowany samym `timer_index` / `counter_index`. Nic nie sprawdza unikalności, a paleta tworzy każdy TON z `timer_index: 0` i każdy CTU z `counter_index: 10` (`elements/*/definition.ts`). Program demonstracyjny już używa T0 i C10, więc pierwszy dołożony TON lub CTU od razu z nim koliduje.

Sonda: dwa TON na T0 (`PT=100`), pierwszy zasilany przez 1000 ms, drugi niezasilany. `Q5` pierwszego nigdy nie wstało, bo drugi zeruje ET w każdym skanie. CTU i CTD na jednym numerze psują sobie tak samo detekcję zbocza (`prev_cu`).

**Fix:** W `compile` zebrać numery z włączonych rungów (także z gałęzi) i zwrócić `CompileError` przy powtórce, osobno dla timerów i liczników. Równolegle paleta powinna przydzielać pierwszy wolny numer. Generator fuzz w `engine.rs` losuje numery z 0..8 i wymaga wtedy unikalnych.

### CR-05: Po FAULT interfejs nie dostaje obrazu procesu i pokazuje wyjścia sprzed błędu

**File:** `src-tauri/src/plc/engine.rs:288-304`

**Issue:** Ścieżka błędu wysyła `scan_tick` i `fault`, ale nie `events.memory`. `plc.memory` zostaje z ostatniego udanego skanu:

- zapisy wykonane w przerwanym skanie przed błędnym rungiem są niewidoczne,
- `memory.run_state` to nadal `run`, więc glify bloków (`mem.run_state === "run" || …`, np. `ton/glyph.svelte`) zostają w trybie online.

Sonda: rung 0 załącza Q0, rung 1 dzieli przez zero. Ostatni wysłany obraz ma `Q0=false`, faktycznie `Q0=true` (widoczne też przez Modbus), stan FAULT. Operator widzi wyjście wyłączone, choć jest załączone.

**Fix:**

```rust
events.scan_tick(&tick);
events.memory(&self.memory.snapshot_ui());
events.fault(&tick);
```

Ma to znaczenie również dla fazy 2: po zerowaniu Q przy FAULT (SAFE-01) obraz trzeba wysłać po wyzerowaniu.

## Warnings

### WR-01: Testy nie wykrywają usunięcia części nowych gwarancji cyklu życia

**File:** `src-tauri/src/plc/engine.rs:1220-1275` (chroniony kod: `engine.rs:158-159`, `200`, `204`)

**Issue:** Ponowiłem cztery mutacje na obecnym kodzie (`cargo test --lib -- engine::`, 34 testy):

| Mutacja | Wynik |
|---|---|
| Usunięte czekanie w `start_with` (linia 200) | **niewykryta** |
| Czekanie w każdym stanie, nie tylko FAULT | **niewykryta** |
| `running` zwalniane przed ustawieniem STOP | wykryta (nowy test z `267bcb4`) |
| `start` nie zeruje `stop_flag` | **niewykryta** |

Brak zerowania `stop_flag` oznaczałby, że RUN po STOP zwraca sukces i natychmiast się kończy.

**Fix:** Dodać dwa testy:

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

Warunek "tylko FAULT" przestaje obowiązywać po poprawce CR-01.

### WR-02: Błąd budowy runtime przechodzi w FAULT bez żadnego zdarzenia

**File:** `src-tauri/src/plc/engine.rs:215-226`

**Issue:** `start()` zwraca już `Ok`, audyt zapisuje `START_SIMULATION`, a wątek może potem wywołać `raise_fault(100, ...)` i wyjść bez `scan_tick` i `fault`. Interfejs może pokazywać RUN, choć silnik jest w FAULT.

**Fix:** W gałęzi `Err` zbudować `ScanTickEvent` z `run_state: Fault` i kodem 100, wysłać `scan_tick`, `memory` i `fault` jak przy błędzie skanu (zob. CR-05), a dopiero potem zwolnić `running`.

### WR-03: `stop()` może nadpisać FAULT stanem STOP

**File:** `src-tauri/src/plc/engine.rs:254-259`

**Issue:** `run_state() == Run` i `set_run_state(Stop)` to dwie osobne blokady. Jeśli wątek skanu wykona `raise_fault` między nimi, FAULT znika: stan to STOP, a `fault_code` i komunikat zostają. Okno jest bardzo wąskie; wniosek z analizy kodu, nie odtworzyłem go.

**Fix:** Zrobić przejście atomowo w `PlcMemory` i użyć go także w `finish_scan_thread` (`engine.rs:248-250`). Blokadę `run_state` trzeba zwolnić przed zapisem IR0, bo `snapshot()` trzyma `input_registers` i dopiero wtedy czyta `run_state`.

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

### WR-04: Timery liczą nominalny cykl, więc odmierzają czas dłuższy od zadanego

**File:** `src-tauri/src/plc/engine.rs:275-316`, `engine.rs:478`, `508`, `544`

**Issue:** Każdy skan dodaje `cycle_ms` do ET, a rzeczywisty okres to praca plus `tokio::time::sleep`, który zawsze lekko zasypia za długo. Przy przekroczeniu cyklu rozjazd rośnie. Zmierzone dla `TON PT=2000 ms` (kompilacja testowa, ta maszyna): 2185 ms przy cyklu 20 ms (+9%) i 2654 ms przy cyklu 5 ms (+33%). Zmiana czasu cyklu zmienia więc rzeczywiste nastawy.

**Fix:** Do ET dodawać zmierzony czas od poprzedniego skanu (w `scan_loop`, przekazywany do `execute_scan`, z zachowaniem deterministycznych testów), albo planować skany na absolutne terminy (`sleep_until(next)`). Jeśli nominalny czas jest zamierzony, trzeba to udokumentować.

### WR-05: Zapis pojedynczego bitu w słowie może skasować równoległy zapis z Modbus

**File:** `src-tauri/src/plc/engine.rs:814-871` (`src-tauri/src/plc/memory.rs:217-225`)

**Issue:** `write_bit` robi `get_holding`, modyfikuje i `set_holding` pod dwiema osobnymi blokadami. Zapis FC06/FC16 albo komenda z interfejsu, która trafi pomiędzy, jest nadpisana starą wartością. Klient dostał już potwierdzenie.

**Fix:** Dodać w `PlcMemory` operację pod jedną blokadą (analogicznie dla `memory_words` i `input_registers`):

```rust
pub fn set_holding_bit(&self, addr: u16, bit: u8, value: bool) -> Result<(), MemoryError> {
    let mut hr = self.holding_registers.write();
    let slot = hr.get_mut(addr as usize).ok_or(MemoryError::OutOfRange {
        area: "holding_register",
        addr,
    })?;
    let mask = 1u16 << bit.min(15);
    *slot = if value { *slot | mask } else { *slot & !mask };
    Ok(())
}
```

### WR-06: Po zmianie nastawy w locie Q nie odpowiada ET ani CV

**File:** `src-tauri/src/plc/engine.rs:477-482`, `543-548`, `576-581`, `609-614`

**Issue:** `q` jest tylko ustawiane w chwili przekroczenia i nigdy nie przeliczane. Edycja elementu w RUN ładuje program od nowa ze starym stanem. Sonda: TON skończył z `PT=40`, po zmianie na `PT=5000` ET=60, a `Q=true`. Dla CTU z `PV` obniżonym poniżej CV wyjście nie wstanie do następnego zbocza.

**Fix:** Wyliczać Q w każdym skanie: TON/RTO `st.q = power_lub_retencja && st.et_ms >= preset`, CTU `st.q = st.cv >= preset`.

### WR-07: STOP/RUN i załadowanie programu zostawiają obraz T/C niezgodny ze stanem silnika

**File:** `src-tauri/src/plc/engine.rs:261-265`, `engine.rs:166-174`

**Issue:** Stany timerów i liczników są lokalne w `scan_loop`, więc każde RUN (także po FAULT) zeruje ET w "retentywnym" RTO i CV liczników. Obraz w pamięci (`timer_et`, `timer_q`, `counter_cv`, bank HR2048+/HR3072+) zostaje ze starymi wartościami do chwili wykonania bloku. Styk `T0` lub `C0` na wcześniejszym rungu czyta w pierwszym skanie nieaktualny bit, a numery usunięte z programu zostają na stałe. Z kolei `load_program` w RUN przenosi stan do zupełnie innego programu.

**Fix:** Ustalić i udokumentować retencję. Przy starcie albo czyścić obraz T/C, albo przechowywać stany w `PlcEngine` i zerować je tylko przy resecie pamięci i zmianie projektu.

### WR-08: Kompilator nie odrzuca programów, których silnik nie wykonuje zgodnie z zapisem

**File:** `src-tauri/src/plc/compiler.rs:374-433`, `616-632`

**Issue:** Import JSON (lub bytecode, rekompilowany ze źródła) przyjmuje:

- powtórzone `id` elementów: dwa styki zboczowe dzielą wtedy jedną pamięć `edges` i wykrywają błędne zbocza, a `{#each ... (el.id)}` w `LadderNetwork` dostaje zduplikowany klucz,
- `parallel` z `branches: []`: przepuszcza zasilanie jak przewód,
- `bit` większy niż 15: silnik po cichu obcina do 15.

**Fix:** Walidować w `compile` i zwracać `CompileError::InvalidElement`. Przy okazji komunikat dla pustej gałęzi grupy (`compiler.rs:624-627`) wpisuje `id` grupy w pole "rung".

### WR-09: Prawa szyna świeci przy fałszywym bloku OR, gdy network nie ma nic za blokiem

**File:** `src/features/ladder/components/LadderNetwork.svelte:451`

**Issue:** `online && series.length === 0` nie uwzględnia `or_branches`. Network z samymi gałęziami OR (kompilator go przyjmuje) pokazuje w RUN zieloną prawą szynę nawet wtedy, gdy żadna gałąź nie przewodzi.

**Fix:**

```svelte
<div class="rail" class:hot={rightPower || (online && series.length === 0 && !rung.or_branches?.length)}></div>
```

### WR-10: Upuszczenie instrukcji na gałąź równoległą wstawia ją gdzie indziej

**File:** `src/features/ladder/components/LadderNetwork.svelte:327-335`, `134-148`

**Issue:** Wiersze gałęzi grupy równoległej nie mają `ondrop`, więc zdarzenie trafia do `.net`, a instrukcja ląduje w głównym szeregu przed cewkami. Cewka upuszczona na gałąź OR jest z kolei po cichu ignorowana (`preventDefault` i `stopPropagation`, a `addToOrBranch` nic nie robi).

**Fix:** Dodać do wiersza gałęzi `ondrop`, który wstawia do `(node.id, bi)`, i dla cewki upuszczonej na gałąź pokazać komunikat albo wstawić ją na szynę wyjść.

### WR-11: Monitoring pokazuje 0 dla poprawnych adresów od 256 wzwyż

**File:** `src-tauri/src/plc/memory.rs:23-29`, `552-555` (skutek: `LadderNetwork.svelte:162-165`)

**Issue:** Obraz dla interfejsu obcina Q, I, M, R i MR do 256 pozycji, a domyślna alokacja to M=1024 i R=1024. Cewka na M300 nigdy nie pokaże stanu załączonego, a blok z R300 pokaże wartość 0 niezależnie od zawartości pamięci. Nic nie sygnalizuje, że wartość jest poza oknem.

**Fix:** Wysyłać zakres pokrywający alokację (lub najwyższy adres użyty w programie), albo oznaczać w interfejsie adresy poza obrazem jako niedostępne.

### WR-12: Logika może nadpisać diagnostyczne rejestry wejściowe

**File:** `src-tauri/src/plc/engine.rs:833-851`, `933-935`

**Issue:** Cewka lub MOVE/MATH z celem `IW0`..`IW5` zapisuje rejestry, w których `memory.rs` publikuje stan pracy, czas cyklu, licznik skanów i kod błędu. Nadpisane IR0 i IR5 nie są odświeżane w każdym skanie, więc klient Modbus odczytuje fałszywy stan lub fałszywy kod błędu. Interfejs przyjmuje `IW` jako cel.

**Fix:** Odrzucać w `compile` zapisy do `InputReg` (albo co najmniej do zakresu 0..=5).

## Info

### IN-01: Przekroczenie limitu czekania jest ciche, a ostrzeżenie w `ScanEvents` jest niepełne

**File:** `src-tauri/src/plc/engine.rs:40-41`, `156-164`, `200-203`

**Issue:** Gdy wątek po FAULT nie wyjdzie w 500 ms, nie powstaje wpis w logu, a RUN zwraca "already running". Komentarz traitu zabrania tylko `is_running`, a `start` też czeka.

**Fix:** Dodać `warn!` po upływie limitu i wymienić w komentarzu również `start`.

### IN-02: Nieudany start po FAULT kasuje diagnostykę błędu, a interfejs dalej pokazuje FAULT

**File:** `src-tauri/src/plc/engine.rs:204-206`, `232-237` (test: `engine.rs:1127-1146`)

**Issue:** `clear_fault()` działa przed próbą utworzenia wątku, więc po nieudanym spawnie znikają kod i komunikat poprzedniego błędu. `plc.start()` nie odświeża wtedy `status`.

**Fix:** Zdecydować: przywrócić poprzedni błąd w tej ścieżce albo odświeżać status po nieudanym starcie.

### IN-03: Komentarz testu zepsutego bytecode opisuje nieistniejącą ścieżkę

**File:** `src-tauri/src/plc/engine.rs:2829-2830`, `2878`

**Issue:** Komentarze mówią, że instrukcje z pliku użytkownika trafiają do silnika w dowolnej kolejności. `import_program_bytecode` kompiluje program od nowa ze źródła (`commands.rs:331`).

**Fix:** Napisać, że test sprawdza odporność publicznego API `import_bytecode` i `load_program`.

### IN-05: Nieużywany prop `onChange` w `LadderElementHost`

**File:** `src/features/ladder/components/LadderElementHost.svelte:30`

**Issue:** `onChange` jest wymagany w `Props`, przekazywany z czterech miejsc w `LadderNetwork.svelte` (285, 361, 405, 431), ale nie jest destrukturyzowany ani wywoływany.

**Fix:** Usunąć prop i jego przekazywanie razem z `onChangeElement` / `onChangeOrElement`.

### IN-06: Fuzz kompilatora pokrywa mniej, niż sugeruje

**File:** `src-tauri/src/plc/compiler.rs:928-1030`

**Issue:** Generator nie tworzy TOF, RTO, CTD, cewki zanegowanej ani grup równoległych. Losuje przez `lcg(r) % n` z niskich bitów, przez co z 12 kombinacji obszar/obecność bitu powstaje tylko 6 (np. `Coil` zawsze z bitem, `Discrete` zawsze bez).

**Fix:** Brać wysokie bity (jak `pick` w `engine.rs`) i dodać brakujące warianty.

### IN-07: Nieużywany prop `onRemoveParallelGroup`

**File:** `src/features/ladder/components/LadderNetwork.svelte:40`, `73`

**Issue:** Prop jest przekazywany z `LadderEditor`, ale żaden element szablonu go nie wywołuje.

**Fix:** Dodać przycisk usuwania grupy albo usunąć prop i `removeParallelGroup`.

### IN-08: `ondblclick` na komórce jest zbędne, a podwójne kliknięcie prawdopodobnie od razu zamyka edytor

**File:** `src/features/ladder/components/LadderElementHost.svelte:105-106`

**Issue:** Pierwsze kliknięcie otwiera dialog, więc drugie trafia w jego `.backdrop`, który ma `onclick={onClose}`. Wniosek z kodu, nie sprawdzony w przeglądarce.

**Fix:** Usunąć `ondblclick` i zamykać dialog tylko przy kliknięciu rozpoczętym na tle (lub ignorować `event.detail > 1`).

### IN-09: Komentarze w `memory.rs` wprowadzają w błąd

**File:** `src-tauri/src/plc/memory.rs:4`, `490-494`

**Issue:** Nagłówek mówi "Military/medical-grade", co przeczy zastrzeżeniu, że to nie jest certyfikowany sterownik bezpieczeństwa. Komentarz `snapshot()` mówi o czterech blokadach, a kod bierze dziesięć.

**Fix:** Usunąć deklarację klasy i poprawić liczbę blokad.

### IN-10: ET timera zatrzymuje się na 65535 ms przy dłuższych nastawach

**File:** `src-tauri/src/plc/engine.rs:715-720`

**Issue:** `preset_ms` to `u32`, a obraz ET to `u16` z nasyceniem. Dla `PT` powyżej 65535 ms wyświetlane i kopiowane przez MOVE ET stoi, choć timer nadal liczy.

**Fix:** Ograniczyć `preset_ms` w `compile` albo udokumentować nasycenie.

---

_Reviewed: 2026-12-24T13:30:06Z_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: standard_
