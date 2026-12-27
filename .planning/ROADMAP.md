# Roadmap: PLC Ladder Simulator Pro

## Overview

Etap utwardza istniejącą aplikację i nie dodaje nowych funkcji. Najpierw potwierdzamy, że obecny kod przechodzi wszystkie kontrole, i utrwalamy testami zachowanie silnika przy błędach. Na tej podstawie zmieniamy zachowanie wyjść Q przy FAULT i STOP oraz sprawiamy, że awarie dziennika audytu są widoczne. Na końcu uzupełniamy brakujące wpisy audytu i obejmujemy testami wszystkie komendy zmieniające stan, bo te testy sprawdzają zachowanie ustalone w poprzednich fazach.

Każda faza kończy się kompletem zielonych kontroli z `AGENTS.md`: `npm run build`, `npm run test`, `npm run check` (0/0), `cargo fmt --all -- --check`, `cargo clippy --all-targets --all-features -- -D warnings` i `cargo test --all-features`.

## Phases

**Phase Numbering:**
- Integer phases (1, 2, 3): Planned milestone work
- Decimal phases (2.1, 2.2): Urgent insertions (marked with INSERTED)

Decimal phases appear between their surrounding integers in numeric order.

- [x] **Phase 1: Punkt odniesienia i awarie silnika** - Zielone kontrole przed zmianami oraz testy każdego błędu silnika i wyjścia z FAULT (completed 2026-12-24)
- [x] **Phase 01.1: Naprawa podatności zależności** (completed 2026-12-24)
- [x] **Phase 2: Zerowanie Q przy FAULT i STOP** - Zatrzymany silnik zawsze zostawia wyjścia Q wyzerowane, a ręczne wymuszenie nadal działa (completed 2026-12-25)
- [x] **Phase 3: Widoczne awarie dziennika audytu** - Błąd zapisu, odczytu lub łańcucha audytu zawsze daje ostrzeżenie i nie zatrzymuje symulacji (completed 2026-12-25)
- [x] **Phase 4: Audyt i testy zmian stanu** - Każda zmiana stanu z aplikacji i z Modbus zostawia ślad, a komendy zmieniające stan mają testy (completed 2026-12-25)
- [ ] **Phase 5: Przemysłowy serwer MCP tylko do odczytu** - Klient MCP czyta tagi symulatora bez możliwości zapisu i bez wpływu na skan

## Phase Details

### Phase 1: Punkt odniesienia i awarie silnika
**Goal**: Wiadomo, że obecny kod jest sprawny, a zachowanie silnika przy każdym błędzie jest potwierdzone testami. Pierwszy plan tej fazy obejmuje wyłącznie BASE-01; pozostałe plany od niego zależą, bo żadna zmiana kodu nie może go wyprzedzić.
**Depends on**: Nothing (first phase)
**Requirements**: BASE-01, ERR-01, ERR-02, ERR-03, ERR-04
**Success Criteria** (what must be TRUE):
  1. Przed pierwszą zmianą kodu istnieje zapis wyników build, vitest, svelte-check, `cargo fmt`, clippy i `cargo test` z tego środowiska, wraz z listą zastanych błędów albo informacją, że ich nie ma. Drobne błędy są naprawione przed resztą fazy, a większe spisane i rozstrzygnięte przez użytkownika.
  2. Program z adresem spoza zakresu, przepełnieniem lub dzieleniem przez zero przełącza działający silnik w FAULT z kodem odpowiednio 1, 2 lub 3 i właściwym komunikatem; potwierdza to osobny test dla każdego wariantu `ScanError`.
  3. Błędny program lub adres spoza zakresu nie zamyka aplikacji: testy obejmują wszystkie rodzaje elementów LAD, w tym pominięte w obecnym teście fuzz (TOF, RTO, CTD, zbocze opadające, cewka zanegowana, gałąź równoległa).
  4. Po FAULT użytkownik może usunąć przyczynę i ponownie uruchomić symulację: stan wraca do RUN, kod błędu znika, a licznik skanów rośnie; potwierdza to test.
  5. Gdy nie da się utworzyć wątku skanu, użytkownik dostaje błąd, silnik pozostaje w STOP (nie w RUN) i kolejna próba startu jest możliwa; potwierdza to test.
