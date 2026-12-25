---
gsd_state_version: "1.0"
current_phase: 04
current_phase_name: Audyt i testy zmian stanu
status: verifying
stopped_at: Completed 04-04-PLAN.md
last_updated: "2026-12-25T14:54:31.363Z"
last_activity: 2026-12-25
last_activity_desc: Phase 04 execution started
state_head: 22066b51b9972ac16d3e349d70e6077816d8579e
progress:
  total_phases: 5
  completed_phases: 4
  total_plans: 18
  completed_plans: 18
  percent: 80
---

# Project State

## Project Reference

See: .planning/PROJECT.md (updated 2026-12-25)

**Core value:** Zachowanie symulatora jest przewidywalne także wtedy, gdy coś zawodzi: błąd prowadzi do znanego, bezpiecznego stanu i nie przechodzi po cichu.
**Current focus:** Phase 04 — Audyt i testy zmian stanu

## Current Position

Phase: 04 (Audyt i testy zmian stanu) — EXECUTING
Plan: 4 of 4
Status: Phase complete — ready for verification
Last activity: 2026-12-25 — Phase 04 execution started

Progress: [████████░░] 80%

## Performance Metrics

**Velocity:**
- Total plans completed: 14
- Average duration: -
- Total execution time: 0.0 hours

**By Phase:**

| Phase | Plans | Total | Avg/Plan |
|-------|-------|-------|----------|
| 1 | 3 | - | - |
| 01.1 | 3 | - | - |
| 02 | 4 | - | - |
| 3 | 4 | - | - |

**Recent Trend:**
- Last 5 plans: -
- Trend: -

*Updated after each plan completion*
**Per-Plan Metrics:**

| Plan | Duration | Tasks | Files |
|------|----------|-------|-------|
| Phase 01 P01 | 10 min | 3 tasks | 4 files |
| Phase 01 P02 | 6 min | 3 tasks | 1 files |
| Phase 01.1 P01 | 5 min | 3 tasks | 13 files |
| Phase 01.1 P02 | 3 min | 2 tasks | 5 files |
| Phase 01.1 P03 | 5 min | 2 tasks | 2 files |
| Phase 02 P01 | 7 min | 3 tasks | 6 files |
| Phase 02 P02 | 5min | 3 tasks | 9 files |
| Phase 02 P03 | 3min | 2 tasks | 2 files |
| Phase 02 P04 | 10min | 3 tasks | 6 files |
| Phase 03 P01 | 10min | 2 tasks | 14 files |
| Phase 03 P02 | 7min | 2 tasks | 2 files |
| Phase 03 P03 | 5 min | 2 tasks | 11 files |
| Phase 03 P04 | 12min | 3 tasks | 9 files |
| Phase 04 P01 | 7min | 2 tasks | 8 files |
| Phase 04 P02 | 13min | 3 tasks | 6 files |
| Phase 04 P03 | 6min | 2 tasks | 2 files |
| Phase 04 P04 | 12min | 3 tasks | 5 files |

## Accumulated Context

### Decisions

Decisions are logged in PROJECT.md Key Decisions table.
Recent decisions affecting current work:

