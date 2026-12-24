# Phase 2: Zerowanie Q przy FAULT i STOP - Pattern Map

**Mapped:** 2026-12-24
**Files analyzed:** 14 (10 modyfikowanych, 4 nowe)
**Analogs found:** 13 / 14 (częściowy brak: test SSR widoku)

Wszystkie wskazane analogi są śledzone przez git. Numery linii dotyczą stanu na `94f4b35` / `f010e1b`.

## File Classification

| New/Modified File | Role | Data Flow | Closest Analog | Match Quality |
|-------------------|------|-----------|----------------|---------------|
| `src-tauri/src/plc/engine.rs` | service | event-driven | ten sam plik (`finish_scan_thread`, `start_with`, `HoldOnFault`) | exact |
| `src-tauri/src/plc/memory.rs` (`clear_coils`) | model | CRUD | `set_coil` i `reset_process_image` w tym pliku | exact |
| `src-tauri/src/plc/compiler.rs` | utility (kompilator) | transform | walidacja pustych gałęzi w `compile` / `compile_elements` | exact |
| `src-tauri/src/plc/modbus.rs` (tylko testy) | test | request-response | `water_tank_fc05_writes_no_coil` | exact |
| `src/shared/stores/plc.svelte.ts` | store | request-response, event-driven | `toggleMemoryBit`, `pushProgram`, `init` | exact |
| `src/features/memory/MemoryView.svelte` | component | request-response | sekcja Markers M w tym pliku | exact |
| `src/shared/lib/api.ts` (mock `get_memory_snapshot`) | utility | request-response | `mockInvoke` w tym pliku | exact |
| `src/features/ladder/lib/instanceNumbers.ts` (nowy) | utility | transform | `src/features/ladder/lib/ladderEdit.ts` | role-match |
| `src/features/ladder/lib/instanceNumbers.test.ts` (nowy) | test | transform | `src/features/ladder/lib/ladderEdit.test.ts` | exact |
| `src/shared/stores/plc.runState.test.ts` (nowy) | test | event-driven | `plc.programHash.test.ts`, `plc.modbus.test.ts` | role-match |
| `src/features/memory/MemoryView.test.ts` (nowy) | test | transform (SSR) | brak (tylko układ mocków z testów store) | none |
| `docs/ARCHITECTURE.md` | docs | - | sekcja "Scan semantics" (l. 120-137) | exact |
| `docs/MODBUS.md` | docs | - | sekcja "Write protection" (l. 61-83) | exact |
| `docs/WATER_TANK_MODBUS_MAP.md` | docs | - | sekcja "Zapis z SCADA (ważne)" (l. 10-21) | exact |

Bez zmian w kodzie: `commands.rs` (`set_coil`, `start_simulation`, `stop_simulation`, `reset_memory`), `elements/*/definition.ts`, `App.svelte`, `WatchPanel.svelte`.

## Pattern Assignments

### `src-tauri/src/plc/engine.rs` (service, event-driven)

**Obowiązują lints** (l. 7): `#![deny(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]`.

**Pole blokady** obok istniejących (l. 122-129); `parking_lot` jest już importowany (`use parking_lot::RwLock;`, l. 13). Nowe pole `scan_gate: parking_lot::Mutex<()>` inicjalizować w `new` (l. 132-140).

**Ograniczone czekanie, do rozszerzenia o `stop_flag`** (l. 62-63 i 156-164):
```rust
const FAULT_EXIT_LIMIT: Duration = Duration::from_millis(500);

fn wait_for_faulted_thread(&self) {
    let deadline = Instant::now() + FAULT_EXIT_LIMIT;
    while self.running.load(Ordering::SeqCst)
        && self.memory.run_state() == PlcRunState::Fault
        && Instant::now() < deadline
    {
        std::thread::sleep(Duration::from_millis(1));
    }
}
```
Wywoływane w `is_running` (l. 145) i `start_with` (l. 200). Zaktualizować komentarze l. 40-41 i 149-155 (mówią "Only FAULT is waited for").

**Warunkowe przejście stanu, wzór dla `leave_run`** (l. 247-259):
```rust
fn finish_scan_thread(&self, release: impl FnOnce()) {
    if self.memory.run_state() == PlcRunState::Run {
        self.memory.set_run_state(PlcRunState::Stop);
    }
    release();
}

pub fn stop(&self) {
    self.stop_flag.store(true, Ordering::SeqCst);
    if self.memory.run_state() == PlcRunState::Run {
        self.memory.set_run_state(PlcRunState::Stop);
    }
}
```
Oba miejsca mają przejść przez `leave_run` pod `scan_gate` (szkic: RESEARCH "Code Examples"). `release()` zostaje ostatnie i poza blokadą.

