# PLC Ladder Simulator Pro

## What This Is

Desktopowy edytor i symulator LAD (Ladder Diagram) działający w czasie rzeczywistym, z wbudowanym slave'em Modbus TCP. Narzędzie szkoleniowe i laboratoryjne (Tauri v2, rdzeń w Rust, UI w Svelte 5). Nie jest certyfikowanym sterownikiem bezpieczeństwa.

Etap utwardzał istniejącą aplikację bez nowych funkcji. Wyjątek zlecony przez użytkownika 2026-12-27: faza 5, serwer MCP, oraz tryb, w którym AI proponuje program i mapę Modbus. Drugi wyjątek z tego samego dnia: edytor LAD i szybsze programowanie (261227-lad, 261227-szy). Trzeci z 2026-12-29: etapy 1, 2, 3, 5 i 6 planu ulepszeń (261229-ulp) z nowymi instrukcjami LAD, przykładem S7 i ćwiczeniami.

## Core Value

Zachowanie symulatora jest przewidywalne także wtedy, gdy coś zawodzi: błąd prowadzi do znanego, bezpiecznego stanu i nie przechodzi po cichu.

## Requirements

### Validated

<!-- Istnieje w kodzie; wywnioskowane z mapy codebase (.planning/codebase/). -->

- ✓ Graficzny edytor LAD: szczeble, gałęzie równoległe, styki, cewki, SET/RESET — existing
- ✓ Timery i liczniki (TON, TOF, RTO, CTU, CTD), operacje matematyczne, MOVE, porównania — existing
- ✓ Kompilacja programu do bytecode z hashem SHA-256 i cyklicznym skanem 5–100 ms — existing
- ✓ Błędy programu użytkownika (dzielenie przez zero, przepełnienie, błąd pamięci) przełączają silnik w FAULT — existing
- ✓ Slave Modbus TCP z mapą rejestrów; domyślnie localhost i zapis wyłączony — existing
- ✓ Tablica symboli, konfiguracja alokacji pamięci, widoki watch i logów — existing
- ✓ Eksport i import programu (JSON, bytecode) — existing
- ✓ Łańcuch audytu SHA-256, przywracany i weryfikowany przy starcie — existing
- ✓ Ścieżki błędów silnika i powrót z FAULT do RUN pokryte testami w Rust — Phase 1
- ✓ Nieudane utworzenie wątku skanu zostawia silnik w STOP i pozwala spróbować ponownie — Phase 1
- ✓ `cargo audit` i `npm audit` bez podatności; pozostałe ostrzeżenia przyjęte z powodem, CI blokuje nowe — Phase 01.1

- ✓ Wyjścia Q są zerowane przy każdym przejściu w FAULT i STOP, a okno pokazuje rzeczywisty stan silnika — Phase 2
- ✓ Program z adresem bitowym jako operandem słownym albo z powtórzonym numerem timera lub licznika nie kompiluje się — Phase 2
- ✓ Niezapisany program, tagi, mapa i alokacja nie giną bez pytania — zadanie 261225-2q7
- ✓ Nieudany zapis, nieczytelny plik i przerwany łańcuch dziennika audytu są widoczne w oknie i w logach, a symulacja działa dalej — Phase 3
- ✓ Dokumentacja opisuje, czego łańcuch audytu nie wykrywa — Phase 3
- ✓ Każda zmiana stanu z aplikacji zostawia wpis w dzienniku z autorem, adresem lub nazwą i wartością — Phase 4
- ✓ Zapisy klienta Modbus są w dzienniku: pierwszy zapis i odmowa jako wpisy, kolejne jako liczba — Phase 4
- ✓ Klient MCP czyta tagi symulatora przez opcjonalny serwer tylko do odczytu, domyślnie wyłączony i nieobecny w zwykłym wydaniu — Phase 5
- ✓ 23 komendy Tauri zmieniające stan mają testy: sukces, błędne dane, wpis w audycie — Phase 4

### Active

Brak. Wszystkie wymagania tego etapu są zrealizowane.

### Out of Scope

- Nowe instrukcje, języki PLC i inne nowe funkcje (poza fazą 5) — etap dotyczy utwardzenia
- Wgrywanie przez MCP bez zgody użytkownika, historia, dostęp z sieci, prawdziwe sterowniki — poza prototypem z fazy 5
- HMAC lub klucz dla łańcucha audytu — wystarcza niezawodność; ograniczenie ochrony zostanie opisane
- Certyfikacja bezpieczeństwa — projekt pozostaje narzędziem szkoleniowym
- Aktualizacje zależności z gałęzi dependabot — osobny temat, nie należy do tego etapu

## Context

