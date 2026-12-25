# Phase 3: Widoczne awarie dziennika audytu - Research

**Researched:** 2026-12-25
**Domain:** zapis i odczyt pliku JSONL w Rust (std), łańcuch SHA-256, store i widoki Svelte 5
**Confidence:** HIGH dla stanu kodu i zachowania na macOS; MEDIUM dla Windows (źródła std i sprawdzenie typów, bez uruchomienia)

Uwzględnia `03-CONTEXT.md` z D-01..D-20 i zatwierdzony `03-UI-SPEC.md` (commit `3b6beb5`).

<user_constraints>
## User Constraints (from CONTEXT.md)

### Locked Decisions

#### Nieudany zapis (AUDIT-01)
- **D-01:** Operacja kończy się powodzeniem, silnik skanuje dalej, wpis zostaje w pamięci i w widoku Audit trail, a użytkownik widzi ostrzeżenie. (Decyzja użytkownika z PROJECT.md: "ostrzegaj i działaj dalej".)
- **D-02:** Wpisy, których nie udało się zapisać, czekają i są dopisywane w kolejności przy następnym zapisie. Plik jest dzięki temu zawsze początkiem łańcucha: chwilowa awaria nie zostawia dziury, którą następny start zgłosiłby jako uszkodzenie.
- **D-03:** Zapis urwany w połowie linii (np. pełny dysk) nie może zostawić śmieci psujących łańcuch na stałe ani skleić się z następnym wpisem.
- **D-04:** Po udanym dopisaniu zaległości ostrzeżenie o zapisie znika samo, a powrót trafia do logów. Bez ponawiania w tle: próba odbywa się przy następnym wpisie. Wpisy niezapisane do zamknięcia aplikacji przepadają i ostrzeżenie to mówi.
- **D-05:** Brak katalogu danych aplikacji albo niemożność jego utworzenia to też awaria zapisu, dziś przechodzi po cichu.

- **D-20:** Plik jest tworzony tylko wtedy, gdy przy starcie go nie było i sesja jeszcze nic do niego nie zapisała. Jeśli zniknie w trakcie pracy, aplikacja nie zakłada nowego od środka łańcucha: zapis się nie udaje i działa D-01. Tak samo utworzony później katalog nie pozwala dopisywać do istniejącego pliku, którego sesja nie wczytała (D-07).

#### Nieczytelny plik przy starcie (AUDIT-02)
- **D-06:** Tylko brak pliku (`NotFound`) jest pierwszym uruchomieniem i nie daje ostrzeżenia. Każdy inny błąd odczytu je daje.
- **D-07:** Gdy pliku nie da się w ogóle odczytać (brak uprawnień, katalog zamiast pliku, błąd I/O), sesja do niego **nie pisze**. Nowe wpisy zaczęłyby w nim drugi łańcuch od zera i uszkodziłyby dobry plik. Wpisy sesji są tylko w pamięci, a ostrzeżenie to mówi.
- **D-08:** Niepoprawne kodowanie to uszkodzona treść, nie błąd odczytu: czytelne linie są wczytywane, nieczytelne liczą się jak nieparsowalne, a łańcuch jest zgłoszony jako uszkodzony.

#### Uszkodzony łańcuch (AUDIT-03)
- **D-09:** Ostrzeżenie pojawia się po każdym starcie, dopóki plik jest uszkodzony, także gdy nie ma w nim ani jednej poprawnej linii. Wpis `AUDIT_CHAIN_WARNING` powstaje w obu przypadkach.
- **D-10:** Aplikacja nie naprawia, nie przenosi i nie kasuje uszkodzonego pliku, bo jest on dowodem. Nowe wpisy są dopisywane za ostatnim czytelnym. Dokumentacja mówi, jak zacząć od nowa: zamknąć aplikację i przenieść plik.
- **D-11:** Widok Audit trail i eksport raportu nie mogą pokazać "CHAIN VALID", gdy plik na dysku był uszkodzony lub nieczytelny. Dziś pokazują, jeśli czytelne wpisy same do siebie pasują.

- **D-19:** Ostrzeżenie w logach i widok Audit trail podają numer linii pierwszej przerwy. Sam `sequence` nie wystarcza: w prawdziwym pliku użytkownika wartość 1 występuje 14 razy.

#### Ostrzeżenie w oknie
- **D-12:** Pasek nad każdym widokiem, pod paskiem FAULT, w kolorze ostrzeżenia (nie czerwony), z tekstem: co się stało, jaki jest skutek i gdzie jest plik. Teksty po angielsku, jak reszta interfejsu.
- **D-13:** Pasek można ukryć do końca sesji, bo trwałe uszkodzenie pokazywałoby go bez przerwy w małym oknie. Nowy rodzaj awarii pokazuje go ponownie. Widok Audit trail pokazuje stan zawsze, także po ukryciu paska.
- **D-14:** Okno pyta backend o stan dziennika, a nie tylko słucha zdarzeń, bo weryfikacja przy starcie kończy się, zanim okno powstanie.
- **D-15:** Pasek mieści się w oknie 1024x700 razem z paskiem FAULT, a długa ścieżka się zawija.

#### Logi
- **D-16:** Awaria i powrót trafiają do logów z przyczyną i ścieżką. Powtarzająca się ta sama awaria nie zalewa bufora logów.

#### Dokumentacja (AUDIT-06)
- **D-17:** Dokumentacja mówi, że łańcuch wykrywa zmianę lub usunięcie wpisów w środku pliku, a nie wykrywa przepisania całego pliku ani obcięcia końca. Opisuje też D-02, D-07 i D-10.
- **D-18:** Opisy obiecujące więcej (nagłówek `audit.rs`: "military/medical grade", "regulated-style log" w widoku, komentarz `load_persisted` o wykrywaniu obcięcia, "tamper-evidence") zostają poprawione do stanu faktycznego.

### Claude's Discretion
- Kształt stanu dziennika i sposób przekazania go do okna (osobna komenda, pole statusu, zdarzenie jako uzupełnienie).
- Sposób spełnienia D-03 (przycięcie pliku do poprzedniej długości, zapis od nowej linii itp.).
- Sposób testowania awarii zapisu i odczytu na macOS, Linux i Windows bez zależności od uprawnień roota.
- Czy zmieniać uprawnienia Tauri: nie wolno ich poszerzać.

### Deferred Ideas (OUT OF SCOPE)
- Przycisk "zacznij nowy dziennik" lub rotacja pliku — nowa funkcja.
- Wykrywanie obcięcia końca lub przepisania pliku (HMAC, kotwica poza plikiem) — poza zakresem etapu.
- Wpisy audytu dla wymuszeń, symboli i Modbus — faza 4.

### Specific Ideas
- Prawdziwy przypadek (odczyt 2026-12-25, bez zmian w pliku): dziennik użytkownika ma 1774 poprawne linie i 14 miejsc, w których `prev_hash` nie pasuje. 13 z nich to starty z 19-20 lipca 2026: ówczesna wersja nie wczytywała pliku i zaczynała łańcuch od zera przy każdym uruchomieniu. Ostatnie to `AUDIT_CHAIN_WARNING` w linii 526 z numerem liczonym od całego pliku. Od tej linii łańcuch jest ciągły. Po fazie 3 ten użytkownik zobaczy ostrzeżenie przy każdym starcie, dopóki nie przeniesie pliku, więc tekst nie może sugerować, że ktoś na pewno zmienił wpisy; dokumentacja wymienia tę przyczynę.
- Użytkownik w fazie 2 uznał komunikat w dolnym pasku za nieczytelny i chciał pełnego tekstu w widocznym miejscu. To samo dotyczy tego ostrzeżenia.
</user_constraints>

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|------------------|
| AUDIT-01 | Nieudany zapis wpisu do pliku daje widoczne ostrzeżenie w UI i w logach, a operacja i symulacja działają dalej | Wzorce 2, 3, 6, 7 |
| AUDIT-02 | Nieczytelny plik audytu przy starcie nie jest traktowany jak pierwsze uruchomienie i użytkownik widzi ostrzeżenie | Wzorzec 1, tabela błędów I/O |
| AUDIT-03 | Uszkodzony łańcuch zawsze daje ostrzeżenie, także gdy żadnej linii nie da się sparsować | Wzorzec 4 (numer linii), poprawka warunku w `lib.rs` |
| AUDIT-06 | Dokumentacja opisuje, przed czym łańcuch audytu chroni, a przed czym nie | Sekcja "Dokumentacja" (z próbą ślepych punktów hasha) |
</phase_requirements>