**Ścieżka błędu skanu: budowa ticku i kolejność zdarzeń** (l. 288-303):
```rust
Err(e) => {
    error!(error = %e, "scan fault — entering STOP");
    self.memory.raise_fault(e.code(), e.to_string());
    let tick = ScanTickEvent {
        scan_count: self.memory.scan_count(),
        last_scan_us: self.memory.last_scan_us(),
        cycle_ms,
        run_state: PlcRunState::Fault,
        active_elements: Vec::new(),
        active_rungs: Vec::new(),
        fault_code: e.code(),
        fault_message: e.to_string(),
    };
    events.scan_tick(&tick);
    events.fault(&tick);
    break;
}
```
Ten sam kształt ticku dla końcowego STOP i błędu runtime. Docelowo: `scan_tick`, `memory` (`self.memory.snapshot_ui()`, jak l. 285-286), `fault`. Żadne `events.*` pod `scan_gate`.

**Błąd budowy runtime** (l. 215-226), dziś bez zdarzeń:
```rust
Err(e) => {
    error!(error = %e, "failed to build engine runtime");
    engine.memory.raise_fault(100, format!("runtime: {e}"));
    engine.running.store(false, Ordering::SeqCst);
    return;
}
```

**Szew testowy przez wstrzyknięcie** (l. 194-199), wzór dla `run_scan_thread(events, io::Result<Runtime>)`:
```rust
/// `start` with thread creation passed in, so that tests can make it fail.
fn start_with(
    self: &Arc<Self>,
    events: impl ScanEvents,
    spawn: impl FnOnce(ScanJob) -> std::io::Result<()>,
) -> Result<(), EngineError> {
```
Nieudane utworzenie wątku (l. 232-236) zostaje bez zerowania Q.

**Testy: atrapa zdarzeń** (l. 995-1015). `Ev::Memory` nie niesie dziś snapshotu; rozszerzyć o `MemorySnapshot` (Wave 0) i poprawić dopasowania `Ev::Memory` (l. 1076, 1198).
```rust
impl ScanEvents for Sink {
    fn memory(&self, _snapshot: &MemorySnapshot) {
        let _ = self.0.send(Ev::Memory);
    }
    ...
```

**Testy: wstrzymany wątek, wzór dla `HoldOnTick`** (l. 1187-1205):
```rust
struct HoldOnFault {
    events: Sender<Ev>,
    release: parking_lot::Mutex<Receiver<()>>,
}
// w fn fault():
let _ = self.events.send(Ev::Fault(tick.clone()));
let _ = self.release.lock().recv_timeout(WAIT);
```

**Testy: współbieżne wywołanie z wątku pomocniczego** (l. 1227-1248): kanał `entered`, `sleep(50 ms)` tylko trzyma okno, potem `join`. Pomocnicze: `next_tick`, `next_fault`, `wait_idle` (l. 1017-1039), `gated_engine`, `divide_by_zero_engine` (l. 1043-1067), `refuse_spawn` (l. 1105), `loaded` (l. 2161), `single_rung_program` (l. 1454).

**Test do świadomej zmiany:** `divide_by_zero_faults_engine` (l. 1079-1088) wymaga ticku bezpośrednio przed `fault`; z kolejnością `tick, memory, fault` asercja musi się zmienić. `restart_with_cause_present_faults_again` (l. 1402+) wymaga ticku jako pierwszego zdarzenia.

**Generator fuzz** (`Fuzz::address`, l. ~2567-2577; ramiona 8-15, l. ~2590-2640):
```rust
let bit = if self.pick(2) == 0 { Some(self.pick(21) as u8) } else { None };
...
timer_index: self.index(TIMER_INSTANCE_COUNT as u16),
...
a: self.address(),
dest: self.address(),
```
Dodać `word_address()` (bit `None`) dla Math/Move/Compare i zbiory zajętych numerów zerowane w `program()` (przy kolizji `wrapping_add`). `fuzz_scan_never_panics` robi `panic!` na odrzuconym programie.

---

### `src-tauri/src/plc/memory.rs` (model, CRUD)

**Analog:** `set_coil` i `reset_process_image` w tym pliku.

```rust
pub fn set_coil(&self, addr: u16, value: bool) -> Result<(), MemoryError> {
    let mut coils = self.coils.write();
    ...
}
// w reset_process_image():
let mut c = self.coils.write();
c.fill(false);
```
`clear_coils()` to jeden `self.coils.write().fill(false)`, bez `Result`.

