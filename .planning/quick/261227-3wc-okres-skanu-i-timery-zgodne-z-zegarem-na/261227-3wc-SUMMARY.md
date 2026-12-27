---
phase: quick-261227-3wc
plan: 01
status: complete
completed: 2026-12-27
tags: [engine, timing, timers, windows]
requirements: [QUICK-261227-3wc]
key-files:
  modified:
    - src-tauri/src/plc/engine.rs
    - docs/ARCHITECTURE.md
commits: 1
---

# Quick Task 261227-3wc: Okres skanu i timery zgodne z zegarem na Windows

## Przyczyna

- `tokio::time::sleep` budzi wątek na Windows z krokiem zegara systemowego (ok. 15,6 ms).
- TON, TOF i RTO dodawały na skan nastawę `cycle_ms`, a nie zmierzony czas, więc odmierzały za wolno w tym samym stosunku co skan. Tak samo na każdym systemie, gdy skan przekraczał cykl.

## Co zrobione (`47e2e5e`)

- Wątek skanu usypia przez `std::thread::sleep`, który na Windows 10 1803+ używa timera wysokiej rozdzielczości. Bez `unsafe`, bez nowej zależności, MSRV bez zmian.
- `ScanClock`: skany mają stałe terminy co cykl, więc spóźnienia się nie sumują, a pominięte skany nie są nadrabiane.
- Timery liczą czas od poprzedniego skanu, z zachowaniem ułamków milisekundy. Pierwszy skan liczy się jak dotąd jako jeden cykl.
- Jeden skan dodaje najwyżej 1000 ms, a dłuższa przerwa zostawia ostrzeżenie w logu. Zegar Windows liczy też czas uśpienia komputera.

## Pomiar

Windows 11 (22631), profil testowy, 10 s na cykl: `cargo test measure_scan_period -- --ignored --nocapture`. Wartości w ms.

| Cykl | Średnia przed | p50 przed | p95 przed | Średnia po | p50 po | p95 po | maks. po |
|---|---|---|---|---|---|---|---|
| 5 | 16,55 | 16,67 | 18,34 | 5,00 | 5,04 | 5,27 | 5,56 |
| 10 | 16,71 | 16,69 | 18,93 | 10,00 | 10,04 | 10,32 | 10,67 |
| 20 | 32,86 | 33,28 | 34,77 | 20,00 | 19,99 | 20,34 | 20,53 |
| 50 | 59,08 | 63,34 | 66,77 | 50,00 | 50,01 | 50,28 | 50,53 |

Prawdziwa aplikacja po poprawce (build debug, osobny identyfikator, Water Tank w RUN, licznik skanów z `plc_state` przez 8 s): 5,00, 10,00, 20,00 i 50,14 ms. Okno odpowiadało w 18-40 ms, bez ostrzeżeń o przekroczeniu cyklu.

## Testy

- RED: `scan_period_matches_the_cycle` (mediana 16,55 ms przy cyklu 10 ms) i `timers_follow_the_clock_when_scans_are_late` (TON 500 ms trwał 2,02 s).
- GREEN: Rust 303/303 i jeden pomiar ignorowany, clippy, fmt, Vitest 473/473, svelte-check 0/0, build. Testy silnika powtórzone 5 razy bez błędu.
- Na Windows binaria testowe potrzebowały manifestu comctl32 v6 obok pliku; dokładał go skrypt spoza repo.

## Skutki do wiadomości

- Na Windows programy liczące na skan (na przykład MATH bez zbocza) i zdarzenia do okna idą teraz z nastawioną częstością, czyli do ok. 3 razy częściej niż dotąd.
- ET rośnie o zmierzony czas, więc nie musi być wielokrotnością cyklu.

## Nie sprawdzone

- `cargo audit`: nie ma go na tej maszynie; `Cargo.lock` się nie zmienił.
- Linux, macOS i CI, profil release oraz rzeczywiste uśpienie komputera (jest test na sztucznych czasach).
- Windows starszy niż 1803: skan zostaje tam przy kroku zegara systemowego, ale timery liczą dobrze.

## Zostawione świadomie

- Runtime Tokio w wątku skanu nie jest już potrzebny. Usunięcie go zabrałoby udokumentowany FAULT 100, więc to osobna decyzja.

## Odstępstwa

- Bez subagentów planner i executor, jak w poprzednich zadaniach quick. Bez niezależnego przeglądu.
