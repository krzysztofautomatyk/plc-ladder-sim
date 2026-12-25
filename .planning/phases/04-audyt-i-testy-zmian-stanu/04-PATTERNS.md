# Phase 4: Audyt i testy zmian stanu - Pattern Map

**Mapped:** 2026-12-25
**Files analyzed:** 14 (2 nowe, 12 zmienianych)
**Analogs found:** 13 / 14 (jeden częściowy brak: okresowy zegar w wątku serwera)

Numery linii dotyczą stanu na `ebc7923`. To, co `04-RESEARCH.md` już cytuje (tabela 23 komend, `mock_app`, strażnik, `run_server` i zegar, wyjście z aplikacji), jest tu tylko wskazane numerem sekcji.

## File Classification

| New/Modified File | Role | Data Flow | Closest Analog | Match Quality |
|---|---|---|---|---|
| `src-tauri/Cargo.toml` | config | - | RESEARCH §Standard Stack | - |
| `src-tauri/src/commands.rs` | controller | request-response | `set_discrete_input`, `set_memory_config` w tym pliku | exact |
| `src-tauri/src/commands/tests.rs` (nowy) | test | request-response | testy w `plc/modbus.rs` i `audit.rs` | role-match |
| `src-tauri/src/plc/write_log.rs` (nowy) | service (maszyna stanów) | event-driven | `src-tauri/src/close_guard.rs` | role-match |
| `src-tauri/src/plc/mod.rs` | config | - | sam plik (`pub mod ...;` alfabetycznie) | exact |
| `src-tauri/src/plc/modbus.rs` | service | request-response / event-driven | sam plik | exact |
| `src-tauri/src/plc/symbols.rs` | model | CRUD / transform | sam plik (`upsert`, `remove`, `sym`) | exact |
| `src-tauri/src/logbuf.rs` | utility | pub-sub | sam plik (`LogStore::push`) | exact |
| `src-tauri/src/lib.rs` | config / bootstrap | event-driven | `setup` i `on_window_event` w tym pliku | exact |
| `src/features/audit/AuditPanel.svelte` | component | request-response | sama tabela | exact |
| `src/features/audit/AuditPanel.test.ts` | test | transform (SSR) | sam plik | exact |
| `docs/ARCHITECTURE.md` | docs | - | §Audit log | exact |
| `docs/MODBUS.md` | docs | - | §Start, stop and port change, §Write protection | exact |
| `README.md` | docs | - | punkt "Audit trail" (linia 55) | exact |

Wszystkie analogi to pliki śledzone w git (`src-tauri/src/...`, `src/...`, `docs/...`).

## Pattern Assignments

### `src-tauri/src/commands.rs` (controller, request-response)

**Wzorzec zapisu i walidacji: `set_discrete_input`** (linie 224-244). Walidacją jest wynik akcesora `PlcMemory`; komenda nie sprawdza zakresu sama. Wpis powstaje tylko w gałęzi `Ok`, po zmianie stanu; `Err` nie zostawia wpisu.

```rust
    match state.memory.set_discrete(address, value) {
        Ok(()) => {
            state.audit.record(
                "operator",
                "SET_DISCRETE",
                format!("I{address}={value}"),
                state.memory.program_hash(),
            );
            CommandResult::ok(value)
        }
        Err(e) => CommandResult::err(e.to_string()),
    }
```

Tak samo mają wyglądać `set_coil` (247-252), `set_holding_register` (255-265), `set_memory_bit` (268-278), `set_memory_word` (281-287); dziś mają tylko `match` bez wpisu.

Treść błędu pochodzi z `plc/memory.rs` (`MemoryError`), test porównuje ją z tym formatem:

```rust
    #[error("address out of range in {area}: {addr}")]
    OutOfRange { area: &'static str, addr: u16 },
```

**Komendy tagów** (linie 446-474): `set_symbols` zapisuje `SET_SYMBOLS` po `set_all` (przykład niżej); `upsert_symbol` i `remove_symbol` nie mają wpisu, a `remove_symbol` ignoruje wynik `bool` z `remove`.

