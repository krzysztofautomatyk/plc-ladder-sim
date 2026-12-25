---
phase: "4"
slug: "audyt-i-testy-zmian-stanu"
status: verified
# threats_open = count of OPEN threats at or above workflow.security_block_on severity (the blocking gate)
threats_open: 0
asvs_level: 1
created: "2026-12-25"
---

# Faza 4: bezpieczeństwo

Rejestr pochodzi z bloków `<threat_model>` w czterech planach fazy. Sprawdzenie ma poziom ASVS 1: obecność każdej mitygacji w kodzie na `67cee5b` i przebieg wskazanych testów (284 testy Rust, 466 Vitest). Żadne podsumowanie planu nie zgłosiło nowego zagrożenia.

---

## Trust Boundaries

| Boundary | Description | Data Crossing |
|----------|-------------|---------------|
| klient Modbus TCP → serwer (tylko `127.0.0.1`) | klient może wysyłać dowolne żądania, bardzo często i na wielu połączeniach | adresy i wartości rejestrów, treść niezaufana |
| serwer Modbus → dziennik audytu | do wpisu trafiają tylko liczby z żądania i stałe teksty | wpisy autora `modbus` |
| okno → komendy Tauri | wymuszenia, tagi, program, ustawienia | argumenty komend, nazwy tagów |
| testy → system | testy nie mogą dotknąć dziennika ani portów użytkownika | pliki w katalogach tymczasowych, wolne porty |
| agent → okno testowej kopii przez serwer MCP | tylko w buildzie z cechą `dev-mcp` | polecenia, token |

---

## Threat Register

