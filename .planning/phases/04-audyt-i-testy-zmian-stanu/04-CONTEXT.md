# Phase 4: Audyt i testy zmian stanu - Context

**Gathered:** 2026-12-25
**Status:** Ready for planning
**Tryb:** `--auto`. Decyzje wybrał agent na podstawie kryteriów fazy, kodu na `567ab31` i wcześniejszych decyzji użytkownika. Użytkownik nie potwierdzał ich pojedynczo.

<domain>
## Phase Boundary

Każda zmiana stanu symulatora wywołana z aplikacji albo przez klienta Modbus zostawia czytelny ślad w dzienniku audytu, a 23 komendy zmieniające stan są chronione testami.

Wymagania: AUDIT-04, AUDIT-05, TEST-01, TEST-02, TEST-03.

Poza fazą: wpisy o zmianach robionych przez sam program LAD i silnik (skan, przejście w FAULT), filtrowanie i wyszukiwanie w widoku, rotacja dziennika, HMAC, nowe funkcje edytora.

</domain>

<decisions>
## Implementation Decisions

### Wpisy z aplikacji (AUDIT-04)
- **D-01:** Każde udane wymuszenie zostawia jeden wpis autora `operator` z adresem i nową wartością, w stylu istniejącego `SET_DISCRETE` (`I0=true`): `SET_COIL` `Q5=true`, `SET_HOLDING` `R100=888`, `SET_MEMORY_BIT` `M5=true`, `SET_MEMORY_WORD` `MR5=12`. Wpis powstaje także, gdy nowa wartość jest równa starej. Starej wartości wpis nie podaje. — **Reversibility:** costly — nazwy akcji zostają na stałe w dziennikach użytkowników.
- **D-02:** `upsert_symbol` zostawia `UPSERT_SYMBOL`, a `remove_symbol` zostawia `REMOVE_SYMBOL`; oba z nazwą i adresem tagu.
- **D-03:** Usunięcie tagu o nieznanym id zwraca błąd i nie zostawia wpisu, bo nic się nie zmieniło. Dziś odpowiada `ok`. Okno tej komendy nie używa.
- **D-04:** Okno zapisuje tagi wyłącznie przez `set_symbols` z całą tabelą, więc wpis `SET_SYMBOLS` musi mówić, co się zmieniło: obok `count` podaje dodane, usunięte i zmienione tagi z nazwą i adresem. Lista jest ucinana do ustalonej liczby pozycji z dopiskiem, ile pominięto, żeby wczytanie projektu (kilkadziesiąt tagów) nie dawało wpisu bez granic. Zapis bez różnic też zostawia wpis i mówi, że zmian nie było.
- **D-05:** `clear_logs` zostawia `CLEAR_LOGS` z liczbą usuniętych wpisów. Najpierw czyszczenie, potem wpis: w pustym widoku Logs zostaje jedna linia o tym, że go wyczyszczono.
- **D-06:** Istniejące wpisy (nazwy, treść, format hasha) pozostają bez zmian, poza rozszerzeniem treści `SET_SYMBOLS`. Odrzucone wywołania zostawiają wpis tylko tam, gdzie robią to dziś (`*_FAILED`), bo odmowa nie zmienia stanu.
- **D-07:** Nieudany zapis dziennika nie blokuje operacji ani nie zmienia odpowiedzi komendy (D-01 fazy 3 obowiązuje dla nowych wpisów).

### Widok Audit trail
- **D-08:** Tabela dostaje kolumnę `Actor` między `Time` a `Action`. Dziś autora w ogóle nie widać, a kryterium 1 i 2 go wymagają. Wartości bez tłumaczenia: `operator`, `system`, `modbus`. Bez kolorów, filtrów i innych zmian w widoku. Tabela nadal przewija się w swoim obszarze przy oknie 1024x700.

