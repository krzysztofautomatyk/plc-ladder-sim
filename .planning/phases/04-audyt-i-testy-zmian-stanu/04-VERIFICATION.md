---
phase: 04-audyt-i-testy-zmian-stanu
verified: 2026-12-25T15:24:19Z
status: human_needed
score: 31/31 must-haves verified
covered_files:
  - ".planning/phases/04-audyt-i-testy-zmian-stanu/04-01-PLAN.md"
  - ".planning/phases/04-audyt-i-testy-zmian-stanu/04-01-SUMMARY.md"
  - ".planning/phases/04-audyt-i-testy-zmian-stanu/04-02-PLAN.md"
  - ".planning/phases/04-audyt-i-testy-zmian-stanu/04-02-SUMMARY.md"
  - ".planning/phases/04-audyt-i-testy-zmian-stanu/04-03-PLAN.md"
  - ".planning/phases/04-audyt-i-testy-zmian-stanu/04-03-SUMMARY.md"
  - ".planning/phases/04-audyt-i-testy-zmian-stanu/04-04-PLAN.md"
  - ".planning/phases/04-audyt-i-testy-zmian-stanu/04-04-SUMMARY.md"
  - ".planning/phases/04-audyt-i-testy-zmian-stanu/04-04-window-trial.jsonl"
  - ".planning/phases/04-audyt-i-testy-zmian-stanu/04-04-window-trial.mjs"
  - "docs/ARCHITECTURE.md"
  - "docs/MODBUS.md"
  - "src-tauri/Cargo.toml"
  - "src-tauri/src/commands.rs"
  - "src-tauri/src/commands/tests.rs"
  - "src-tauri/src/lib.rs"
  - "src-tauri/src/logbuf.rs"
  - "src-tauri/src/plc/mod.rs"
  - "src-tauri/src/plc/modbus.rs"
  - "src-tauri/src/plc/symbols.rs"
  - "src-tauri/src/plc/write_log.rs"
  - "src/features/audit/AuditPanel.svelte"
  - "src/features/audit/AuditPanel.test.ts"
covered_digest: "v4:sha256:b0996849040043ee6600347a1a27735a3ca94d5fd1249680560ce2251c735f21"
behavior_unverified: 0
overrides_applied: 0
human_verification:
  - test: "Przy oknie 1024x700 otwórz Audit trail z wpisami autorów `operator`, `system` i `modbus` (human-check 1 z 04-04). Zdecyduj też o podtytule widoku, który nadal mówi tylko o operatorze i systemie (IN-01)."
    expected: "Od razu widać, kto zrobił każdą zmianę, a kolumna `Actor` nie utrudnia czytania `Action` i `Detail`. Z pomiaru: tabela ma około 1005 px w obszarze 524 px, więc wymaga przewijania w poziomie."
    why_human: "Pomiar szerokości nie mówi, czy tabelę wygodnie się czyta; o podtytule decyduje użytkownik (04-REVIEW-DISPOSITION.md)."
  - test: "Bez zaglądania do dokumentacji przeczytaj w tabeli wiersze `MODBUS_WRITE`, `MODBUS_WRITE_COUNT`, `MODBUS_WRITE_REFUSED` i `SET_SYMBOLS` (human-check 2 z 04-04)."
    expected: "Wiadomo, co klient zapisał, ile razy, dlaczego dostał odmowę i które tagi się zmieniły. `requests=N` nie obejmuje pierwszego zapisu, który ma własny wiersz."
    why_human: "Testy i skrypt porównują teksty z oczekiwanymi, ale nie oceniają, czy są zrozumiałe."
  - test: "unverified-prohibition: testy i próba w oknie nie dotknęły prawdziwego dziennika ani portu użytkownika (04-01 zakaz 1, 04-03 zakaz 2, 04-04 zakaz 1)."
    expected: "Akceptujesz ocenę (niewiążącą): zakazy nie są naruszone. Uwzględnij, że przed pierwszą próbą prawdziwy dziennik raz odczytano, żeby policzyć SHA-256 (04-04-SUMMARY, odstępstwo 2)."
    why_human: "Zakazy poziomu judgment. Prawdziwego dziennika weryfikator nie otwierał."
  - test: "unverified-prohibition: wpis nie powstaje dla operacji z okna, która się nie udała, poza akcjami `_FAILED` (04-01 zakaz 2); skan nie czeka na dziennik ani na blokadę licznika (04-02 zakaz 3)."
    expected: "Akceptujesz ocenę (niewiążącą): oba zachowane. Wszystkie `record` w commands.rs stoją w gałęzi powodzenia albo mają `_FAILED`; engine.rs i memory.rs są bez zmian i nie znają dziennika ani licznika."
    why_human: "Zakazy poziomu judgment; drugiego nie pilnuje żaden test."
  - test: "unverified-prohibition: dokumentacja i raporty nie obiecują za dużo (04-04 zakazy 2 i 3). Sprawdź zdanie o T-04-13 w 04-SECURITY.md."
    expected: "Ocena (niewiążąca): dokumentacja i SUMMARY zakazów nie naruszają. 04-SECURITY.md mówi, że suma SHA-256 dziennika użytkownika była taka sama przed i po, a 04-04-SUMMARY, że po próbie sprawdzono tylko rozmiar i czas modyfikacji. Potwierdź, że sumę policzono także po próbie, albo popraw to zdanie."
    why_human: "Zakazy poziomu judgment; rozstrzygnięcie rozbieżności wymagałoby otwarcia prawdziwego dziennika."
