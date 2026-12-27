---
phase: 05
status: secured
threats_open: 0
date: 2026-12-27
---

# Phase 5: Bezpieczeństwo

Ustalenia niezależnego audytu i ich naprawy: `05-REVIEW.md`. Audytor czytał kod i źródło SDK; nie prowadził ataków na działający program.

| ID | Wynik | Dowód |
|---|---|---|
| T-05-01 Dostęp bez uprawnień | zamknięte | `security_requests_without_a_valid_token_*`, `security_foreign_host_and_any_origin_*` |
| T-05-02 Zapis przez MCP | zamknięte | `security_nothing_a_client_sends_changes_the_simulator`, `security_module_uses_no_writer` |
| T-05-03 Odgadywanie tagów | zamknięte | `security_scope_covers_every_tool_and_every_item` |
| T-05-04 Token w logach | zamknięte | `security_log_has_nothing_that_a_client_sent`; 0 trafień tokenu w logu i dzienniku próbnej aplikacji |
| T-05-05 Przeciążenie | zamknięte dla klienta z tokenem; **przyjęte**: lokalny proces bez tokenu może zająć 32 połączenia i odciąć innych klientów | testy `limits_*` |
| T-05-06 Wpływ na skan | zamknięte | `05-BENCHMARK.md`, `limits_parallel_readers_do_not_stop_the_scan` |
| T-05-07 Brak śladu | zamknięte | testy `audit_*`; wpisy z próbnej aplikacji |
| T-05-08 Instrukcje w nazwach tagów | ograniczone: tylko dane, bez ukrytych znaków, ostrzeżenie w `instructions`. Model nadal może dać się zwieść | `contract_text_of_tags_is_only_data` |
| T-05-09 Stara wartość jako bieżąca | zamknięte | testy `data_*` |
| T-05-10 Plik konfiguracji czytany przez proces użytkownika | przyjęte | plik ma tylko skróty |
| T-05-11, T-05-12 Próby | zamknięte | osobny identyfikator i porty; tokeny i dane usunięte |
| T-05-13 Dokumentacja | zamknięte | `docs/INDUSTRIAL_MCP.md` |
| T-05-SC Zależności | zamknięte | `cargo audit --deny warnings` kod 0 bez nowych wyjątków; `rmcp` przypięty |

## Mutacje

Na kopii kodu osłabiono 20 zabezpieczeń po kolei (zakres, ważność, świeżość, FAULT, znak int16, spójność odczytu, czas skanu po STOP, Origin, rola, limit żądań, klucz serii, limit czasu, długość tokenu, filtr logów SDK, bezczynne połączenia, połączenia autora, zamykanie, znacznik w STOP i reset, adres nasłuchu). Testy wykryły wszystkie 20; próba kontrolna bez zmian przeszła. Lista: `05-evidence/mutations.txt`.