**Plans**: 3/3 plans complete

Plans:
**Wave 1**
- [x] 01-01-PLAN.md — Punkt odniesienia: wyniki kontroli przed zmianami, drobne poprawki, decyzja użytkownika o większych błędach (BASE-01)

**Wave 2** *(blocked on Wave 1 completion)*
- [x] 01-02-PLAN.md — Interfejs zdarzeń silnika, wejście w FAULT, restart i nieudane utworzenie wątku (ERR-01, ERR-03, ERR-04)

**Wave 3** *(blocked on Wave 2 completion)*
- [x] 01-03-PLAN.md — Brak paniki w ścieżce skanu: pełny fuzz, test adresów, zepsuty bytecode i linty (ERR-02)

### Phase 01.1: Naprawa podatności zależności (INSERTED)

**Goal:** Podatności zgłaszane przez `cargo audit` i `npm audit`, spisane w `01-BASELINE.md` fazy 1 ("Zastane błędy większe"), są usunięte albo świadomie przyjęte, a kontrole z `AGENTS.md` nadal przechodzą.
**Requirements**: DEP-01, DEP-02, DEP-03, DEP-04, DEP-05, DEP-06
**Depends on:** Phase 1
**Plans:** 3/3 plans complete

Plans:
**Wave 1**
- [x] 01.1-01-PLAN.md — Rust: aktualizacja 9 crate'ów, lista przyjętych ostrzeżeń, `cargo audit --deny warnings` w CI, `rust-version` 1.88 (DEP-02, DEP-03, DEP-04, DEP-05)

**Wave 2** *(blocked on Wave 1 completion)*
- [x] 01.1-02-PLAN.md — npm: zatwierdzenie wersji przez użytkownika, usunięcie 9 podatności, `npm audit` w CI (DEP-01, DEP-04)

**Wave 3** *(blocked on Wave 2 completion)*
- [x] 01.1-03-PLAN.md — Komplet kontroli, build release i test dymny aplikacji po aktualizacji (DEP-05, DEP-06)

### Phase 2: Zerowanie Q przy FAULT i STOP
**Goal**: Gdy silnik przestaje pracować, wyjścia Q są w znanym stanie: wszystkie wyzerowane, dopóki użytkownik świadomie ich nie wymusi. Aplikacja pokazuje ten stan zgodnie z prawdą i nie wykonuje po cichu czegoś innego niż załadowany program.
**Depends on**: Phase 1
**Requirements**: SAFE-01, SAFE-02, SAFE-03, SAFE-04, SAFE-05, SAFE-06, SAFE-07, SAFE-08, SAFE-09, EXEC-01, EXEC-02
**Success Criteria** (what must be TRUE):
  1. Gdy program z załączonymi wyjściami wpada w FAULT, wszystkie Q mają wartość 0 zarówno w aplikacji, jak i w odczycie przez Modbus.
  2. Po STOP wszystkie Q mają wartość 0 w aplikacji i przez Modbus i tak zostają, także gdy STOP trafi w środek trwającego skanu; potwierdza to test tego wyścigu.
  3. Przy silniku w STOP lub FAULT użytkownik może wymusić Q kliknięciem w widoku Process image, a klient Modbus może to zrobić przy włączonym zapisie i mapie pozwalającej pisać Q. Wymuszona wartość utrzymuje się do kolejnej zmiany, także po RUN, jeśli program nie steruje tym wyjściem, a ponowne STOP przy stojącym silniku jej nie kasuje. Przy wyłączonym zapisie albo mapie z Q tylko do odczytu (Water Tank) Modbus dostaje odmowę i Q się nie zmienia.
  4. Dokumentacja mówi, co dzieje się z Q przy FAULT i STOP, które obszary pamięci zachowują wartości i kiedy można ręcznie wymusić wyjście.
  5. RUN wciśnięty zaraz po STOP, zanim wątek skanu skończy cykl, uruchamia symulację i nie zwraca „simulation already running”; potwierdza to test.
  6. Po STOP status nie zgłasza `running`, przycisk RUN jest aktywny, a STOP nie wymaga drugiego kliknięcia; po stronie silnika potwierdza to test (CR-01, `01-REVIEW.md` fazy 1).
  7. Gdy budowa runtime w wątku skanu się nie uda, aplikacja dostaje informację o FAULT i nie pokazuje symulacji jako działającej; potwierdza to test (WR-02, `01-REVIEW.md` fazy 1).
  8. Po FAULT i przy STOP aplikacja pokazuje rzeczywisty stan Q i stan silnika, także gdy zmienił go klient Modbus; po FAULT obraz pamięci jest wysyłany już po wyzerowaniu (CR-05).
  9. Gdy kompilacja przed RUN się nie powiedzie, symulacja nie startuje i użytkownik widzi błąd kompilacji, nie „Simulation RUN”; potwierdza to test.
  10. Program z adresem bitowym jako operandem słownym MOVE, MATH lub CMP nie kompiluje się i komunikat wskazuje element; potwierdza to test (CR-03).
  11. Program z dwoma timerami albo dwoma licznikami o tym samym numerze nie kompiluje się, a blok wstawiony z palety dostaje wolny numer; potwierdzają to testy. Programy Demo i Water Tank kompilują się nadal (CR-04).