---

# Faza 4: Audyt i testy zmian stanu — raport weryfikacji

**Cel fazy:** Każda zmiana stanu zostawia ślad w audycie, niezależnie od tego, czy pochodzi z aplikacji, czy z klienta Modbus, a komendy zmieniające stan są chronione testami.
**Zweryfikowano:** 2026-12-25T15:24:19Z (HEAD `4dc8e17`, baza `21b7fb7`)
**Status:** human_needed
**Weryfikacja ponowna:** nie, pierwsza.

Luk nie znaleziono. Cztery kryteria sukcesu i 27 prawd z planów są potwierdzone kodem i testami uruchomionymi w tym przebiegu na macOS. Zostaje pięć pozycji do oceny przez użytkownika. Windows, Linux i CI nie były sprawdzane.

## Goal Achievement

### Observable Truths

Pozycje 1-4 to kryteria sukcesu z ROADMAP, 5-11 prawdy planu 04-01, 12-18 planu 04-02, 19-24 planu 04-03, 25-31 planu 04-04. "Próba n" to krok n z drugiej dziesiątki linii `04-04-window-trial.jsonl` (po `7f938b2`); aplikacji nie uruchamiano ponownie, przeczytano wyniki i dziennik kopii.

| # | Prawda | Status | Dowód |
|---|--------|--------|-------|
| 1 | SC1: wymuszenie Q, M, R, MR, zmiana tagów i czyszczenie logów dają w Audit trail wpis z autorem, adresem lub nazwą i wartością | VERIFIED | `commands.rs`, `symbols.rs`, `AuditPanel.svelte` (`<td>{e.actor}</td>`); testy `*_is_recorded`; próba 1-3; dziennik kopii ma `Q5=true`, `M5=true`, `R60=888`, `MR5=12`, `Trial_Tag I0 -> Trial_Tg2 I0`, `CLEAR_LOGS removed=38` |
| 2 | SC2: pierwszy zapis i odmowa z Modbus mają wpisy `modbus`, kolejne są liczbą, szybki klient nie dodaje wpisu na zapis | VERIFIED | `write_log.rs`, `modbus.rs`; testy z gniazdem; próba 4-6: 1300 zapisów dało `MODBUS_WRITE` i `MODBUS_WRITE_COUNT requests=1199` |
| 3 | SC3: każda z 23 komend ma test udanego wywołania ze zmianą stanu i wpisem | VERIFIED | 23 testy `*_is_recorded` przechodzą; usunięcie wpisu z każdej komendy po kolei psuje test (patrz Spot-Checks) |
| 4 | SC4: każda komenda, która może odmówić, ma test błędu i niezmienionego stanu | VERIFIED | 14 testów `*_refusal_changes_nothing` i `start_modbus_on_a_busy_port_only_reports_the_error`; 8 pozostałych komend wypisanych z powodem |
| 5 | D-01: każde udane wymuszenie Q, R, M, MR zostawia jeden wpis `operator`, także przy tej samej wartości | VERIFIED | cztery testy wołają komendę dwa razy i porównują całą listę wpisów |
| 6 | D-02, D-03: dodanie, zmiana, usunięcie tagu zostawiają wpis; nieznane `id` daje błąd bez wpisu | VERIFIED | `upsert_symbol_is_recorded`, `remove_symbol_is_recorded`, `remove_symbol_refusal_changes_nothing` |
| 7 | D-04: `SET_SYMBOLS` wymienia dodane, usunięte, zmienione, z granicą i `no changes` | VERIFIED | `describe_changes`; pięć testów w `symbols.rs`; próba 2 |
| 8 | D-05: `CLEAR_LOGS` z liczbą linii, dodany po czyszczeniu | VERIFIED | `clear_logs_is_recorded`; kolejność sprawdzona tymczasowym testem z subskrybentem (po `clear_logs` w buforze jest jedna linia, `action=CLEAR_LOGS`) i próbą 3 |
| 9 | D-06, D-07: dotychczasowe wpisy i hash bez zmian, odmowy bez nowych wpisów, awaria pliku nie zmienia odpowiedzi | VERIFIED | `audit.rs` bez zmian; `failed_audit_write_does_not_change_the_answer`; `assert_refused` porównuje listę wpisów z pustą |
| 10 | D-08: kolumna `Actor` między `Time` a `Action`, bez tłumaczenia | VERIFIED | `AuditPanel.svelte`; test nagłówków; próba 10 (autorzy `modbus`, `operator`, `system`). Komórki nie pilnuje test (IN-02) |
| 11 | D-17, D-20: prawdziwe funkcje i `AppState`, bez pliku dziennika; cecha `test` poza zwykłym buildem | VERIFIED | `app()` w `commands/tests.rs`; `CECHA-OK` |
| 12 | D-09, D-10: pierwszy przyjęty zapis od razu z funkcją, adresami i wartością; odczyty bez wpisów | VERIFIED | `first_write_is_recorded_with_its_target`, `reads_leave_no_entry`, `written_values_are_listed_with_plc_addresses` |
| 13 | D-11: licznik wspólny dla serwera, także przy nowych połączeniach | VERIFIED | `writes_over_new_connections_share_one_series` |
| 14 | D-12: liczba co 60 s, przy zatrzymaniu, zmianie portu, przełączeniu zgody i zamknięciu; cicha minuta kończy serię | VERIFIED | `count_is_recorded_while_the_server_runs`, `a_quiet_minute_ends_the_series`, testy `*_records_the_count*`; w dzienniku kopii liczba dokładnie 60,0 s po pierwszym zapisie, a przy Quit ostatnia linia przed restartem to `requests=2` |
| 15 | D-13: osobna seria dla każdego powodu odmowy | VERIFIED | `each_refusal_reason_has_its_own_series`, `each_refusal_is_recorded_once_over_new_connections`; próba 6 |
| 16 | D-14: `silent_drop` liczy wartości; żądanie przyjęte w części ma ślad w obu licznikach | VERIFIED | `silent_drop_counts_dropped_values`, `partly_dropped_write_leaves_a_trace_in_both_counts` |
| 17 | D-15: liczba stoi przed wpisem o zdarzeniu kończącym serię, także przy równoległym kliencie | VERIFIED | `gate_change_and_writes_keep_their_order`, `gate_command_and_writes_keep_their_order`; mutacje "brak flush" i "wpis poza blokadą" wykryte |
| 18 | D-16: odpowiedzi, kody, kolejność sprawdzeń i ustawienia domyślne jak przed; skan nie dotyka dziennika ani licznika | VERIFIED | diff `modbus.rs` przeczytany; żadna asercja nie usunięta; `engine.rs`, `memory.rs` bez zmian |
| 19 | D-18, TEST-01/03: każda z 23 komend ma test ze zmianą i dokładnym wpisem | VERIFIED | jak w 3 |
| 20 | D-18, TEST-02: 15 komend, które mogą odmówić, ma test; 8 wypisanych z powodem | VERIFIED | jak w 4; komentarz w `commands/tests.rs` |
| 21 | D-19: nieprzypisana komenda z `lib.rs` psuje test | VERIFIED | `every_registered_command_is_sorted`; mutacja list wykryta |
| 22 | D-17, D-20: bez dziennika i portu 5020, w każdej kolejności | VERIFIED | `open` tylko z katalogiem tymczasowym, porty z `free_port` lub `:0`; 20 powtórzeń bez porażki |
| 23 | D-21: raport z eksportu ma wpis o tym eksporcie jako ostatni | VERIFIED | `export_audit_report_answers_with_its_own_entry` |
| 24 | D-06: testy opisują dotychczasowe wpisy dosłownie | VERIFIED | dla 23 komend. Poza tym zakresem `EXPORT_JSON`, `EXPORT_BYTECODE` i `START_SIMULATION_FAILED` nie mają testu (patrz Anti-Patterns) |
| 25 | D-22: ARCHITECTURE mówi, co zostawia wpis, a co nie | VERIFIED | `## Audit log` porównany z `commands.rs`; `DOCS-OK` |
| 26 | D-22: MODBUS opisuje cztery akcje, pięć powodów i liczenie pominiętych | VERIFIED | `## Writes in the audit log` porównana z `write_log.rs` i `modbus.rs` |
| 27 | D-22: licznik wspólny, kiedy liczba trafia do dziennika, co ginie przy zabiciu procesu | VERIFIED | tamże |
| 28 | D-22, D-19: liczba komend w ROADMAP zgadza się z `lib.rs` | VERIFIED | 41 = 23 + 18 |
| 29 | D-23, AUDIT-04: w prawdziwym oknie wymuszenia, tagi i czyszczenie logów dają wiersz | VERIFIED | próba 1-3 i dziennik kopii (80 wpisów, `SMOKE-LOG-OK`) |
| 30 | D-23, AUDIT-05: w prawdziwej aplikacji 20 zapisów/s przez 65 s daje dwa wpisy, skan działa, żaden zapis nie ginie z rachunku | VERIFIED | próba 5-9; rachunek przeliczony z dziennika: 1308 potwierdzonych, odmowy 5/3/3/3 |
| 31 | Komplet kontroli na jednym commicie; zależności, uprawnienia, CSP, silnik i obraz procesu bez zmian | VERIFIED | uruchomione na `4dc8e17` (Spot-Checks); `GRANICE-OK` |