```rust
    state.symbols.set_all(symbols);
    state.audit.record(
        "operator",
        "SET_SYMBOLS",
        format!("count={}", state.symbols.list().len()),
        state.memory.program_hash(),
    );
```

**Odmowa przed zmianą** (D-03): wzór z `set_modbus_map` (linie 564-575), wczesny `return CommandResult::err(e);` bez wpisu.

**`clear_logs`** (linie 601-603): dostaje `State<'_, AppState>`; reguła z D-05: najpierw `crate::logbuf::clear()`, potem `record`.

**Sygnatury:** tylko `start_simulation` (i opcjonalnie `discard_and_close`), patrz RESEARCH §1.

**Moduł testów:** plik kończy się inline `#[cfg(test)] mod tests` (linie 678-697) z testem `check_program_answers_as_a_load_would`. Przejście na `#[cfg(test)] mod tests;` + `commands/tests.rs` wymaga przeniesienia tego testu. To pierwszy osobny plik testów w repo.

---

### `src-tauri/src/commands/tests.rs` (nowy, test)

**Analogi:** `src-tauri/src/audit.rs` (linie 682-755), `src-tauri/src/plc/modbus.rs` (linie 1855-1906).

**Nagłówek modułu testów** (konwencja w `audit.rs:682`, `engine.rs:1165`): moduły z `#![deny(clippy::unwrap_used, ...)]` dodają w testach:

```rust
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
```

**Katalog tymczasowy** (`audit.rs:696-715`). Potrzebny tylko testom, które otwierają plik dziennika; `TempDir` jest prywatny w `audit::tests`, a testy komend mogą zwykle użyć `AuditTrail::new()` bez `open` (same wpisy w pamięci).

```rust
    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> Self {
            let dir = std::env::temp_dir().join(format!("plc_audit_test_{}", Uuid::new_v4()));
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
        fn log(&self) -> PathBuf {
            self.0.join(LOG_FILE)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
```

**Awaria zapisu (D-07)** (`audit.rs:731-739`): katalog w miejscu pliku psuje zapis na każdym systemie.

```rust
    fn block(path: &Path) {
        std::fs::rename(path, path.with_extension("aside")).unwrap();
        std::fs::create_dir(path).unwrap();
    }
```

**Porty** (`modbus.rs:1855-1872`): nigdy stały port; `set_port` na zatrzymanym serwerze tylko zapisuje numer.

```rust
    fn free_port() -> u16 {
        std::net::TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port()
    }
    // ...
        let controller = ModbusController::new(Arc::clone(&memory), ModbusMap::new());
        let port = free_port();
        controller.set_port(port).unwrap();
        controller.start().unwrap();
```

**Zajęty port** (`modbus.rs:1949-1963`): `holder` trzyma `TcpListener` na `127.0.0.1:0`, asercja `err.contains(&port.to_string())`. To wzór dla `MODBUS_START_FAILED`.

**Testy tabelaryczne z etykietą** (`audit.rs:1475-1497`): tablica `(label, wejście, oczekiwane)`, `assert_eq!(..., "{label}")`. Nadaje się do czterech wymuszeń i listy odmów.

**Sprawdzanie treści wpisu** (`audit.rs:1450-1462`): filtr po `action`, porównanie całego `detail` przez `assert_eq!`, nie `contains`. Tekst budowany w jednej funkcji pomocniczej (`warning_at`).

```rust
    fn warnings(trail: &AuditTrail) -> Vec<String> {
        trail
            .entries()
            .into_iter()
            .filter(|entry| entry.action == "AUDIT_CHAIN_WARNING")
            .map(|entry| entry.detail)
            .collect()
    }
```

**Teksty błędów FAULT** (`engine.rs:1464-1484`, `1279-1280`): dokładne `assert_eq!(fault.fault_message, "divide by zero")` i kod liczbowy. Ten sam styl dla `CommandResult.error`.

Układ `app()` i strażnik: RESEARCH §1 i §6. Analog `include_str!`: `plc/modbus.rs:1716`, `plc/compiler.rs:945`.