**Plans**: 4/4 plans complete

Plans:
**Wave 1**
- [x] 02-01-PLAN.md — Zerowanie Q przy każdym wyjściu z RUN, odporne na trwający skan; końcowe zdarzenia z wątku skanu i klikalny bit Q w widoku Memory (SAFE-01, SAFE-02, SAFE-03, SAFE-05, SAFE-06, SAFE-07, SAFE-08)

**Wave 2** *(blocked on Wave 1 completion)*
- [x] 02-02-PLAN.md — Okno: stan i komunikaty niezależne od kolejności zdarzeń, odświeżanie Q przy zatrzymanym silniku, RUN zatrzymany przez błąd kompilacji, wolny numer timera i licznika (SAFE-06, SAFE-08, SAFE-09, EXEC-02)
- [x] 02-03-PLAN.md — Kompilator: adres z bitem jako operand słowny i powtórzony numer timera lub licznika są błędami (EXEC-01, EXEC-02)

**Wave 3** *(blocked on Wave 2 completion)*
- [x] 02-04-PLAN.md — Dokumentacja Q przy STOP i FAULT, komplet kontroli fazy i test dymny w prawdziwym oknie (SAFE-03, SAFE-04, SAFE-06, SAFE-08)
**UI hint**: yes

### Phase 3: Widoczne awarie dziennika audytu
**Goal**: Użytkownik zawsze wie, że dziennik audytu nie działa lub jest uszkodzony, a symulacja działa mimo to.
**Depends on**: Phase 1
**Requirements**: AUDIT-01, AUDIT-02, AUDIT-03, AUDIT-06
**Success Criteria** (what must be TRUE):
  1. Gdy wpisu nie da się zapisać do pliku, użytkownik widzi ostrzeżenie w UI i w logach, jego operacja kończy się powodzeniem, a symulacja dalej skanuje.
  2. Gdy plik audytu istnieje, ale nie da się go odczytać (brak uprawnień, niepoprawne kodowanie), po starcie widać ostrzeżenie. Prawdziwe pierwsze uruchomienie, bez pliku, ostrzeżenia nie daje.
  3. Uszkodzony łańcuch daje ostrzeżenie po każdym starcie, także gdy w pliku nie ma ani jednej linii, którą da się sparsować.
  4. Dokumentacja mówi, że łańcuch wykrywa zmianę lub usunięcie wpisów w środku pliku, a nie wykrywa przepisania całego pliku ani obcięcia jego końca.
