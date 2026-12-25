# Phase 4: Audyt i testy zmian stanu - Research

**Researched:** 2026-12-25
**Domain:** Tauri 2.11.5 (testy komend), Rust, dziennik audytu, serwer Modbus (tokio-modbus 0.16.1)
**Confidence:** HIGH

Oznaczenia: `[VERIFIED: run]` uruchomione w kopii roboczej, `[VERIFIED: read plik:linie]` przeczytane w źródle, `[ASSUMED]` założenie.

<user_constraints>
## User Constraints (from CONTEXT.md)

Decyzje wybrane w trybie `--auto`; użytkownik nie potwierdzał ich pojedynczo.

### Locked Decisions

#### Wpisy z aplikacji (AUDIT-04)
- **D-01:** Każde udane wymuszenie zostawia jeden wpis autora `operator` z adresem i nową wartością, w stylu istniejącego `SET_DISCRETE` (`I0=true`): `SET_COIL` `Q5=true`, `SET_HOLDING` `R100=888`, `SET_MEMORY_BIT` `M5=true`, `SET_MEMORY_WORD` `MR5=12`. Wpis powstaje także, gdy nowa wartość jest równa starej. Starej wartości wpis nie podaje. — **Reversibility:** costly — nazwy akcji zostają na stałe w dziennikach użytkowników.
- **D-02:** `upsert_symbol` zostawia `UPSERT_SYMBOL`, a `remove_symbol` zostawia `REMOVE_SYMBOL`; oba z nazwą i adresem tagu.
- **D-03:** Usunięcie tagu o nieznanym id zwraca błąd i nie zostawia wpisu, bo nic się nie zmieniło. Dziś odpowiada `ok`. Okno tej komendy nie używa.
- **D-04:** Okno zapisuje tagi wyłącznie przez `set_symbols` z całą tabelą, więc wpis `SET_SYMBOLS` musi mówić, co się zmieniło: obok `count` podaje dodane, usunięte i zmienione tagi z nazwą i adresem. Lista jest ucinana do ustalonej liczby pozycji z dopiskiem, ile pominięto, żeby wczytanie projektu (kilkadziesiąt tagów) nie dawało wpisu bez granic. Zapis bez różnic też zostawia wpis i mówi, że zmian nie było.
- **D-05:** `clear_logs` zostawia `CLEAR_LOGS` z liczbą usuniętych wpisów. Najpierw czyszczenie, potem wpis: w pustym widoku Logs zostaje jedna linia o tym, że go wyczyszczono.
- **D-06:** Istniejące wpisy (nazwy, treść, format hasha) pozostają bez zmian, poza rozszerzeniem treści `SET_SYMBOLS`. Odrzucone wywołania zostawiają wpis tylko tam, gdzie robią to dziś (`*_FAILED`), bo odmowa nie zmienia stanu.
- **D-07:** Nieudany zapis dziennika nie blokuje operacji ani nie zmienia odpowiedzi komendy (D-01 fazy 3 obowiązuje dla nowych wpisów).

#### Widok Audit trail
- **D-08:** Tabela dostaje kolumnę `Actor` między `Time` a `Action`. Dziś autora w ogóle nie widać, a kryterium 1 i 2 go wymagają. Wartości bez tłumaczenia: `operator`, `system`, `modbus`. Bez kolorów, filtrów i innych zmian w widoku. Tabela nadal przewija się w swoim obszarze przy oknie 1024x700.

#### Zapisy Modbus (AUDIT-05)
- **D-09:** Wpisy z sieci mają autora `modbus`. Liczą się wszystkie żądania zapisu (FC05, FC06, FC15, FC16 oraz nieobsługiwane FC22 i FC23 jako odmowy). Odczyty nie zostawiają wpisów.
- **D-10:** Pierwszy przyjęty zapis zostawia od razu wpis z funkcją, adresem Modbus, adresem PLC i wartością; przy wielu wartościach z ich liczbą i ograniczoną listą. Kolejne są tylko liczone.
- **D-11:** Licznik jest wspólny dla całego serwera, a nie dla połączenia. Klient, który łączy się na nowo przy każdym zapisie, dawałby inaczej wpis na każdy zapis.
- **D-12:** Liczba kolejnych zapisów trafia do dziennika raz na 60 s, jeśli coś przybyło, oraz przy zatrzymaniu serwera, zmianie portu, przełączeniu zgody na zapis i zamknięciu aplikacji. Gdy przez całe 60 s nic nie przyszło, seria się kończy i następny zapis znów jest pierwszy. Klient piszący bez przerwy daje więc najwyżej jeden wpis o zapisach na minutę. Zabicie procesu gubi najwyżej liczbę z ostatniej minuty i dokumentacja to mówi.
- **D-13:** Odmowy działają tak samo, osobno dla każdego powodu: zapis wyłączony, adres chroniony, adres spoza mapy lub pamięci, funkcja nieobsługiwana. Pierwsza odmowa z danego powodu zostawia wpis od razu, kolejne są liczone. Liczba powodów jest stała, więc klient nie zaleje dziennika przy wyłączonym zapisie.
- **D-14:** W trybie `Silent drop` klient dostaje potwierdzenie, choć wartość nie została zapisana. Dziennik liczy pominięte wartości jako odmowę z osobnym powodem, a nie jako zapis. Żądanie przyjęte w części zostawia ślad w obu licznikach.
- **D-15:** Wpis o liczbie zapisów poprzedza wpis o zdarzeniu, które kończy serię (`MODBUS_STOP`, `MODBUS_SET_PORT`, `MODBUS_SET_WRITE_ENABLED`), żeby kolejność w dzienniku odpowiadała kolejności zdarzeń.
- **D-16:** Odpowiedzi protokołu, kody wyjątków i to, które zapisy przechodzą, nie zmieniają się. Domyślne ustawienia (localhost, serwer i zapis wyłączone) zostają. Dziennik nie jest dotykany z wątku skanu ani pod blokadami obrazu procesu.

#### Testy komend (TEST-01, TEST-02, TEST-03)
- **D-17:** Testy wywołują prawdziwe funkcje komend z `commands.rs` na prawdziwym `AppState`, a nie ich kopie ani wydzieloną logikę obok. Do tego służy cecha `test` pakietu `tauri`, włączona tylko w `[dev-dependencies]`. Nie dochodzi nowa zależność i nic nie trafia do wydania.
- **D-18:** Każda z 23 komend ma test sprawdzający zmianę stanu i dokładną treść wpisu (autor, akcja, szczegóły). Każda, która może odrzucić dane, ma test błędu i niezmienionego stanu. Komendy, które nie mogą odrzucić danych, są wypisane z powodem.
- **D-19:** Test strażnik porównuje listę komend zarejestrowanych w `lib.rs` z podziałem na zmieniające stan i pozostałe. Nowa komenda bez przypisania psuje test.
- **D-20:** Testy nie dotykają prawdziwego dziennika użytkownika ani stałych portów i nie zależą od kolejności uruchamiania. Bufor logów jest globalny dla procesu, więc test `clear_logs` nie może zakładać, że jest jedynym użytkownikiem.
- **D-21 [folded]:** Przy okazji dochodzi test z IN-08 fazy 3: `export_audit_report` zapisuje wpis przed odpowiedzią, bo od tego zależy świeżość komunikatu po eksporcie.

