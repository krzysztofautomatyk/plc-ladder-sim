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

Gałąź `fix/modbus-fc15-panic` od `9969c89` (gałąź fazy 4). Nie scalona: czeka na koniec fazy 4.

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

- Samo wydanie z `panic = "abort"` ani okno aplikacji nie były uruchamiane.
- Windows i Linux: tylko przez CI po push.

## Przy scalaniu z fazą 4

- Faza 4 zmienia `run_server`; owinięcie w `FrameGuard` musi zostać. Bez niego nie przejdą `malformed_frames_close_only_their_own_connection` i `frames_ahead_of_a_malformed_one_are_answered`.
- Pomocnik testów `counted_server` woła `run_server` wprost; po zmianie jego argumentów trzeba poprawić to jedno wywołanie.
- `GRANICE-OK` z `04-04-PLAN.md` nie zna `frame_guard.rs`, więc scalać po tych kontrolach.
- Wadliwe ramki nie docierają do usługi, więc licznik zapisów i odmów ich nie zobaczy. Zostaje po nich wpis w logu.