**Plans**: 4/4 plans complete

Plans:
**Wave 1**
- [x] 03-01-PLAN.md — Nieudany zapis widoczny w pasku okna; wpisy czekają w pamięci, a aplikacja dopisuje tylko do pliku w stanie, w jakim go zostawiła (AUDIT-01, AUDIT-02)

**Wave 2** *(blocked on Wave 1 completion)*
- [x] 03-02-PLAN.md — Start: brak katalogu danych, numer linii pierwszej przerwy, ostrzeżenie także bez czytelnych linii, wynik sprawdzenia zgodny ze stanem pliku (AUDIT-01, AUDIT-02, AUDIT-03)

**Wave 3** *(blocked on Wave 2 completion)*
- [x] 03-03-PLAN.md — Okno: teksty wszystkich stanów, ukrywanie paska, widok Audit trail i eksport bez fałszywie zielonego wyniku (AUDIT-01, AUDIT-02, AUDIT-03)

**Wave 4** *(blocked on Wave 3 completion)*
- [x] 03-04-PLAN.md — Dokumentacja granic dziennika, komplet kontroli fazy i test w prawdziwym oknie na zepsutych plikach (AUDIT-01, AUDIT-02, AUDIT-03, AUDIT-06)
**UI hint**: yes

### Phase 4: Audyt i testy zmian stanu
**Goal**: Każda zmiana stanu zostawia ślad w audycie, niezależnie od tego, czy pochodzi z aplikacji, czy z klienta Modbus, a komendy zmieniające stan są chronione testami.
**Depends on**: Phase 2, Phase 3
**Requirements**: AUDIT-04, AUDIT-05, TEST-01, TEST-02, TEST-03
**Zakres komend**: 23 z 41 komend zarejestrowanych w `src-tauri/src/lib.rs`: `update_program`, `load_demo_program`, `import_program_json`, `import_program_bytecode`, `start_simulation`, `stop_simulation`, `reset_memory`, `set_cycle_ms`, `set_discrete_input`, `set_coil`, `set_holding_register`, `set_memory_bit`, `set_memory_word`, `set_symbols`, `upsert_symbol`, `remove_symbol`, `start_modbus`, `stop_modbus`, `set_modbus_port`, `set_modbus_write_enabled`, `set_modbus_map`, `set_memory_config`, `clear_logs`. Pozostałe 18 (`get_*`, `export_*`, `check_program`, `verify_audit_chain`, `set_unsaved_changes`, `discard_and_close`) nie zmienia stanu symulatora.
**Success Criteria** (what must be TRUE):
  1. Po wymuszeniu Q, M, R lub MR, dodaniu albo usunięciu symbolu i wyczyszczeniu logów użytkownik widzi w widoku Audit trail wpis z autorem, adresem lub nazwą oraz nową wartością, jeśli operacja ją ma.
  2. Pierwszy zapis z klienta Modbus i odmowa zapisu tworzą wpisy oznaczone jako pochodzące z Modbus, a kolejne zapisy są widoczne jako liczba. Klient piszący wiele razy na sekundę nie dodaje wpisu na każdy zapis.
  3. Każda z 23 komend ma test, w którym udane wywołanie zmienia stan i tworzy właściwy wpis w audycie.
  4. Każda z tych komend, która może odrzucić dane, ma test, w którym błędne dane dają błąd, a stan pozostaje bez zmian.
**Plans**: 4/4 plans complete

Plans:
**Wave 1**
- [x] 04-01-PLAN.md — Wpisy z aplikacji (wymuszenia, tagi, wyczyszczenie logów), kolumna Actor i aplikacja testowa dla komend (AUDIT-04, TEST-01, TEST-02, TEST-03)

**Wave 2** *(blocked on Wave 1 completion)*
- [x] 04-02-PLAN.md — Zapisy i odmowy Modbus w dzienniku: pierwszy wpis, liczniki co 60 s, osobne powody odmowy, opróżnienie przy zamknięciu (AUDIT-05, TEST-01, TEST-03)