## Summary

Faza nie potrzebuje żadnej nowej zależności. Zmiany są w `audit.rs`, `lib.rs`, jednej nowej komendzie w `commands.rs`, w store, nowym komponencie paska, `AuditPanel.svelte` i dokumentacji. Silnik skanu nie ma żadnego odwołania do audytu [VERIFIED: `grep -rn "audit" src-tauri/src/plc` nie zwraca nic], więc I/O pliku nie może zablokować ścieżki skanu.

Sedno po stronie zapisu to jedna reguła: **dopisuję tylko do pliku w takim stanie, w jakim go zostawiłem** (ta sama długość i ten sam koniec, ewentualnie z kawałkiem właśnie zapisywanej linii). Ta jedna kontrola realizuje D-02, D-03 i D-20: urwana linia jest przycinana, plik podmieniony, skrócony lub pusty nie jest ruszany, a ten sam plik odłożony z powrotem dostaje zaległości po kolei. Zniknięcie pliku wynika z `NotFound` przy otwarciu bez `create`, a pierwsze utworzenie idzie przez `create_new`, więc nie ma wyścigu "sprawdź i utwórz". Prototyp tej reguły przeszedł 6 testów w scratchpad.

Po stronie odczytu: `fs::read` zamiast `read_to_string`, parsowanie linia po linii z numerem linii, czysta funkcja `first_break` bez logowania i trwała informacja "przerwa w linii N" w stanie dziennika. Dzisiejszy `verify_chain` ostrzega przy każdym wywołaniu, a widok Audit woła go co 5 s, co przy uszkodzonym pliku łamie D-16.

**Primary recommendation:** zastąp `entries` i `log_path` w `AuditTrail` jednym `RwLock<Inner>` (wpisy, stan pliku, stan problemu), zapisuj pod tą blokadą przez jedną funkcję `flush`, a okno niech co 1 s pyta nową komendą `get_audit_status`.

## Architectural Responsibility Map

| Capability | Primary Tier | Secondary Tier | Rationale |
|------------|-------------|----------------|-----------|
| Kolejkowanie i zapis wpisów (D-02, D-03, D-20) | `audit.rs` | system plików | Tylko dziennik zna, co jest już w pliku |
| Klasyfikacja przy starcie (D-06..D-09, D-19) | `audit.rs` | `lib.rs` (katalog danych, `AUDIT_CHAIN_WARNING`) | `setup` nie jest testowalne, więc logika ma być w metodzie `AuditTrail` |
| Stan dziennika dla okna (D-14) | komenda `get_audit_status` | store | Weryfikacja kończy się przed powstaniem okna |
| Pasek, ukrywanie, teksty (D-12, D-13, D-15) | store i czysta funkcja TS | komponent paska, `AuditPanel` | Teksty w jednym miejscu (UI-SPEC) |
| `CHECK PASSED` i raport (D-11) | `audit.rs` (`chain_valid`) | `AuditPanel` | Sama zgodność wpisów w pamięci nie wystarcza |
| Symulacja działa dalej (D-01) | silnik skanu | — | Silnik nie dotyka audytu; nic do zrobienia |

## Project Constraints (from CLAUDE.md)

Źródła: `.claude/CLAUDE.md`, `AGENTS.md`, `.github/instructions/rust.instructions.md`, `.github/instructions/frontend.instructions.md` [VERIFIED: przeczytane w tej sesji].

- Ścieżka skanu nigdy nie panikuje; błędy wracają jako `ScanError` (release ma `panic = "abort"`). W `audit.rs` też bez `unwrap` i indeksowania poza testami: panika w komendzie zamyka aplikację.
- `#![forbid(unsafe_code)]`.
- Nie osłabiać domyślnych ustawień: localhost, zapis Modbus wyłączony, CSP, minimalne uprawnienia Tauri.
- Bez zmiany stosu; w tej fazie bez nowych zależności.
- Każda zmiana semantyki wykonania ma test w Rust.
- Definicja ukończenia: `npm run build`, `npm run test`, `npm run check` (0/0), `cargo fmt --all -- --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test --all-features`.
- Komendy zwracają `CommandResult<T>`; wywołania z frontendu przez `shared/lib/api.ts` z mockiem przeglądarkowym.
- Svelte tylko runes; `svelte-check` 0/0.
- Zmiany chirurgiczne; edycje kodu przez komendy GSD; odpowiedzi dla użytkownika po polsku.

## Standard Stack

Bez nowych bibliotek. Używane są: `std::fs` / `std::io`, `serde_json`, `sha2`, `parking_lot`, `tracing`, `uuid`, `chrono` [VERIFIED: `src-tauri/Cargo.toml`].

`rust-version = "1.88"` [VERIFIED: `src-tauri/Cargo.toml`]:

| API | Od | Można użyć |
|-----|----|-----------|
| `io::ErrorKind::{IsADirectory, NotADirectory, StorageFull}` | 1.83 | tak [VERIFIED: `core/src/io/error.rs`, atrybuty `since`] |
| `<[u8]>::trim_ascii` | 1.80 | tak |
| `io::Error::other` | 1.74 | tak |
| `File::lock` / `File::try_lock` | **1.89** | **nie** [VERIFIED: `std/src/fs.rs`, `since = "1.89.0"`] |

| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| Kontrola "długość i koniec pliku" przed dopisaniem | Trzymany otwarty uchwyt | Uchwyt nie widzi, że plik został przeniesiony: zapis "udaje się" do nieistniejącej ścieżki (wbrew D-20) |
| Dopisywanie (`append`) + drugi uchwyt do `set_len` | `write(true)` i `seek(End)` | Bez trybu append dwa procesy nadpisywałyby się po pozycji |
| Brak `fsync` | `sync_data` po każdym wpisie | 4,5 ms na wpis na tym Macu wobec 3 µs [VERIFIED: próba `errs.rs`], w komendach na głównym wątku; chroni przed zanikiem zasilania, którego faza nie obejmuje |
| Osobna komenda `get_audit_status` | pole w `SimStatus` | `get_status` nie jest odpytywane cyklicznie, a `SimStatus` pochodzi z silnika |

## Package Legitimacy Audit

Nie dotyczy: faza nie instaluje żadnych pakietów.

## Stan obecny (ustalenia z kodu)

Stan wyjściowy jest zielony: 180 testów Rust i 363 testy Vitest (27 plików) [VERIFIED: `cargo test --all-features` i `npm run test` na `3b6beb5`].