#### Dokumentacja
- **D-22:** `docs/ARCHITECTURE.md` (sekcja Audit log) mówi, co zostawia wpis, a co nie (program, silnik, odczyty, odmowy z aplikacji). `docs/MODBUS.md` opisuje pierwszy zapis, liczniki, 60 s i to, co ginie przy zabiciu procesu. Liczba komend w dokumentach i ROADMAP pozostaje zgodna z `lib.rs`.

#### Kontrola w oknie
- **D-23 [informational]:** Ostatni plan sprawdza kryteria 1 i 2 w prawdziwym oknie osobnej kopii (`com.plc-ladder-sim.verify`, własny `HOME`, inny port) z klientem Modbus. Prawdziwego dziennika użytkownika nie wolno dotknąć.

### Claude's Discretion

- Nazwy akcji Modbus i dokładny zapis szczegółów, o ile są czytelne i spójne z istniejącymi.
- Podział kodu licznika zapisów (osobny moduł lub część `modbus.rs`) i sposób przekazania dziennika do serwera.
- Limity długości list w szczegółach wpisów.

### Deferred Ideas (OUT OF SCOPE)

- Wpis audytu przy przejściu silnika w FAULT — zmiana wywołana przez program, nie przez operatora ani klienta.
- Filtr według autora lub akcji w widoku Audit trail.
- Rotacja lub punkty kontrolne dziennika (PERF-01).
- Rozróżnienie w audycie, czy komendę wywołał człowiek, czy skrypt deweloperski.
</user_constraints>

<phase_requirements>
## Phase Requirements

| ID | Opis | Co to umożliwia |
|----|------|-----------------|
| AUDIT-04 | Każda zmiana stanu z aplikacji tworzy wpis audytu, w tym wymuszenia Q/M/R/MR, dodanie i usunięcie symbolu oraz czyszczenie logów | §2 (tabela 23 komend), §5 (`SET_SYMBOLS`), §8 (kolumna Actor) |
| AUDIT-05 | Zapisy Modbus odnotowane zbiorczo | §3 (powody odmowy), §4 (licznik) |
| TEST-01 | Test udanego wywołania każdej komendy zmieniającej stan | §1 (MockRuntime), §2 |
| TEST-02 | Test błędnych danych: błąd i stan bez zmian | §2 (kolumna "Odmowa") |
| TEST-03 | Test wpisu w audycie | §1, §2, §6 (strażnik) |
</phase_requirements>

## Summary

Wszystkie decyzje D-01..D-23 są technicznie wykonalne i żadna nie stoi w sprzeczności z kodem. Cecha `test` pakietu `tauri` w `[dev-dependencies]` kompiluje się, nie zmienia `Cargo.lock`, nie trafia do zwykłego buildu, a prawdziwe funkcje komend dają się wywołać na `tauri::State` z `MockRuntime` `[VERIFIED: run]`. Konieczne są tylko dwie zmiany sygnatur: `start_simulation` generyczne po `Runtime` i `State` w `clear_logs`.

Licznik zapisów Modbus najlepiej zrobić jako czystą maszynę stanów z czasem podawanym z zewnątrz, z zegarem w pętli wątku serwera i opróżnieniem po `drop(runtime)` w tym samym wątku. To samo z siebie daje kolejność z D-15 dla zatrzymania i zmiany portu; osobnej synchronizacji wymaga tylko przełączenie zgody na zapis.

**Znalezisko poza zakresem fazy, ważne:** jeden 14-bajtowy pakiet FC15 (ilość większa niż niosą dane) wywołuje panikę w `tokio-modbus` 0.16.1, a przy `panic = "abort"` **zamyka całą aplikację**, także przy wyłączonym zapisie `[VERIFIED: run]`. Patrz Pułapka 1 i Open Question 1.

**Primary recommendation:** testy wołają funkcje komend bezpośrednio na `mock_app()`; licznik w nowym `plc/write_log.rs` pod jednym `Mutex`, obejmującym obsługę żądania zapisu i przełączenie zgody.

## Project Constraints (from CLAUDE.md)

- Ścieżka skanu nigdy nie panikuje; błędy wracają jako `ScanError`.
- Nie osłabiać ustawień domyślnych: localhost, zapis Modbus wyłączony, CSP, minimalne uprawnienia Tauri.
- Każda zmiana semantyki wykonania ma test w Rust.
- Definicja ukończenia jak w CI: build, vitest, svelte-check 0/0, `cargo fmt`, `clippy -D warnings`, `cargo test`.
- Bez zmiany stosu (Tauri 2, Rust, Svelte 5); w tym etapie bez nowych funkcji.
- `#![forbid(unsafe_code)]`; MSRV 1.88; lockfile obowiązuje.
- Edycje repozytorium tylko przez przepływ GSD.
- Odpowiedzi dla użytkownika po polsku; kod i commity w oryginale.

## Architectural Responsibility Map

| Capability | Primary Tier | Secondary | Uzasadnienie |
|------------|-------------|-----------|--------------|
| Wpisy audytu dla komend | Backend (`commands.rs`) | — | Jedyne miejsce, przez które okno zmienia stan |
| Diff tagów | Backend (`commands.rs` / `symbols.rs`) | — | Backend zna poprzednią tabelę |
| Licznik zapisów Modbus | Backend (`plc/`) | — | Tylko serwer zna wynik żądania |
| Opróżnienie przy wyjściu | Proces Tauri (`lib.rs`) | `plc/modbus.rs` | Zdarzenie pętli aplikacji |
| Kolumna Actor | Frontend (`AuditPanel.svelte`) | — | Pole `actor` już przychodzi |

## Standard Stack

Bez nowych pakietów i bez nowych wersji. Jedyna zmiana w `Cargo.toml` `[VERIFIED: run]`:

```toml
[dev-dependencies]
tauri = { version = "2", features = ["test"] }
```

Używane wersje z `Cargo.lock`: `tauri` 2.11.5, `tokio-modbus` 0.16.1, `tokio` 1.53.0.

