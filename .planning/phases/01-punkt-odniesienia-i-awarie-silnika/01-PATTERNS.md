# Phase 1: Punkt odniesienia i awarie silnika - Pattern Map

**Mapped:** 2026-12-24
**Files analyzed:** 7 (1 nowy dokument, 6 modyfikowanych; plus `commands.rs` bez zmian)
**Analogs found:** 6 / 7

Wszystkie ścieżki źródłowe poniżej są śledzone przez git.

## File Classification

| New/Modified File | Role | Data Flow | Closest Analog | Match Quality |
|---|---|---|---|---|
| `src-tauri/src/plc/engine.rs` (trait `ScanEvents`, `start_with`, `#![deny]`) | service | event-driven | ten sam plik (`start`, `scan_loop`); `impl` zewnętrznego traitu w `src-tauri/src/logbuf.rs` | role-match |
| `src-tauri/src/plc/engine.rs` (`mod tests`) | test | event-driven, batch (fuzz) | ten sam `mod tests` | exact |
| `src-tauri/src/plc/memory.rs` | model | CRUD | brak lintów modułowych w repo; `#![forbid]` w `src-tauri/src/lib.rs` | partial |
| `src-tauri/src/plc/compiler.rs` (zalecane) | service | transform | jak `memory.rs` | partial |
| `src/features/ladder/components/LadderElementHost.svelte` | component | event-driven | istniejące komentarze `svelte-ignore` (tylko komentarze) | exact |
| `src/features/ladder/components/LadderNetwork.svelte` | component | event-driven | jak wyżej | exact |
| `.planning/phases/01-.../01-BASELINE.md` (nazwa proponowana w RESEARCH) | dokument | batch | brak | none |

`src-tauri/src/commands.rs`: bez zmian. `state.engine.start(app)` ma się nadal kompilować.

## Pattern Assignments

### `src-tauri/src/plc/engine.rs`: kod produkcyjny (service, event-driven)

**Imports** (linie 7-18). Dodać `MemorySnapshot` do importu z `super::memory`. `Emitter` zostaje.
```rust
use super::compiler::{CmpOp, CompiledProgram, Instruction, MathOp, MemArea};
use super::memory::{PlcMemory, PlcRunState};
#[cfg(test)]
use super::memory::{COUNTER_HR_BASE, TIMER_HR_BASE};
use parking_lot::RwLock;
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use tracing::{error, info, warn};
```

**Payload zdarzeń** (linie 21-33): `ScanTickEvent` ma `#[derive(Debug, Clone, Serialize)]`, więc atrapa może go klonować.

**`start` do podziału** (linie 132-173). Błąd ERR-04: `?` w linii 169 nie cofa `running` ani stanu RUN.
```rust
pub fn start(self: &Arc<Self>, app: AppHandle) -> Result<(), EngineError> {
    if self.running.swap(true, Ordering::SeqCst) {
        return Err(EngineError::AlreadyRunning);
    }
    self.stop_flag.store(false, Ordering::SeqCst);
    self.memory.clear_fault();
    self.memory.set_run_state(PlcRunState::Run);

    let engine = Arc::clone(self);
    std::thread::Builder::new()
        .name("plc-scan-engine".into())
        .spawn(move || { /* linie 144-167: priorytet, runtime tokio, scan_loop */ })
        .map_err(|e| EngineError::Spawn(e.to_string()))?;
```

**Wzorzec cofnięcia stanu** istnieje już w tym domknięciu (linie 154-159):
```rust
Err(e) => {
    error!(error = %e, "failed to build engine runtime");
    engine.memory.raise_fault(100, format!("runtime: {e}"));
    engine.running.store(false, Ordering::SeqCst);
    return;
}
```
Dla nieudanego `spawn`: `running.store(false, ...)`, `set_run_state(PlcRunState::Stop)`, `Err(EngineError::Spawn(..))`. Szkic `start_with` jest w RESEARCH, Pattern 2.