- [Roadmap]: BASE-01 jest osobnym, pierwszym planem w Phase 1; żadna zmiana kodu go nie wyprzedza
- [Roadmap]: Testy błędów silnika (ERR) powstają przed zmianą zachowania Q (SAFE)
- [Roadmap]: Testy komend (TEST) są na końcu, bo sprawdzają wpisy audytu z AUDIT-04 i zachowanie Q z SAFE
- [Phase 01]: insert-phase: wszystkie większe zastane problemy z zależnościami (cargo audit, npm audit) idą do fazy 1.1; faza 1 jest kontynuowana
- [Phase 01]: is_running i start_with czekają po FAULT na koniec wątku skanu (najwyżej 500 ms), po STOP nie czekają
- [Phase 01]: RUN tuż po STOP może zwrócić 'simulation already running' (wątek skanu śpi do końca cyklu); użytkownik zdecydował naprawić to w Phase 2 (SAFE-05)
- [Phase 01]: CR-01 z przeglądu (po STOP interfejs zostaje w stanie "działa") użytkownik przeniósł do Phase 2 (SAFE-06)
- [Phase 01]: WR-02 z przeglądu (błąd budowy runtime daje FAULT bez zdarzenia) użytkownik przeniósł do Phase 2 (SAFE-07)
- [Phase 01.1]: Rust: 9 crate'ów zaktualizowanych, 10 ostrzeżeń przyjętych w src-tauri/.cargo/audit.toml, CI uruchamia cargo audit --deny warnings
- [Phase 01.1]: rust-version = 1.88 potwierdzone przez cargo +1.88.0 check; linty clippy z nowego MSRV poprawione równoważnym zapisem, bez allow
- [Phase 01.1]: npm: 9 podatności usuniętych aktualizacją 21 pakietów do wersji zatwierdzonych przez użytkownika (2026-12-24), vite zostaje w 6.x
- [Phase 01.1]: CI: npm audit jest ostatnim krokiem zadania frontend, bez progu i bez --omit=dev
- [Phase 01.1]: Po aktualizacji zależności: kontrole i oba audyty zielone, build release i test dymny na macOS przeszły poza stopką w kroku 1; wygląd okna zaakceptowany przez użytkownika (2026-12-24)
- [Phase 02]: Q jest zerowane przed publikacją STOP lub FAULT w jednym przejściu pod scan_gate; pierwsze przejście z RUN wygrywa (zamyka też WR-03)
- [Phase 02]: Nieudane utworzenie wątku skanu nie zeruje Q; nieudana budowa runtime to przejście w FAULT, więc zeruje
- [Phase 02]: Czekanie na wychodzący wątek po STOP i FAULT ma jeden limit 500 ms (THREAD_EXIT_LIMIT)
- [Phase 02]: Spóźnione zdarzenie run jest rozpoznawane po scan_count względem statusu w oknie; start() nie ustawia blokady
- [Phase 02]: Błąd widziany w zdarzeniu podczas startu ma pierwszeństwo przed odpowiedzią komendy start
- [Phase 02]: Mock przeglądarkowy odpowiada błędem na get_memory_snapshot bez logowania, bo store pyta co 500 ms
- [Phase 02]: Adres z bitem jako operand MOVE, MATH lub CMP jest błędem kompilacji (CompileError::BitAddressAsWord)
- [Phase 02]: Powtórzony numer timera lub licznika jest błędem kompilacji; liczą się tylko włączone sieci, pule TON/TOF/RTO i CTU/CTD są osobne
- [Phase 02]: Dokumentacja mówi wprost, że STOP nie chroni przed klientem Modbus z prawem zapisu i że timery i liczniki (także RTO) po RUN liczą od zera
- [Phase 02]: Stan timera i licznika należy do bloku (id i numer): nowy, usunięty lub przenumerowany blok startuje od zera razem z adresem done
- [Phase 02]: Zmiany w programie, tagach, mapie i alokacji są niezapisane, dopóki nie trafią do pliku lub zapisu; podmiana projektu i zamknięcie okna pytają
- [Phase 02]: SAFE-06 i SAFE-08 potwierdzone w oknie Tauri: kroki 2-4, 6 i 7 testu dymnego 02-04 mają PASS; trzy human-checki czekają na człowieka
- [Phase 03]: Plik dziennika tworzy tylko create_new, gdy nie było go przy starcie; dopisywanie wyłącznie do końca, jaki zostawiła sesja, a skraca tylko cut_back przez własny uchwyt read+write
- [Phase 03]: Okno pyta get_audit_status co 1 s z watchAudit(), poza init(); stany unreadable i break_line dostaną teksty w planach 03-02 i 03-03
- [Phase 03]: Katalog i plik dziennika rozróżnia etap, na którym wystąpił błąd, a nie ErrorKind; zablokowany katalog nie jest czytany
- [Phase 03]: break_line jest ustawiany raz przy starcie; verify_chain i raport są fałszem przy przerwie lub nieczytelnym pliku i niczego nie logują
- [Phase 03]: Widok Audit trail ma jeden element główny, bo .tia-center-body > * daje każdemu równy udział wysokości
- [Phase 03]: Zielony badge tylko przy znanym stanie bez problemu i przerwy; raport chain_valid=false bez przerwy daje tekst o nieznanym stanie
- [Phase 03]: refreshAudit czeka na trwające zapytanie o stan i wysyła własne; klucz ukrycia awarii zapisu niesie numer outage
- [Phase 03]: Granice dziennika audytu są opisane w jednym miejscu (docs/ARCHITECTURE.md#audit-log), pozostałe dokumenty do niego odsyłają
- [Phase 03]: Okno 1024x700 daje na macOS stronę 1024x668; układ w najmniejszym oknie sprawdza się przy 668 px
- [Phase 04]: Wpisy z aplikacji mają autora operator; lista tagów w szczegółach ma najwyżej 10 pozycji i nazwy do 40 znaków, a REMOVE_SYMBOL używa jej bez nawiasów
- [Phase 04]: Testy komend wołają commands.rs na AppState w tauri::test::mock_app() bez pliku dziennika; cecha test pakietu tauri jest tylko w dev-dependencies
- [Phase 04]: Przedrostki adresów I, Q, R, IW, M, MR zna address_text w plc/symbols.rs; kompilator ma własne mapowanie, bo faza go nie zmienia
- [Phase 04]: Zapisy Modbus: powód odmowy nadaje miejsce odmowy (Refused w modbus.rs); licznik i wpisy stoją za jedną blokadą WriteLog, kolejność: lifecycle, licznik, obraz procesu, dziennik
- [Phase 04]: Zgodę na zapis Modbus zmienia w kodzie produkcyjnym tylko ModbusController::set_write_enabled; zamknięcie aplikacji (RunEvent::Exit) czeka na lifecycle najwyżej 500 ms
- [Phase 04]: Nowa komenda Tauri musi trafić do STATE_CHANGING albo OTHER w commands/tests.rs, bo inaczej strażnik czytający lib.rs nie przechodzi; komenda zmieniająca stan potrzebuje też wpisu i testów
- [Phase 04]: Dokumentacja dziennika mówi także, czego w nim nie ma: odczytów, żądań nieczytelnych dla biblioteki Modbus i liczników utraconych po zabiciu procesu

### Pending Todos

- Po push sprawdzić przebieg CI na Ubuntu dla fazy 01.1 (odłożone w 01.1-UAT.md, test 2)

### Blockers/Concerns

Ustalenia z kodu na commicie `64820c2`, do uwzględnienia przy planowaniu:

- [Phase 1]: `PlcEngine::start` wymaga `AppHandle`, a komendy `State<AppState>`; w `Cargo.toml` nie ma funkcji `test` pakietu `tauri`. Sposób uruchamiania silnika w testach zdecyduje też o testach komend w Phase 4
- [Phase 1]: Gdy nie uda się utworzyć wątku skanu, `start()` zwraca błąd, ale zostawia `running = true` i stan RUN, więc ponowny start jest niemożliwy. Objęte wymaganiem ERR-04
- [Phase 2]: `stop()` ustawia STOP bez czekania na wątek skanu. Skan nie może nadpisać wyzerowanych Q, a spóźnione zerowanie nie może skasować ręcznego wymuszenia
- [Phase 2]: Po FAULT i STOP aplikacja nie dostaje nowego obrazu pamięci (`plc://memory` jest wysyłane tylko po udanym skanie), więc bez zmiany pokazywałaby stare wartości Q
- [Phase 2]: Decyzja użytkownika 2026-12-24: do fazy 2 dochodzą CR-03, CR-04, CR-05 (`01-REVIEW.md` fazy 1) i błąd `start()` w `plc.svelte.ts` (po nieudanej kompilacji pokazuje „Simulation RUN” i uruchamia poprzedni program). Przy planowaniu rozszerzyć wymagania i kryteria w ROADMAP
- [Phase 3]: Po nieudanym zapisie kolejne wpisy odwołują się do brakującego, więc następny start zgłosi przerwany łańcuch. Trzeba ustalić, czy to pożądane i co robić z trwale uszkodzonym plikiem
- [Phase 3]: Weryfikacja audytu przy starcie działa, zanim powstanie okno; samo zdarzenie może nie dotrzeć do UI
- [Phase 4]: Do ustalenia, kiedy zapisywać liczbę zapisów Modbus i czy powtarzające się odmowy też zliczać (klient przy wyłączonym zapisie może je wywoływać wiele razy na sekundę)
- Zastany błąd poza zakresem fazy 4: ramka Modbus FC15 z liczbą cewek większą, niż niosą dane, wywołuje panikę w dekoderze `tokio-modbus` 0.16.1 (`codec/mod.rs`, `decode_packed_coils`). W wydaniu (`panic = "abort"`) zamyka to całą aplikację, także przy wyłączonym zapisie; wymaga włączonego serwera (domyślnie wyłączony, tylko localhost). Potwierdzone na osobnym małym programie, nie na samej aplikacji. Naprawa jako osobne zadanie, decyzja użytkownika (04-RESEARCH.md, Pułapka 1).
- Kontrole planów fazy 4 (`ASERCJE-OK`, `GRANICE-OK`) porównują kod z commitem `21b7fb7`. Zmiana w `modbus.rs` lub nowy plik spoza fazy, dodane przed jej końcem, wymagają poprawienia tych kontroli.

### Quick Tasks Completed

| # | Description | Date | Commit | Directory |
|---|-------------|------|--------|-----------|
| 261224-alu | Deweloperski serwer MCP (feature dev-mcp) do sterowania oknem aplikacji | 2026-12-24 | e040fcd | [261224-alu-dev-mcp-server](./quick/261224-alu-dev-mcp-server/) |
| 261224-b3u | Zimny start i ładowanie Water Tank nie włączają serwera ani zapisu Modbus | 2026-12-24 | d366321 | [261224-b3u-zimny-start-nie-wlacza-modbus-ani-zapisu](./quick/261224-b3u-zimny-start-nie-wlacza-modbus-ani-zapisu/) |
| 261224-c6b | Mapa Water Tank: zapisywalne tylko HR R/W, atomowe FC15/16, mapa zostaje przy włączonym zapisie | 2026-12-24 | 9a9055e | [261224-c6b-ograniczenie-zapisu-mapy-water-tank](./quick/261224-c6b-ograniczenie-zapisu-mapy-water-tank/) |
| 261224-c4d | Utwardzenie po przeglądzie: wybór gałęzi z klawiatury, svelte-check 0/0 z --fail-on-warnings, testy Modbus, mock w przeglądarce, aktualne opisy | 2026-12-24 | 2f8cc12 | [261224-c4d-utwardzenie-po-przegladzie](./quick/261224-c4d-utwardzenie-po-przegladzie/) |
| 261224-jc8 | Stopka pokazuje hash załadowanego programu po starcie, Water Tank, Demo i imporcie JSON | 2026-12-24 | ec395d5 | [261224-jc8-po-starcie-stopka-pokazuje-hash-programu](./quick/261224-jc8-po-starcie-stopka-pokazuje-hash-programu/) |
| 261224-jg6 | Modbus: Disable i zmiana portu rozłączają klientów, zajęty port zwraca błąd, test bramki zapisu FC15 | 2026-12-24 | 3a27c35 | [261224-jg6-modbus-server-disable-and-port-change-di](./quick/261224-jg6-modbus-server-disable-and-port-change-di/) |
| 261224-kh5 | Bloki i styki w gałęzi równoległej nie działają bez zasilania grupy (CR-02) | 2026-12-24 | 741f343 | [261224-kh5-bloki-w-galezi-rownoleglej-nie-wykonuja-](./quick/261224-kh5-bloki-w-galezi-rownoleglej-nie-wykonuja-/) |
| 261224-mfq | Odrzucony import JSON lub Demo nie podmienia programu w edytorze i nie ukrywa błędu | 2026-12-24 | ba9814e | [261224-mfq-importjsonfile-loaddemo-replace-the-edit](./quick/261224-mfq-importjsonfile-loaddemo-replace-the-edit/) |
| 261225-1sr | Widok Modbus TCP zachowuje niezapisane zmiany po akcjach na serwerze | 2026-12-25 | 8f3490d | [261225-1sr-widok-modbus-zachowuje-niezapisane-zmian](./quick/261225-1sr-widok-modbus-zachowuje-niezapisane-zmian/) |
| 10 | Widok Modbus TCP zachowuje niezapisane zmiany po przejściu do innego widoku i oznacza je jako niezapisane | 2026-12-25 | 7416db9 | — |
| 11 | Panel Watch mieści się w oknie 1024 px także przy długim komunikacie FAULT | 2026-12-25 | 40e0122 | — |
| 12 | Zmiana Cycle dociera do silnika, a odmowa przywraca pokazywany czas i daje komunikat | 2026-12-25 | 5e4bddf | — |
| 261225-2q7 | Niezapisany program, tagi, mapa i alokacja nie giną po cichu: pytanie przed utratą, także przy zamknięciu okna; Export zapisuje edytor | 2026-12-25 | 1861344 | [261225-2q7-ochrona-niezapisanych-edycji-przed-nieza](./quick/261225-2q7-ochrona-niezapisanych-edycji-przed-nieza/) |
| 261225-5sq | Deweloperski serwer MCP: narzędzia window, menu, logs i plc_state | 2026-12-25 | 1861344 | [261225-5sq-rozbudowa-deweloperskiego-serwera-mcp](./quick/261225-5sq-rozbudowa-deweloperskiego-serwera-mcp/) |

### Roadmap Evolution

- Phase 01.1 inserted after Phase 1: Naprawa zastanych podatności zależności (cargo audit, npm audit) z 01-BASELINE.md (URGENT)

## Deferred Items

Items acknowledged and deferred at milestone close, most recent first:

| Category | Item | Status | Deferred At | Milestone |
|----------|------|--------|-------------|-----------|
| *(none)* | | | | |

## Session Continuity

Last session: 2026-12-25T14:54:31.177Z
Stopped at: Completed 04-04-PLAN.md
Resume file: None