| Threat ID | Category | Component | Severity | Disposition | Mitigation (dowód) | Status |
|-----------|----------|-----------|----------|-------------|--------------------|--------|
| T-04-01 | Repudiation | wymuszenie Q, R, M, MR i zmiana tagów bez śladu | high | mitigate | wpis w gałęzi powodzenia; testy `*_is_recorded` porównują całą listę wpisów; w oknie kroki 1 i 2 | closed |
| T-04-02 | Denial of Service | ogromna tabela tagów lub bardzo długa nazwa w szczegółach wpisu | medium | mitigate | 10 pozycji na listę, 40 znaków nazwy; testy `long_lists_are_cut_with_the_number_left_out`, `long_names_are_cut_by_characters` | closed |
| T-04-03 | Repudiation | wyczyszczenie logów zaciera ślady | medium | mitigate | wpis `CLEAR_LOGS`; test `clear_logs_is_recorded`, w oknie krok 3 | closed |
| T-04-04 | Elevation of Privilege | cecha `test` pakietu `tauri` w wydaniu | medium | mitigate | tylko `[dev-dependencies]`; `CECHA-OK` | closed |
| T-04-05 | Denial of Service | klient zalewa dziennik zapisami, odmowami lub połączeniami | high | mitigate | wspólny licznik, sześć stałych rodzajów, listy do 8 pozycji; testy `continuous_writer_gets_at_most_one_entry_per_minute`, `each_refusal_reason_has_its_own_series`, `writes_over_new_connections_share_one_series`; w oknie krok 5: 1300 zapisów, dwa wpisy | closed |
| T-04-06 | Repudiation | zmiana lub próba zmiany z sieci bez śladu | high | mitigate | testy `first_write_is_recorded_with_its_target`, `each_refusal_is_recorded_once_over_new_connections`; po przeglądzie także kolejność przy uruchomieniu serwera (WR-01) | closed |
| T-04-07 | Denial of Service | zakleszczenie albo aplikacja, która nie daje się zamknąć | high | mitigate | jedna kolejność blokad, `try_lock_for` 500 ms; testy `gate_change_and_writes_keep_their_order`, `shut_down_does_not_wait_for_a_port_change`; przegląd nie znalazł odwrotnej ścieżki; w oknie krok 9 | closed |
| T-04-08 | Elevation of Privilege | przebudowa zapisu osłabia zgodę na zapis lub ochronę adresów | high | mitigate | `ASERCJE-OK`: asercje istniejących testów bez zmian; przegląd porównał odpowiedzi z `21b7fb7` | closed |
| T-04-09 | Repudiation | liczba zapisów ginie przy zatrzymaniu, zmianie portu, przełączeniu zgody lub zamknięciu | medium | mitigate | testy `stop_records_the_count_before_itself`, `port_change_records_the_count_before_itself`, `gate_change_records_the_count_before_itself`, `exit_records_the_count`; reszta w R-01 | closed |
| T-04-10 | Denial of Service | wadliwa ramka powoduje panikę w dekoderze tokio-modbus | medium | transfer | osobne zadanie zlecone przez użytkownika; poprawka czeka na gałęzi `fix/modbus-fc15-panic` (`09f9750`). **Do czasu scalenia ta gałąź nadal ma ten błąd** | closed (transfer) |
| T-04-11 | Repudiation | nowa komenda zmienia stan bez śladu | medium | mitigate | strażnik `every_registered_command_is_sorted`; próby kontrolne w 04-03-SUMMARY | closed |
| T-04-12 | Tampering | testy dopisują do dziennika albo zajmują port użytkownika | high | mitigate | `AuditTrail::new()` bez `open` lub z katalogiem tymczasowym, porty z `free_port` | closed |
| T-04-13 | Tampering | próba w oknie dopisuje do dziennika użytkownika | high | mitigate | inny identyfikator i `HOME`, `SMOKE-LOG-OK`; suma SHA-256 dziennika użytkownika taka sama przed i po | closed |
| T-04-14 | Information Disclosure | token serwera MCP w skrypcie lub wynikach | medium | mitigate | świeży token w pliku 0600 poza repozytorium, usunięty; w śledzonych plikach go nie ma | closed |
| T-04-15 | Repudiation | dokumentacja obiecuje więcej, niż dziennik widzi | medium | mitigate | `What leaves no entry`, `What is not recorded`; `DOCS-OK` i przegląd zdań względem kodu | closed |
| T-04-16 | Elevation of Privilege | poszerzone uprawnienia Tauri, CSP lub nowe zależności | high | mitigate | `GRANICE-OK` względem `21b7fb7` | closed |
| T-04-17 | Denial of Service | próba zajmuje port lub zatrzymuje proces użytkownika | medium | mitigate | porty 5031-5033 sprawdzone przed startem, zatrzymywany tylko własny PID | closed |
| T-04-SC | Tampering | instalacje npm i cargo | high | mitigate | pliki lock bez zmian; `CECHA-OK` z `--locked` | closed |

*Severity: critical > high > medium > low. Do `threats_open` liczą się tylko otwarte zagrożenia od poziomu `high`.*

---

## Accepted Risks Log

| Risk ID | Threat Ref | Rationale | Accepted By | Date |
|---------|------------|-----------|-------------|------|
| R-01 | T-04-09 | zabicie procesu, awaria lub brak prądu gubi liczby od ostatniego wpisu, najwyżej z około minuty; zapis na dysk przy każdym żądaniu dawałby wpis na żądanie. Opisane w `docs/MODBUS.md` | plan 04-02 (D-12) | 2026-12-25 |
| R-02 | T-04-05 | odmowy nadal dają linię w widoku Logs, więc klient może wypełnić ten bufor; dziennika audytu to nie dotyczy, tak było przed fazą | plan 04-02 | 2026-12-25 |

Użytkownik nie potwierdzał tych ryzyk osobno.

---

## Security Audit Trail

| Audit Date | Threats Total | Closed | Open | Run By |
|------------|---------------|--------|------|--------|
| 2026-12-25 | 18 | 18 | 0 | Claude (orkiestrator, sprawdzenie L1) |

---

## Sign-Off

- [x] All threats have a disposition (mitigate / accept / transfer)
- [x] Accepted risks documented in Accepted Risks Log
- [x] `threats_open: 0` confirmed
- [x] `status: verified` set in frontmatter

**Approval:** mitygacje sprawdził agent 2026-12-25; przyjęte ryzyka pochodzą z planów i czekają na uwagi użytkownika, jeśli jakieś ma
