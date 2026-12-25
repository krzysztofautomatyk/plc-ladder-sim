---
phase: 03-widoczne-awarie-dziennika-audytu
verified: 2026-12-25T09:23:00Z
status: human_needed
score: 63/63 must-haves verified
covered_files:
  - ".github/copilot-instructions.md"
  - ".github/instructions/rust.instructions.md"
  - ".planning/phases/03-widoczne-awarie-dziennika-audytu/03-01-PLAN.md"
  - ".planning/phases/03-widoczne-awarie-dziennika-audytu/03-01-SUMMARY.md"
  - ".planning/phases/03-widoczne-awarie-dziennika-audytu/03-02-PLAN.md"
  - ".planning/phases/03-widoczne-awarie-dziennika-audytu/03-02-SUMMARY.md"
  - ".planning/phases/03-widoczne-awarie-dziennika-audytu/03-03-PLAN.md"
  - ".planning/phases/03-widoczne-awarie-dziennika-audytu/03-03-SUMMARY.md"
  - ".planning/phases/03-widoczne-awarie-dziennika-audytu/03-04-PLAN.md"
  - ".planning/phases/03-widoczne-awarie-dziennika-audytu/03-04-SUMMARY.md"
  - "README.md"
  - "SECURITY.md"
  - "docs/ARCHITECTURE.md"
  - "docs/SETUP.md"
  - "src-tauri/src/audit.rs"
  - "src-tauri/src/commands.rs"
  - "src-tauri/src/lib.rs"
  - "src/app/App.svelte"
  - "src/app/app.css"
  - "src/features/audit/AuditBanner.svelte"
  - "src/features/audit/AuditBanner.test.ts"
  - "src/features/audit/AuditNoticeBlock.svelte"
  - "src/features/audit/AuditPanel.svelte"
  - "src/features/audit/AuditPanel.test.ts"
  - "src/shared/lib/api.test.ts"
  - "src/shared/lib/api.ts"
  - "src/shared/lib/auditText.test.ts"
  - "src/shared/lib/auditText.ts"
  - "src/shared/lib/types.ts"
  - "src/shared/stores/plc.audit.test.ts"
  - "src/shared/stores/plc.svelte.ts"
  - "vitest.config.ts"
covered_digest: "v4:sha256:443063176a3c600660e12a182785e8ad8ebd359f997178b8a3bea3b87cd5b87b"
behavior_unverified: 0
overrides_applied: 0
coincidental_reliance_items:
  - truth: "D-22: przy dwóch kopiach aplikacji plik zostaje jednym ciągłym łańcuchem"
    reason: incidental-ordering
    harden: "Sprawdzenie końca pliku i zapis to dwa kroki bez blokady pliku; test robi zapisy po kolei. Zostawić jako przyjęte ryzyko (mikrosekundy, opisane w Flagged assumptions) albo dodać blokadę pliku."