**Publikacja stanu:** `set_run_state` zapisuje też IR0, `raise_fault` ustawia kod, komunikat, stan i IR5. Dlatego `clear_coils()` musi być wywołane przed nimi.

**Test:** wzór `coil_roundtrip` (`PlcMemory::new()`, `set_coil`, `assert!(m.get_coil(10).unwrap())`).

---

### `src-tauri/src/plc/compiler.rs` (kompilator, transform)

**Błędy** (`CompileError`):
```rust
#[error("rung {0}: empty (no elements and no OR branches)")]
EmptyRung(String),
#[error("rung {0}: invalid element: {1}")]
InvalidElement(String, String),
```
UI-SPEC zabrania prefiksu `rung {id}: invalid element:` dla nowych komunikatów, więc potrzebne są nowe warianty. Wzory tekstów (obowiązujące, UI-SPEC "Komunikaty błędów kompilacji"):
- `timer T{n} used twice: network {i}, element {id} (first: network {j}, element {first_id})`
- `counter C{n} used twice: network {i}, element {id} (first: network {j}, element {first_id})`
- `bit address {addr} used as word: network {i}, element {id} ({MOVE|MATH|CMP} {source|dest|a|b})`

**Pętla po rungach** (w `compile`):
```rust
for rung in &program.rungs {
    if !rung.enabled {
        continue;
    }
```
`{i}` to indeks od 0 po wszystkich rungach, także wyłączonych: `enumerate()` przed `continue`.

**Rekurencja przez `compile_elements`** obejmuje `or_branches` i `ParallelGroup`; kontekst (indeks sieci, zajęte numery) przekazywać parametrem:
```rust
compile_elements(branch, &mut instructions, &mut debug_map)?;   // or_branches
...
compile_elements(branch, instructions, debug_map)?;             // ParallelGroup
```

**Miejsca, gdzie bit jest dziś po cichu gubiony** (ramiona `Math`, `Move`, `Compare`):
```rust
a: (a.area, a.index),
b: (b.area, b.index),
dest: (dest.area, dest.index),
...
source: (source.area, source.index),
```
Siedem operandów przez jedną funkcję `word_ref(...) -> Result<(MemArea, u16), CompileError>`, obok `bit_ref`:
```rust
fn bit_ref(a: &Address) -> BitRef {
    (a.area, a.index, a.bit)
}
```
Numery T/C sprawdzać w ramionach `Ton`/`Tof`/`Rto` i `Ctu`/`Ctd` (wzór: `timer_index: *timer_index`).

**Testy:** helper `single_rung(elements)` i styl asercji:
```rust
assert!(matches!(compile(p), Err(CompileError::EmptyRung(_))));
```
Demo i Water Tank pilnują `compile_demo` i `water_tank_program_compiles`.

**Fuzz** `rand_addr` daje bit w połowie przypadków, a `rand_element` losuje numery `% 60`; `Err` jest tolerowany, więc pokrycie spadnie po cichu. Dać adresy słowne bez bitu, unikalne numery i asercję minimalnej liczby skompilowanych programów.

---

### `src-tauri/src/plc/modbus.rs` (tylko testy, request-response)

**Analog:** `water_tank_fc05_writes_no_coil` (l. 1613-1632):
```rust
let (memory, map) = water_tank();
assert_eq!(
    handle_request(&memory, &map, Request::WriteSingleCoil(addr, !seeded(addr)))
        .unwrap_err(),
    ExceptionCode::IllegalDataAddress,
);
assert_eq!(memory.get_coil(q).unwrap(), seeded(q), "Q{q}");
```
Nowe przypadki: odczyt FC01 po FAULT daje 0; mapa z zapisem Q i włączony zapis pozwala na FC05 po STOP. Kod produkcyjny bez zmian.

---

### `src/shared/stores/plc.svelte.ts` (store, request-response + event-driven)

**`toggleCoil`, wzór `toggleMemoryBit`** (l. 282-291):
```ts
async toggleMemoryBit(addr: number) {
  const cur = this.memory.memory_bits[addr] ?? false;
  const res = await api.setMemoryBit(addr, !cur);
  if (res.ok) {
    const next = [...this.memory.memory_bits];
    while (next.length <= addr) next.push(false);
    next[addr] = !cur;
    this.memory = { ...this.memory, memory_bits: next };
  }
}
```
Różnice: `api.setCoil`, pole `coils`, wyjście gdy stan to `run`, przy błędzie komunikat `Q{i} not changed. ...` (UI-SPEC).