## Package Legitimacy Audit

Faza nie instaluje pakietów. SLOP: brak. SUS: brak.

---

## 1. Testy komend z `tauri::test`

| Pytanie | Odpowiedź | Status |
|---------|-----------|--------|
| Kompiluje się z tym crate | tak, `cargo test --all-features` przechodzi (208 istniejących testów) | `[VERIFIED: run]` |
| `Cargo.lock` | bez zmian (`cmp` przed i po); cecha to `test = []` | `[VERIFIED: run]`, `[VERIFIED: read tauri-2.11.5/Cargo.toml: "test = []"]` |
| Zwykły build | `cargo tree -e features,no-dev -i tauri` (także `--target all`) nie pokazuje `tauri feature "test"`; fingerprint biblioteki z `cargo build` nie ma `test` | `[VERIFIED: run]` |
| `clippy --all-targets --all-features -- -D warnings` | przechodzi z cechą i z generycznymi komendami | `[VERIFIED: run]` |
| MSRV | `cargo +1.88.0 check --all-targets --all-features` przechodzi | `[VERIFIED: run]` |
| Wątki równoległe, poza głównym wątkiem macOS | 32 aplikacje naraz w osobnych wątkach; test działa w wątku `commands::proto::direct_calls` | `[VERIFIED: run]` |
| Ubuntu bez ekranu | kontener `ubuntu:24.04` (aarch64, bez `DISPLAY`), Rust 1.97.1: 212 testów (208 + 4 próbne) i clippy przechodzą, `Cargo.lock` bez zmian. CI to x86_64, to jedyna różnica | `[VERIFIED: run]` |
| `cargo llvm-cov` z cechą | powinno działać; nie uruchamiałem | `[ASSUMED]` |

**Jak dostać `State`** `[VERIFIED: run]`:

```rust
use tauri::test::{mock_app, MockRuntime};
use tauri::Manager;

fn app() -> tauri::App<MockRuntime> {
    let app = mock_app();
    let memory = PlcMemory::new().into_arc();
    app.manage(AppState {
        engine: PlcEngine::new(Arc::clone(&memory)),
        audit: AuditTrail::new(),                 // bez open(): tylko pamięć, żadnego pliku
        modbus: ModbusController::new(Arc::clone(&memory), ModbusMap::new()),
        symbols: SymbolTable::new(),
        mem_config: crate::plc::memconfig::MemoryConfigStore::new(),
        memory,
    });
    app.manage(CloseGuard::default());
    app
}
// wywołanie: set_coil(app.state(), 5, true)
//            start_simulation(app.handle().clone(), app.state())
```

**Najmniejsza zmiana dla dwóch komend** `[VERIFIED: run]`; `generate_handler!` przyjmuje je bez zmian w `lib.rs`:

```rust
pub fn start_simulation<R: tauri::Runtime>(app: tauri::AppHandle<R>, state: State<'_, AppState>) -> CommandResult<SimStatus>
pub fn discard_and_close<R: tauri::Runtime>(window: tauri::Window<R>, guard: State<'_, CloseGuard>) -> CommandResult<()>
```

`Window<MockRuntime>` uzyskuje się tak: `WebviewWindowBuilder::new(&app, "main", Default::default()).build()?.as_ref().window()`. `window.close()` bez działającej pętli zwraca `Ok` i **nie** usuwa okna `[VERIFIED: run]`. `discard_and_close` nie należy do 23 komend, więc ta druga zmiana jest opcjonalna; zalecam ją pominąć, chyba że plan chce test tej komendy.

**Bezpośrednie wywołanie czy `get_ipc_response`** `[VERIFIED: run]`:

| | Bezpośrednio | IPC |
|---|---|---|
| Typy argumentów i odpowiedzi | sprawdza kompilator | JSON, deserializacja w teście |
| Nazwy argumentów (`cycleMs`) | nie sprawdza | sprawdza (`cycle_ms` → `missing required key cycleMs`) |
| Zakres typu (`u16`, `u32`) | nie da się przekazać | odrzuca przed komendą |
| ACL / origin | nie dotyczy | lokalny `tauri://localhost` przechodzi, `https://example.com` odrzucony |
| Koszt | brak okna | okno `main` i druga lista `generate_handler!` w teście |

**Zalecenie: bezpośrednio** (zgodne z D-17). Testuje prawdziwe funkcje na prawdziwym `AppState`; ACL i nazwy argumentów nie są przedmiotem TEST-01..03, a nazwy komend pilnuje `api.test.ts`. Ścieżka IPC w mocku i tak nie używa prawdziwych capabilities aplikacji (`mock_context` ma puste uprawnienia) `[VERIFIED: read tauri-2.11.5/src/test/mod.rs, mock_context]`.

Uwaga: `MockRuntime::request_exit` to `unimplemented!()`, więc w testach nie wolno wołać `app.handle().exit()` `[VERIFIED: read tauri-2.11.5/src/test/mock_runtime.rs:143-145]`.

## 2. Tabela 23 komend

Źródło: `src-tauri/src/commands.rs:80-639` `[VERIFIED: read]`. Wpisy dzisiejsze przytoczone dosłownie. Autor zawsze `operator`. "Po" = wpis po zmianie stanu.