| Miejsce | Zachowanie | Skutek |
|---------|------------|--------|
| `audit.rs:146-150` | Błędy `open`, `to_string`, `writeln!` są ignorowane | AUDIT-01 |
| `audit.rs:73` | `Err(_) => return (0, true)` dla każdego błędu odczytu | AUDIT-02; potem sesja dopisuje od genesis |
| `audit.rs:87` | `warn!` dla każdej nieparsowalnej linii | Plik binarny wypycha cały bufor logów (5000 linii) |
| `audit.rs:173, 186` | `verify_chain` loguje przy każdym wywołaniu; `AuditPanel.svelte:13, 39` woła je co 5 s | D-16 |
| `audit.rs:174-191` | `sequence != i+1` zwraca fałsz bez logu i bez numeru linii | D-19 |
| `lib.rs:85` | `if restored > 0 && !chain_intact` | AUDIT-03: sam śmieć w pliku nie daje ostrzeżenia |
| `lib.rs:78-81` | `app_data_dir` i `create_dir_all` po cichu | D-05 |
| `lib.rs:101` | `APPLICATION_START` z `chain_intact={chain_intact}` | Przy błędzie odczytu wpis twierdzi `true` |
| `commands.rs:386-397` | Eksport liczy `report()` dwa razy i nagrywa `EXPORT_AUDIT` | `chain_valid` musi brać pod uwagę stan z dysku (D-11) |
| `commands.rs:93-102` | `update_program` nagrywa wpis **przed** `engine.load_program` | Wiszący dysk opóźnia załadowanie programu; skan działa dalej na starym |

### Zachowanie obecnego kodu w przypadkach fazy

Uruchomiony niezmieniony `audit.rs` w osobnym crate w scratchpad [VERIFIED: wyjście testu `report_current_behaviour`]. Wynik to `(liczba, chain_intact)` z `load_persisted`:

| Przypadek | Wynik dziś |
|-----------|-----------|
| Dwa łańcuchy od genesis w jednym pliku (dawne wersje) | `(4, false)` |
| Tylko `garbage` w pliku | `(0, false)`, więc `lib.rs` nic nie zgłasza |
| Niepoprawne UTF-8 w ostatniej linii | `(0, true)` |
| Ostatnia linia bez `\n`, potem jeden `record` | przy następnym starcie `(0, false)`: **obie linie sklejone i stracone** |
| Katalog zamiast pliku | `(0, true)` |
| Zmienione `id` / dodane pole / przesunięty `\|` z `detail` do `program_hash` | `(3, true)` — **niewykrywane** |
| Usunięta ostatnia linia | `(2, true)` — niewykrywane |
| Usunięta pierwsza lub środkowa linia | `(2, false)` — wykrywane |
| Plik opróżniony | `(0, true)` — niewykrywane |

### Prawdziwy przypadek (D-19, Specific Ideas)

Pliku użytkownika nie otwierano. Z opisu w CONTEXT wynika tyle:

- Łańcuch zaczynający się od nowa od `GENESIS_HASH` **musi dalej liczyć się jako przerwa**. Obecna reguła to robi (`prev_hash != expected_prev`, `audit.rs:172`). Nie wprowadzać "segmentów" ani wyjątku dla `sequence == 1`.
- Wersje 1.0.0-1.0.2 nie czytały pliku: `git show v1.0.2:src-tauri/src/audit.rs` nie ma `load_persisted`, `v1.0.3` ma [VERIFIED]. Dokumentacja może podać tę granicę.
- Numer pierwszej przerwy to linia, nie `sequence`. W widoku (100 ostatnich wpisów) linii z przerwą i tak nie widać.

### Błędy I/O

macOS zmierzone (`errs.rs`, uid 501); Windows z `std/src/sys/io/error/windows.rs` i `sys/fs/windows.rs` [VERIFIED: lokalne źródła toolchainu 1.97.1].

| Przypadek | macOS / Linux | Windows |
|-----------|---------------|---------|
| Brak pliku | `NotFound` | `NotFound` (`ERROR_FILE_NOT_FOUND`) |
| Brak katalogu nadrzędnego | `NotFound` | `NotFound` (`ERROR_PATH_NOT_FOUND`) |
| Element ścieżki jest plikiem | `NotADirectory` | `NotFound` [ASSUMED: system zwraca `ERROR_PATH_NOT_FOUND`] |
| Katalog zamiast pliku | `IsADirectory` (samo `File::open` się udaje, błąd daje dopiero odczyt) | `PermissionDenied` [ASSUMED: `CreateFileW` bez `FILE_FLAG_BACKUP_SEMANTICS`] |
| Brak uprawnień | `PermissionDenied` | `PermissionDenied` |
| Plik zablokowany przez inny program | — | `ERROR_SHARING_VIOLATION`, rodzaj bez nazwy; std otwiera z pełnym współdzieleniem |
| Niepoprawne UTF-8 | `read_to_string`: `InvalidData`; `read`: sukces | tak samo |
| Pełny dysk | `StorageFull` | `StorageFull` |
| `create_dir_all`, gdy element jest plikiem | `AlreadyExists` | błąd; rodzaju nie zakładać |

Wniosek dla D-06: `NotFound` przy odczycie to jedyne "pierwsze uruchomienie"; wszystkie pozostałe błędy to stan U. Testy nie mogą wymagać konkretnego rodzaju poza `NotFound`.

### Zapis urwany w połowie (D-03)

Sprawdzone na prawdziwym pełnym dysku (obraz HFS+ 2 MB w scratchpad, linie po 3000 B) [VERIFIED: `full.rs`]:

```
lines ok=637; error StorageFull os=Some(28); before=1911000 written=1832 after=1912832
flush: Ok(())
sync_data: Ok(())
set_len back on full disk: Ok(())
len now=1911000
```

Czyli: (1) zostaje częściowa linia; (2) `flush` nic nie mówi — dla `File` to pusta operacja na wszystkich systemach, nie używać go jako kontroli; (3) przycięcie działa także na pełnym dysku.

## Architecture Patterns

### System Architecture Diagram

```
start aplikacji
  app_data_dir() --Err--> [N: brak katalogu] ---------------------------+
      | Ok                                                             |
  create_dir_all --Err--> ToCreate (nie czytaj; F wyjdzie przy zapisie)|
      | Ok                                                             |
  fs::read --NotFound--> ToCreate                                      |
      |    --inny Err--> Never [U]                                     |
      | Ok(bytes)                                                      |
  parsowanie linii + first_break --> break_line [D] --> AUDIT_CHAIN_WARNING
      |                                                                |
      v                                                                v
  record(APPLICATION_START) <---------- record(...) z komend
      |
  [RwLock<Inner>] push do pamięci --> flush(zaległości po kolei)
      |                                  |
      |                 Loaded: open bez create --NotFound--> [W, file_missing]
      |                 ToCreate: create_new --AlreadyExists--> Never [U]
      |                                  |
      |                 koniec pliku == mój koniec (+ kawałek mojej linii)?
      |                        nie --> [W: plik podmieniony]
      |                        tak --> przytnij kawałek, write_all
      |                                  błąd --> przytnij --> [W]
      |                                  sukces --> persisted += 1
      v
  get_audit_status  <--co 1 s-- store --> pasek / badge / opis stanu
```

### Recommended Project Structure

```
src-tauri/src/audit.rs              # stan, zapis, odczyt, testy
src-tauri/src/lib.rs                # audit.open(...), rejestracja komendy
src-tauri/src/commands.rs           # get_audit_status, verify_audit_chain -> chain_valid()
src/shared/lib/types.ts             # AuditStatus, AuditProblem
src/shared/lib/api.ts               # getAuditStatus + mock przed console.warn
src/shared/lib/auditText.ts         # czyste teksty paska, widoku, eksportu (nowy)
src/shared/stores/plc.svelte.ts     # auditStatus, watchAudit(), ukrywanie
src/features/audit/AuditBanner.svelte   # nowy, renderowany w App.svelte
src/features/audit/AuditPanel.svelte
```

### Pattern 1: otwarcie dziennika jako jedna testowalna metoda (D-05..D-10)

`lib.rs` woła `audit.open(app.path().app_data_dir().map_err(|e| e.to_string()))`. Metoda:

1. `Err` z `app_data_dir` → stan N, nigdy nie pisze.
2. `create_dir_all` nieudane → `ToCreate` i **bez czytania**. Inaczej na macOS/Linux odczyt da `NotADirectory` i pokaże U zamiast F.
3. `fs::read`: `NotFound` → `ToCreate`; inny błąd → `Never` (U).
4. `Ok(bytes)` → parsowanie; `persisted = loaded.len()`, `good_len = bytes.len()`, `tail` = ostatnie 128 B; `break_line`.

Potem `lib.rs` nagrywa `AUDIT_CHAIN_WARNING`, gdy `break_line.is_some()` (bez warunku `restored > 0`), i `APPLICATION_START`. Ten drugi wpis sam ujawnia F i W przy starcie. `detail` wpisu `APPLICATION_START` powinien mówić `not_read` / `broken` / `ok` / `new` zamiast `chain_intact=true/false`.

### Pattern 2: stan pliku i tworzenie (D-20)

| Stan | Kiedy | Otwarcie |
|------|-------|----------|
| `ToCreate` | brak pliku przy starcie | `create_dir_all`, potem `create_new(true)` + `append` |
| `Created` | utworzony przez tę sesję | bez `create`; jeśli `persisted == 0` i pliku nie ma, znów jak `ToCreate` |
| `Loaded` | wczytany przy starcie (także pusty lub z samymi śmieciami) | bez `create` |
| `Never` | U, N, albo plik pojawił się przed pierwszym utworzeniem | wcale |

Zasady:

- `create_new` to `O_CREAT|O_EXCL` / `CREATE_NEW` [VERIFIED: `sys/fs/windows.rs:317`], więc sprawdzenie i utworzenie są jedną operacją. `append(true).create_new(true)` jest dozwolone (`windows.rs:300-307`).
- `AlreadyExists` z `create_new` → `Never` (stan U): to plik, którego sesja nie wczytała. Tak realizuje się przejście F→U z UI-SPEC.
- `AlreadyExists` z `create_dir_all` to **inny etap** (stan F). Rozróżniać po etapie, nie po `ErrorKind`.
- `NotFound` przy otwarciu bez `create` → `file_missing: true`. To jedyne źródło tego pola; okno nie czyta tekstu błędu.
- Na Windows element ścieżki zamieniony w plik też da `NotFound`, czyli "plik zniknął"; na macOS/Linux będzie to zwykłe W z `NotADirectory`. Obie odpowiedzi są prawdziwe.
- Wykrycie następuje przy następnym wpisie (D-04), nie w zapytaniu o stan.

### Pattern 3: kolejka jako indeks i dopisywanie tylko do "własnego" końca (D-02, D-03, D-20)

Kolejka to jedna liczba `persisted`: wpisy `entries[persisted..]` czekają. Bez osobnej kopii i bez limitu (wpisy i tak są w pamięci). Każda linia jest osobnym zapisem, po sukcesie `persisted += 1`, więc mało wolnego miejsca też coś opróżnia.

Przed każdą linią:

1. `buf` = `"\n"` (tylko gdy `tail` nie kończy się `\n`) + JSON + `"\n"`. Jedno `write_all`, bez `writeln!`.
2. Plik musi mieć `len >= good_len`, a bajty przed `good_len` muszą równać się `tail`.
3. To, co leży za `good_len`, musi być pusty ciągiem albo **początkiem `buf`** (własny urwany zapis, także cała linia, po której przyszedł błąd). Wtedy przyciąć i pisać od nowa. Inaczej nic nie ruszać.
4. Po błędzie `write_all` od razu przyciąć do `good_len`; gdy przycięcie się nie uda, punkt 3 zrobi to przy następnej próbie.

Ogon 128 B wystarcza, bo linia kończy się polem `entry_hash` (64 znaki; kolejność pól w `AuditEntry`, `audit.rs:20-31`).

**Co się dzieje, gdy użytkownik odłoży plik w trakcie pracy** [VERIFIED: test `vanished_file_then_what_is_put_back` w prototypie]:

| Odłożony plik | Skutek | Zaległości |
|---------------|--------|-----------|
| Ten sam, bez zmian | Zapis wraca, ostrzeżenie znika | dopisane po kolei; plik jest początkiem łańcucha |
| Starsza, krótsza kopia | Nic nie pisane, W | czekają w pamięci |
| Pusty | Nic nie pisane, W | czekają |
| Inny, ta sama lub większa długość | Nic nie pisane, W | czekają |
| Ten sam, zapisany przez edytor z CRLF | Nic nie pisane, W | czekają |

Zniknął: `file_missing: true`. Jest, ale nie ten: `file_missing: false` i własny tekst błędu (patrz Open Questions 1). Restart aplikacji zawsze kończy ten stan: wczytuje to, co leży na dysku, a niezapisane przepadają (D-04).

Nie dopisywać "brakującej różnicy" do krótszej kopii, choć pamięć ją ma: to drugi tor kodu, a przy uszkodzonym pliku indeksy w pamięci nie odpowiadają liniom.

Uchwyt do przycinania jest osobny: `OpenOptions::new().write(true)`. Uchwyt `append` na Windows nie ma `FILE_WRITE_DATA` (`sys/fs/windows.rs:267-270`), a `set_len` tego wymaga [CITED: github.com/rust-lang/rust/issues/105437]. Na macOS oba uchwyty działają, więc błąd nie wyszedłby w testach lokalnych ani w CI na Ubuntu.

### Pattern 4: numer linii pierwszej przerwy (D-08, D-09, D-19)

- Czytać `fs::read`, dzielić po `b'\n'`, numer = indeks + 1 **przed** pominięciem pustych.
- Linia niepusta, która nie jest UTF-8 albo nie parsuje się do `AuditEntry`, to kandydat na przerwę.
- `first_break(&[AuditEntry]) -> Option<usize>` — czysta funkcja z obecnymi trzema warunkami (`prev_hash`, `entry_hash`, `sequence == i+1`), bez `warn!`.
- `break_line` = mniejszy z: pierwsza nieczytelna linia, linia wpisu z `first_break`. Gdy nic nie da się odczytać, wychodzi pierwsza niepusta linia (zgodnie z UI-SPEC).
- `break_line` ustawiane tylko raz, przy starcie; dopisywanie na końcu nie zmienia numeru.
- Jedno `warn!` na start: `audit log hash chain breaks`, pola `path`, `line`.
- `chain_valid()` = `first_break(..).is_none() && break_line.is_none() && problem != Unreadable`. Używają go `report()` i `verify_audit_chain`.

### Pattern 5: stan dla okna zgodny z UI-SPEC (D-11, D-14)

```rust
#[derive(Debug, Clone, Serialize)]
pub struct AuditStatus {
    /// Absolute path of the log file; `None` when the system gave no data folder.
    pub path: Option<String>,
    /// N, F, U, W exclude each other.
    pub problem: Option<AuditProblem>,
    /// State D: first break, 1-based line of the file as read at startup.
    pub break_line: Option<usize>,
    /// Entries in memory that are not in the file.
    pub unsaved: usize,
    /// Counts entries into a failing write, so a recovery between two polls is seen.
    pub outage: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AuditProblem {
    NoFolder { error: String },                        // N
    Folder { folder: String, error: String },          // F
    Unreadable { error: String },                      // U
    NotSaving { error: String, file_missing: bool },   // W
}
```

| Potrzeba UI-SPEC | Pole |
|------------------|------|
| Rodzaje problemu, pierwszeństwo N, F, U, W, D | `problem` wygrywa z `break_line`; W + D to oba naraz |
| Ścieżka także bez problemu | `path` |
| Tekst błędu | `error` (`io::Error::to_string()`) |
| Plik zniknął (D-20) | `file_missing` |
| `{line}`, `{k}` | `break_line`, `unsaved` |
| "Powrót zapisu kasuje ukrycie" | `outage`: ukrycie rodzaju "zapis" zapamiętuje numer i przestaje działać po jego zmianie. Bez tego powrót i nowa awaria między dwoma odpytaniami byłyby niewidoczne |
| `STATE UNKNOWN` | po stronie store: nieudane zapytanie |

