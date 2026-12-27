# Requirements: PLC Ladder Simulator Pro

**Defined:** 2026-12-24
**Core Value:** Zachowanie symulatora jest przewidywalne także wtedy, gdy coś zawodzi: błąd prowadzi do znanego, bezpiecznego stanu i nie przechodzi po cichu.

## v1 Requirements

Etap utwardzenia. Każde wymaganie trafia do dokładnie jednej fazy roadmapy.

### Punkt odniesienia

- [x] **BASE-01**: Przed zmianami build, vitest, svelte-check, `cargo fmt`, clippy i `cargo test` przechodzą w tym środowisku, a zastane błędy są spisane

### Zależności

- [x] **DEP-01**: `npm audit` zgłasza 0 podatności
- [x] **DEP-02**: `cargo audit` zgłasza 0 podatności
- [x] **DEP-03**: Każde pozostałe ostrzeżenie `cargo audit` ma w repozytorium zapisane przyjęcie z powodem i warunkiem przeglądu
- [x] **DEP-04**: CI nie przechodzi po nowym, nieprzyjętym ostrzeżeniu `cargo audit` ani po podatności npm
- [x] **DEP-05**: Po aktualizacji kontrole z `AGENTS.md` przechodzą (svelte-check 0/0), a zadeklarowana `rust-version` odpowiada wersji, na której projekt się buduje
- [x] **DEP-06**: Aplikacja po aktualizacji buduje się i działa jak przedtem

### Audyt

- [x] **AUDIT-01**: Nieudany zapis wpisu do pliku daje widoczne ostrzeżenie w UI i w logach, a operacja i symulacja działają dalej
- [x] **AUDIT-02**: Nieczytelny plik audytu przy starcie nie jest traktowany jak pierwsze uruchomienie i użytkownik widzi ostrzeżenie
- [x] **AUDIT-03**: Uszkodzony łańcuch zawsze daje ostrzeżenie, także gdy żadnej linii nie da się sparsować
- [x] **AUDIT-04**: Każda zmiana stanu z aplikacji tworzy wpis audytu, w tym wymuszenia Q/M/R/MR, dodanie i usunięcie symbolu oraz czyszczenie logów
- [x] **AUDIT-05**: Zapisy Modbus są odnotowane zbiorczo: pierwszy zapis i odmowy tworzą wpisy, a kolejne zapisy są zliczane
- [x] **AUDIT-06**: Dokumentacja opisuje, przed czym łańcuch audytu chroni, a przed czym nie

### Bezpieczny stan

- [x] **SAFE-01**: Przejście w FAULT zeruje wszystkie wyjścia Q
- [x] **SAFE-02**: Przejście w STOP zeruje wszystkie wyjścia Q, bez nadpisania ich przez trwający skan
- [x] **SAFE-03**: Po zerowaniu przy stojącym silniku można ręcznie wymusić Q z aplikacji (kliknięciem w widoku Process image) i przez Modbus, jeśli zapis jest włączony i aktywna mapa pozwala pisać Q; mapa Water Tank udostępnia Q tylko do odczytu
- [x] **SAFE-04**: Dokumentacja opisuje zachowanie wyjść przy FAULT i STOP
- [x] **SAFE-05**: RUN wciśnięty zaraz po STOP uruchamia symulację zamiast zwracać „simulation already running”, co potwierdza test
- [x] **SAFE-06**: Po STOP aplikacja pokazuje stan zatrzymany: status nie zgłasza `running`, a RUN jest dostępny bez drugiego kliknięcia STOP; po stronie silnika potwierdza to test (CR-01 z przeglądu fazy 1)
- [x] **SAFE-07**: Gdy wątek skanu nie może zbudować runtime, aplikacja dostaje informację o FAULT i nie pokazuje symulacji jako działającej, co potwierdza test (WR-02 z przeglądu fazy 1)
- [x] **SAFE-08**: Aplikacja pokazuje rzeczywisty obraz wyjść i stan silnika po FAULT i przy STOP, także po zapisie z klienta Modbus (CR-05 z przeglądu fazy 1)
- [x] **SAFE-09**: Gdy kompilacja przed RUN się nie powiedzie, symulacja nie startuje, poprzedni program nie jest uruchamiany, a błąd kompilacji zostaje widoczny

### Wykonanie programu

- [x] **EXEC-01**: Adres z bitem jako operand słowny MOVE, MATH lub CMP jest błędem kompilacji i nie nadpisuje całego słowa (CR-03 z przeglądu fazy 1)
- [x] **EXEC-02**: Dwa timery albo dwa liczniki nie mogą dzielić numeru: kompilator odrzuca powtórkę, a paleta nadaje nowemu blokowi wolny numer (CR-04 z przeglądu fazy 1)

### Błędy silnika

- [x] **ERR-01**: Każdy wariant `ScanError` ma test, który przechodzi przez silnik do FAULT z właściwym kodem i komunikatem
- [x] **ERR-02**: Testy pokazują, że błędny program lub adres spoza zakresu nie powoduje paniki w ścieżce skanu
- [x] **ERR-03**: Ze stanu FAULT da się wyjść i uruchomić symulację ponownie, co potwierdza test
- [x] **ERR-04**: Gdy nie da się utworzyć wątku skanu, start zwraca błąd, silnik wraca do STOP i można spróbować ponownie

### Testy komend

- [x] **TEST-01**: Każda komenda Tauri zmieniająca stan ma test udanego wywołania
- [x] **TEST-02**: Każda komenda zmieniająca stan, która może odrzucić dane, ma test błędnych danych: zwraca błąd i nie zmienia stanu
- [x] **TEST-03**: Każda komenda zmieniająca stan ma test wpisu w audycie