**Score:** 31/31 (0 behavior-unverified)

### Deferred Items

Brak. Faza 4 jest ostatnia w kamieniu milowym.

### Required Artifacts

`verify.artifacts`: 04-01 4/4, 04-02 3/3, 04-03 2/2, 04-04 4/4. Wszystkie mają treść i są podłączone: `write_log.rs` przez `modbus.rs`, `address_text` przez `commands.rs` i `write_log.rs`, `on_exit` przez `run` w `lib.rs`, `commands/tests.rs` przez `mod tests;`.

### Key Link Verification

`verify.key-links`: 3/3, 5/5, 2/2, 2/2. Wszystkie WIRED.

### Data-Flow Trace (Level 4)

| Artifact | Dane | Źródło | Status |
|----------|------|--------|--------|
| Tabela w `AuditPanel.svelte` | `entries`, `e.actor` | `get_audit_entries` → `AuditTrail::entries()` → `record` z `commands.rs` i `write_log.rs` | FLOWING |

### Behavioral Spot-Checks

Testy i mutacje uruchomione na kopii `git archive HEAD` w scratchpadzie z osobnym `CARGO_TARGET_DIR`; worktree nie był zmieniany.

| Zachowanie | Polecenie | Wynik | Status |
|------------|-----------|-------|--------|
| Testy Rust | `cargo test --offline --locked --all-features` | 284 passed, 0 failed | PASS |
| Powtórzenia | to samo z `--lib`, 20 razy (load 16-40) | 20/20 | PASS |
| Format i lint | `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings` | kod 0 | PASS |
| Build, testy, typy | `npm run build`, `npm run test`, `npm run check -- --fail-on-warnings` | 466 testów w 31 plikach; 437 plików, 0/0 | PASS |
| Kontrole z planów | `DOCS-OK`, `GRANICE-OK`, `CECHA-OK`, `ASERCJE-OK`, `WYJSCIE-OK`, `SMOKE-LOG-OK`, `SMOKE-PASS`, lista nazw z `KOMENDY-TESTY-OK` | zaliczone | PASS |