### Zapisy Modbus (AUDIT-05)
- **D-09:** Wpisy z sieci mają autora `modbus`. Liczą się wszystkie żądania zapisu (FC05, FC06, FC15, FC16 oraz nieobsługiwane FC22 i FC23 jako odmowy). Odczyty nie zostawiają wpisów.
- **D-10:** Pierwszy przyjęty zapis zostawia od razu wpis z funkcją, adresem Modbus, adresem PLC i wartością; przy wielu wartościach z ich liczbą i ograniczoną listą. Kolejne są tylko liczone.
- **D-11:** Licznik jest wspólny dla całego serwera, a nie dla połączenia. Klient, który łączy się na nowo przy każdym zapisie, dawałby inaczej wpis na każdy zapis.
- **D-12:** Liczba kolejnych zapisów trafia do dziennika raz na 60 s, jeśli coś przybyło, oraz przy zatrzymaniu serwera, zmianie portu, przełączeniu zgody na zapis i zamknięciu aplikacji. Gdy przez całe 60 s nic nie przyszło, seria się kończy i następny zapis znów jest pierwszy. Klient piszący bez przerwy daje więc najwyżej jeden wpis o zapisach na minutę. Zabicie procesu gubi najwyżej liczbę z ostatniej minuty i dokumentacja to mówi.
- **D-13:** Odmowy działają tak samo, osobno dla każdego powodu: zapis wyłączony, adres chroniony, adres spoza mapy lub pamięci, funkcja nieobsługiwana. Pierwsza odmowa z danego powodu zostawia wpis od razu, kolejne są liczone. Liczba powodów jest stała, więc klient nie zaleje dziennika przy wyłączonym zapisie.
- **D-14:** W trybie `Silent drop` klient dostaje potwierdzenie, choć wartość nie została zapisana. Dziennik liczy pominięte wartości jako odmowę z osobnym powodem, a nie jako zapis. Żądanie przyjęte w części zostawia ślad w obu licznikach.
- **D-15:** Wpis o liczbie zapisów poprzedza wpis o zdarzeniu, które kończy serię (`MODBUS_STOP`, `MODBUS_SET_PORT`, `MODBUS_SET_WRITE_ENABLED`), żeby kolejność w dzienniku odpowiadała kolejności zdarzeń.
- **D-16:** Odpowiedzi protokołu, kody wyjątków i to, które zapisy przechodzą, nie zmieniają się. Domyślne ustawienia (localhost, serwer i zapis wyłączone) zostają. Dziennik nie jest dotykany z wątku skanu ani pod blokadami obrazu procesu.

### Testy komend (TEST-01, TEST-02, TEST-03)
- **D-17:** Testy wywołują prawdziwe funkcje komend z `commands.rs` na prawdziwym `AppState`, a nie ich kopie ani wydzieloną logikę obok. Do tego służy cecha `test` pakietu `tauri`, włączona tylko w `[dev-dependencies]`. Nie dochodzi nowa zależność i nic nie trafia do wydania.
- **D-18:** Każda z 23 komend ma test sprawdzający zmianę stanu i dokładną treść wpisu (autor, akcja, szczegóły). Każda, która może odrzucić dane, ma test błędu i niezmienionego stanu. Komendy, które nie mogą odrzucić danych, są wypisane z powodem.
- **D-19:** Test strażnik porównuje listę komend zarejestrowanych w `lib.rs` z podziałem na zmieniające stan i pozostałe. Nowa komenda bez przypisania psuje test.
- **D-20:** Testy nie dotykają prawdziwego dziennika użytkownika ani stałych portów i nie zależą od kolejności uruchamiania. Bufor logów jest globalny dla procesu, więc test `clear_logs` nie może zakładać, że jest jedynym użytkownikiem.
- **D-21 [folded]:** Przy okazji dochodzi test z IN-08 fazy 3: `export_audit_report` zapisuje wpis przed odpowiedzią, bo od tego zależy świeżość komunikatu po eksporcie.

### Dokumentacja
- **D-22:** `docs/ARCHITECTURE.md` (sekcja Audit log) mówi, co zostawia wpis, a co nie (program, silnik, odczyty, odmowy z aplikacji). `docs/MODBUS.md` opisuje pierwszy zapis, liczniki, 60 s i to, co ginie przy zabiciu procesu. Liczba komend w dokumentach i ROADMAP pozostaje zgodna z `lib.rs`.

### Kontrola w oknie
- **D-23 [informational]:** Ostatni plan sprawdza kryteria 1 i 2 w prawdziwym oknie osobnej kopii (`com.plc-ladder-sim.verify`, własny `HOME`, inny port) z klientem Modbus. Prawdziwego dziennika użytkownika nie wolno dotknąć.
- **D-24 (decyzja użytkownika przy UAT, IN-01):** Podtytuł widoku Audit trail wymienia też klienta Modbus: `Operator, system and Modbus client actions in a SHA-256 hash chain.` To jedyny wyjątek od D-08. Dokładne brzmienie wybrał agent. Komentarz w nagłówku `audit.rs` zostaje bez zmian, bo plik jest poza zakresem fazy.

### Claude's Discretion
- Nazwy akcji Modbus i dokładny zapis szczegółów, o ile są czytelne i spójne z istniejącymi.
- Podział kodu licznika zapisów (osobny moduł lub część `modbus.rs`) i sposób przekazania dziennika do serwera.
- Limity długości list w szczegółach wpisów.

</decisions>