---

### `src-tauri/src/plc/write_log.rs` (nowy, maszyna stanów)

**Analog:** `src-tauri/src/close_guard.rs`. Ten sam układ: `//!` z celem, stała z limitem czasu i komentarzem, `Mutex<State>` w środku, czas jako argument.

**Czas z zewnątrz** (linie 2-12, 47-59):

```rust
use parking_lot::Mutex;
use std::time::{Duration, Instant};

/// How long after a close request the UI may stay silent before it counts as dead.
const UI_SILENCE_LIMIT: Duration = Duration::from_secs(5);
```

```rust
    pub fn on_close_requested(&self, now: Instant) -> CloseDecision {
        let mut state = self.state.lock();
        // ...
        let since = *state.unanswered_since.get_or_insert(now);
        if now.saturating_duration_since(since) >= UI_SILENCE_LIMIT {
```

**Testy bez `sleep`** (`close_guard.rs`, `mod tests`):

```rust
    fn later(start: Instant, seconds: u64) -> Instant {
        start + Duration::from_secs(seconds)
    }
```

**Lint:** nowy moduł działa na ścieżce serwera, więc na górze `#![deny(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]`, jak `plc/engine.rs:7`, `plc/memory.rs:7`, `audit.rs:14`.

Rodzaje, `tick/note/flush`, nazwy akcji: RESEARCH §4. Rejestracja: `pub mod write_log;` w `plc/mod.rs`.

---

### `src-tauri/src/plc/modbus.rs` (service)

**Przekazanie zależności do usługi** (linie 36-48): `PlcModbusService` to struktura z `Arc` i ręcznym `Clone`; licznik i `Arc<AuditTrail>` dochodzą jako kolejne pole tego samego kształtu. Import `crate::audit::AuditTrail` będzie pierwszą zależnością `plc/` od modułu spoza `plc/`.

**`Service::call`** (linie 55-72): tu już jest rozróżnienie `Ok`/`Err` z logiem `debug!`/`warn!(target: "modbus", ...)`; licznik wpina się w to miejsce.

**Budowa serwera:** `run_server` (linie 567-595) dostaje argumenty przez wartość i klonuje `Arc` w `on_connected`. `ServerThread::spawn(port, attempts, memory, map, running)` (609-664) przenosi `Arc` do wątku `modbus-tcp`. Nowe `Arc` idą tą samą drogą: `ModbusController` (pola 690-702, `new` 705-716) -> `start_locked` (`ServerThread::spawn(...)`, linie 777-784) -> `spawn` -> `run_server` -> `PlcModbusService`. Miejsce opróżnienia licznika: linie 649-655 (między `drop(runtime)` a `running.store(false, ...)`).

**Koniec serii przy przełączeniu i zatrzymaniu:** publiczne metody kontrolera mają kształt "weź `lifecycle`, wywołaj `*_locked`, zwróć status" (linie 730-763). `set_port` z portem 0 wraca przed jakąkolwiek zmianą (731-733).

**Wywołania do poprawienia po zmianie sygnatur:**
- `ModbusController::new`: `lib.rs:74`, `modbus.rs:1867`, `modbus.rs:1951`
- `run_server(...)`: `modbus.rs:824`
- `PlcModbusService { ... }`: `modbus.rs:1213`
- `handle_request(...)` w testach: około 20 miejsc (nakładka `#[cfg(test)]`, RESEARCH §3)

**Testy do naśladowania:**

| Potrzeba | Analog (linie) |
|---|---|
| mapa bez identity fallback, zapis włączony | `writable`, `hr`, `coil`, `rule` (1275-1338) |
| żądania FC15/FC16 bez gniazda | `fc16`, `fc15` (1340-1358) |
| pełne odrzucenie i pominięcia | `fc16_*`, `fc15_*` (1374-1550), `write_protect_silent_drop_acks_without_mutation` (1017) |
| klient po surowym TCP | `connect`, `write_r0` (1874-1893) |
| klient `tokio-modbus` | `modbus_tcp_end_to_end_read_and_write_gate` (1199-1260) |
| zatrzymanie, zmiana portu | `stop_disconnects_every_client` (1908), `port_change_*` (1928, 1974) |