Mutacje (każda cofnięta, pliki porównane z oryginałem):

| Mutacja | Wynik |
|---------|-------|
| po kolei każdy z 28 `record` w `commands.rs` kierowany do wyrzucanego dziennika | 25 wykrytych, w tym wszystkie wpisy powodzenia 23 komend; niewykryte `START_SIMULATION_FAILED`, `EXPORT_JSON`, `EXPORT_BYTECODE` |
| serwer obsługuje klientów bez czekania na wpis | wykryta |
| brak `flush` na końcu wątku serwera | wykryta (9 testów) |
| brak odliczania w pętli serwera | wykryta |
| wpis o przełączeniu zgody poza blokadą | wykryta |
| brak wpisów `modbus` | wykryta (19 testów) |
| reset przed sprawdzeniem RUN; nieznane `id` odpowiada `ok`; wpis przy odmowie `set_coil`; komenda poza obiema listami | wszystkie wykryte |
| komenda `start_modbus` zapisuje wpis po powrocie, nie w domknięciu | niewykryta (potwierdza IN-03) |

### Probe Execution

Brak skryptów `probe-*.sh` i deklaracji w planach.

### Ocena próby w oknie

Druga seria (15:11-15:13 UTC) jest późniejsza niż `7f938b2` (15:10:50 UTC), a binarium kopii ma czas 16:11 lokalnie. Dziennik kopii zgadza się z wynikami: ta sama liczba zapisów i odmów, `MODBUS_START` przed pierwszym zapisem, liczby przed `MODBUS_SET_PORT` i `MODBUS_STOP`, po Quit liczba jako ostatnia linia i `restored=56, log=ok` po restarcie. W katalogu próby nie ma identyfikatora produkcyjnego. Ograniczenia: wyniki nie zapisują hasha commita, build był debug na macOS, zamknięcie sprawdzono tylko przez Quit z menu (nie przyciskiem okna ani z Docka).