human_verification:
  - test: "Przy oknie 1024x700 popatrz na czerwony pasek FAULT razem z paskiem o dzienniku pod nim, a potem na widok Audit trail z badge'em ostrzeżenia (przewiń też ten widok)."
    expected: "FAULT jest wyraźnie ważniejszy, tekst o dzienniku czyta się bez wysiłku, ostrzeżenie nie wygląda jak awaria sterownika, obszar sieci LAD pod paskami jest do przyjęcia."
    why_human: "Czytelności i hierarchii nie da się ocenić programowo. Przy ścieżce 244 znaków oba paski mają 275,6 px, a obszar LAD 71 px."
  - test: "Przy widocznym pasku o dzienniku dojdź klawiszem Tab do Hide i naciśnij Enter. Powtórz ze Spacją (na macOS z włączoną nawigacją klawiaturą)."
    expected: "Na Hide widać niebieską obwódkę, pasek znika, fokus lub następny Tab zaczyna od aktywnej zakładki, schemat się nie zmienia."
    why_human: "Prawdziwych klawiszy i widocznej obwódki skrypt nie sprawdził; sprawdził tylko kliknięcie i fokus po nim."
  - test: "Zakaz 03-01: aplikacja nie zmienia, nie skraca, nie zastępuje ani nie usuwa w pliku dziennika treści, której sama w tej sesji nie zapisała."
    expected: "Użytkownik potwierdza albo odrzuca."
    why_human: "unverified-prohibition — human review recommended (poziom judgment)"
  - test: "Zakaz 03-02: wpis AUDIT_CHAIN_WARNING i log o przerwie nie stwierdzają, że ktoś zmienił wpisy."
    expected: "Użytkownik potwierdza albo odrzuca."
    why_human: "unverified-prohibition — human review recommended (poziom judgment)"
  - test: "Zakaz 03-03: okno nie pokazuje zielonego wyniku ani napisu o zdanym sprawdzeniu, gdy stan dziennika jest nieznany albo plik był przerwany lub nieczytelny."
    expected: "Użytkownik potwierdza albo odrzuca; przy okazji decyduje o IN-02 (po zmianie pliku w trakcie pracy eksport nadal mówi 'Chain check passed.')."
    why_human: "unverified-prohibition — human review recommended (poziom judgment)"
  - test: "Zakaz 03-03: żaden tekst w oknie nie sugeruje, że ktoś zmienił wpisy lub że plik jest dowodem ingerencji."
    expected: "Użytkownik potwierdza albo odrzuca (w tym tekst 'The log file was changed while the app was running...')."
    why_human: "unverified-prohibition — human review recommended (poziom judgment)"
  - test: "Zakaz 03-04: dokumentacja nie obiecuje ochrony, której łańcuch bez klucza nie daje, ani nie nazywa dziennika zabezpieczonym przed zmianą."
    expected: "Użytkownik potwierdza albo odrzuca (docs/ARCHITECTURE.md, sekcja Audit log)."
    why_human: "unverified-prohibition — human review recommended (poziom judgment)"
  - test: "Zakaz 03-04: kontrola, której nie uruchomiono lub która nie przeszła (w tym każda na Windows), nie jest opisana w SUMMARY jako zielona."
    expected: "Użytkownik potwierdza albo odrzuca."
    why_human: "unverified-prohibition — human review recommended (poziom judgment)"
---

# Phase 3: Widoczne awarie dziennika audytu — raport weryfikacji

**Cel fazy:** Użytkownik zawsze wie, że dziennik audytu nie działa lub jest uszkodzony, a symulacja działa mimo to.
**Zweryfikowano:** 2026-12-25T09:23:00Z (HEAD `3389efd`, kod `a9b50bd`, baza `14ab77e`)
**Status:** human_needed
**Weryfikacja ponowna:** nie, pierwsza.

Luk w kodzie nie znaleziono. Cztery kryteria sukcesu z ROADMAP i wymagania AUDIT-01, AUDIT-02, AUDIT-03, AUDIT-06 są spełnione w zakresie sprawdzonym na macOS. Windows, Linux i CI nie były sprawdzane. Zostają dwie pozycje dla użytkownika (czytelność pasków, `Hide` z klawiatury) i sześć zakazów poziomu judgment do potwierdzenia.

## Goal Achievement

### Observable Truths