**Kontrakt błędu i komunikat** (`pushProgram`):
```ts
const res = await api.updateProgram(normalizeProgram(this.program));
if (res.ok && res.data) {
  ...
} else {
  this.message = res.error ?? "update_program failed";
}
return res;
```
**Do poprawy w `start()`** (dziś ignoruje wynik):
```ts
async start() {
  await this.pushProgram();
  const res = await api.start();
```
Sprawdzać `pushed.ok` (nie `.data`).

**Uwaga: UI-SPEC wygrywa ze szkicami z RESEARCH.** Store składa teksty z tabeli "Komunikaty błędów": `{res.error}. Not loaded: ...` (inny w RUN), `Simulation not started. ...`, `Simulation not stopped. ...`, `FAULT {code}: {message}. Outputs Q cleared: ...` (osobny dla kodu 100). Ten sam tekst z odpowiedzi komendy (`start`, `stop` przy `run_state: "fault"`) i z `listenFault` (l. ~189-193), więc jedna wspólna funkcja pomocnicza.

**Import** (`importJsonFile`): odrzucony program obsługuje od `ba9814e` metoda `replaceProgram()` (edytor zmienia się tylko po `ok`, komunikat `Import failed: …`); nie zastępować jej `pushProgram()`. Zostaje tekst `Program not imported. ...` dla nieczytelnego pliku.

**Timer odświeżania w `init` / `destroy`** (l. 164-199):
```ts
this.unsubs.push(
  await listenMemory((payload) => {
    this.memory = payload as MemorySnapshot;
  })
);
...
destroy() {
  for (const u of this.unsubs) u();
  this.unsubs = [];
}
```
Do `unsubs` dodać `() => clearInterval(id)`. Żądanie: `api.getMemory(true)`, jak w `init` (`if (mem.ok && mem.data) this.memory = mem.data;`). Jedno w locie, odrzucane po starcie RUN, bez pisania do `message`. Porównanie stanu w metodzie pomocniczej (`inRun()`).

**Wolny numer T/C:** `const el = createElement(kind);` w l. ~649 (`addElement`), ~703 (`addToOrBranch`), ~1026 (wstawienie do gałęzi równoległej) opakować w `withFreeInstanceNumber(el, this.program)`. L. ~1054 i ~1079 tworzą tylko styki.

---

### `src/features/memory/MemoryView.svelte` (component, request-response)

**Analog:** sekcja Markers M (l. 160-161 i 180-188):
```svelte
Markers M <span>({rangeNote("M", plc.memoryConfig.markers, mCount)} · click = force)</span>
...
<button
  type="button"
  class="bit"
  class:on={plc.memory.memory_bits?.[i]}
  onclick={() => plc.toggleMemoryBit(i)}
  title="Click to force"
>
  {plc.memory.memory_bits?.[i] ? "1" : "0"}
</button>
```
Zastosować w sekcji Q (l. 128 i 147-149) w bloku `{#if plc.status?.run_state !== "run"}`; gałąź `{:else}` to obecny `<span class="bit">`. Dopisek w nagłówku tylko poza RUN. Dodać `aria-label="Q{i}"` i `aria-pressed`. Style `button.bit` istnieją (l. 339-341); do reguły `.bit` (l. 327-338) dodać `font-size: inherit`.

---

### `src/shared/lib/api.ts` (mock, request-response)

Gałąź `if (cmd === "get_memory_snapshot")` w `mockInvoke` zwraca same zera, więc odpytywanie kasowałoby ręczne przełączenia w przeglądarce. Zwrócić `{ ok: false, error: ... }`. Nie dodawać eksportów: testy store mockują moduł jawną listą.

---

### `src/features/ladder/lib/instanceNumbers.ts` (utility, transform)

**Analog:** `ladderEdit.ts` (czysty, niemutujący moduł z nagłówkiem `/** ... */`, obsługa `parallel`).
```ts
import type { LadderElement, ParallelNode, RungNode } from "../../../shared/lib/types";

export function updateNodeById(nodes: RungNode[], element: LadderElement): RungNode[] {
  return nodes.map((n) => {
    if (n.type === "parallel") {
      return { ...n, branches: n.branches.map((b) => b.map(...)) };
    }
    ...
```
Przejść wszystkie rungi (także wyłączone): `elements` (w tym `branches` grup) i `or_branches`. Pule: timer (`ton`/`tof`/`rto`, `timer_index`), licznik (`ctu`/`ctd`, `counter_index`); pierwszy wolny od 0. Wynik jako nowy obiekt. `definition.ts` zostają (`timer_index: 0` w `ton/definition.ts`).

Moduł jest w zakresie coverage (`vitest.config.ts`: `src/features/ladder/lib/**`).

### `src/features/ladder/lib/instanceNumbers.test.ts` (test)