`write_r0` sprawdza echo FC06; dla odmów (wyjątek, 9 bajtów) potrzebny osobny pomocnik.

---

### `src-tauri/src/plc/symbols.rs` (model)

**Zapis pod jedną blokadą:** `set_all` (59-61), `upsert` (63-73, dopasowanie po `id` **lub** `name`, więc wpis `UPSERT_SYMBOL` dotyczy tagu przekazanego), `remove` (75-80, dziś zwraca `bool`).

```rust
    pub fn remove(&self, id: &str) -> bool {
        let mut list = self.symbols.write();
        let before = list.len();
        list.retain(|s| s.id != id);
        list.len() < before
    }
```

**Przedrostki adresów** (funkcja `sym`, obecnie wewnątrz konstruktora, do wydzielenia; RESEARCH §3 i §5):

```rust
    let address_display = match area {
        MemArea::Discrete => format!("I{}", index),
        MemArea::Coil => format!("Q{}", index),
        MemArea::Holding => format!("R{}", index),
        MemArea::InputReg => format!("IW{}", index),
        MemArea::MemoryBit => format!("M{}", index),
        MemArea::MemoryWord => format!("MR{}", index),
    };
```

**Testy:** `mod tests` na końcu pliku; `remove_reports_whether_anything_was_deleted` wymaga zmiany razem z typem zwracanym. `SymbolTable::new()` zawiera 12 domyślnych tagów; dla czystego stanu `t.set_all(vec![])`.

---

### `src-tauri/src/logbuf.rs` (utility)

`push` i `LOG_STORE` są prywatne (linie 52, 67, 108). `push_for_test` to cienka funkcja obok `snapshot`/`clear` (130-137):

```rust
pub fn clear() -> usize {
    LOG_STORE.clear()
}
```

Plus `#[cfg(test)] pub(crate)`; RESEARCH §7.

---

### `src-tauri/src/lib.rs` (bootstrap)

**Kolejność w `setup`:** `audit = AuditTrail::new()` (przed `ModbusController::new`), więc wystarczy `Arc::clone(&audit)` jako argument. `audit.open(...)` i `APPLICATION_START` (autor `system`) są niżej, przed `app.manage(AppState { ... })`.

**Obsługa zdarzeń aplikacji:** jedyny analog to `.on_window_event(...)` z `let ... else { return; }` i `error!(error = %e, "...")`. Obsługa `RunEvent::Exit`: RESEARCH §4. `generate_handler!` bez zmian (strażnik i `api.test.ts` go czytają).

---

### `src/features/audit/AuditPanel.svelte` (component)

**Tabela** (linie 89-119). Nowe `<th>Actor</th>` i `<td>{e.actor}</td>` między Time a Action, bez stylów i klas:

```svelte
        <tr>
          <th>#</th>
          <th>Time</th>
          <th>Action</th>
          <th>Detail</th>
          <th>Hash</th>
        </tr>
```

Pętla `{#each entries as e}` celowo bez klucza (komentarz w pliku); nie dodawać.

---

### `src/features/audit/AuditPanel.test.ts` (test SSR)

**Render** (funkcja `panel`, linie ok. 37-50): `api` zamockowane pustym obiektem, import po `vi.resetModules()`, `render(AuditPanel).body` bez komentarzy HTML, `plc.destroy()` w `afterEach`.

```ts
  const draw = () => render(AuditPanel).body.replace(/<!--.*?-->/g, "");
```

**Styl asercji:** ekstraktor regex zwracający tablicę i porównanie całości (`badges`, `paragraphs`). Dla nagłówków analogicznie:

```ts
const headers = (html: string) =>
  [...html.matchAll(/<th\b[^>]*>([\s\S]*?)<\/th>/g)].map((m) => m[1].trim());
// expect(headers(html)).toEqual(["#", "Time", "Actor", "Action", "Detail", "Hash"]);
```

(przykład nowy, nie z repo). Wierszy SSR nie widzi (`onMount`); RESEARCH §8.