<canonical_refs>
## Canonical References

**Downstream agents MUST read these before planning or implementing.**

### Reguły projektu
- `AGENTS.md` — ścieżka skanu nigdy nie panikuje; definicja ukończenia
- `.github/instructions/rust.instructions.md` — reguły dla kodu Rust
- `.github/instructions/frontend.instructions.md` — reguły dla frontendu

### Zakres
- `.planning/ROADMAP.md` — kryteria sukcesu fazy 4 i lista 23 komend
- `.planning/REQUIREMENTS.md` — AUDIT-04, AUDIT-05, TEST-01, TEST-02, TEST-03
- `.planning/PROJECT.md` — Key Decisions: zapisy Modbus zbiorczo, wymuszenia i symbole w audycie

### Zachowanie dziennika z fazy 3
- `.planning/phases/03-widoczne-awarie-dziennika-audytu/03-CONTEXT.md` — D-01 (operacja działa mimo awarii zapisu), D-02, D-16, D-20
- `.planning/phases/03-widoczne-awarie-dziennika-audytu/03-REVIEW.md` — IN-08

### Dokumentacja do aktualizacji
- `docs/ARCHITECTURE.md` §Audit log
- `docs/MODBUS.md`
- `README.md` — punkt "Audit trail"

</canonical_refs>

<code_context>
## Existing Code Insights

### Reusable Assets
- `AuditTrail::record(actor, action, detail, program_hash)` w `src-tauri/src/audit.rs`: dopisuje do łańcucha i pliku, awarię zgłasza sam. Bez otwartego pliku trzyma wpisy w pamięci.
- `ScanEvents` jest zaimplementowane dla `AppHandle<R>` z dowolnym `Runtime` (`plc/engine.rs`), więc silnik da się uruchomić na atrapie okna z `tauri::test`.
- Testy w `plc/modbus.rs`: `free_port`, `running_server`, `connect`, `write_r0`, `water_tank`, pomocniki FC15 i FC16.
- `src/shared/lib/api.test.ts` porównuje nazwy komend z listą w `lib.rs`.

### Established Patterns
- Komendy zwracają `CommandResult<T>` i zapisują audyt po zmianie stanu (`update_program` robi to przed załadowaniem).
- `start_simulation` przyjmuje `tauri::AppHandle` z domyślnym runtime; do testu musi być generyczna. `clear_logs` nie ma dziś dostępu do `AppState`.
- Zapisy Modbus przechodzą przez `handle_request` → `write_coils` / `write_holdings`; odmowa z powodu bramki, ochrony i braku adresu powstaje w różnych miejscach, a `IllegalDataAddress` oznacza kilka powodów.
- Serwer Modbus ma własny wątek z runtime `current_thread`; `stop` czeka na jego koniec.
- `lib.rs` kończy się na `.run(generate_context!())`, bez obsługi zdarzenia zamknięcia aplikacji.

### Integration Points
- `src-tauri/src/commands.rs`: `set_coil`, `set_holding_register`, `set_memory_bit`, `set_memory_word`, `upsert_symbol`, `remove_symbol`, `set_symbols`, `clear_logs`.
- `src-tauri/src/plc/modbus.rs`: `PlcModbusService::call`, `handle_request`, `ModbusController::{new, start, stop, set_port}`.
- `src-tauri/src/lib.rs` `setup`: kolejność tworzenia `AuditTrail` i `ModbusController`; zamknięcie aplikacji.
- `src/features/audit/AuditPanel.svelte`: tabela wpisów.

</code_context>

<specifics>
## Specific Ideas

- `seedWaterTankMemory` w `plc.svelte.ts` wysyła przy wczytaniu Water Tank serię `set_holding_register` i `set_discrete_input`. Po D-01 każda zostawi wpis. To rzeczywiste zmiany stanu, więc zostają w dzienniku.
- `set_modbus_port` na zajęty port zwraca błąd, ale serwer jest już zatrzymany, a port zmieniony. To awaria otoczenia, nie błędne dane; wpis `MODBUS_SET_PORT_FAILED` już powstaje. Test błędnych danych używa portu 0.

</specifics>

<deferred>
## Deferred Ideas

- Wpis audytu przy przejściu silnika w FAULT — zmiana wywołana przez program, nie przez operatora ani klienta.
- Filtr według autora lub akcji w widoku Audit trail.
- Rotacja lub punkty kontrolne dziennika (PERF-01).
- Rozróżnienie w audycie, czy komendę wywołał człowiek, czy skrypt deweloperski.

</deferred>

---

*Phase: 4-Audyt i testy zmian stanu*
*Context gathered: 2026-12-25*