Pozycje 1-4 to kryteria sukcesu z ROADMAP, 5-13 prawdy planu 03-01, 14-26 planu 03-02, 27-50 planu 03-03, 51-63 planu 03-04. "Okno n" to krok n z `src-tauri/target/smoke-home-03/results.jsonl` (krok 13 z `results-refresh.jsonl`): wyniki zapisane przez skrypty, przeczytane tu, nie powtórzone. "DOM" to tymczasowy test tego przebiegu (`happy-dom`, poza repozytorium).

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | Nieudany zapis: ostrzeżenie w UI i logach, operacja się udaje, symulacja skanuje | VERIFIED | `flush`, `set_problem`, `AuditBanner`; skan nie ma dostępu do dziennika; `failed_write_keeps_the_entry_and_is_reported`; Okno 2 (`scan` 95 na 160), 4 |
| 2 | Nieczytelny plik (brak uprawnień, złe kodowanie) daje ostrzeżenie po starcie; pierwsze uruchomienie nie | VERIFIED | `open`; `unreadable_file_is_never_written`, `line_with_invalid_encoding_is_skipped_and_numbered`; Okno 1 (bez paska), 7b (złe kodowanie: przerwa w linii 2), 8a (uprawnienia) |
| 3 | Uszkodzony łańcuch daje ostrzeżenie po każdym starcie, także bez czytelnej linii | VERIFIED | `file_without_a_readable_line_warns_on_every_start`; Okno 7a (dwa starty), 6 |
| 4 | Dokumentacja: wykrywa zmianę i usunięcie w środku, nie wykrywa przepisania ani obcięcia końca | VERIFIED | `ARCHITECTURE.md` "Audit log", przeczytane i porównane z kodem; `chain_does_not_notice_what_the_docs_exclude` |
| 5 | D-01: `record` zwraca wpis, wpis w pamięci, komenda się udaje, silnik skanuje | VERIFIED | `record` nie zwraca błędu zapisu; test jak w 1; Okno 2 |
| 6 | D-12, D-14: stan od razu po starcie i co 1 s, jedno żądanie naraz, pasek nad widokami pod FAULT | VERIFIED | `watchAudit`, `App.svelte` `onMount`; `plc.audit.test.ts`, `starts to ask about the audit log`, `stands below the FAULT banner...` |
| 7 | D-02, D-04: zaległości po kolei przy następnym wpisie; problem znika sam | VERIFIED | `waiting_entries_are_written_in_order_after_recovery`; Okno 4 |
| 8 | D-03: urwana linia przycinana tylko, gdy za własnym końcem leży jej początek; brak sklejania | VERIFIED | `half_written_line_is_cut_back`, `piece_that_could_not_be_cut...`, `last_line_without_newline...`; mutacje wykryte |
| 9 | D-20: plik tworzony tylko, gdy go nie było; zniknięty nie jest zakładany od środka | VERIFIED | `vanished_file_is_not_created_again`; Okno 2; mutacja wykryta |
| 10 | D-21: dopisuje tylko do pliku w stanie, w jakim go zostawiła | VERIFIED | `changed_file_is_left_alone` (pusty, krótszy, inny, dłuższy, CRLF); Okno 3 |
| 11 | D-22: kopia, która zobaczy cudzy wpis, przestaje pisać; łańcuch ciągły | VERIFIED (coincidental-reliance) | `second_copy_does_not_fork_the_chain`; ciągłość zależy od tego, że nikt nie pisze między sprawdzeniem a zapisem |
| 12 | D-06, D-07: tylko brak pliku to pierwsze uruchomienie; inaczej `unreadable` i zero zapisów | VERIFIED | `unreadable_file_is_never_written`, `link_to_a_missing_file_is_not_a_first_run`; Okno 8, 12b |
| 13 | D-16: ta sama awaria raz; inny błąd, ponowna awaria i powrót osobno | VERIFIED | `each_new_failure_is_reported_once`, `repeated_failure_is_one_transition`; logi w Oknie 2-4 |
| 14 | D-05: brak katalogu i nieudane utworzenie widoczne w stanie i logach | VERIFIED | `missing_data_folder_keeps_entries_in_memory`, `blocked_data_folder_is_reported_and_recovers`; Okno 9. Stan `no_folder`: tylko test jednostkowy, a jego log tylko czytany w kodzie |
| 15 | D-05, D-04: po usunięciu przeszkody powstaje katalog, plik i wszystkie wpisy | VERIFIED | ten sam test; Okno 9 |
| 16 | Plik, który pojawił się w późniejszym katalogu, nie jest ruszany | VERIFIED | `file_that_appears_in_a_created_folder_is_left_alone` |
| 17 | D-19: `break_line` to pierwsza zła linia, od 1, z pustymi | VERIFIED | `break_is_the_first_line_that_does_not_fit` |
| 18 | Łańcuch od nowa w środku pliku to przerwa | VERIFIED | `second_chain_in_one_file_breaks_where_it_starts` |
| 19 | D-08: złe kodowanie pominięte, reszta wczytana | VERIFIED | `line_with_invalid_encoding...`; Okno 7b |
| 20 | D-09: przy każdym starcie `AUDIT_CHAIN_WARNING` i jeden WARN | VERIFIED | test jak w 3; Okno 5, 7a; mutacja wykryta |
| 21 | D-10: bez naprawy; treść bajt w bajt; nowe wpisy za ostatnim czytelnym | VERIFIED | `broken_file_keeps_its_lines_and_gets_new_entries`; Okno 6 |
| 22 | D-11: fałsz przy pliku przerwanym lub nieczytelnym; sam nieudany zapis nie zmienia | VERIFIED | `check_and_report_fail_for_a_broken_or_unreadable_file`; Okno 5. Zob. IN-02 niżej |
| 23 | D-16: sprawdzanie z okna i eksportu niczego nie loguje | VERIFIED | `passes_check` bez logowania; Okno 5 (30 s ciszy, eksport bez logu) |
| 24 | D-17, D-23: test pokazuje, czego łańcuch nie wykrywa | VERIFIED | `chain_does_not_notice_what_the_docs_exclude` (5 przypadków) |
| 25 | D-23: format hasha bez zmian | VERIFIED | `entries_of_earlier_versions_still_pass`; mutacja separatora wykryta |
| 26 | D-18: opisy w `audit.rs` i `lib.rs` zgodne z kodem | VERIFIED | przeczytane |
| 27 | D-12: każdy stan ma tytuł, treść, ścieżkę lub błąd | VERIFIED | `auditText.ts` porównany z tabelą UI-SPEC; `auditText.test.ts` |
| 28 | D-12: dwa problemy, jeden tekst, zdanie o linii | VERIFIED | `auditBannerNotice`; testy; Okno 6, 10 |
| 29 | D-13: `Hide` ukrywa aktywne rodzaje, pasek wraca | VERIFIED | `plc.audit.test.ts` "hiding the banner"; Okno 6 |
| 30 | D-13: po `Hide` fokus na aktywnej zakładce, widok opisuje stan | VERIFIED | Okno 6; DOM |
| 31 | D-11, D-13: `CHECK PASSED` tylko przy znanym stanie bez problemu (D-26: i przeczytanym pliku) | VERIFIED | `auditBadges`; testy; Okno 1, 12 |
| 32 | D-25: badge zmienia się dopiero przy następnym wpisie, widok mówi o sprawdzeniu przy starcie | VERIFIED | `status()` nie dotyka pliku; `auditCheckedText` |
| 33 | D-19: ten sam numer linii w pasku, badge'u, opisie i eksporcie | VERIFIED | jedno pole `break_line`; Okno 5 |
| 34 | D-14: `Refresh` i eksport pokazują stan po wywołaniu, jedno żądanie | VERIFIED | `refreshAudit`, testy; Okno 13 |
| 35 | Nieudane zapytanie: pasek bez zmian, `STATE UNKNOWN` | VERIFIED | `marks the state unknown after a failed request and keeps the banner` |
| 36 | Tabela, empty: przed wczytaniem sam nagłówek | VERIFIED | DOM; Okno 1 (`APPLICATION_START` w pliku) |
| 37 | Tabela, loading: `Refresh` nieaktywny podczas pobierania | VERIFIED | DOM; w repozytorium brak testu |
| 38 | Tabela, error: komunikat, poprzednie wiersze zostają | VERIFIED | DOM; w repozytorium testowany tylko tekst |
| 39 | Tabela, populated: ostatnie 100 od najnowszego | VERIFIED | `getAudit(100)`, `reverse`; Okno 7b, 9; DOM |
| 40 | Tabela, partial: w U i N tylko wpisy sesji, opis to mówi | VERIFIED | teksty U i N; `describes an unreadable file` |
| 41 | Tabela, overflow: przewijanie w pionie, `Detail` się zawija | VERIFIED | tylko CSS: `.tia-center-body > *` ma `overflow: auto`, komórki bez `nowrap`; układu nie mierzono |
| 42 | `Entries: {n}` bez liczby mnogiej | VERIFIED | `auditExportText` |
| 43 | Badge: krótkie stałe teksty | VERIFIED | `auditBadges` |
| 44 | Dwa badge'e się zawijają | VERIFIED | tylko CSS: `.tia-actions { flex-wrap: wrap }` |
| 45 | `Hide` się nie zwęża | VERIFIED | `.audit-hide { flex-shrink: 0; white-space: nowrap }`; Okno 10 |
| 46 | Eksport bez wskaźnika ładowania | VERIFIED | `AuditPanel.svelte` |
| 47 | Eksport nieudany: komunikat z błędem | VERIFIED | testy tekstu i store; DOM |
| 48 | Komunikat eksportu się zawija | VERIFIED | `.audit-line { overflow-wrap: anywhere }` |
| 49 | 1024x700: długa ścieżka zawija się, `Hide` widoczny (backstop) | VERIFIED | Okno 10: ścieżka 244 znaków, nic nie przycięte, bez poziomego przewijania (macOS) |
| 50 | 1024x700: oba paski w całości, pod nimi zakładki i LAD (backstop) | VERIFIED | Okno 10. Czytelność: human item 1 |
| 51 | Dokumentacja: co łańcuch wykrywa i czego nie | VERIFIED | `ARCHITECTURE.md` "Audit log" |
| 52 | Dokumentacja: `id`, obce pola, `\|` | VERIFIED | tamże |
| 53 | Dokumentacja: kiedy wpisy czekają, kiedy nic nie pisze, jak zacząć od nowa | VERIFIED | tamże i `SETUP.md` §6 |
| 54 | Dokumentacja: jedna kopia na koncie | VERIFIED | `SETUP.md` §6 |
| 55 | Dokumentacja: niewinne przyczyny przerwy | VERIFIED | `ARCHITECTURE.md`, w tym "versions up to 1.0.2" |
| 56 | Dokumentacja: linia urwana i zauważanie zmian przy następnym wpisie | VERIFIED | tamże |
| 57 | D-18: nic nie obiecuje więcej, niż robi dziennik | VERIFIED | przegląd diffu dokumentów i wyszukiwanie haseł |
| 58 | W oknie w RUN: zniknięcie pliku daje pasek do 1 s, operacja udana, `Scan` rośnie | VERIFIED | Okno 2: `clickToBannerMs=134` |
| 59 | W oknie: katalog w miejscu pliku i plik bez odczytu, zero zapisów | VERIFIED | Okno 8 |
| 60 | W oknie: numer linii po dwóch startach, także bez czytelnej linii | VERIFIED | Okno 5, 6, 7a |
| 61 | W działającej aplikacji po jednym wpisie w logach z poziomem, tekstem i polami | VERIFIED | Okno 2-9 i 12 (asercje na `level`, `message`, `fields`). `no_folder` nie wywołany w oknie |
| 62 | D-15: oba paski przy 1024x700 bez poziomego przewijania | VERIFIED | Okno 10 |
| 63 | Zależności, uprawnienia Tauri, CSP, silnik i Modbus bez zmian | VERIFIED | `git diff --stat 14ab77e..HEAD` dla `capabilities/`, `tauri.conf.json`, `src/plc/`, manifestów i lockfile: pusty |

