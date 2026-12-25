---
phase: "3"
slug: "widoczne-awarie-dziennika-audytu"
status: verified
# threats_open = count of OPEN threats at or above workflow.security_block_on severity (the blocking gate)
threats_open: 0
asvs_level: 1
created: "2026-12-25"
---

# Faza 3: bezpieczeństwo

Rejestr pochodzi z bloków `<threat_model>` w czterech planach fazy. Sprawdzenie ma poziom ASVS 1: obecność każdej mitygacji w kodzie na `a9b50bd` i przebieg wskazanych testów. Żadne podsumowanie planu nie zgłosiło nowego zagrożenia.

---

## Trust Boundaries

| Boundary | Description | Data Crossing |
|----------|-------------|---------------|
| plik dziennika na dysku → aplikacja | plik może być uszkodzony, podmieniony, dopisywany przez inny program lub drugą kopię aplikacji | wpisy JSON Lines, treść niezaufana |
| aplikacja → plik dziennika | dopisywanie i sprzątanie po nieudanym zapisie | wpisy audytu |
| backend → okno (webview) | stan dziennika: ścieżka, treść błędu, szczegóły wpisów | odpowiedź `get_audit_status` |
| okno → komendy Tauri | odczyt stanu, wpisów i raportu; żadna z nich nie zmienia pliku | argumenty komend |
| agent → okno testowej kopii przez serwer MCP | tylko w buildzie z cechą `dev-mcp` | polecenia, token |

---

## Threat Register

| Threat ID | Category | Component | Severity | Disposition | Mitigation (dowód) | Status |
|-----------|----------|-----------|----------|-------------|--------------------|--------|
| T-03-01 | Repudiation | wpisy tracone po cichu przy nieudanym zapisie | high | mitigate | stan `not_saving`, pasek i log; testy `failed_write_keeps_the_entry_and_is_reported`, `waiting_entries_are_written_in_order_after_recovery`; w oknie kroki 2, 3, 4 | closed |
| T-03-02 | Tampering | aplikacja niszczy lub rozwidla cudzy albo podmieniony plik | high | mitigate | dopisywanie tylko za własnym końcem, `create_new`, sprawdzenie bajtów przed przycięciem; testy `foreign_line_between_check_and_failed_write_survives`, `changed_file_is_left_alone`, `second_copy_does_not_fork_the_chain`, `unreadable_file_is_never_written`; przegląd kodu nie znalazł ścieżki, która gubi cudze bajty | closed |
| T-03-03 | Denial of Service | panika na treści pliku zamyka aplikację | high | mitigate | `#![deny(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]` w `audit.rs`, clippy czysty; w oknie krok 7 | closed |
| T-03-04 | Denial of Service | zalanie bufora logów powtarzaną awarią | medium | mitigate | test `each_new_failure_is_reported_once`; w oknie krok 5, 30 s ciszy | closed |
| T-03-05 | Denial of Service | wiszący dysk trzyma blokadę dziennika i główny wątek okna | medium | accept | R-01 | closed |
| T-03-06 | Denial of Service | ogromny plik lub FIFO pod ścieżką dziennika | low | accept | R-02 | closed |
| T-03-07 | Information Disclosure | ścieżka z nazwą konta w odpowiedzi komendy i w logach | low | accept | R-03 | closed |
| T-03-08 | Repudiation | uszkodzony lub nieczytelny dziennik uznany za poprawny | high | mitigate | test `check_and_report_fail_for_a_broken_or_unreadable_file`; po przeglądzie także `only_a_file_read_at_startup_counts_as_checked` (D-26) | closed |
| T-03-09 | Tampering | zmiana lub usunięcie wpisu w środku pliku | medium | mitigate | testy `break_is_the_first_line_that_does_not_fit`, `file_without_a_readable_line_warns_on_every_start`; w oknie krok 5 | closed |
| T-03-10 | Tampering | przepisanie pliku z przeliczeniem hashy, ucięcie końca, pola poza hashem | medium | accept | R-04 | closed |
| T-03-11 | Tampering | zmiana formatu hasha unieważnia istniejące dzienniki | high | mitigate | `compute_hash` identyczne jak na `14ab77e` (`GRANICE-OK`) i test na wpisach wzorcowych | closed |
| T-03-12 | Denial of Service | brak katalogu danych zatrzymuje start aplikacji | medium | mitigate | stany `no_folder` i `folder` z testami; w oknie krok 9 (stan `no_folder` tylko w testach jednostkowych) | closed |
| T-03-13 | Repudiation | zielony wynik mimo przerwanego, nieczytelnego lub niesprawdzonego pliku | high | mitigate | badge i tekst ze stanu dziennika; testy stanów w `auditText.test.ts` i `AuditPanel.test.ts`; `NEW LOG` zamiast `CHECK PASSED`, gdy pliku nie było | closed |
| T-03-14 | Elevation of Privilege | wstrzyknięcie HTML ze ścieżki, błędu lub szczegółu wpisu | high | mitigate | w `src/` nie ma `{@html}`; test ze znacznikiem w ścieżce w `AuditBanner.test.ts`; CSP bez zmian | closed |
| T-03-15 | Denial of Service | nakładające się zapytania przy wolnym backendzie | low | mitigate | testy "keeps one request in flight" i "keeps one request at a time for two callers" | closed |
| T-03-16 | Repudiation | ukryty pasek zasłania nową awarię | medium | mitigate | testy ukrycia w `plc.audit.test.ts`; w oknie krok 6 | closed |
| T-03-17 | Tampering | test psuje prawdziwy dziennik użytkownika | high | mitigate | identyfikator `com.plc-ladder-sim.verify` i osobny `HOME`; w `smoke-home-03` nie ma katalogu z identyfikatorem produkcyjnym (`SMOKE-LOG-OK`) | closed |
| T-03-18 | Information Disclosure | token serwera MCP | medium | mitigate | świeży token w pliku 0600 poza repozytorium, usunięty po próbach; w śledzonych plikach nie ma tokenu | closed |
| T-03-19 | Repudiation | dokumentacja obiecuje więcej, niż łańcuch wykrywa | medium | mitigate | `DOCS-OK`, `OBIETNICE-OK`, test `chain_does_not_notice_what_the_docs_exclude` | closed |
| T-03-20 | Elevation of Privilege | poszerzone uprawnienia Tauri, CSP lub nowe zależności | high | mitigate | `GRANICE-OK`; uprawnienia, `tauri.conf.json`, silnik i Modbus bez zmian od `14ab77e` | closed |
| T-03-SC | Tampering | instalacje npm i cargo | high | mitigate | manifesty i pliki lock bez zmian od `14ab77e` | closed |