**Wave 3** *(blocked on Wave 2 completion)*
- [x] 04-03-PLAN.md — Testy wszystkich 23 komend zmieniających stan i strażnik listy komend (TEST-01, TEST-02, TEST-03)

**Wave 4** *(blocked on Wave 3 completion)*
- [x] 04-04-PLAN.md — Dokumentacja dziennika, komplet kontroli i próba w prawdziwym oknie z klientem Modbus (AUDIT-04, AUDIT-05, TEST-01, TEST-02, TEST-03)

### Phase 5: Przemysłowy serwer MCP tylko do odczytu
**Goal**: Autoryzowany klient MCP czyta tagi symulatora przez oficjalny SDK `rmcp`, z jawną świeżością i jakością danych. Serwer niczego nie zapisuje, nie dodaje odpytywania PLC i jest domyślnie wyłączony.
**Depends on**: Phase 4
**Requirements**: MCP-01, MCP-02, MCP-03, MCP-04, MCP-05, MCP-06, MCP-07, MCP-08, MCP-09, MCP-10
**Success Criteria** (what must be TRUE):
  1. Zwykłe wydanie nie zawiera `rmcp`; z cechą `industrial-mcp`, ale bez pliku konfiguracji, żaden port nie jest otwarty.
  2. `tools/list` zwraca najwyżej 4 narzędzia tylko do odczytu, a żadne wywołanie MCP nie zmienia obrazu procesu, programu, tagów ani ustawień Modbus.
  3. Brak tokenu, zły token, token wygasły, obcy Host i każdy Origin dają odmowę; tag spoza zakresu odrzuca całą paczkę bez zdradzania, czy istnieje.
  4. Wartości w jednej odpowiedzi pochodzą z jednego, zakończonego skanu i mają wiek liczony od tego skanu; FAULT nie podaje wartości jako bieżących.
  5. Klient z protokołem 2025-11-25 i klient z 2026-07-28 wykonują pełny scenariusz; zainstalowany klient MCP odczytuje tag z działającej aplikacji.
  6. Benchmark podaje CPU, RAM i latency oraz porównuje czas skanu z MCP i bez MCP.
**Plans**: 3/3 plans executed; weryfikacja 22/22, czeka na potwierdzenie użytkownika

Plans:
**Wave 1**
- [x] 05-01-PLAN.md — Serwer MCP od konfiguracji po odczyt tagów, z autoryzacją, spójnym odczytem, audytem i testami (MCP-01..MCP-07, MCP-10)

**Wave 2** *(blocked on Wave 1 completion)*
- [x] 05-02-PLAN.md — Benchmarki CPU, RAM i latency oraz próba zgodności z klientami MCP w prawdziwej aplikacji (MCP-08, MCP-09)

**Wave 3** *(blocked on Wave 2 completion)*
- [x] 05-03-PLAN.md — Niezależny audyt, naprawa ustaleń, dokumentacja, komplet kontroli i raport końcowy (MCP-01..MCP-10)

## Progress

**Execution Order:**
Phases execute in numeric order: 1 → 1.1 → 2 → 3 → 4 → 5

| Phase | Plans Complete | Status | Completed |
|-------|----------------|--------|-----------|
| 1. Punkt odniesienia i awarie silnika | 3/3 | Complete    | 2026-12-24 |
| 1.1. Naprawa podatności zależności | 3/3 | Complete    | 2026-12-24 |
| 2. Zerowanie Q przy FAULT i STOP | 4/4 | Complete    | 2026-12-25 |
| 3. Widoczne awarie dziennika audytu | 4/4 | Complete    | 2026-12-25 |
| 4. Audyt i testy zmian stanu | 4/4 | Complete    | 2026-12-25 |
| 5. Przemysłowy serwer MCP tylko do odczytu | 3/3 | Human verification | - |