### Requirements Coverage

Identyfikatory z frontmatter czterech planów to dokładnie AUDIT-04, AUDIT-05, TEST-01, TEST-02, TEST-03, czyli zestaw przypisany fazie 4 w `REQUIREMENTS.md`. Osieroconych brak.

| Wymaganie | Plany | Status | Pozycje |
|-----------|-------|--------|---------|
| AUDIT-04 | 01, 04 | SATISFIED | 1, 5-10, 25, 29 |
| AUDIT-05 | 02, 04 | SATISFIED | 2, 12-18, 26, 27, 30 |
| TEST-01 | 01, 02, 03, 04 | SATISFIED | 3, 11, 19, 21, 22 |
| TEST-02 | 01, 03, 04 | SATISFIED | 4, 20 |
| TEST-03 | 01, 02, 03, 04 | SATISFIED | 3, 19, 23, 24 |

### Prohibitions

| Plan | Zakaz (skrót) | Poziom | Ocena |
|------|---------------|--------|-------|
| 04-01 | Test nie dotyka prawdziwego dziennika | judgment | niewiążąco: nie naruszony; do człowieka |
| 04-01 | Brak wpisu dla nieudanej operacji poza `_FAILED` | judgment | niewiążąco: nie naruszony; do człowieka |
| 04-02 | Klient nie powiększa dziennika szybciej niż jeden wpis z liczbą na minutę dla rodzaju | test | VERIFIED: `continuous_writer_gets_at_most_one_entry_per_minute`, `each_refusal_reason_has_its_own_series`, `writes_over_new_connections_share_one_series` |
| 04-02 | Żaden odrzucany zapis nie przechodzi; kody i ustawienia domyślne bez zmian | test | VERIFIED: asercje istniejących testów nietknięte, nowe testy sprawdzają powód z kodem |
| 04-02 | Skan nie czeka na dziennik ani licznik | judgment | niewiążąco: nie naruszony; do człowieka |
| 04-03 | Komenda nie zostaje poza podziałem | test | VERIFIED: strażnik i mutacja |
| 04-03 | Test nie otwiera stałego portu | judgment | niewiążąco: nie naruszony; do człowieka |
| 04-04 | Próba nie zapisuje, nie przenosi i nie kopiuje prawdziwego dziennika | judgment | niewiążąco: nie naruszony (jeden odczyt do sumy kontrolnej); do człowieka |
| 04-04 | Dokumentacja nie twierdzi, że widzi każdą próbę ani że serwer przetrwa każdą ramkę | judgment | niewiążąco: nie naruszony; do człowieka |
| 04-04 | Nieuruchomione nie jest opisane jako zielone | judgment | niewiążąco: SUMMARY nie narusza; rozbieżność w 04-SECURITY.md; do człowieka |

### Test Quality Audit

| Pliki testów | Wymagania | Pominięte | Cykliczne | Poziom asercji | Werdykt |
|--------------|-----------|-----------|-----------|----------------|---------|
| `commands/tests.rs` | TEST-01/02/03, AUDIT-04/05 | 0 | nie (teksty dosłowne) | cała lista wpisów i cały stan | dobre |
| `modbus.rs`, `write_log.rs` | AUDIT-05 | 0 | nie | prawdziwe gniazdo, pamięć, kody | dobre |
| `symbols.rs` | AUDIT-04 | 0 | nie | pełne teksty | dobre |
| `AuditPanel.test.ts` | AUDIT-04 | 0 | nie | tylko nagłówki | słabe dla komórek (IN-02) |