**Score:** 63/63 (0 behavior-unverified)

### Ocena testu w oknie

Skrypty liczą werdykt z asercji (`finished && ran > 0 && failed.length === 0`), a asercje sprawdzają to, co opisują kroki. Artefakty są spójne z kodem: program zbudowano 09:06:09Z, po `a9b50bd` (09:04:31Z), `results.jsonl` ma 09:08Z, `results-refresh.jsonl` 09:12Z; w katalogu testu nie ma identyfikatora produkcyjnego. Ograniczenia: wyniki nie zapisują hasha commita (związek z `a9b50bd` wynika tylko z czasów), skryptów nie ma w repozytorium ani w CI, a build był debug na macOS. Aplikacji i skryptów nie uruchamiano.

### Required Artifacts

`verify.artifacts` dla czterech planów: 5/5, 2/2, 4/4, 3/3. Wszystkie mają treść i są podłączone.

### Key Link Verification

`verify.key-links`: 3/4, 2/2, 4/4, 3/3. Jedyny błąd narzędzia to fałszywy alarm: `plc.svelte.ts` wywołuje `api` i `.getAuditStatus()` w dwóch liniach, więc wzorzec `api\.getAuditStatus` nie pasuje. Połączenie jest (`askAuditStatus`) i pokrywają je testy `watchAudit`. Status: WIRED.