| Komenda (argumenty) | Zmienia | Wpis dziś: akcja, detail | Wymagany | Odmowa i co po niej zostaje |
|---|---|---|---|---|
| `update_program(program)` | program silnika, hash, wersja | `UPDATE_PROGRAM` `name={} version={} hash={} instr={}`; **przed** `load_program` | bez zmian | błąd kompilacji: `UPDATE_PROGRAM_FAILED` (tekst błędu), stan bez zmian |
| `load_demo_program()` | jw. | jw. (przez `update_program`) | bez zmian | nie odrzuca: stały program |
| `import_program_json(json)` | jw. | jw. | bez zmian | zły JSON: błąd, **bez wpisu**; błąd kompilacji: `UPDATE_PROGRAM_FAILED`; stan bez zmian |
| `import_program_bytecode(hex_data)` | jw. | `IMPORT_BYTECODE` `hash={}`; po | bez zmian | hex / bincode / kompilacja: błąd, bez wpisu, bez zmian |
| `start_simulation(app)` | stan RUN, wątek skanu, kasuje FAULT | `START_SIMULATION` `cycle_ms={}`; po. Błąd: `START_SIMULATION_FAILED` | bez zmian | "simulation already running": bez wpisu, bez zmian. Nieudany wątek: patrz niżej |
| `stop_simulation()` | STOP, Q=0 | `STOP_SIMULATION` `scan_count={}`; po | bez zmian | nie odrzuca (brak danych); wpis także, gdy już stoi |
| `reset_memory()` | obraz procesu, liczniki skanów, FAULT→STOP | `RESET_MEMORY` `process image cleared`; po | bez zmian | w RUN: błąd, bez wpisu, bez zmian |
| `set_cycle_ms(cycle_ms)` | czas cyklu, IR1 | `SET_CYCLE_MS` `{actual}`; po | bez zmian | nie odrzuca: przycina do 5..100 |
| `set_discrete_input(address, value)` | I | `SET_DISCRETE` `I{address}={value}`; po | bez zmian | adres ≥ 4096: błąd, bez wpisu, bez zmian |
| `set_coil(address, value)` | Q | **brak** | `SET_COIL` `Q5=true` | jw. |
| `set_holding_register(address, value)` | R | **brak** | `SET_HOLDING` `R100=888` | jw. |
| `set_memory_bit(address, value)` | M | **brak** | `SET_MEMORY_BIT` `M5=true` | jw. |
| `set_memory_word(address, value)` | MR | **brak** | `SET_MEMORY_WORD` `MR5=12` | jw. |
| `set_symbols(symbols)` | cała tabela tagów | `SET_SYMBOLS` `count={}`; po | `count` + dodane/usunięte/zmienione (§5) | nie odrzuca |
| `upsert_symbol(symbol)` | jeden tag (po `id` **lub** `name`) | **brak** | `UPSERT_SYMBOL` nazwa i adres | nie odrzuca |
| `remove_symbol(id)` | tag(i) o tym `id` | **brak** | `REMOVE_SYMBOL` nazwa i adres | **nowa** odmowa dla nieznanego `id` (D-03): błąd, bez wpisu |
| `start_modbus()` (async) | serwer, `enabled`, `last_error` | `MODBUS_START` `port={}`; po. Błąd: `MODBUS_START_FAILED` | bez zmian | zajęty port: `enabled=false`, `last_error` ustawiony |
| `stop_modbus()` (async) | serwer | `MODBUS_STOP` `port={}`; po | bez zmian | nie odrzuca |
| `set_modbus_port(port)` (async) | port, ewentualnie restart serwera | `MODBUS_SET_PORT` `{port}`; po. Błąd: `MODBUS_SET_PORT_FAILED` | bez zmian | 0: błąd **z** wpisem FAILED, bez zmian. Zajęty port przy działającym serwerze: patrz niżej |
| `set_modbus_write_enabled(allow)` | bramka zapisu | `MODBUS_SET_WRITE_ENABLED` `{allow}`; po | bez zmian | nie odrzuca |
| `set_modbus_map(map)` | mapa | `MODBUS_SET_MAP` `entries={n} write_protect_mode={mode:?}`; po | bez zmian | zła mapa: błąd, bez wpisu, stara mapa (walidacja przed zapisem) |
| `set_memory_config(config)` | alokacja | `MEMORY_CONFIG_SET` `I={} Q={} M={} R16={} R32={} MR={} T={} C={}`; po | bez zmian | ponad limit: błąd, bez wpisu, bez zmian |
| `clear_logs()` | bufor logów | **brak** (nie ma `State`) | `CLEAR_LOGS` z liczbą | nie odrzuca |

**Gdzie odmowa dziś jednak zmienia stan** `[VERIFIED: read]`:
1. `set_modbus_port` na zajęty port przy działającym serwerze: serwer zatrzymany, port **zmieniony**, `enabled=false`, `last_error` (`modbus.rs:730-743`). Przy zatrzymanym serwerze zajęty port jest po prostu zapisywany i komenda zwraca `ok`.
2. `start_modbus` na zajęty port: `last_error` i `enabled=false` (`modbus.rs:765-801`).
3. `start_simulation` przy nieudanym utworzeniu wątku: `clear_fault()` już wykonane, więc z FAULT zostaje STOP bez kodu błędu (`engine.rs:261-299`). Z poziomu komendy nie da się tego wywołać w teście (`start_with` jest prywatne), więc gałąź `START_SIMULATION_FAILED` zostaje bez testu komendy.

To awarie otoczenia, nie błędne dane. TEST-02 używa: `set_modbus_port(0)`, adresu poza zakresem, zepsutego JSON/hex/mapy/alokacji, `start_simulation` przy działającym silniku, `reset_memory` w RUN, nieznanego `id`.

**Komendy, które nie mogą odrzucić danych (D-18):** `load_demo_program`, `stop_simulation`, `set_cycle_ms`, `set_symbols`, `upsert_symbol`, `stop_modbus`, `set_modbus_write_enabled`, `clear_logs`. `start_modbus` nie ma danych, ale może odmówić (port).

Odrzucenie przez typ (np. adres 70000 jako `u16`) robi Tauri przed wywołaniem funkcji; test bezpośredni go nie obejmuje i nie musi.

**Test D-21:** `export_audit_report` zapisuje `EXPORT_AUDIT` i zwraca **drugi** raport (`commands.rs:385-398`), więc asercja: `data.entries.last().action == "EXPORT_AUDIT"`.

## 3. Zapisy Modbus: gdzie rozróżnić powód

`src-tauri/src/plc/modbus.rs` `[VERIFIED: read]`:

| Powód (D-13/D-14) | Miejsce | Wyjątek dziś |
|---|---|---|
| zapis wyłączony | `handle_request`, cztery gałęzie `if !memory.allow_modbus_write()` (480-519) | `ServerDeviceFailure` |
| adres chroniony (Strict) | `deny_write` (380-391) z `write_coils`/`write_holdings` | `IllegalDataAddress` |
| pominięte (Silent drop) | `deny_write` zwraca `Ok`, pętla robi `continue` (337-340, 363-366) | potwierdzenie |
| poza mapą lub pamięcią | `write_address`, `resolve_bit`/`resolve_reg`, `read_bit`/`read_reg` w pętli planowania | `IllegalDataAddress` |
| funkcja nieobsługiwana | gałąź `other =>` (521-524) | `IllegalFunction` |

Jedyna potrzebna zmiana: `write_coils`/`write_holdings` zwracają wynik opisowy zamiast `()`: przy sukcesie listę zapisanych `(adres Modbus, cel PLC, wartość)` i listę pominiętych; przy odmowie `(powód, kod wyjątku, adres)`. Kod wyjątku i kolejność sprawdzeń zostają. Pominięcia liczyć **tylko po sukcesie całego żądania**: w trybie Silent drop późniejszy niezmapowany adres odrzuca całe żądanie.

Aby nie ruszać ~20 istniejących wywołań w testach, zostawić `handle_request` jako cienką nakładkę (`#[cfg(test)]`) nad nową funkcją zwracającą `(Result<Response, ExceptionCode>, WriteReport)`.