### Regresja fazy 2 i 3

`audit.rs`, `engine.rs` i `memory.rs` są bez zmian. Testy faz 2 i 3 przechodzą w ramach pełnego zestawu. IN-08 fazy 3 (świeżość eksportu) ma teraz test.

### Anti-Patterns Found

W dodanych liniach brak znaczników TBD, FIXME, XXX, TODO, HACK i PLACEHOLDER, brak stubów i pominiętych testów. Nic nie blokuje fazy.

| Miejsce | Uwaga | Severity |
|---------|-------|----------|
| `commands.rs`, `start_modbus` i `set_modbus_port` (IN-03) | Żaden test nie pilnuje, że wpis jest w domknięciu; powrót błędu WR-01 przeszedłby testy. Kod jest poprawny i opisany komentarzem | Warning |
| `AuditPanel.test.ts` (IN-02) | Usunięcie komórki z autorem nie psuje testu | Warning |
| `04-SECURITY.md`, T-04-13 | Twierdzenie o sumie SHA-256 po próbie nie ma pokrycia w 04-04-SUMMARY | Warning |
| `AuditPanel.svelte`, `audit.rs` (IN-01) | Opisy mówią tylko o operatorze i systemie | Info |
| `commands.rs` | `EXPORT_JSON`, `EXPORT_BYTECODE`, `START_SIMULATION_FAILED` bez testu treści (poza 23 komendami albo nie do wymuszenia) | Info |
| `lib.rs`, `.run(...)` | Wywołanie `on_exit` przy `RunEvent::Exit` pilnuje tylko kontrola tekstu i próba w oknie | Info |
| Dziennik przy starcie | Wczytanie Water Tank przez okno daje po każdym starcie 24 wiersze, w tym 19 `SET_HOLDING` autora `operator`, choć użytkownik nic nie kliknął (zamierzone w CONTEXT) | Info |
| `set_modbus_write_enabled` | Komenda synchroniczna może chwilę czekać na blokadę licznika podczas zapisu wpisu na dysk | Info |

### Pozostałe ryzyka (poza zakresem, nie są lukami fazy)

- Wadliwa ramka FC15 może zamknąć aplikację (release ma `panic = "abort"`). Poprawka jest na `fix/modbus-fc15-panic` (`09f9750`), celowo nie scalona; ta gałąź nadal ma błąd.
- 04-02-SUMMARY zgłasza z samej lektury podobne liczenie `quantity * 2` w dekoderze FC16 i FC23 w tokio-modbus. Nie sprawdzano.
- Przyjęte ryzyka R-01 (zabicie procesu gubi ostatnią minutę liczb) i R-02 (odmowy zapełniają widok Logs) z 04-SECURITY.md nie były potwierdzane przez użytkownika.

### Human Verification Required

1. **Czytelność tabeli przy 1024x700.** Czy widać, kto zrobił zmianę, i czy kolumna `Actor` nie przeszkadza; co z podtytułem widoku.
2. **Zrozumiałość wpisów.** Czy z wierszy `MODBUS_*` i `SET_SYMBOLS` wiadomo, co się stało, bez dokumentacji.
3. **Dane użytkownika.** Zakazy dotknięcia prawdziwego dziennika i portu (z jednym odczytem do sumy kontrolnej).
4. **Zachowanie.** Brak wpisu dla nieudanej operacji; skan nie czeka na dziennik.
5. **Rzetelność opisów.** Dokumentacja i raporty; do rozstrzygnięcia zdanie o SHA-256 w 04-SECURITY.md.

Szczegóły (co zrobić, czego oczekiwać) są w `human_verification` we frontmatter. Pozycje 3-5 to zakazy poziomu judgment (`unverified-prohibition — human review recommended`).

### Nie sprawdzono

- Windows, Linux, CI, build release, `cargo llvm-cov`.
- `cargo audit` i `npm audit` (pliki lock bez zmian).
- Aplikacji desktopowej w tym przebiegu; pozycje "Próba n" opierają się na zapisanych wynikach i dzienniku kopii.
- Zamknięcia przyciskiem okna, z Docka, przy wylogowaniu i przez zabicie procesu.

### Gaps Summary

Brak luk.

---

_Zweryfikowano: 2026-12-25T15:24:19Z_
_Weryfikator: Claude (gsd-verifier)_