### Data-Flow Trace (Level 4)

| Artifact | Data | Source | Status |
|----------|------|--------|--------|
| `AuditBanner`, badge i opis w `AuditPanel` | `plc.auditStatus` | `get_audit_status` → `AuditTrail::status()` (stan z `open` i `flush`) | FLOWING |
| Tabela audytu | `entries` | `get_audit_entries` → `AuditTrail::entries()` | FLOWING |
| Komunikat eksportu | raport i stan | `export_audit_report`, potem `refreshAudit` | FLOWING |

Mock przeglądarkowy zwraca stan bez ścieżki i nie pokazuje badge'a, co jest zamierzone.

### Behavioral Spot-Checks

Eksport `git archive a9b50bd` w scratchpadzie z osobnym `CARGO_TARGET_DIR`, kontrole po kolei.

| Behavior | Command | Result | Status |
|----------|---------|--------|--------|
| Build | `npm run build` | kod 0 | PASS |
| Testy Rust | `cargo test --all-features` | 208 passed | PASS |
| Lint | `cargo clippy --all-targets --all-features -- -D warnings` | kod 0 | PASS |
| Format | `cargo fmt --all -- --check` | kod 0 | PASS |
| Testy frontendu | `npm run test` | 459 passed, 31 plików | PASS |
| Typy | `npm run check -- --fail-on-warnings` | 437 plików, 0/0 | PASS |