Komenda `get_audit_status` bierze blokadę do odczytu i kopiuje mały stan. Nie może klonować wpisów ani liczyć hashy (wołana co 1 s, plik użytkownika ma ponad 1700 wpisów). Uprawnienia Tauri bez zmian: komendy z `invoke_handler` ich nie wymagają przy zwykłym `tauri_build::build()` [VERIFIED: `src-tauri/build.rs`; reguła z dokumentacji Tauri: ASSUMED].

### Pattern 6: logować przejścia, nie próby (D-16)

Jedna funkcja `set_problem(new)` porównuje poprzedni i nowy stan i tylko przy zmianie loguje. Klucz "ten sam błąd": wariant, etap, `ErrorKind` i `raw_os_error` (dla W także `file_missing`). Komunikaty i pola dokładnie z tabeli "Logi" w UI-SPEC. Przy powtórce nic, także nie `debug!`: domyślny filtr `plc_ladder_sim_lib=debug` (`lib.rs:37`) wpuszcza `debug` do bufora. `outage` rośnie przy przejściu z braku problemu w W/F.

Test: sprawdzać, czy funkcja zgłosiła przejście (zwracana wartość), zamiast przechwytywać `tracing` — bufor `LOG_STORE` jest globalny, a subskrybent w testach wielowątkowych bywa zawodny [ASSUMED].

### Pattern 7: store i okno (D-13, D-14)

`plc.watchAudit()` jako **osobna metoda** wołana z `onMount` w `App.svelte`, nie część `init()`. Sześć plików testów woła `plc.init()` z własnym mockiem `api` bez `getAuditStatus` (`plc.svelte.test.ts`, `plc.runState.test.ts`, `plc.modbus.test.ts`, `plc.programHash.test.ts`, `plc.unsaved.test.ts`, `MemoryView.test.ts`); dołożenie odpytywania do `init()` wymagałoby zmiany wszystkich.

`refreshIdleMemory` się nie nadaje: nie działa w RUN. Osobny interwał 1000 ms, jedno żądanie w locie, pierwsze zapytanie od razu.

`AuditPanel` bierze badge z `plc.auditStatus`, więc `verify_audit_chain` przestaje być potrzebne w widoku. Komenda zostaje i musi używać `chain_valid()`.

### Kolejność blokad

`Inner` → `LOG_STORE.buf` (przez `tracing`), nigdy odwrotnie: `logbuf.rs` nie woła audytu. `parking_lot::RwLock` nie jest wielowejściowy, więc funkcje wewnętrzne dostają `&Inner` / `&mut Inner`, a nie biorą blokady ponownie. Zapis **musi** zostać pod blokadą zapisu: komendy Modbus są `async` i nagrywają z innego wątku, a kolejność w pliku ma być kolejnością łańcucha.

I/O pod blokadą może wstrzymać główny wątek (komendy synchroniczne), tak jak dziś; skanu nie, bo silnik nie ma dostępu do `AuditTrail`.

### Druga instancja aplikacji

Nie ma ochrony pojedynczej instancji [VERIFIED: brak wtyczek w `Cargo.toml`]. Dziś obie dopisują z własnej głowy łańcucha, więc plik się rozwidla i każdy następny start zgłosi przerwę (teraz z trwałym paskiem). Z regułą z Pattern 3: instancja B wczytuje plik i pisze normalnie, a instancja A po pierwszym wpisie B widzi obcy koniec, przestaje pisać i pokazuje W. Plik zostaje poprawnym łańcuchem. Zostaje okno wyścigu liczone w mikrosekundach (bez blokady plików przy MSRV 1.88).

### Anti-Patterns to Avoid

- **`create(true)` przy dopisywaniu:** zakłada nowy plik od środka łańcucha (D-20).
- **`set_len(długość sprzed zapisu)` bez kontroli końca:** kasuje cudze wpisy.
- **`path.exists()` przed `create`:** wyścig; `create_new` załatwia to atomowo.
- **Rozpoznawanie błędu po tekście:** zależy od systemu i języka.
- **Przerywanie komendy, gdy zapis się nie udał:** sprzeczne z D-01. Sygnatura `record` zostaje.
- **Przepisywanie pliku "na czysto":** sprzeczne z D-10.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Sprawdzenie i utworzenie pliku | `exists()` + `create` | `create_new(true)` | Atomowe na trzech systemach |
| Dopisywanie | `seek(End)` + `write` | `append(true)` | Pozycję końca ustala system |
| Kolejka niezapisanych | osobny `Vec` lub kanał | indeks `persisted` | Jedno źródło kolejności |
| Ponawianie | zadanie w tle | próba przy następnym wpisie | D-04 |
| Wstrzykiwanie błędów | trait na system plików | dwa pola `#[cfg(test)]` | Patrz niżej |

**Testowanie awarii bez roota** (wszystko działa na trzech systemach, poza gdzie zaznaczono):

| Awaria | Sposób |
|--------|--------|
| U | katalog w miejscu pliku |
| F i powrót | zwykły plik w miejscu katalogu danych; potem go usunąć |
| D-20 i powrót | `rename` pliku, potem z powrotem |
| F→U | zwykły plik w miejscu katalogu, potem katalog z istniejącym plikiem |
| N | `open(Err("..".into()))` |
| Zapis urwany | pole `#[cfg(test)] fail_after: Option<usize>`: pisze N bajtów i zwraca `ErrorKind::StorageFull` |
| Nieudane przycięcie | pole `#[cfg(test)] skip_cut_back: bool` |

`chmod` pomijać: nie działa jako root ani na Windows. `ulimit -f` i obraz dysku nadają się do jednorazowej próby, nie do testów.

## Dokumentacja (AUDIT-06, D-17, D-18)

### Miejsca obiecujące za dużo lub do uzupełnienia

| Plik i linia | Tekst dziś | Co zrobić |
|--------------|-----------|-----------|
| `src-tauri/src/audit.rs:2` | "military/medical grade cryptographic hash chaining" | zastąpić opisem faktycznym |
| `src-tauri/src/audit.rs:4` | "Exportable report for regulatory review (IEC 62304 / 21 CFR Part 11 style)." | usunąć |
| `src-tauri/src/audit.rs:59-64` | "append-only log"; "tampered with or truncated" | obcięcie końca **nie** jest wykrywane |
| `src-tauri/src/audit.rs:101, 144` | "immutable audit record", "Append-only file mirror" | wpisy nie są niezmienne; jedyne przycięcie to własna urwana linia |
| `src-tauri/src/lib.rs:83` | "so tamper-evidence spans restarts" | "so the chain continues across restarts" |
| `src/features/audit/AuditPanel.svelte:47` | "regulated-style log" | tekst z UI-SPEC |
| `docs/ARCHITECTURE.md:220-222` | "so tamper-evidence is not reset each session" | przepisać: co wykrywa, czego nie; D-02, D-07, D-10, D-20 |
| `README.md:55` | "append-only SHA-256 hash chain, restored & re-verified on startup" | dodać jedno zdanie o granicach z odsyłaczem |
| `README.md:18, 20` | "hash-chained audit trail"; "high-assurance systems ... audit chain" | prawdziwe z zastrzeżeniem; opcjonalnie |
| `.github/copilot-instructions.md:14, 85` | "append-only SHA-256 chain restored & re-verified" | spójnie z resztą |
| `.github/instructions/rust.instructions.md:21` | "append-only SHA-256 chain" | spójnie z resztą |
| `src-tauri/Cargo.toml:3` | "High-assurance core: ... audit trail" | opcjonalnie |
| `src-tauri/src/plc/memory.rs:3` | "Military/medical-grade" | nie dotyczy audytu, poza D-18; opcjonalnie |
| `SECURITY.md` | brak opisu dziennika | dodać punkt w "Scope & known characteristics" |
| `docs/SETUP.md:136-142` | tylko ścieżki | jak zacząć od nowa (zamknąć, przenieść), ostrzeżenia, jedna instancja |