**Wywołania do zastąpienia traitem** (linie 202-225). Zachować nazwy i kolejność zdarzeń:
```rust
Ok(tick) => {
    let _ = app.emit("plc://scan-tick", &tick);
    let snap = self.memory.snapshot_ui();
    let _ = app.emit("plc://memory", &snap);
}
Err(e) => {
    error!(error = %e, "scan fault — entering STOP");
    self.memory.raise_fault(e.code(), e.to_string());
    let tick = ScanTickEvent { /* ... */ };
    let _ = app.emit("plc://scan-tick", &tick);
    let _ = app.emit("plc://fault", &tick);
    break;
}
```

**`impl` traitu:** w repo nie ma własnych traitów. Jedyny wzorzec stylu to zewnętrzny trait z komentarzem `///` nad typem, `src-tauri/src/logbuf.rs` linie 162-177:
```rust
/// `tracing` layer that mirrors every event into the in-memory ring buffer.
pub struct MemoryLayer;

impl<S: Subscriber> Layer<S> for MemoryLayer {
    fn on_event(&self, event: &Event<'_>, _ctx: Context<'_, S>) {
```
Kształt `ScanEvents` wziąć z RESEARCH, Pattern 1.

**Błędy** (linie 868-894): `EngineError::Spawn(String)` już istnieje, nowe warianty nie są potrzebne. `ScanError::code()`: Memory = 1, ArithmeticOverflow = 2, DivideByZero = 3.

### `src-tauri/src/plc/engine.rs`: `mod tests` (test)

**Importy** (linie 896-902):
```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::plc::compiler::{
        compile, demo_program, Address, LadderElement, LadderProgram, Rung,
    };
    use std::collections::BTreeMap;
```

**Budowa programu i silnika** (linie 915-929 oraz 1442-1454). Używać `single_rung_program`, a nie ręcznego literału `LadderProgram` jak w `divide_by_zero_faults`.
```rust
let mem = PlcMemory::new().into_arc();
let eng = PlcEngine::new(Arc::clone(&mem));
let prog = single_rung_program("ovf", vec![LadderElement::Math {
    id: "m".into(),
    op: crate::plc::compiler::MathOp::Add,
    a: Address::holding(0),
    b: Address::holding(1),
    dest: Address::holding(2),
}]);
eng.load_program(compile(prog).unwrap());
mem.set_holding(0, u16::MAX).unwrap();
```

**Skany bez wątku:** `run_n` (linie 904-913) i `ScanState` (linie 931-955) używają `.expect("scan")`, więc nie nadają się do testów błędu. Test tabelaryczny ERR-02 woła `execute_scan` bezpośrednio i dopasowuje `ScanError::Memory`. Istniejące testy błędów (linie 1092-1093, 1458-1461) sprawdzają tylko `is_err()`; nowe mają sprawdzać wariant, kod i komunikat.

**Parallel i zbocze opadające** jako wzorce dla generatora: linie 1554-1579 (`ParallelGroup`), 1499-1511 (`ContactFalling`).

**Testy na prawdziwym wątku (ERR-01, ERR-03, ERR-04):** brak analogu w repo (żaden test nie uruchamia `start`). Pomocniki `Sink`, `next_fault`, `wait_idle` wziąć z RESEARCH, Pattern 3. Przed restartem zawsze `wait_idle`, a `scan_count` porównywać z wartością po FAULT.

**Fuzz do rozszerzenia** (linie 1603-1744). Zachować `lcg`, `addr`, `maybe`, `element` i stałe ziarno:
```rust
fn lcg(state: &mut u64) -> u64 {
    *state = state
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    *state
}
// ...
match lcg(r) % 12 {            // docelowo % 18
// ...
or_branches: vec![],           // docelowo 0-3 niepustych gałęzi
// ...
let Ok(compiled) = compile(prog) else { continue; };   // usunąć ciche pomijanie
```
Wszystkie 18 wariantów: `src-tauri/src/plc/compiler.rs` linie 75-178. W serde `ParallelGroup` ma nazwę `"parallel"`; `Ctd` ma `load_address` zamiast `reset_address`.