**Próby mutacyjne** (`cargo test --lib audit::`), 10 z 10 wykrytych: pominięcie nieczytelnych linii w `break_line`; ostrzeżenie tylko przy wczytanych wpisach; brak `\n` przed urwanym końcem; przyjmowanie dowolnych dodatkowych bajtów; sprawdzenie ignorujące `unreadable`; sprawdzenie ignorujące przerwę; `cut_back` bez cięcia; zakładanie zniknionego pliku od nowa; inny separator hasha; błąd odczytu jako pierwsze uruchomienie.

**Wrogie treści pliku** (test tymczasowy): skrajne znaczniki czasu, `sequence = u64::MAX`, podmiana i ucięcie na każdej pozycji, same zera, 200 000 znaków `[`. Bez paniki.

**DOM** (test tymczasowy, `happy-dom`): nieaktywny `Refresh`, komunikat o niepobranych wpisach z zachowanymi wierszami, eksport udany i nieudany, `Hide` z przejściem fokusu, powrót paska. Przeszedł; nie ma go w repozytorium.

### Probe Execution

Brak skryptów `probe-*.sh` i deklaracji w planach.

### Requirements Coverage

Identyfikatory z frontmatter czterech planów to dokładnie AUDIT-01, AUDIT-02, AUDIT-03, AUDIT-06, czyli zestaw przypisany fazie 3 w `REQUIREMENTS.md`. Brak osieroconych. AUDIT-04 i AUDIT-05 należą do fazy 4.

| Requirement | Plany | Status | Pozycje |
|-------------|-------|--------|---------|
| AUDIT-01 | 01, 02, 03, 04 | SATISFIED | 1, 5-11, 13-16, 58 |
| AUDIT-02 | 01, 02, 03, 04 | SATISFIED | 2, 12, 19, 59 |
| AUDIT-03 | 02, 03, 04 | SATISFIED | 3, 17, 18, 20-22, 60 |
| AUDIT-06 | 04 | SATISFIED | 4, 24, 51-57 |

### Prohibitions

Werdykty poniżej są oceną modelu i nie są rozstrzygające (`unverified-prohibition — human review recommended`). Każdy zakaz jest też pozycją w `human_verification`.

| Plan | Zakaz (skrót) | Ocena pomocnicza | Podstawa |
|------|---------------|------------------|----------|
| 01 | Nie niszczy cudzej treści pliku | dotrzymany, poza oknem mikrosekund | jedyna operacja skracająca to `set_len` w `cut_back`, po ponownym sprawdzeniu; brak `remove`, `rename`, `truncate` poza testami |
| 02 | Wpis i log nie przypisują winy | dotrzymany | tekst podaje tylko numer linii |
| 03 | Brak zielonego wyniku przy stanie nieznanym lub złym pliku | dotrzymany w brzmieniu zakazu; zob. IN-02 | testy badge'y i eksportu |
| 03 | Brak sugestii ingerencji | dotrzymany; tekst o zmienionym pliku warto ocenić | test listy słów, przegląd tekstów |
| 04 | Dokumentacja nie obiecuje za dużo | dotrzymany | sekcja "Audit log" |
| 04 | Nieuruchomione nie jest zielone | dotrzymany | SUMMARY mówi, że Windows i Linux nie były uruchamiane, i opisuje `FAIL` kroku 10 |

### Harvested human-check (03-04)

Dwa bloki `<human-check>` z planu 03-04 to pozycje 1 i 2 w `human_verification`.

### Test Quality Audit

