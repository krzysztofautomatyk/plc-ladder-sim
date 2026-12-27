---
phase: 05
status: resolved
reviewers: 2 agentów, którzy nie pisali kodu i nie dostali uzasadnień autora (audyt bezpieczeństwa; przegląd kodu)
date: 2026-12-27
---

# Phase 5: Przegląd i postępowanie

Numery: A = audyt bezpieczeństwa, R = przegląd kodu, P = kontrola planu przed wykonaniem.

| ID | Waga | Ustalenie | Postępowanie | Dowód |
|---|---|---|---|---|
| P-1 | blocker | Przerwany skan mógł po restarcie wyglądać na `good` | naprawione: czas ostatniego skanu jest kasowany przy każdym wyjściu z RUN, więc następny start zaczyna bez niego | `data_of_a_broken_scan_is_not_good_after_a_restart` |
| P-2 | blocker | Liczba serii audytu zależna od klienta | kod używał stałych nazw; dodany test | `audit_series_cannot_be_multiplied_by_a_client` |
| P-3 | warning | `reset_process_image` bez znacznika aktualizacji | naprawione | przegląd kodu |
| P-4 | warning | „Jeden skan" nie obejmuje zapisów z okna i Modbus | przyjęte, opisane w `docs/INDUSTRIAL_MCP.md` | dokumentacja |
| A-1 | high | Ostrzeżenia SDK cytowały tekst klienta: bufor logów mógł urosnąć o setki MB, a linie dało się fałszować | naprawione: zdarzenia `rmcp` nie trafiają do żadnego logu niezależnie od `RUST_LOG`; nieznana metoda ma stałą odpowiedź i serię w audycie | `security_log_has_nothing_that_a_client_sent`, `protocol_unknown_method_is_not_repeated_in_the_answer` |
| A-2 | medium | Jeden autor mógł zająć wszystkie połączenia; proces bez tokenu też | naprawione częściowo: 12 połączeń na autora, 5 s na nagłówki. Reszta (32 ciche połączenia lokalnego procesu) przyjęta i opisana; skan nie cierpi | `limits_one_principal_cannot_take_every_connection`, `limits_slow_clients_lose_their_connection` |
| A-3 | low | Linia `debug` na każde zepsute połączenie wypierała logi | naprawione: linia usunięta | przegląd kodu |
| A-4 | low | Zamknięcie zapisywało liczniki, ale serwer dalej przyjmował żądania | naprawione: 503 i zapis liczników | `start_with_a_good_file_serves_until_shut_down` |
| A-5, R-7 | low | Kolejność odczytów na ARM | naprawione: bariery `fence(SeqCst)` po obu stronach | przegląd kodu; bez testu na ARM |
| A-6 | low | Niepełny filtr ukrytych znaków | naprawione: U+00AD, U+061C, U+180B..F, selektory wariantów, U+E0000..E0FFF | `contract_text_of_tags_is_only_data` (część zakresów) |
| A-7 | low | Q wyzerowane po STOP miało czas wcześniejszego skanu | naprawione: po STOP wiek nieznany | `data_after_stop_is_not_dated_by_the_last_scan` |
| A-8 | low | Zapis pliku audytu na wątku asynchronicznym | przyjęte: najwyżej kilkanaście wpisów na minutę na autora, tak samo działa reszta aplikacji, skan nie czeka | — |
| R-1 | warning | Benchmark mógł przejść mimo dłuższego skanu | naprawione: progi dla p99 okresu i długości skanu oraz najmniejsza liczba skanów | `scripts/mcp-bench.mjs` |
| R-2 | warning | CPU na Linuksie z dokładnością 1 s, zła nazwa pola pamięci | naprawione; na Linuksie nieuruchomione | `scripts/mcp-bench.mjs` |
| R-3..R-5 | warning | Trzy testy nie dowodziły swojej nazwy | przepisane | `limits_parallel_readers_*`, `limits_idle_*`, `data_of_a_broken_scan_*` |
| R-6 | warning | `RUST_LOG` wyłączał filtr SDK | naprawione razem z A-1 | jak A-1 |
| R-8 | warning | Bez testów: start z plikiem, zamknięcie, liczniki z zegara | dodane | `start_with_*`, `audit_counts_are_recorded_on_the_clock` |
| R-9 | info | Zegar monotoniczny nie liczy uśpienia komputera (macOS, Linux) | przyjęte: w RUN następny skan poprawia wiek, w STOP wiek jest nieznany | — |
| V-1 | warning | (weryfikacja fazy) Bez testów: nazwy odmów z limitów, znacznik w STOP i reset, adres tylko loopback | dodane | `audit_names_what_a_limit_refused`, `data_is_not_read_in_the_middle_of_a_stop_or_a_reset`, `start_with_a_good_file_serves_until_shut_down` |
| V-2 | info | Znacznik w `start_with` bez testu | przyjęte: chroni tylko parę stan i kod błędu, bez wartości tagów | — |
| V-3 | warning | Nieścisłości w dokumentacji i `PROJECT.md`, brak surowych dowodów | poprawione; dowody w `05-evidence/` | — |