**FC22 i FC23** dekodują się do `MaskWriteRegister` i `ReadWriteMultipleRegisters`, trafiają w `other =>` i dają wyjątek 01, niezależnie od bramki zapisu; pamięć bez zmian `[VERIFIED: run]`. Dopasować je jawnie jako `unsupported`. Gałąź `other` obejmuje też odczyty i diagnostykę (FC17, `Custom`), których **nie** liczyć.

Zachowania na brzegach `[VERIFIED: run]` (surowe ramki):
- FC15/FC16 z ilością 0: przy włączonym zapisie potwierdzenie i nic nie zapisane (przy wyłączonym wyjątek 04). Zalecenie: potwierdzone puste żądanie nie tworzy wpisu.
- FC05 z wartością inną niż 0x0000/0xFF00, FC16 ze złym `byte_count`, FC15 z za krótkimi danymi: połączenie zrywane w dekoderze, `call` nie jest wywoływane. **Takich prób dziennik nie zobaczy**; napisać to w `docs/MODBUS.md`.

Adres PLC w detail: `ResolvedBit::Direct` → `Q3`; `FromWord` → `R100.3`; `ResolvedReg::Direct` → `R100`; `FromBits` → `I0..I15`. Przedrostki I/Q/R/IW/M/MR są już w `symbols.rs` (`sym`); wyciągnąć do jednej funkcji i użyć też w §5.

## 4. Licznik zapisów

### Układ

```
klient ─► PlcModbusService::call
            │ odczyt ─► handle (bez licznika)
            └ zapis  ─► WriteLog.lock { bramka + zapis; Tally.note(); audit.record() }
wątek modbus-tcp: select!{ serve | shutdown | ticker 1 s ─► WriteLog.tick(now) }
                  po pętli: drop(runtime) ─► WriteLog.flush() ─► running=false
set_modbus_write_enabled: WriteLog.lock { set_allow; flush; audit.record(toggle) }
RunEvent::Exit: modbus.stop()  (flush robi wątek serwera)
```

### Czysta maszyna stanów (`plc/write_log.rs`)

Rodzaje (stała liczba, D-13): `Written`, `WriteDisabled`, `Protected`, `Unmapped`, `Unsupported`, `SilentDrop`. Każdy ma `Option<Series { next_report: Instant, pending: u64 }>`.

- `tick(now)`: dla serii z `now >= next_report`: gdy `pending > 0`, zwróć licznik, wyzeruj, `next_report = now + 60 s`; w przeciwnym razie zakończ serię.
- `note(kind, amount, now)` (po `tick`): brak serii → utwórz i zwróć `First`; w przeciwnym razie `pending = pending.saturating_add(amount)`.
- `flush()`: zwróć niezerowe liczniki i zakończ wszystkie serie.

`now` jest argumentem, więc testy nie śpią. `note` i `tick` muszą iść pod tą samą blokadą co zapis do dziennika, inaczej licznik może wyprzedzić swój "pierwszy" wpis.

Jednostki: `Written` i cztery odmowy liczą **żądania**; `SilentDrop` liczy **pominięte wartości** (D-14). Żądanie przyjęte w części: +1 do `Written`, +k do `SilentDrop`. Żądanie w całości pominięte: tylko `SilentDrop`.

### Nazwy i treść (swoboda Claude'a)

| Akcja (autor `modbus`) | Detail |
|---|---|
| `MODBUS_WRITE` | `FC06 addr=100 R100=888`; wiele: `FC16 addr=100 qty=12 R100=1 R101=2 … +4 more` (limit 8) |
| `MODBUS_WRITE_COUNT` | `requests=118` |
| `MODBUS_WRITE_REFUSED` | `reason=write_disabled FC06 addr=0 qty=1`; dla `silent_drop` z listą pominiętych |
| `MODBUS_WRITE_REFUSED_COUNT` | `reason=write_disabled requests=240`; `reason=silent_drop values=3` |

Najgorszy przypadek przy ciągłym zalewie: 6 wpisów o licznikach na minutę.

### Zegar i koniec wątku

`run_server` dziś robi `select!` na `serve` i `shutdown` (`modbus.rs:567-595`). Przerobić na pętlę z `tokio::pin!(serve)` i `tokio::time::interval(1 s)`; taki prototyp kompiluje się (future zostaje `Send`, istniejący `tokio::spawn(run_server(..))` działa) i przechodzą wszystkie testy `[VERIFIED: run]`. Zegar znika razem z pętlą.

`ServerThread` po `block_on(run_server)` robi `drop(runtime)`, co zamyka gniazda i kasuje zadania połączeń, potem `running=false` (`modbus.rs:649-654`). `flush()` wstawić **między** te dwie linie: nie ma już współbieżnych zapisów, a `stop()` czeka na `join`, więc licznik trafia do dziennika przed `MODBUS_STOP`, `MODBUS_SET_PORT` i `MODBUS_SET_PORT_FAILED` (D-15). Obejmuje to też pętlę serwera, która skończyła się sama.

Drobne: po restarcie w `set_modbus_port` (i po `start_modbus`) bardzo szybki klient może dostać `MODBUS_WRITE` przed wpisem komendy. Nie narusza D-15 (dotyczy licznika).

### Przełączenie zgody

Tu serwer działa dalej. Metoda typu `write_log.toggle(|| { memory.set_allow_modbus_write(allow) }, || audit.record(..))` wykonuje pod blokadą licznika: zmianę bramki, `flush`, wpis o przełączeniu. Żądanie w locie kończy się w całości przed albo po.

### Kolejność blokad

`Lifecycle` → (join wątku) ; `WriteLog` → blokady obszarów pamięci (krótkie, zwalniane przed `record`) ; `WriteLog` → `AuditTrail.inner` → bufor logów. Nigdy w drugą stronę: nic nie bierze `WriteLog`, trzymając `AuditTrail`. Silnik i `scan_gate` nie dotykają ani licznika, ani dziennika (`grep audit engine.rs` pusty) `[VERIFIED: read]`. Nie trzymać `parking_lot` guard przez `.await`.

### Wolny zapis pliku

`record` dopisuje plik synchronicznie pod blokadą `AuditTrail` (`audit.rs:447-501`). Wątek serwera ma runtime `current_thread`, więc wolny dysk wstrzymałby na ten czas wszystkich klientów, ale tylko przy kilku zapisach na minutę. Komendy synchroniczne (główny wątek) mogą czekać na tę blokadę, tak jak dziś. Nie dodawać osobnego wątku zapisującego: psułby gwarancję z D-21 i kolejność.

### Wyjście z aplikacji