| Pliki testów | Wymagania | Pominięte | Cykliczne | Poziom asercji | Werdykt |
|--------------|-----------|-----------|-----------|----------------|---------|
| `audit.rs` | AUDIT-01/02/03/06 | 0 | nie (wpisy wzorcowe z hashem policzonym osobno) | zawartość pliku i stan | dobre |
| `auditText.test.ts`, `plc.audit.test.ts` | AUDIT-01/02/03 | 0 | nie | pełne teksty i zachowanie | dobre |
| `AuditPanel.test.ts`, `AuditBanner.test.ts` | AUDIT-01/02/03 | 0 | nie | render SSR | dobre, bez kliknięć |

### Anti-Patterns Found

W dodanych liniach brak znaczników TBD/FIXME/XXX/TODO/HACK/PLACEHOLDER i brak stubów. Żadna pozycja nie blokuje fazy.

| Miejsce | Uwaga | Severity |
|---------|-------|----------|
| `auditText.ts`, `auditExportText` (IN-02) | Gdy plik zniknął lub zmienił się w trakcie pracy, eksport mówi `Chain check passed.`, a raport ma `chain_valid: true`; sprawdzone są tylko wpisy w pamięci. Zgodne z UI-SPEC, ale szersze brzmienie D-11 ("plik na dysku był uszkodzony") można czytać inaczej. Decyzja użytkownika | Warning |
| `AuditPanel.svelte`, `AuditBanner.svelte` (IN-06) | Kliknięcia `Export report`, `Refresh`, `Hide` nie mają testu w repozytorium | Warning |
| `audit.rs`, `cut_back`; `ci.yml` | Ścieżka napisana dla Windows nie była tam nigdy uruchomiona; `cargo test` w CI działa tylko na Ubuntu | Warning |
| `audit.rs`, `write_line` | Bez `sync_all`: błąd zgłoszony dopiero przy zamknięciu pliku (np. dysk sieciowy) przeszedłby po cichu. Zauważone przy czytaniu, nie odtworzone | Info |
| Zamykanie aplikacji | Niezapisane wpisy przepadają bez pytania; mówi o tym tylko pasek (D-04), także po `Hide` już niewidoczny | Info |
| `src-tauri/src/plc/memory.rs:3` | Komentarz "Military/medical-grade" został; dotyczy pamięci, nie dziennika | Info |
| 1024x700, oba paski, ścieżka 244 znaki | Obszar LAD ma 71 px (`deferred-items.md`); przy ścieżce zwykłej instalacji 140 px | Info |

### Decision Coverage

26/26: All trackable CONTEXT.md decisions are honored by shipped artifacts.

### Nie sprawdzono

- Niczego w działającej aplikacji desktopowej w tym przebiegu; pozycje "Okno n" opierają się na zapisanych wynikach.
- Windows, Linux, CI, `cargo audit`, `cargo llvm-cov`, `npm audit`, build release.
- Stan bez katalogu danych (`no_folder`) w oknie: tylko testy jednostkowe.
- Prawdziwa klawiatura i ocena czytelności (human items 1 i 2).
- Układ widoku Audit trail przy przepełnieniu (pozycje 41, 44, 48 tylko z CSS).
- Mutacje frontendu w tym przebiegu (robił je przegląd kodu).

### Human Verification Required

#### 1. Czytelność obu pasków i badge'a

**Test:** Przy 1024x700 popatrz na pasek FAULT razem z paskiem o dzienniku, potem na widok Audit trail z badge'em ostrzeżenia i przewiń go.
**Expected:** FAULT jest wyraźnie ważniejszy, tekst o dzienniku czyta się bez wysiłku, ostrzeżenie nie wygląda jak awaria sterownika.
**Why human:** czytelność i hierarchię ocenia człowiek.

#### 2. `Hide` z prawdziwej klawiatury

**Test:** Tab do `Hide`, Enter; powtórz ze Spacją.
**Expected:** widoczna obwódka fokusu, pasek znika, fokus zaczyna od aktywnej zakładki, schemat bez zmian.
**Why human:** prawdziwych klawiszy i obwódki skrypt nie sprawdził.

#### 3-8. Zakazy poziomu judgment

Sześć zakazów z tabeli "Prohibitions" (pełne brzmienie we frontmatter). Potwierdzić albo odrzucić każdy osobno, tak jak w UAT fazy 2.

### Gaps Summary

Brak luk. Status `human_needed` wynika z dwóch pozycji dla człowieka i sześciu zakazów do potwierdzenia.

---

_Zweryfikowano: 2026-12-25T09:23:00Z_
_Weryfikator: Claude (gsd-verifier)_