---

### Dokumentacja

**`docs/ARCHITECTURE.md`, `## Audit log`** (linie 211-278). Styl: krótkie akapity z pogrubionym zdaniem otwierającym i listą (`**What the check finds.**`, `**What the check does not find:**`, `**A failed write** ...`). Nowy blok "co zostawia wpis / co nie" pasuje po akapicie wstępnym (linie 213-217). Zdanie "Entries still waiting when the app closes are lost." (linia 242) to miejsce pokrewne dla liczników. Przy okazji: tabela `## Tauri commands (selected)` (101-115) i drzewo `## Backend layout` (84-99); w drzewie dopisać `write_log.rs` (oraz ewentualnie `commands/`).

**`docs/MODBUS.md`:** naturalne miejsce na nową sekcję to po `### Write protection` (linie 65-87) albo po `### Forcing Q after STOP or FAULT`, przed `### Seed defaults`; lepiej jako osobne `## ...` przed `## Address map sizes` (136). Styl: punkty z pogrubionymi nazwami przycisków z UI (`**Enable Modbus**`, `**Allow SCADA writes**`, `**Apply port**`), kody wyjątków w postaci `` `IllegalDataAddress` (`0x02`) ``. Akapity `## Start, stop and port change` (18-32) mówią o zdarzeniach, które kończą serię.

**`README.md`, linia 55:**

```markdown
- **Audit trail** — SHA-256 hash chain kept in a file, with report export; the check at every start finds entries changed or removed inside the file, not a rewritten file or a cut-off end ([details](./docs/ARCHITECTURE.md#audit-log))
```

Rozszerzyć o to, co jest logowane (w tym zbiorcze zapisy Modbus); kotwica `#audit-log` zostaje.

**Liczby komend:** `ROADMAP.md:123` mówi "23 z 41" i 18 pozostałych; faza nie dodaje komend. `export_program_json` zostawia wpis, ale nie zmienia stanu, więc w strażniku należy do grupy pozostałych.

## Shared Patterns

### Wpis audytu
**Source:** `src-tauri/src/audit.rs:447-501`
**Apply to:** `commands.rs`, `plc/modbus.rs` / `write_log.rs`

`record(actor, action, detail, program_hash)` przyjmuje `impl Into<String>`, sam zapisuje plik i sam zgłasza awarię; wywołujący ignoruje zwracany `AuditEntry` (D-07 spełnione bez dodatkowego kodu). `program_hash` to zawsze `memory.program_hash()`. Autorzy: `operator`, `system`, nowy `modbus`.

### Obsługa błędów komend
**Source:** `src-tauri/src/commands.rs:38-57`
`CommandResult::ok(..)` / `CommandResult::err(e.to_string())`; bez `Result` i bez paniki. Pola `ok`, `data`, `error` są publiczne, więc testy czytają je wprost.

### Logowanie
`tracing` z `target: "modbus"` w kodzie serwera, pola strukturalne (`error = %e`, `%port`).

### Blokady i brak paniki
`parking_lot`, krótkie zasięgi; arytmetyka `saturating_*`/`checked_*` (`modbus.rs` `write_address`), bez indeksowania w kodzie produkcyjnym. Kolejność blokad: RESEARCH §4.

## No Analog Found

| File / element | Role | Data Flow | Reason |
|---|---|---|---|
| pętla z zegarem w `run_server` | service | event-driven | Serwer ma dziś tylko `select!` na `serve` i `shutdown`; użyć RESEARCH §4 "Zegar i koniec wątku" |
| `RunEvent::Exit` w `lib.rs` | bootstrap | event-driven | Brak obsługi zdarzeń pętli aplikacji; RESEARCH §4 |
| `tauri::test` w `commands/tests.rs` | test | request-response | Brak testów z atrapą aplikacji; RESEARCH §1 |

## Metadata

**Analog search scope:** `src-tauri/src/`, `src/features/audit/`, `src/shared/lib/api.test.ts`, `docs/`, `README.md`
**Pattern extraction date:** 2026-12-25