```rust
let app = tauri::Builder::default()
    /* jak dziś */
    .build(tauri::generate_context!())
    .expect("error while running PLC Ladder Simulator Pro");
app.run(|app, event| {
    if let tauri::RunEvent::Exit = event {
        if let Some(state) = app.try_state::<AppState>() {
            state.modbus.stop(); // wątek serwera opróżnia liczniki; bez wpisu MODBUS_STOP
        }
    }
});
```

Użyć `Exit`, nie `ExitRequested`:
- Zamknięcie ostatniego okna (przycisk, `discard_and_close`, własne "Quit" z `close_guard`): `CloseRequested` → `ExitRequested` → `Exit` `[VERIFIED: read tauri-runtime-wry-2.11.4/src/lib.rs:4185-4187 i obsługa okna]`.
- macOS `terminate:` (Dock → Quit, wylogowanie, domyślne Cmd+Q, gdyby `replace_quit_item` zawiodło): pomija `ExitRequested` i `close_guard`, ale daje `applicationWillTerminate` → `LoopDestroyed` → `Exit` `[VERIFIED: read tao-0.35.3 app_delegate.rs:132-134, app_state.rs:268-275]`, nieuruchomione.
- Po `Exit` idzie `process::exit`, więc `Drop` nie zadziała; opróżnienie musi być jawne.

Nieobjęte: `kill -9`, `SIGTERM`/Ctrl+C (brak obsługi sygnałów), awaria i `abort`, utrata zasilania `[ASSUMED]`. `stop()` może czekać na trwającą komendę `set_modbus_port` (do ok. 4 s).

## 5. Diff w `SET_SYMBOLS`

- Okno wysyła `toSave()` → `cleaned(rows)`: pełna tabela, `name` przycięte (puste → `Unnamed`), `address_display` wyliczone z `area` i `index` (`symbolDraft.svelte.ts:30-57`). Nowy wiersz ma `id = uid("tag")` (`SymbolTableView.svelte`, `addRow`). Water Tank wysyła własną tabelę z `id` `wt_*`, demo w backendzie ma `s_*` `[VERIFIED: read]`.
- **Tożsamość po `id`.** Zmiana nazwy to jedna pozycja "zmienione", nie usunięcie i dodanie.
- Zmieniony: różni się `name`, `area`, `index`, `data_type` lub `comment`. `address_display` pomijać (pochodne) i adres formatować w backendzie z `area`+`index`.
- Backend nie sprawdza unikalności `id`, więc parować kolejne wystąpienia (`HashMap<id, VecDeque>`), bez indeksowania i bez paniki.
- Atomowość: zamiast `set_all` dodać `replace(symbols) -> Vec<PlcSymbol>` (`std::mem::replace` pod jedną blokadą). `remove` powinno zwracać usunięte tagi (dziś `bool`, test w `symbols.rs` do poprawienia).
- Detail: `count=41 added=41 [SIM_EN I0, FLT_LO I1, … +31 more] removed=12 [...] changed=0`; bez różnic `count=12 no changes`. Limit 10 pozycji na listę, nazwa ucinana do np. 40 znaków po `chars()` (nie po bajtach).
- Wczytanie Water Tank przy domyślnych tagach: 41 dodanych, 12 usuniętych.

## 6. Test strażnik (D-19)

W `src-tauri/src/commands/tests.rs` (nie w `lib.rs`, bo `include_str!` objąłby własny tekst testu):

```rust
const LIB: &str = include_str!("../lib.rs");
// 1. dokładnie jedno wystąpienie "generate_handler!["
// 2. wytnij do pierwszego ']', usuń komentarze "//", podziel po ',', trim, odrzuć puste
// 3. każdy element MUSI zaczynać się od "commands::", inaczej panic z treścią elementu
// 4. zbiór == STATE_CHANGING ∪ OTHER, listy rozłączne, bez powtórzeń
```

Tryby zawodu i obrona: `#[cfg]` wewnątrz makra daje element bez `commands::` → test pada (pkt 3); komenda z innego modułu jw.; drugie `invoke_handler` → pkt 1; komenda napisana, ale niezarejestrowana, nie jest wykrywana (i nie da się jej wywołać). Cecha `dev-mcp` nie rejestruje komend; `dev_mcp` działa przez `eval` i `request_quit` `[VERIFIED: read lib.rs:117-159, dev_mcp.rs]`. Komendy wtyczek rdzenia (`core:window`) nie są na liście i nie zmieniają stanu symulatora. Strażnik nie sprawdza, że dla każdej pozycji istnieje test; to sprawdza weryfikacja planu.

## 7. Globalny `LOG_STORE` w testach

Testy biblioteki nie instalują subskrybenta (`init()` jest tylko w `run()`), więc nic samo nie pisze do globalnego bufora, a istniejące testy `logbuf` używają lokalnego `LogStore` `[VERIFIED: read logbuf.rs, lib.rs:33-38]`. Zalecenie:

- `#[cfg(test)] pub(crate) fn push_for_test(msg)` w `logbuf.rs` (bez `tracing::with_default`: pamięć podręczna callsite bywa zawodna przy równoległych testach `[ASSUMED]`).
- **Jeden** test woła globalne czyszczenie: wstawia linię z unikalnym znacznikiem, woła `clear_logs`, sprawdza `n >= 1`, brak znacznika w `snapshot` i `detail == format!("removed={n}")` (z liczbą zwróconą, nie z góry założoną).
- Inne testy nie zakładają nic o zawartości globalnego bufora.

W działającej aplikacji `record` loguje `info!("audit")` po czyszczeniu, więc w Logs zostaje ta linia (D-05) `[VERIFIED: read audit.rs:489-494]`.

## 8. Frontend

| Element | Zmiana |
|---|---|
| `api.ts` mock | brak: `remove_symbol` → ogólne `{ok:true,data:null}`, `clear_logs` → `0`, okno `remove_symbol`/`upsert_symbol` nie woła |
| `types.ts` | brak: `AuditEntry.actor` już jest (linie 178-188) |
| store | brak; nic nie czyta treści wpisów (tylko wyświetlanie i eksport) |
| `AuditPanel.svelte` | `<th>Actor</th>` i `<td>{e.actor}</td>` między Time a Action; widok przewija się jako całość (`.tia-center-body > *` ma `overflow:auto`) |

Testy panelu: `AuditPanel.test.ts` renderuje przez `svelte/server`, a wpisy ładują się w `onMount`, więc **żaden test nie widzi wierszy**. Zautomatyzować można tylko kolejność nagłówków; komórkę i układ przy 1024x700 sprawdzić w oknie (D-23). Pozostałe testy panelu nie wymagają zmian. `api.test.ts` czyta `commands::(\w+)` z `lib.rs`; bez zmian.