### Co dokumentacja może obiecać (sprawdzone próbą)

Wykrywane: zmiana czasu, autora, akcji, szczegółu, hasha programu, numeru lub hashy wpisu; usunięcie, wstawienie lub zamiana kolejności wpisów przed końcem pliku; linia nie do odczytania.

Niewykrywane:

- przepisanie pliku z przeliczeniem hashy (brak klucza),
- obcięcie końca, opróżnienie i usunięcie pliku,
- zmiana pola `id` i dodanie obcych pól (nie wchodzą do hasha, `compute_hash`, `audit.rs:214-238`),
- przesunięcie znaku `|` między sąsiednimi polami (pola są łączone separatorem bez długości).

Dwa ostatnie punkty wychodzą poza brzmienie D-17. Zdanie "wykrywa zmianę wpisów w środku pliku" trzeba doprecyzować do pól objętych hashem. Formatu hasha nie zmieniać: unieważniłoby istniejące dzienniki.

Przyczyny przerwy do wymienienia: ręczna zmiana, wersje do 1.0.2 (nowy łańcuch przy każdym starcie), dwie instancje naraz (wersje sprzed tej fazy), zanik zasilania lub zabicie procesu w trakcie zapisu.

## Common Pitfalls

### Pitfall 1: `set_len` przez uchwyt `append`
**What goes wrong:** na Windows `PermissionDenied`, urwana linia zostaje.
**Why it happens:** brak `FILE_WRITE_DATA`.
**How to avoid:** osobny uchwyt `write(true)`.
**Warning signs:** testy przechodzą na macOS i Linux; Windows nie ma CI.

### Pitfall 2: plik bez końcowego `\n`
**What goes wrong:** następny wpis skleja się z ostatnim i oba giną (dziś `(0, false)` po jednym `record`).
**How to avoid:** separator z `tail`, także po `Loaded` z urwaną ostatnią linią.

### Pitfall 3: `verify_chain` w pętli
**What goes wrong:** przy uszkodzonym pliku ostrzeżenie co 5 s z widoku i dwa przy eksporcie.
**How to avoid:** sprawdzanie bez logowania; log tylko w `open`.
**Warning signs:** `logs` w dev-mcp rośnie przy otwartym widoku Audit.

### Pitfall 4: `AlreadyExists` z dwóch etapów
**What goes wrong:** plik w miejscu katalogu daje `AlreadyExists` z `create_dir_all`; potraktowany jak z `create_new` wyłącza zapis na stałe (U zamiast F, brak powrotu).
**How to avoid:** typ błędu z etapem (`Folder` / `NotRead` / `Missing` / `Io`).

### Pitfall 5: odczyt przy nieudanym `create_dir_all`
**What goes wrong:** macOS/Linux pokazują U, Windows F.
**How to avoid:** nie czytać, gdy katalogu nie da się utworzyć.

### Pitfall 6: `sequence` po pominiętej linii
**What goes wrong:** `record` liczy `len() + 1`, więc po nieczytelnej linii w środku numer się powtarza.
**How to avoid:** zostawić (łańcuch i tak jest przerwany, D-19 każe podawać linię). Nie "naprawiać" numeracji i nie używać `sequence` jako klucza.

### Pitfall 7: mock przeglądarkowy i logowanie co sekundę
**What goes wrong:** `mockInvoke` robi `console.warn` dla każdej komendy poza `get_memory_snapshot` (`api.ts:36-39`).
**How to avoid:** obsłużyć `get_audit_status` przed tym `console.warn`, ze stanem bez problemów.

### Pitfall 8: testy ręczne na prawdziwym dzienniku
**What goes wrong:** każde uruchomienie aplikacji dopisuje `APPLICATION_START` do pliku użytkownika, a próby F, U, D-20 wymagają jego przenoszenia i psucia.
**How to avoid:** uruchamiać z innym identyfikatorem, np. `npm run tauri:dev -- --config '{"identifier":"com.plc-ladder-sim.uat"}'`, co daje osobny katalog danych [ASSUMED: opcja `--config` i ścieżka z identyfikatora; sprawdzić ścieżkę w pasku lub logu przed pierwszą próbą]. Nie otwierać ani nie ruszać pliku z `com.plc-ladder-sim.pro`.

### Pitfall 9: urwana linia po zaniku zasilania
**What goes wrong:** proces zginął w trakcie zapisu; przycięcie się nie wykona, a następny start zgłosi przerwę na stałe.
**How to avoid:** to zachowanie zgodne z D-09 i D-10 (aplikacja nie naprawia pliku z dysku). D-03 obejmuje błędy, które proces widzi. Wpisać do dokumentacji.

## Code Examples

Szkielet strony zapisu; wersja prototypowa przeszła testy w scratchpad na macOS. Nazwy można zmienić.

```rust
const TAIL: usize = 128;

enum FileUse { ToCreate, Created, Loaded, Never }

enum WriteFail {
    Missing,              // D-20
    Changed,              // another file at the path
    NotRead(io::Error),   // exists, never read: D-07
    Folder(io::Error),    // create_dir_all
    Io(io::Error),
}

fn open_for_append(&mut self) -> Result<File, WriteFail> {
    let mut options = OpenOptions::new();
    options.read(true).append(true);
    let create = match self.usage {
        FileUse::ToCreate => true,
        FileUse::Created => self.persisted == 0 && !self.path.exists(),
        FileUse::Loaded | FileUse::Never => false,
    };
    if !create {
        return options.open(&self.path).map_err(|e| match e.kind() {
            io::ErrorKind::NotFound => WriteFail::Missing,
            _ => WriteFail::Io(e),
        });
    }
    if let Some(dir) = self.path.parent() {
        std::fs::create_dir_all(dir).map_err(WriteFail::Folder)?;
    }
    match options.create_new(true).open(&self.path) {
        Ok(f) => {
            self.usage = FileUse::Created;
            Ok(f)
        }
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
            self.usage = FileUse::Never;
            Err(WriteFail::NotRead(e))
        }
        Err(e) => Err(WriteFail::Io(e)),
    }
}

fn append(&mut self, file: &mut File, line: &str) -> Result<(), WriteFail> {
    let mut buf = Vec::with_capacity(line.len() + 2);
    if self.tail.last().is_some_and(|b| *b != b'\n') {
        buf.push(b'\n');
    }
    buf.extend_from_slice(line.as_bytes());
    buf.push(b'\n');

    // Append only to the file as it was left, or with a piece of this very line.
    let len = file.metadata().map_err(WriteFail::Io)?.len();
    if len < self.good_len || len - self.good_len > buf.len() as u64 {
        return Err(WriteFail::Changed);
    }
    let mut end = Vec::new();
    file.seek(SeekFrom::Start(self.good_len - self.tail.len() as u64))
        .and_then(|_| file.read_to_end(&mut end))
        .map_err(WriteFail::Io)?;
    let Some(extra) = end.strip_prefix(self.tail.as_slice()) else {
        return Err(WriteFail::Changed);
    };
    if !extra.is_empty() {
        if !buf.starts_with(extra) {
            return Err(WriteFail::Changed);
        }
        cut_back(&self.path, self.good_len).map_err(WriteFail::Io)?;
    }

    if let Err(e) = file.write_all(&buf) {
        // Best effort: what stays is recognised as our own piece next time.
        let _ = cut_back(&self.path, self.good_len);
        return Err(WriteFail::Io(e));
    }
    self.good_len += buf.len() as u64;
    self.tail.extend_from_slice(&buf);
    let drop = self.tail.len().saturating_sub(TAIL);
    self.tail.drain(..drop);
    Ok(())
}

/// An append handle has no FILE_WRITE_DATA on Windows: truncate through another one.
fn cut_back(path: &Path, len: u64) -> io::Result<()> {
    OpenOptions::new().write(true).open(path)?.set_len(len)
}
```