### Serwer MCP tylko do odczytu

- [ ] **MCP-01**: Serwer używa oficjalnego SDK `rmcp` z najmniejszym zestawem cech; MSRV zostaje 1.88, a zależności nie mają podatności ani licencji utrudniających użycie komercyjne
- [ ] **MCP-02**: Serwer jest wyłączony domyślnie: osobna cecha kompilacji i plik konfiguracji; słucha tylko na 127.0.0.1, a błędna konfiguracja go nie uruchamia
- [ ] **MCP-03**: Narzędzia `list_assets`, `describe_tags`, `read_tag_values`, `get_data_health` mają ścisłe schematy wejścia i wyjścia oraz limity; nie ma narzędzia zapisu ani adresowania wprost
- [ ] **MCP-04**: Tożsamość pochodzi z tokenu, rola i zakres tagów z konfiguracji, a brak zgody jest odmową, także dla jednego elementu paczki
- [ ] **MCP-05**: Odczyt pochodzi z istniejącego `PlcMemory`, z jednego zakończonego skanu, bez blokowania silnika i bez dodatkowego odpytywania
- [ ] **MCP-06**: Każda wartość ma wiek, świeżość, jakość i pochodzenie; stan nieznany nie jest pokazywany jako dobry
- [ ] **MCP-07**: Wywołania i odmowy trafiają do dziennika audytu z autorem, bez tokenów i bez możliwości zalania dziennika
- [ ] **MCP-08**: Zmierzone są CPU, RAM i latency oraz wpływ na czas skanu, z opisem warunków pomiaru
- [ ] **MCP-09**: Protokoły 2025-11-25 i 2026-07-28 są sprawdzone, a dostępni klienci MCP opisani jako PASS, FAIL lub NOT RUN
- [ ] **MCP-10**: Czas, rozmiar żądania, liczba połączeń i częstość wywołań są ograniczone, a przekroczenie daje przewidywalną odmowę

## v2 Requirements

Odłożone.

- **SEC-01**: Łańcuch audytu podpisany HMAC z kluczem poza plikiem
- **PERF-01**: Rotacja lub punkty kontrolne dziennika audytu

## Out of Scope

| Feature | Reason |
|---------|--------|
| Nowe instrukcje i języki PLC | Etap dotyczy wyłącznie utwardzenia |
| Certyfikacja bezpieczeństwa | Narzędzie szkoleniowe |
| Aktualizacje z gałęzi dependabot | Osobny temat |
| Podział dużych modułów | Tylko tam, gdzie wymaga tego test lub poprawka |

## Traceability

| Requirement | Phase | Status |
|-------------|-------|--------|
| BASE-01 | Phase 1 | Complete |
| DEP-01 | Phase 01.1 | Complete |
| DEP-02 | Phase 01.1 | Complete |
| DEP-03 | Phase 01.1 | Complete |
| DEP-04 | Phase 01.1 | Complete |
| DEP-05 | Phase 01.1 | Complete |
| DEP-06 | Phase 01.1 | Complete |
| AUDIT-01 | Phase 3 | Complete |
| AUDIT-02 | Phase 3 | Complete |
| AUDIT-03 | Phase 3 | Complete |
| AUDIT-04 | Phase 4 | Complete |
| AUDIT-05 | Phase 4 | Complete |
| AUDIT-06 | Phase 3 | Complete |
| SAFE-01 | Phase 2 | Complete |
| SAFE-02 | Phase 2 | Complete |
| SAFE-03 | Phase 2 | Complete |
| SAFE-04 | Phase 2 | Complete |
| SAFE-05 | Phase 2 | Complete |
| SAFE-06 | Phase 2 | Complete |
| SAFE-07 | Phase 2 | Complete |
| SAFE-08 | Phase 2 | Complete |
| SAFE-09 | Phase 2 | Complete |
| EXEC-01 | Phase 2 | Complete |
| EXEC-02 | Phase 2 | Complete |
| ERR-01 | Phase 1 | Complete |
| ERR-02 | Phase 1 | Complete |
| ERR-03 | Phase 1 | Complete |
| ERR-04 | Phase 1 | Complete |
| TEST-01 | Phase 4 | Complete |
| TEST-02 | Phase 4 | Complete |
| TEST-03 | Phase 4 | Complete |
| MCP-01 | Phase 5 | Implemented, awaiting confirmation |
| MCP-02 | Phase 5 | Implemented, awaiting confirmation |
| MCP-03 | Phase 5 | Implemented, awaiting confirmation |
| MCP-04 | Phase 5 | Implemented, awaiting confirmation |
| MCP-05 | Phase 5 | Implemented, awaiting confirmation |
| MCP-06 | Phase 5 | Implemented, awaiting confirmation |
| MCP-07 | Phase 5 | Implemented, awaiting confirmation |
| MCP-08 | Phase 5 | Implemented, awaiting confirmation |
| MCP-09 | Phase 5 | Implemented, awaiting confirmation |
| MCP-10 | Phase 5 | Implemented, awaiting confirmation |

**Coverage:**
- v1 requirements: 41 total
- Mapped to phases: 41
- Unmapped: 0

---
*Requirements defined: 2026-12-24*
*Last updated: 2026-12-27 after adding MCP-01..MCP-10 (phase 5); earlier: SAFE-08, SAFE-09, EXEC-01, EXEC-02 (phase 2 discussion)*