## 9. Zalew wpisów przy Water Tank

- `WATER_TANK_MEMORY_SEED` (`waterTankProgram.ts:452`): 19 rejestrów + 1 wejście. Dziś 1 wpis (`SET_DISCRETE`), po fazie **20** (+19), do tego `UPDATE_PROGRAM`, `SET_SYMBOLS`, ewentualnie `MODBUS_SET_MAP`.
- `record` **nie robi fsync** (brak `sync_all`/`sync_data` w `src-tauri/src`), tylko `open` + kontrola końca + `write_all` `[VERIFIED: read]`.
- Pomiar w profilu testowym, macOS, APFS: 20 wpisów 2,0 ms (pusty dziennik), 0,7 ms (przy 5000 wpisów); wpis ok. 400 B; `entries()` dla 5020 wpisów 0,9 ms `[VERIFIED: run]`.
- Dla porównania 20 × `write`+fsync to 70-90 ms `[VERIFIED: run]`.

Koszt pomijalny; nie grupować i nie dodawać fsync.

## Don't Hand-Roll

| Problem | Nie budować | Użyć |
|---|---|---|
| Test komend | wydzielonej "logiki" obok komend, atrapy `State` | `tauri::test::mock_app` + `manage` |
| Czas w testach licznika | `sleep`, zegara globalnego | `Instant` jako argument |
| Lista komend | makra generującego rejestrację | `include_str!` + parse |
| Zapis dziennika | kolejki i wątku zapisującego | istniejące `AuditTrail::record` |

## Common Pitfalls

1. **FC15 zamyka aplikację (poza zakresem fazy).** Ramka `00 01 00 00 00 08 01 0F 00 00 00 10 01 FF` (ilość 16, 1 bajt danych): `decode_packed_coils` robi `bytes[i / 8]` bez sprawdzenia (`tokio-modbus-0.16.1/src/codec/mod.rs:509-515`). Minimalny serwer z `panic = "abort"` kończy się kodem 134, `call` nie jest wywoływane `[VERIFIED: run]`; w profilu dev ginie tylko zadanie połączenia. 0.17.0 ma ten sam kod dekodera `[VERIFIED: read]`, więc aktualizacja nie pomoże. Wymaga działającego serwera (domyślnie wyłączony, tylko localhost). Skutek dla fazy: liczniki giną, a test D-23 i fuzz klienta mogą ubić aplikację. Możliwa naprawa bez forka: `Server::serve` przyjmuje dowolny transport `AsyncRead + AsyncWrite` (`server/tcp.rs`), więc da się owinąć `TcpStream` filtrem sprawdzającym ramkę przed dekoderem.
2. **Zdublowany "pierwszy" wpis lub licznik przed nim:** `note`/`tick` i `record` poza jedną blokadą.
3. **Liczniki gubione przy zatrzymaniu:** `flush` w komendzie zamiast w wątku serwera (ściga się z połączeniami).
4. **Test startujący serwer na 5020:** `ModbusController::new` ma port 5020; najpierw `set_modbus_port` (przy zatrzymanym serwerze tylko zapisuje) na port z `bind("127.0.0.1:0")`.
5. **Silnik zostawiony w RUN po teście:** kończyć `stop_simulation`.
6. **Asercja `STOP_SIMULATION`:** `scan_count` czytać z pamięci po `stop` (po powrocie `stop` żaden skan go nie podbije).
7. **Zmiana `ModbusController::new`:** dochodzi `Arc<AuditTrail>`; poprawić `lib.rs` i testy w `modbus.rs`. `audit` powstaje w `setup` przed kontrolerem, a `audit.open` i tak przed jakimkolwiek startem serwera.

## Runtime State Inventory

Nie dotyczy (bez zmian nazw i migracji). Nowe nazwy akcji trafiają tylko do nowych wpisów; format hasha bez zmian.

## Environment Availability

| Zależność | Po co | Dostępne |
|---|---|---|
| cargo / rustc 1.97.1, toolchain 1.88.0 | build, testy | tak |
| Node + `node_modules` | vitest, svelte-check | tak |
| klient Modbus do D-23 | kontrola w oknie | wystarczy skrypt z surowym TCP; nie dodawać zależności |
| Docker | jednorazowa próba na Linuksie | tak (nie jest potrzebny fazie) |

## Validation Architecture

### Test Framework

| Własność | Wartość |
|---|---|
| Rust | wbudowany harness + `tauri::test` (dev-dependency) |
| Frontend | Vitest 4.1.10, `vitest.config.ts` |
| Quick | `cd src-tauri && cargo test --all-features commands` lub `write_log` / `modbus` |
| Full | `cd src-tauri && cargo fmt --all -- --check && cargo clippy --all-targets --all-features -- -D warnings && cargo test --all-features`; potem w korzeniu `npm run test && npm run check && npm run build` |

Czasy zmierzone na tym Macu (Apple Silicon), na niezmienionym kodzie `[VERIFIED: run]`:

| Polecenie | Czas | Wynik |
|---|---|---|
| `cargo test --all-features` (zależności skompilowane częściowo z prób) | 40 s | 208 testów |
| `cargo test --all-features` po zmianie `commands.rs` | 3,7 s | |
| `cargo test --all-features commands` po zmianie | 1,8 s | |
| `cargo clippy --all-targets --all-features -- -D warnings` pierwszy / kolejny | 11 s / 1,1 s | |
| `cargo fmt --all -- --check` | 0,1 s | |
| `npm run test` | 1,8 s | 31 plików, 465 testów |
| `npm run check` | 2,0 s | |
| `vite build` | 1,2 s | |

Pierwsza kompilacja testów w pustym `target` trwała ok. 45 s.

### Phase Requirements → Test Map

