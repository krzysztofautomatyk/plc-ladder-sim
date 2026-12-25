---
phase: quick-261225-l2l
plan: 01
status: complete
completed: 2026-12-25
tags: [modbus, robustness, security, testing]
requirements: [QUICK-261225-l2l]
key-files:
  created:
    - src-tauri/src/plc/frame_guard.rs
  modified:
    - src-tauri/src/plc/mod.rs
    - src-tauri/src/plc/modbus.rs
    - docs/MODBUS.md
    - docs/ARCHITECTURE.md
commits: 2
---

# Quick Task 261225-l2l: Wadliwa ramka Modbus FC15 nie zamyka aplikacji

Gałąź `fix/modbus-fc15-panic` od `9969c89` (gałąź fazy 4). Scalona z gałęzią fazy 4 w `e9635dc`; opis na końcu.

## Co zrobione (`09f9750`, `1090f70`)

- `FrameGuard` owija gniazdo klienta i oddaje dekoderowi tylko całe, sprawdzone ramki. Wadliwa zamyka swoje połączenie; ramki przed nią dostają odpowiedź, a po niej są pomijane.
- W `modbus.rs` zmienił się tylko `on_connected` w `run_server`.
- `docs/MODBUS.md`, sekcja "Malformed frames".

## Przegląd dekodera żądań (`tokio-modbus` 0.16.1)

| Miejsce | Wynik |
|---------|-------|
| FC15, `decode_packed_coils` | Panika w każdym profilu, gdy cewek jest więcej, niż niosą dane |
| FC16 i FC23, `quantity * 2` | Panika tylko z `overflow-checks` (dev i test). W wydaniu wynik się zawija, a dekoder zwraca błąd |
| Pozostałe funkcje, nagłówek MBAP | Bez paniki, dekoder zwraca błąd i połączenie się zamyka |

## Testy

- RED na prawdziwym `run_server`: 24 paniki (FC15 12, FC16 6, FC23 6). Panika zamyka w profilu testowym połączenie tak samo jak odmowa, więc testy liczą paniki na wątku serwera.
- GREEN: `cargo test --all-features` 217/217, clippy i fmt czyste, Vitest 465/465, build, svelte-check 0/0. Testy Modbus powtórzone 12 razy bez błędu.
- Test na dekoderze: każda liczba 0..=65535 dla FC15, FC16 i FC23 oraz każdy kod funkcji w każdej długości; przepuszczona ramka nie wywołuje paniki.
- Próba kontrolna: po wyłączeniu porównania liczby z bajtami nie przechodzi 5 testów. Cofnięta.
- `valid_frames_get_the_same_replies_joined_or_split` przeszedł przed zmianą i po niej.

## Zmiana zachowania

- FC15 z większą liczbą bajtów, niż trzeba (np. 1 cewka w 2 bajtach), była dotąd wykonywana. Teraz zamyka połączenie, tak jak FC16 już wcześniej. Protokół wymaga zgodności.
- Ramka z długością MBAP powyżej 254 zamyka połączenie od razu; dotąd serwer czekał na zapowiedziane bajty.

## Odstępstwa

- Bez subagentów (planner, executor): plan i wykonanie w jednej sesji, zgodnie z zasadą oszczędzania limitu w `CLAUDE.md` użytkownika.
- Test i poprawka są w jednym commicie.

## Nie sprawdzone

- Samo wydanie z `panic = "abort"` ani okno aplikacji nie były uruchamiane (sprawdzone później, przy scaleniu).
- Windows i Linux: tylko przez CI po push.

## Przy scalaniu z fazą 4

- Faza 4 zmienia `run_server`; owinięcie w `FrameGuard` musi zostać. Bez niego nie przejdą `malformed_frames_close_only_their_own_connection` i `frames_ahead_of_a_malformed_one_are_answered`.
- Pomocnik testów `counted_server` woła `run_server` wprost; po zmianie jego argumentów trzeba poprawić to jedno wywołanie.
- `GRANICE-OK` z `04-04-PLAN.md` nie zna `frame_guard.rs`, więc scalać po tych kontrolach.
- Wadliwe ramki nie docierają do usługi, więc licznik zapisów i odmów ich nie zobaczy. Zostaje po nich wpis w logu.

## Scalenie z fazą 4 (`e9635dc`, `9862816`)

- Konflikty były w `run_server` (`modbus.rs`) i w `STATE.md`. Obsługa połączenia ma teraz i `WriteLog`, i `FrameGuard`.
- Testy sprawdzają też, że wadliwa ramka nie zostawia wpisu w dzienniku audytu ani nie zwiększa licznika zapisów.
- Kontrole: Rust 293/293, clippy, fmt, Vitest 466/466, svelte-check 0/0, build, `DOCS-OK`.
- Niezależny przegląd: GO. Jego dwie uwagi, za słaba asercja o liczniku i za szerokie zdanie w `docs/MODBUS.md`, poprawiono w `9862816`.

Próba w aplikacji na macOS: osobna kopia (`com.plc-ladder-sim.verify`, własny `HOME`, port 5031), profil release z `panic = "abort"`. Dla sterowania oknem włączono `dev-mcp` i `debug-assertions`, więc to nie jest dokładnie wydanie. Kod z `e9635dc`; `9862816` zmienia tylko testy i dokumentację.

| Kopia | Wynik |
|-------|-------|
| Bez `FrameGuard` (porównanie) | Pierwsza ramka FC15 zamyka aplikację: SIGABRT, panika w `tokio-modbus` `codec/mod.rs:512` |
| Scalona | 19/19: sześć wadliwych ramek przy zapisie wyłączonym i włączonym zamyka tylko swoje połączenie, serwer i okno działają, poprawny zapis FC06 trafia do dziennika, powód jest w logach |

Znalezione przy przeglądzie, istniało wcześniej, naprawione w zadaniu 261225-nlk: błąd `accept` (np. brak wolnych deskryptorów przy bardzo wielu połączeniach) kończy pętlę serwera. Port się zamyka, a stan pokazuje `enabled = true`, `running = false` i pusty `last_error`. Potwierdzone w kodzie, nie wywołane w próbie.