- Mapa codebase z 2026-12-24 jest w `.planning/codebase/` (commit `64820c2`). Dokumenty pisały agenty na modelu Haiku, więc twierdzenia przed użyciem warto potwierdzić w kodzie.
- Stan sprzed etapu, potwierdzony w kodzie na `64820c2` i naprawiony w fazach 3 i 4:
  - `src-tauri/src/audit.rs`: błąd otwarcia lub zapisu pliku jest ignorowany; błąd odczytu przy starcie jest traktowany jak pierwsze uruchomienie.
  - `src-tauri/src/lib.rs`: ostrzeżenie o łańcuchu powstaje tylko, gdy `restored > 0`, więc plik z samymi nieparsowalnymi liniami nie daje ostrzeżenia.
  - `src-tauri/src/commands.rs`: brak testów. `set_coil`, `set_holding_register`, `set_memory_bit`, `set_memory_word`, `upsert_symbol`, `remove_symbol` i `clear_logs` nie tworzą wpisów audytu.
- Naprawione 2026-12-24 (zadanie 261224-b3u): interfejs nie włącza już zapisu Modbus ani nie uruchamia serwera przy starcie i przy ładowaniu Water Tank; robi to tylko świadoma akcja użytkownika.
- Zależności frontendu są zainstalowane, a pełna weryfikacja z `AGENTS.md` jest uruchamiana lokalnie od 2026-12-24; stan wyjściowy opisuje `.planning/phases/01-punkt-odniesienia-i-awarie-silnika/01-BASELINE.md`.

## Constraints

- **Bezpieczeństwo**: ścieżka skanu nigdy nie panikuje; błędy wracają jako `ScanError` — reguła z `AGENTS.md` (release ma `panic = "abort"`)
- **Bezpieczeństwo**: nie osłabiać domyślnych ustawień (localhost, zapis Modbus wyłączony, CSP, minimalne uprawnienia Tauri)
- **Testy**: każda zmiana semantyki wykonania ma test w Rust
- **Jakość**: definicja ukończenia jak w CI — build, vitest, svelte-check 0/0, `cargo fmt`, `clippy -D warnings`, `cargo test`
- **Tech stack**: bez zmiany stosu (Tauri 2, Rust, Svelte 5)

## Key Decisions

| Decision | Rationale | Outcome |
|----------|-----------|---------|
| Tylko utwardzenie, bez nowych funkcji | Najpierw solidność tego, co jest | — Pending |
| Błąd zapisu audytu: ostrzegaj i działaj dalej | Narzędzie szkoleniowe nie powinno stawać z powodu dziennika | ✓ Phase 3 |
| Bez HMAC dla audytu | Celem jest niezawodność, nie ochrona przed atakującym z dostępem do pliku | ✓ Phase 3 |
| Aplikacja nie rusza w dzienniku treści, której sama nie zapisała | Historia użytkownika jest ważniejsza niż ciągłość zapisu sesji | ✓ Phase 3 |
| Eksport nie mówi o zdanym sprawdzeniu, gdy plik zniknął lub się zmienił | Wynik ze startu nie dotyczy takiego pliku | ✓ Phase 3 |
| Zerowanie Q przy FAULT i STOP | Bezpieczny stan typowy dla PLC; zmienia obecne zachowanie | ✓ Phase 2 |
| Testy obejmują komendy zmieniające stan | Komendy tylko do odczytu dają małą wartość testową | ✓ Phase 4 |
| Zapisy Modbus w audycie jako wpisy zbiorcze | Pełny ślad każdego zapisu rozdąłby dziennik czytany w całości przy starcie | ✓ Phase 4 |
| Wymuszenia z aplikacji i zmiany symboli trafiają do audytu | Każda zmiana stanu ma być odnotowana | ✓ Phase 4 |
| Po zerowaniu Q wolno je wymusić przy stojącym silniku | Testowanie wyjść na postoju ma nadal działać | ✓ Phase 2 |
| Stan timera i licznika należy do bloku (id i numer), nie do samego numeru | Nowy blok nie może załączyć wyjścia stanem usuniętego | ✓ Phase 2 |
| Serwer MCP w procesie aplikacji, za cechą `industrial-mcp`, na oficjalnym `rmcp` | Odczyt z istniejącej pamięci bez odpytywania; zwykłe wydanie bez nowych zależności | ✓ Phase 5 |
| 10 ostrzeżeń `cargo audit` przyjętych w `src-tauri/.cargo/audit.toml` zamiast aktualizacji do Tauri 2.13 | Wąska zmiana usuwa wszystkie podatności; aktualizacja Tauri wymaga sprawdzenia na Linuksie i Windows | ✓ Phase 01.1 |

## Evolution

This document evolves at phase transitions and milestone boundaries.

**After each phase transition** (via `/gsd-transition`):
1. Requirements invalidated? → Move to Out of Scope with reason
2. Requirements validated? → Move to Validated with phase reference
3. New requirements emerged? → Add to Active
4. Decisions to log? → Add to Key Decisions
5. "What This Is" still accurate? → Update if drifted

**After each milestone** (via `/gsd-complete-milestone`):
1. Full review of all sections
2. Core Value check — still the right priority?
3. Audit Out of Scope — reasons still valid?
4. Update Context with current state

---
*Last updated: 2026-12-27 after Phase 5*