| Req | Zachowanie | Typ | Komenda | Plik |
|---|---|---|---|---|
| TEST-01/03 | 23 komendy: zmiana stanu i dokładny wpis | unit | `cargo test commands` | Wave 0 (`commands/tests.rs`) |
| TEST-02 | odmowy: błąd, stan bez zmian, właściwy brak wpisu / `*_FAILED` | unit | jw. | Wave 0 |
| TEST-03 | strażnik listy komend | unit | jw. | Wave 0 |
| AUDIT-04 | nowe wpisy wymuszeń, tagów, `CLEAR_LOGS`; diff `SET_SYMBOLS` (bez różnic, ucięcie, powtórzone `id`) | unit | `cargo test commands symbols` | Wave 0 |
| AUDIT-04 | nagłówek Actor | unit | `npm run test -- AuditPanel` | istnieje, dopisać |
| AUDIT-05 | maszyna stanów: pierwszy, 60 s, koniec serii, flush, 6 rodzajów | unit | `cargo test write_log` | Wave 0 |
| AUDIT-05 | powody odmów, Silent drop częściowy i pełny, FC22/23, wyjątki bez zmian | unit | `cargo test modbus` | dopisać |
| AUDIT-05 | przez gniazdo: nowe połączenie na każdy zapis daje jeden wpis (D-11); licznik przed `MODBUS_STOP`, `MODBUS_SET_PORT`, przełączeniem | integracyjny | `cargo test modbus` | dopisać (pomocniki `running_server`, `connect`, `write_r0`) |
| AUDIT-05 | opróżnienie przy wyjściu (funkcja wołana z `RunEvent::Exit`) | unit | `cargo test` | Wave 0 |
| D-21 | `EXPORT_AUDIT` w zwróconym raporcie | unit | `cargo test commands` | Wave 0 |
| D-23 | kryteria 1 i 2 w oknie osobnej kopii | manual | — | ostatni plan |

`cargo test` przyjmuje jeden filtr; przy dwóch modułach użyć `cargo test --all-features -- commands symbols`.

### Sampling Rate
Po zadaniu: quick dla dotkniętego modułu. Po fali: pełny zestaw. Przed `/gsd:verify-work`: pełny zestaw zielony.

### Wave 0 Gaps
- [ ] `Cargo.toml`: `[dev-dependencies] tauri` z `test`
- [ ] generyczny `start_simulation`; `State` w `clear_logs`
- [ ] `commands/tests.rs` z pomocnikami `app()`, `last_entry()`
- [ ] `plc/write_log.rs` z testami
- [ ] `logbuf::push_for_test`

## Security Domain

| ASVS | Dotyczy | Kontrola |
|---|---|---|
| V2 Authentication / V3 Session | nie | Modbus nie ma uwierzytelniania; chronią localhost i bramka zapisu |
| V4 Access Control | tak | bramka zapisu i ochrona reguł, bez zmian (D-16) |
| V5 Input Validation | tak | walidacja adresów w `PlcMemory` i mapie; ograniczone listy i nazwy w detail |
| V6 Cryptography | bez zmian | `sha2`, łańcuch bez klucza |
| V7 Logging | tak, główny temat | autor `modbus` nadawany przez serwer; agregacja |

| Zagrożenie | STRIDE | Obrona |
|---|---|---|
| Zalew dziennika zapisami lub odmowami, reconnect na każdy zapis | DoS / Repudiation | wspólny licznik serwera, stała liczba rodzajów |
| Długie lub dziwne nazwy tagów w detail | Tampering | obcięcie po znakach; JSON ucieka znaki nowej linii |
| Zmiana bez śladu przez nową komendę | Repudiation | test strażnik |
| Jeden pakiet zamyka aplikację | DoS | poza zakresem fazy, Open Question 1 |
| Kto naprawdę działał | Repudiation | `operator` nie identyfikuje osoby; poza zakresem |

## State of the Art

`[VERIFIED: read]` `tauri::test` jest w dokumentacji modułu oznaczony jako niestabilny ("This module is unstable"). Wersję trzyma `Cargo.lock`; przy aktualizacji Tauri testy mogą wymagać poprawek.

## Assumptions Log

| # | Twierdzenie | Gdzie | Ryzyko |
|---|---|---|---|
| A1 | `cargo llvm-cov` działa z cechą `test` | §1 | czerwone zadanie coverage w CI |
| A2 | `SIGTERM`, `kill`, zamknięcie systemu Windows nie dają `RunEvent::Exit` | §4 | dokumentacja zaniża lub zawyża gwarancję |
| A3 | `tracing::with_default` bywa zawodne przy równoległych testach | §7 | żadne, obejście jest prostsze |

Ścieżki wyjścia (przyciski, Cmd+Q, Dock) są przeczytane, nie uruchomione; kontrola D-23 może dodać krok "zapis, potem Quit, potem odczyt pliku dziennika kopii".

## Open Questions (RESOLVED)

1. **Panika FC15 (Pułapka 1): naprawić teraz czy osobno?** Poza zakresem fazy 4, ale łamie Core Value. Zalecenie: zgłosić użytkownikowi przed planowaniem i zrobić jako osobne szybkie zadanie (filtr ramki + test), nie dokładać po cichu do fazy. RESOLVED dla fazy 4: poza zakresem; o osobnym zadaniu decyduje użytkownik. Plany fazy nie naprawiają tej paniki, a klient w próbach D-23 nie wysyła takiej ramki.
2. **FC21 (Write File Record)** to też żądanie zapisu, a D-09 wymienia tylko FC22 i FC23. Zalecenie: liczyć `Custom(0x15, _)` jako `unsupported` (jedna linia, zgodne z "wszystkie żądania zapisu"). RESOLVED: tak, FC21 liczy się jako odmowa `unsupported`; odpowiedź protokołu bez zmian.
3. **FC15/16 z ilością 0.** Bez wpisu, gdy potwierdzone; odmowa przy wyłączonym zapisie liczona normalnie. RESOLVED.
4. **Co liczy licznik.** Żądania, dla `silent_drop` wartości. RESOLVED.
5. **Czy zmiana mapy lub alokacji kończy serię.** Nie: D-12 ich nie wymienia. RESOLVED.
6. **Bezpośrednie wywołanie czy IPC.** Bezpośrednio. RESOLVED.

## Sources

### Primary (HIGH)
- Kod repozytorium na `aa5330c`: `commands.rs`, `lib.rs`, `audit.rs`, `symbols.rs`, `logbuf.rs`, `close_guard.rs`, `memconfig.rs`, `plc/{modbus,modbus_map,engine,memory,compiler}.rs`, `AuditPanel.svelte`, `api.ts`, `plc.svelte.ts`, `symbolDraft.svelte.ts`
- `~/.cargo/registry/src`: `tauri-2.11.5` (`Cargo.toml`, `src/test/`, `src/app.rs`), `tauri-runtime-wry-2.11.4`, `tao-0.35.3`, `tokio-modbus-0.16.1` (`codec/`, `server/tcp.rs`), `tokio-modbus-0.17.0` (`codec/mod.rs`)
- Eksperymenty w jednorazowej kopii (scratchpad), katalog `target` usunięty po pracy

## Metadata

**Confidence:** stos i testy HIGH (uruchomione); architektura licznika HIGH (kod przeczytany, pętla z zegarem sprawdzona, sam licznik nienapisany); zdarzenia wyjścia MEDIUM (tylko czytane).
**Valid until:** do zmiany `Cargo.lock`, ok. 30 dni.