Czytanie z numerami linii:

```rust
for (index, raw) in bytes.split(|b| *b == b'\n').enumerate() {
    let raw = raw.trim_ascii();
    if raw.is_empty() {
        continue;
    }
    match std::str::from_utf8(raw)
        .ok()
        .and_then(|s| serde_json::from_str::<AuditEntry>(s).ok())
    {
        Some(entry) => {
            lines.push(index + 1);
            loaded.push(entry);
        }
        None => {
            first_unreadable.get_or_insert(index + 1);
        }
    }
}
let chain = first_break(&loaded).and_then(|i| lines.get(i).copied());
let break_line = [first_unreadable, chain].into_iter().flatten().min();
```

Test przypadku z prawdziwego pliku (obecne API wystarcza do zbudowania danych): dwa razy `AuditTrail::new()` + `set_log_path` + `record` **bez** `load_persisted`, potem `open`; oczekiwana przerwa w linii równej liczbie wpisów pierwszej sesji + 1, mimo że wpis ma `sequence == 1`.

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| `read_to_string` i jeden wynik `bool` | `read` i klasyfikacja per linia | ta faza | D-08, D-19 |
| `create(true).append(true)` przy każdym wpisie | `create_new` raz, potem bez `create` | ta faza | D-20 |

## Testy, które się zmieniają

| Plik | Zmiana |
|------|--------|
| `audit.rs` `persisted_chain_continues_across_restart`, `tampered_persisted_log_is_detected`, `missing_log_is_not_an_integrity_failure` | Używają `load_persisted() -> (usize, bool)`; przepisać na nowy wynik. `tampered_...` ma sprawdzać numer linii |
| `audit.rs` `chain_valid_after_records` | Bez ścieżki: przechodzi, o ile `record` bez `open` nie jest błędem paniki ani asercji o stanie |
| Testy store i `MemoryView.test.ts` | Bez zmian, jeśli odpytywanie jest w `watchAudit()`, nie w `init()` |
| `AuditPanel`, `commands.rs` | Brak istniejących testów audytu |
| `.planning/ROADMAP.md` Phase 4 | "23 z 40 komend ... Pozostałe 17": po `get_audit_status` będzie 41 i 18 |

## Assumptions Log