*Severity: critical > high > medium > low. Do `threats_open` liczą się tylko otwarte zagrożenia od poziomu `high`.*

---

## Accepted Risks Log

| Risk ID | Threat Ref | Rationale | Accepted By | Date |
|---------|------------|-----------|-------------|------|
| R-01 | T-03-05 | tak było przed fazą; wątek skanu nie ma dostępu do dziennika, więc symulacja działa dalej | plan 03-01 | 2026-12-25 |
| R-02 | T-03-06 | wymaga prawa zapisu w katalogu danych użytkownika | plan 03-01 | 2026-12-25 |
| R-03 | T-03-07 | ścieżka trafia tylko do własnego okna i lokalnych logów; bez niej użytkownik nie znajdzie pliku | plan 03-01 | 2026-12-25 |
| R-04 | T-03-10 | bez klucza nie da się tego wykryć; HMAC to SEC-01 poza etapem; granice opisuje `docs/ARCHITECTURE.md` | plan 03-02 | 2026-12-25 |

Użytkownik nie potwierdzał tych czterech ryzyk osobno.

---

## Security Audit Trail

| Audit Date | Threats Total | Closed | Open | Run By |
|------------|---------------|--------|------|--------|
| 2026-12-25 | 21 | 21 | 0 | Claude (orkiestrator, sprawdzenie L1) |

---

## Sign-Off

- [x] All threats have a disposition (mitigate / accept / transfer)
- [x] Accepted risks documented in Accepted Risks Log
- [x] `threats_open: 0` confirmed
- [x] `status: verified` set in frontmatter

**Approval:** mitygacje sprawdził agent 2026-12-25; przyjęte ryzyka pochodzą z planów i czekają na uwagi użytkownika, jeśli jakieś ma