**Analog:** `ladderEdit.test.ts` (l. 1-31):
```ts
import { describe, it, expect } from "vitest";
import type { LadderElement, RungNode } from "../../../shared/lib/types";

const contact = (id: string, index = 0): LadderElement => ({
  type: "contact_no",
  id,
  address: { area: "discrete", index },
});
```

---

### `src/shared/stores/plc.runState.test.ts` (test, event-driven)

**Analog:** `plc.programHash.test.ts` (mock modułu i świeży store):
```ts
vi.mock("../lib/api", () => {
  const unused = () => vi.fn(async () => ({ ok: false, error: "not mocked" }));
  return {
    api: { getStatus: unused(), stop: unused(), /* ... */ },
    listenScanTick: vi.fn(async () => () => {}),
    listenMemory: vi.fn(async () => () => {}),
    listenFault: vi.fn(async () => () => {}),
  };
});

async function freshStore() {
  const { plc } = await import("./plc.svelte");
  const { api } = await import("../lib/api");
  plc.status = { ...startup };
  return { plc, api: vi.mocked(api) };
}

beforeEach(() => {
  vi.resetModules();
  vi.clearAllMocks();
});
```
Typ startowy `SimStatus` przez `vi.hoisted`; odpowiedzi jednorazowe przez `api.X.mockResolvedValueOnce(...)`.

**Fake timers** (`plc.modbus.test.ts`): `vi.useFakeTimers()` dopiero po dynamicznych importach, potem `await vi.advanceTimersByTimeAsync(...)`.

Listenerów żaden test dziś nie przechwytuje: mocki `listen*` muszą zapamiętać handler, żeby podać spóźniony tick `run` i końcowy `stop`. Mock potrzebuje też `start`, `setCoil`, `getMemory`.

Istniejące testy przechodzące przez `init()` mają `getMemory: unused()`; po dodaniu timera sprawdzić, że nadal przechodzą.

## Shared Patterns

### Wynik komendy
**Source:** `src-tauri/src/commands.rs` (`set_coil`), `src/shared/lib/api.ts` (`invoke`)
**Apply to:** store
```rust
match state.memory.set_coil(address, value) {
    Ok(()) => CommandResult::ok(value),
    Err(e) => CommandResult::err(e.to_string()),
}
```
Frontend sprawdza `res.ok`, nie łapie wyjątków.

### Bezpieczeństwo ścieżki skanu
**Source:** `engine.rs` l. 7, `ScanError` (l. 957-975)
**Apply to:** `engine.rs`, `memory.rs`
Bez `unwrap`/`expect`/indeksowania w kodzie produkcyjnym; moduły testowe mają jawne `#[allow(...)]` (l. 978).

### Logowanie
**Source:** `engine.rs`
`error!(error = %e, "...")`, `warn!`, `info!` z `tracing`. Frontend: bez nowych `console.*`.

### Dokumentacja (SAFE-04)
- `docs/ARCHITECTURE.md`: nowa sekcja po "Scan semantics" (l. 120-137), ten sam styl (punkty z pogrubionym terminem, po angielsku); w tabeli "Events" (l. 112-118) ewentualnie dopisać końcowe zdarzenia. Nie obiecywać retencji ET/CV przez STOP/RUN.
- `docs/MODBUS.md`: przy "Write protection" (l. 61-83): wymuszenie Q po STOP, klient cykliczny, Silent drop.
- `docs/WATER_TANK_MODBUS_MAP.md` (po polsku): przy "Zapis z SCADA" (l. 10-21) albo "Poza blokiem holding" (l. 55-61): wymuszenie Q przez Modbus niemożliwe przy tej mapie.

## No Analog Found

| File | Role | Data Flow | Reason |
|------|------|-----------|--------|
| `src/features/memory/MemoryView.test.ts` | test | SSR render | W repozytorium nie ma testów komponentów ani importów `svelte/server` |

Dla tego pliku: `import { render } from "svelte/server";`, `render(MemoryView).body` i asercje na HTML (64 przyciski Q przy STOP, 0 w RUN; liczyć tylko w sekcji Q, bo I i M też mają `button.bit`). `plugins: [svelte()]` i `environment: "node"` już są w `vitest.config.ts`; badacz sprawdził, że render działa. Komentarz w tym pliku ("components are not unit-tested") przestanie być prawdziwy.

## Metadata

**Analog search scope:** `src-tauri/src/plc/`, `src-tauri/src/commands.rs`, `src/shared/`, `src/features/memory/`, `src/features/ladder/`, `docs/`
**Pattern extraction date:** 2026-12-24