| # | Claim | Section | Risk if Wrong |
|---|-------|---------|---------------|
| A1 | Windows: katalog zamiast pliku daje `PermissionDenied` | Błędy I/O | Żadne, jeśli testy sprawdzają tylko "nie `NotFound`" |
| A2 | Windows: plik w miejscu elementu ścieżki daje `NotFound` | Błędy I/O, Pattern 2 | Inny wariant tekstu (W zamiast "plik zniknął") |
| A3 | `set_len` na uchwycie `append` na Windows zawodzi (std i zgłoszenie #105437, bez uruchomienia) | Pattern 3 | Żadne: drugi uchwyt działa tak czy inaczej |
| A4 | Komendy aplikacji nie wymagają wpisu w capabilities | Pattern 5 | Komenda odrzucana w oknie; wyjdzie w teście ręcznym |
| A5 | `tauri dev --config` z innym `identifier` daje osobny katalog danych | Pitfall 8 | Test ręczny dopisze do prawdziwego dziennika: sprawdzić ścieżkę przed próbami |
| A6 | Przechwytywanie `tracing` w testach wielowątkowych bywa zawodne | Pattern 6 | Żadne: test stanu i tak wystarcza |

## Open Questions (RESOLVED)

> Rozstrzygnięte 2026-12-25 w CONTEXT.md. Decyzje mają pierwszeństwo przed zaleceniami niżej.
> 1. **RESOLVED (D-21):** plik zmieniony ma własną treść w UI-SPEC, bez linii `Error:`. Zamiast `file_missing: bool` wariant `NotSaving` niesie przyczynę: `io` (z tekstem błędu systemu), `missing` albo `changed`.
> 2. **RESOLVED (D-22):** przyjęte; dokumentacja mówi o jednej kopii aplikacji.
> 3. **RESOLVED:** CI bez zmian; weryfikacja zapisze, że Windows nie był uruchomiony.
> Zakres obietnicy w dokumentacji: D-23.


1. **Plik podmieniony (jest pod ścieżką, ale nie ten) nie ma osobnego tekstu w UI-SPEC**
   - What we know: D-20 i UI-SPEC opisują plik, którego brak. Dopisanie do innego pliku łamie D-02 i ducha D-07.
   - What's unclear: tekst dla `Changed`. Ogólne W radzi "Free disk space or allow writing to this file".
   - Recommendation: zwykłe W (`file_missing: false`) z błędem `the log file was changed or replaced while the app was running`. To jedyny `{error}` niebędący tekstem systemu; planista powinien to odnotować jako odstępstwo od UI-SPEC.
2. **Druga instancja przestanie zapisywać zamiast rozwidlać plik**
   - What we know: skutek reguły z Pattern 3; dziś obie piszą.
   - What's unclear: żadna decyzja o tym nie mówi.
   - Recommendation: przyjąć i powiedzieć użytkownikowi w podsumowaniu planu. Węższy wariant (tylko `len < good_len`) zostawia rozwidlenie i nie chroni przed podmianą na dłuższy plik.
3. **Windows bez uruchomienia**
   - What we know: CI testuje tylko na `ubuntu-latest` (`ci.yml`), lokalnie jest sam target `x86_64-pc-windows-msvc` do sprawdzenia typów.
   - Recommendation: nie rozszerzać CI w tej fazie bez decyzji użytkownika; odnotować w weryfikacji, że Windows nie był uruchomiony.

## Environment Availability

| Dependency | Required By | Available | Version | Fallback |
|------------|------------|-----------|---------|----------|
| cargo / rustc | Rust | tak | 1.97.1 | — |
| Node / npm | frontend | tak | jak w CI lub nowszy | — |
| Windows (uruchomienie) | gałąź Windows | nie | — | sprawdzenie typów, źródła std |
| Linux (uruchomienie) | gałąź Linux | tylko CI | ubuntu-latest | — |

**Missing dependencies with no fallback:** brak.

## Validation Architecture

### Test Framework
| Property | Value |
|----------|-------|
| Framework | Rust test harness (180 testów, ok. 1,2 s po kompilacji); Vitest (363 testy, ok. 1,4 s), środowisko `node` |
| Config file | `vitest.config.ts`; testy Rust w modułach `#[cfg(test)]` |
| Quick run command | `cargo test --manifest-path src-tauri/Cargo.toml --lib audit` / `npx vitest run <plik>` |
| Full suite command | `npm run build && npm run test && npm run check`, potem w `src-tauri/`: `cargo fmt --all -- --check && cargo clippy --all-targets --all-features -- -D warnings && cargo test --all-features` |

Przedrostki nazw testów (`write_`, `open_`, `break_`) są propozycją i służą jako filtry.

### Phase Requirements -> Test Map

| Req | Behavior | Type | Command | File |
|-----|----------|------|---------|------|
| AUDIT-01 | Nieudany zapis: `record` zwraca wpis, wpis w pamięci, `problem: not_saving`, `unsaved` rośnie | unit | `cargo test --manifest-path src-tauri/Cargo.toml --lib audit::tests::write_` | `audit.rs`, nowe |
| AUDIT-01 (D-02, D-03) | Urwany zapis przycięty; pozostawiony kawałek usunięty przy następnej próbie; zaległości po kolei; po `open` łańcuch cały; brak `\n` nie skleja linii | unit | jak wyżej | nowe |
| AUDIT-01 (D-20) | `rename` → `file_missing: true`, plik nie powstaje; pusty, krótszy, inny plik nietknięty; ten sam wraca i dostaje zaległości; plik, który pojawił się przed utworzeniem, nietknięty | unit | jak wyżej | nowe |
| AUDIT-01 (D-05) | Plik w miejscu katalogu: F, potem powrót; F→U; `Err` z `app_data_dir`: N | unit | jak wyżej | nowe |
| AUDIT-01 (D-16) | Powtórzony ten sam błąd: jedno przejście; inny błąd i powrót: kolejne; `outage` rośnie | unit | `cargo test --manifest-path src-tauri/Cargo.toml --lib audit::tests::log_` | nowe |
| AUDIT-02 | Katalog zamiast pliku: `unreadable`, nic nie zapisane, `chain_valid` fałsz; brak pliku: bez problemu | unit | `cargo test --manifest-path src-tauri/Cargo.toml --lib audit::tests::open_` | nowe |
| AUDIT-02 (D-08) | Bajty spoza UTF-8: czytelne linie wczytane, `break_line` = numer złej linii | unit | jak wyżej | nowe |
| AUDIT-03 | Same śmieci; pusta linia przed śmieciami; urwany koniec; zmieniony wpis; dwa łańcuchy od genesis; ostrzeżenie po drugim starcie; wpis `AUDIT_CHAIN_WARNING` także przy 0 czytelnych | unit | `cargo test --manifest-path src-tauri/Cargo.toml --lib audit::tests::break_` | nowe |
| AUDIT-03 (D-11) | `report().chain_valid` fałsz przy D i U, prawda przy W | unit | `cargo test --manifest-path src-tauri/Cargo.toml --lib audit` | nowe |
| AUDIT-01..03 (teksty) | Każdy wariant UI-SPEC, W + D, `file_missing` bez linii `Error:`, teksty eksportu | unit | `npx vitest run src/shared/lib/auditText.test.ts` | Wave 0 |
| AUDIT-01..03 (store) | Odpytywanie co 1 s, także w RUN, jedno w locie; ukrywanie per rodzaj; nowy rodzaj i nowy `outage` pokazują pasek; błąd zapytania nie zmienia paska | unit | `npx vitest run src/shared/stores/plc.audit.test.ts` | Wave 0 |
| AUDIT-01..03 (widoki) | SSR: pasek i badge dla każdego stanu; bez zielonego badge'a przy problemie | unit | `npx vitest run src/features/audit` | Wave 0 |
| AUDIT-06 | Żadnej z dawnych obietnic; dokumentacja wymienia, co niewykrywane | smoke + przegląd | `! grep -rniE "military/medical grade cryptographic\|regulatory review\|regulated-style\|tamper-evidence" src src-tauri/src docs README.md SECURITY.md` | — |

SSR: `onMount` nie działa w `svelte/server`, więc komponenty muszą brać stan ze store, który test ustawia wprost.

Tylko ręcznie (osobny identyfikator, Pitfall 8), w oknie 1024x700: pasek D razem z paskiem FAULT i długą ścieżką (D-15, dwa backstopy z UI-SPEC); `Hide` i fokus; `mv` pliku w trakcie RUN → pasek "plik zniknął" po następnej operacji, operacja udana, `Scan` rośnie; `mv` z powrotem → pasek znika; katalog w miejscu pliku przed startem → U; widok Logs bez powtórek przy otwartym widoku Audit przez 30 s.

### Sampling Rate
- **Per task commit:** szybka komenda dla dotkniętej warstwy.
- **Per wave merge:** pełne testy Rust i Vitest oraz `npm run check`.
- **Phase gate:** pełny zestaw z definicji ukończenia zielony.

### Wave 0 Gaps
- [ ] Testy w `audit.rs`: pomocnik z katalogiem tymczasowym i pola `#[cfg(test)]` (`fail_after`, `skip_cut_back`).
- [ ] `src/shared/lib/auditText.test.ts`.
- [ ] `src/shared/stores/plc.audit.test.ts` (fake timers).
- [ ] `src/features/audit/AuditBanner.test.ts`, `AuditPanel.test.ts`.

Instalacji frameworka nie trzeba.

## Security Domain

### Applicable ASVS Categories

| ASVS Category | Applies | Standard Control |
|---------------|---------|-----------------|
| V2 Authentication | nie | — |
| V3 Session Management | nie | — |
| V4 Access Control | nie | Capabilities i CSP bez zmian |
| V5 Input Validation | tak | Plik dziennika to dane niezaufane: parsowanie per linia przez `serde_json`, bez paniki, bez indeksowania; tekst w oknie przez interpolację Svelte (bez `{@html}`) |
| V6 Cryptography | tak | SHA-256 bez zmian; łańcuch bez klucza nie chroni przed przepisaniem (HMAC to SEC-01, v2) |
| V7 Error Handling and Logging | tak | Sedno fazy: awarie widoczne, logowane raz, dowód nienaruszany |

### Known Threat Patterns

| Pattern | STRIDE | Standard Mitigation |
|---------|--------|---------------------|
| Cicha utrata wpisów | Repudiation | Stan `not_saving` i pasek |
| Zmiana lub usunięcie wpisu w pliku | Tampering | Weryfikacja przy starcie z numerem linii |
| Przepisanie lub obcięcie pliku | Tampering | Zaakceptowane; opisać |
| Zniszczenie dowodu przez aplikację | Tampering | Bez naprawy; przycinany jest wyłącznie własny urwany zapis |
| Podmiana pliku w trakcie pracy | Tampering | Kontrola długości i końca |
| Zalanie bufora logów | Denial of Service | Log tylko przy przejściu i raz przy wczytaniu |
| Ogromny lub specjalny plik pod ścieżką (np. FIFO) | Denial of Service | Zaakceptowane: odczyt całości jak dziś; wymaga zapisu w katalogu danych użytkownika |

## Sources

### Primary (HIGH confidence)
- Kod na `3b6beb5`: `audit.rs`, `lib.rs`, `commands.rs`, `logbuf.rs`, `build.rs`, `Cargo.toml`, `api.ts`, `types.ts`, `plc.svelte.ts`, `App.svelte`, `app.css`, `AuditPanel.svelte`, testy store, dokumentacja.
- Źródła std toolchainu 1.97.1: `sys/fs/windows.rs`, `sys/io/error/windows.rs`, `core/src/io/error.rs`, `fs.rs`.
- Próby w scratchpad (`probe/errs.rs`, `probe/full.rs`, `proto/`) pod `/private/tmp/claude-501/-Users-krzysztof--claude-spares-spare-EW0zMQ/08954d4b-b117-4b04-a03a-bfddc909e9a1/scratchpad/`; mogą zniknąć po sprzątaniu, wyniki są przepisane wyżej.

### Secondary (MEDIUM confidence)
- [rust-lang/rust#105437](https://github.com/rust-lang/rust/issues/105437) (`set_len` na Windows przy `append`), znalezione wyszukiwarką, zgodne z kodem std.

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH (bez nowych zależności)
- Architecture: HIGH dla zapisu i odczytu na macOS (prototyp); MEDIUM na Windows
- Pitfalls: HIGH (z kodu i prób)

**Research date:** 2026-12-25
**Valid until:** do zmiany w `audit.rs`, `lib.rs` lub `03-UI-SPEC.md`