### `src-tauri/src/plc/memory.rs` i `compiler.rs` (linty, D-07)

**Analog:** jedyne atrybuty lintów w repo to `#![forbid(unsafe_code)]` (`lib.rs:4`, `main.rs:7`). Dla D-07 użyć `deny`, nie `forbid`:
```rust
// po nagłówku //!, przed pierwszym `use`
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]
mod tests {
```
`mod tests` zaczyna się w: `engine.rs:896`, `memory.rs:562`, `compiler.rs:795`.

### Komponenty Svelte (tylko komentarze, plan 1)

Komentarze do poprawy: `LadderElementHost.svelte:120`, `LadderNetwork.svelte:168`, `:246`, `:315` (RESEARCH podaje linie elementów pod nimi). Obecna forma, z kodami rozdzielonymi spacją:
```svelte
<!-- svelte-ignore a11y_no_static_element_interactions a11y_click_events_have_key_events -->
```
W repo nie ma przykładu formy z przecinkami. Według RESEARCH lista sprawdzona na kopii to:
```svelte
<!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
```
Kody dobrać do faktycznych ostrzeżeń w każdym miejscu. Nie zmieniać znaczników ani handlerów. Weryfikacja: w wyjściu `npm run check` musi być `0 ERRORS 0 WARNINGS`.

## Shared Patterns

### Stan FAULT
**Source:** `src-tauri/src/plc/memory.rs` linie 412-423. **Apply to:** `start`, testy ERR-01 i ERR-03.
```rust
pub fn raise_fault(&self, code: u16, message: impl Into<String>) {
    self.fault_code.store(code as u32, Ordering::Relaxed);
    *self.fault_message.write() = message.into();
    self.set_run_state(PlcRunState::Fault);
    let _ = self.set_input_reg(5, code);
}

pub fn clear_fault(&self) {
    self.fault_code.store(0, Ordering::Relaxed);
    *self.fault_message.write() = String::new();
    let _ = self.set_input_reg(5, 0);
}
```

### Obsługa błędu w komendzie
**Source:** `src-tauri/src/commands.rs` linie 143-161. Już obsługuje `Err` z `start` (audyt `START_SIMULATION_FAILED` i `CommandResult::err`); nie ruszać.

### Logowanie
`tracing` z polami strukturalnymi: `warn!(error = %e, "...")`, `error!(error = %e, "...")`.

### Testy z kanałem
**Source:** `src-tauri/src/plc/modbus.rs` linie 703-733: test w module, port efemeryczny, jawne zamknięcie (`tx.send(())`, `handle.await`). Dla silnika odpowiednikiem jest `stop()` i `wait_idle` na końcu każdego testu.

## No Analog Found

| File / element | Role | Data Flow | Reason |
|---|---|---|---|
| `01-BASELINE.md` | dokument | batch | brak wcześniejszego zapisu wyników; tabela jak w RESEARCH, "Próbny przebieg kontroli" |
| trait `ScanEvents` | interfejs | event-driven | brak własnych traitów w repo; RESEARCH, Pattern 1 |
| testy z wątkiem skanu | test | event-driven | brak testów wywołujących `start`; RESEARCH, Pattern 3 |

## Uwagi dla planera

- D-01: plan punktu odniesienia poprzedza wszystkie zmiany kodu.
- Nagłówek `engine.rs` (linie 1-5) mówi "faults → STOP" i "Tokio task", a kod przechodzi do FAULT na osobnym wątku OS. Nie jest to zakres fazy; można poprawić przy okazji edycji nagłówka, ale nie trzeba.

## Metadata

**Analog search scope:** `src-tauri/src/`, `src/features/ladder/components/`
**Pattern extraction date:** 2026-12-24
