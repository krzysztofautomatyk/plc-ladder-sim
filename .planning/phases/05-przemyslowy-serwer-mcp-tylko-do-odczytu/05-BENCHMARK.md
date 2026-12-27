# Phase 5: Benchmark

**Data:** 2026-12-27. Polecenie: `node scripts/mcp-bench.mjs`, kod wyjścia 0. Kod: drzewo robocze fazy 5 na `8c8993f`, zatwierdzone razem z tym plikiem.

Surowe wyniki: `05-evidence/bench.json`. Po pomiarze zmieniono w kodzie produkcyjnym tylko jedno: usunięto nadmiarowe kasowanie czasu skanu przy starcie silnika. Pomiaru nie powtarzano.

## Warunki

Intel i7-8700K (12 wątków), 31,9 GiB RAM, Windows 10.0.22631, rustc 1.96.0, Node 26.15.0. Host: `cargo test --release` (LTO, opt-level 3) z prawdziwym silnikiem, `PlcMemory`, 4096 tagami i serwerem, bez okna; obciążenie w osobnym procesie, HTTP bez TLS na loopbacku, najwyżej 10 połączeń. Cykl 10 ms, program demo. 3 powtórzenia po 5 s na scenariusz, kolejność na przemian, rozgrzewka 2 s. Żądania startują według stałego planu (open loop).

## Wyniki

Czas w ms. „Od planu" liczy od zaplanowanego startu i zawiera opóźnienie zegara Node na Windows (do ok. 16 ms). „Usługa" liczy od wysłania do końca odpowiedzi.

| Scenariusz | Próby ok | Od planu p50 / p95 / p99 / max | Usługa p50 / p95 / p99 / max | CPU, % rdzenia | Pamięć prywatna, MiB |
|---|---:|---|---|---|---|
| bez serwera | — | — | — | 0; 0; 0 | 3,1 |
| serwer bez ruchu | — | — | — | 0; 0; 0 | 4,1–7,0 |
| 10 tagów, 20/s | 300/300 | 8,0 / 15,0 / 15,4 / 15,5 | 1,5 / 2,2 / 2,4 / 3,2 | 0,3; 0; 0 | 4,4–6,9 |
| 100 tagów, 20/s | 300/300 | 11,5 / 13,1 / 13,7 / 14,5 | 2,3 / 3,3 / 3,7 / 4,6 | 0,3; 0; 0 | 4,1–7,1 |
| 10 tagów, 90/s | 1350/1350 | 7,4 / 14,5 / 16,1 / 17,6 | 1,5 / 2,1 / 2,4 / 2,9 | 0,9; 0,9; 0,6 | 4,7–7,4 |
| 10 tagów, 400/s (ponad limit) | 1799, a 4201 razy 429 | 11,6 / 15,8 / 16,7 / 18,3 | 1,8 / 2,5 / 2,8 / 3,5 | 0,6; 1,7; 1,2 | 6,2–6,9 |

Największa odpowiedź na 100 tagów: 66 270 bajtów.

| Wpływ na skan | Bez serwera | Najgorszy scenariusz z ruchem |
|---|---|---|
| Skany na sekundę (średnia) | 60,01 | 60,06 |
| Okres skanu p99 | 19,62 ms | 19,54 ms |
| Długość skanu p99 | 54 µs | 60 µs |
| Długość skanu max | 71 µs | 1668 µs (jeden z 894) |

## Progi

Wszystkie 11 kontroli skryptu ma PASS: p95 i p99 dla 10 tagów (50 i 100 ms), p99 dla 100 tagów (250 ms), rozmiar (128 KiB), komplet udanych wywołań w limicie, same 429 ponad limitem, pamięć (+4,4 z dozwolonych 100 MiB) i cztery kontrole skanu.

## Ograniczenia

- Rozdzielczość czasu CPU w Windows to ok. 16 ms, czyli ok. 0,3% rdzenia przy 5 s. Zera oznaczają „poniżej rozdzielczości".
- Pojedynczy skan 1668 µs nie ma ustalonej przyczyny. Mieści się w cyklu 10 ms.
- Cykl 10 ms daje na tym komputerze ok. 60, a nie 100 skanów na sekundę, także bez serwera. To cecha zegara Windows w istniejącym silniku, sprzed tej fazy.
- NOT RUN: próba wielogodzinna, 10 000 i 100 000 tagów, macOS i Linux, okno aplikacji pod obciążeniem.
