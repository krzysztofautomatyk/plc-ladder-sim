---
phase: 03-widoczne-awarie-dziennika-audytu
plan: 04
subsystem: docs
tags: [audit-log, documentation, dev-mcp, smoke-test, verification]

requires:
  - phase: 03-01
    provides: stan dziennika, pasek ostrzeżenia, dopisywanie do własnego końca pliku
  - phase: 03-02
    provides: stany przy starcie i numer linii przerwy
  - phase: 03-03
    provides: teksty wszystkich stanów, Hide, widok Audit trail i komunikat eksportu
provides:
  - sekcja "Audit log" w docs/ARCHITECTURE.md i instrukcja ostrzeżeń w docs/SETUP.md
  - komplet kontroli fazy na jednym commicie
  - wynik testu awarii dziennika w prawdziwym oknie na macOS
affects: [04]

actuals:
  tokens: 9500
  tasks: 3
  commits: 3
commits: 3
plan_head_before: e7e2bfd46ae5bb7f459ef4c2b0121410db465b60
plan_head_after: aaaf34530deea6b3673a0196d1bafa09a6961db8

tech-stack:
  added: []
  patterns:
    - "Test w oknie jako skrypt po dev MCP: każdy werdykt wynika z listy asercji, a każda próba dopisuje linię do results.jsonl"

key-files:
  created:
    - .planning/phases/03-widoczne-awarie-dziennika-audytu/deferred-items.md
  modified:
    - docs/ARCHITECTURE.md
    - docs/SETUP.md
    - README.md
    - SECURITY.md
    - .github/copilot-instructions.md
    - .github/instructions/rust.instructions.md
    - .planning/ROADMAP.md
    - .planning/phases/03-widoczne-awarie-dziennika-audytu/03-VALIDATION.md

key-decisions:
  - "Granice dziennika są opisane w jednym miejscu (docs/ARCHITECTURE.md#audit-log), pozostałe dokumenty do niego odsyłają"
  - "Okno 1024x700 ustawione narzędziem window daje stronę 1024x668 (macOS), i to jest najmniejszy obszar, w którym układ trzeba sprawdzać"

requirements-completed: [AUDIT-01, AUDIT-02, AUDIT-03, AUDIT-06]

coverage:
  - id: D1
    description: "Dokumentacja mówi, co sprawdzenie dziennika wykrywa, czego nie, kiedy aplikacja nie pisze i co zrobić przy każdym ostrzeżeniu"
    requirement: AUDIT-06
    verification:
      - kind: other
        ref: "DOCS-OK, OBIETNICE-OK, KOMENDY-OK z 03-04-PLAN.md"
        status: pass
    human_judgment: true
    rationale: "Zakaz obiecywania ochrony, której łańcuch nie daje, ma weryfikację 'judgment'; kontrole tekstu nie oceniają treści"
  - id: D2
    description: "W prawdziwej aplikacji każda awaria dziennika wywołana na macOS jest widoczna, nie zatrzymuje symulacji i nie niszczy pliku"
    requirement: AUDIT-01
    verification:
      - kind: e2e
        ref: "src-tauri/target/smoke-home-03/results.jsonl (kroki 1-11, SMOKE-LOG-OK, SMOKE-PASS)"
        status: pass
    human_judgment: false
  - id: D3
    description: "Oba paski mieszczą się w najmniejszym oknie bez przycięcia i poziomego przewijania"
    requirement: AUDIT-03
    verification:
      - kind: e2e
        ref: "src-tauri/target/smoke-home-03/results.jsonl krok 10"
        status: pass
    human_judgment: true
    rationale: "Czytelność i to, który pasek przyciąga wzrok, ocenia człowiek (human-check 1 w planie); obszar LAD ma w tym układzie 71 px"
  - id: D4
    description: "Hide działa z klawiatury (Tab, Enter, Spacja) i widać obwódkę fokusu"
    verification: []
    human_judgment: true
    rationale: "Prawdziwych klawiszy i widocznej obwódki ui_eval nie sprawdza (human-check 2 w planie); skrypt sprawdził tylko kliknięcie i fokus po nim"

duration: 12min
completed: 2026-12-25
status: complete
---

# Phase 3 Plan 04: Opis granic dziennika i test awarii w prawdziwym oknie Summary

**Dokumentacja mówi teraz, co sprawdzenie dziennika wykrywa, a czego nie, a jedenaście prób na osobnej kopii aplikacji pokazało, że każda wywołana awaria jest widoczna, nie zatrzymuje symulacji i nie niszczy pliku.**

## Performance

- **Duration:** ok. 12 min (od zapisu czasu startu; lektura przed nim nie jest liczona)
- **Started:** 2026-12-25T08:40:07Z
- **Completed:** 2026-12-25
- **Tasks:** 3
- **Files modified:** 9

## Accomplishments

- `docs/ARCHITECTURE.md` ma sekcję `## Audit log`, `docs/SETUP.md` mówi, co zrobić przy każdym ostrzeżeniu i jak zacząć nowy dziennik. Zniknęły obietnice ponad to, co robi łańcuch bez klucza.
- Liczby komend w ROADMAP (faza 4) zgadzają się z `lib.rs`: 41 i 18.
- Definicja ukończenia z `AGENTS.md` przeszła na jednym commicie, a zależności, uprawnienia Tauri, CSP, silnik i Modbus są takie jak przed fazą.
- Test w oknie: kroki 1-10 z planu i dodatkowy krok 11 mają `PASS`.

## Task Commits

1. **Task 1: Opisać, co dziennik audytu wykrywa, a czego nie** - `07d0d0c` (docs)
2. **Task 2: Komplet kontroli fazy i granice zakresu** - `726da3b` (docs)
3. **Task 3: Zepsuć dziennik w działającej kopii aplikacji** - `aaaf345` (test)

## Kontrole fazy

Wszystkie na commicie `07d0d0cf702679dab5441ab7406a22a377c04cd3`, po kolei. Czasy przy skompilowanych zależnościach.

| Komenda | Kod | Wynik | Czas |
|---------|-----|-------|------|
| `npm run build` | 0 | zbudowane | 1 s |
| `npm run test` | 0 | 450 testów w 31 plikach (przed fazą 363 w 27) | 2 s |
| `npm run check -- --output machine --fail-on-warnings` | 0 | 0 ERRORS 0 WARNINGS | 2 s |
| `cargo fmt --all -- --check` | 0 | bez różnic | 0 s |
| `cargo clippy --all-targets --all-features -- -D warnings` | 0 | bez ostrzeżeń | 1 s |
| `cargo test --all-features` | 0 | 206 testów (przed fazą 180) | 2 s |
| `GRANICE-OK` | 0 | zmienione tylko pliki fazy, `compute_hash` jak w `14ab77e` | 0 s |

Po poprawkach z przeglądu kodu pełny zestaw powtórzono na `1c29244`: 459 testów Vitest w 31 plikach, 208 testów Rust, svelte-check 437 plików bez błędów i ostrzeżeń, build, fmt i clippy bez uwag. Kontrole tekstu i granic z tego planu powtórzono na `a9b50bd`, wszystkie przeszły.

Dodatkowo na tym samym kodzie przeszły `DOCS-OK`, `OBIETNICE-OK`, `KOMENDY-OK` (41 komend) oraz kontrole z planów 03-01 do 03-03: trzy razy `TESTY-OK`, `OPISY-OK`, `HASH-OK`, `PASEK-OK`, `WIDOK-OK`.

**Windows i Linux sprawdza dopiero CI. Tutaj ich nie uruchomiono.**

## Pokrycie listy "czego sprawdzenie nie znajduje"

| Pozycja w dokumentacji | Dowód |
|------------------------|-------|
| plik przepisany z nowymi hashami | kod: `compute_hash` w `src-tauri/src/audit.rs` nie ma klucza |
| ucięty koniec | `chain_does_not_notice_what_the_docs_exclude`, "the last line removed" |
| plik opróżniony | ten sam test, "the file emptied" |
| plik usunięty | `missing_log_is_not_an_integrity_failure` i gałąź `NotFound` w `open` |
| zmiana `id`, dodane pole, przesunięty `\|` | `chain_does_not_notice_what_the_docs_exclude` |

## Test w oknie

Tabela pokazuje próby powtórzone na `a9b50bd`, czyli po poprawkach z przeglądu kodu (D-26). Pierwszy przebieg planu, na `07d0d0c`, dał te same wyniki w krokach 1-11 ze starym napisem `CHECK PASSED` przy pierwszym uruchomieniu; jego `results.jsonl` leży w `src-tauri/target/smoke-home-03-przed-przegladem/`, razem z linią `FAIL` kroku 10 opisaną niżej. W skrypcie zmieniły się oczekiwania kroków 1 i 9, doszły asercje eksportu w krokach 1 i 4 oraz krok 12.

Osobna kopia (`com.plc-ladder-sim.verify`, debug, `--features dev-mcp`, port 5031, Modbus wyłączony), każdy start z bezwzględnym `HOME` pod `src-tauri/target/smoke-home-03/`. Ścieżka dziennika odczytana z okna przed pierwszym psuciem pliku:

`/Users/krzysztof/Repo/plc-ladder-sim/.claude/worktrees/phase-02-integration/src-tauri/target/smoke-home-03/kroki1do6i10dlugisegmentbezspacjiimyslnikowdosprawdzeniazawijania/Library/Application Support/com.plc-ladder-sim.verify/audit_trail.jsonl`

| Krok | Oczekiwanie | Obserwacja | Wynik |
|------|-------------|------------|-------|
| 1 Pierwsze uruchomienie | Bez paska, `NEW LOG`, pełna ścieżka, bez WARN, eksport nie mówi o zdanym sprawdzeniu | `badges=["NEW LOG"]`, `path` jak wyżej, `Report exported. Entries: 6. No log file was found at startup to check.` | PASS |
| 2 Plik przeniesiony w RUN | Pasek najpóźniej po 1100 ms, operacja udana, zaległości po powrocie | `clickToBannerMs=134`, `loadavg=267/243/175`, `scan` 95 na 160, dopisane `I0=false`, `I0=true`, jeden WARN i jeden INFO | PASS |
| 3 Obca linia w pliku | Pasek o zmienionym pliku, zawartość nietknięta, powrót po odłożeniu oryginału | `entries=12`, jeden WARN i jeden INFO | PASS |
| 4 Bez prawa zapisu | `Permission denied (os error 13)`, pięć przełączeń, jeden WARN i jeden INFO, po restarcie `CHECK PASSED` | `badgeAfterRestart=["CHECK PASSED"]`, `linesAtEnd=24`, dopisane 6 wpisów | PASS |
| 5 Zmieniona linia 3 | Pasek i badge z linią 3, jeden WARN, 30 s ciszy, eksport mówi o linii 3 | `Report exported. Entries: 31. Chain check failed at line 3 of the log file.`, `quietSeconds=30` | PASS |
| 6 `Hide` | Fokus na zakładce, pasek wraca przy awarii zapisu i po restarcie, stare linie bajt w bajt | `focus=Audit trail`, `bytesKept=10258` z `bytesAtEnd=16811` | PASS |
| 7 Uszkodzona treść przy starcie | `7a`: linia 1 po obu startach; `7b`: linia 2 i czytelne wpisy w tabeli | `7a`: dwa razy `breaks at line 1`; `7b`: `breaks at line 2`, `rows=30`, w tym wszystkie 24 z kopii | PASS |
| 8 Plik nieczytelny | Pasek U, pięć przełączeń nic nie zmienia, jeden WARN U, żadnego o zapisie | `8a`: `Permission denied (os error 13)`; `8b`: `Is a directory (os error 21)` | PASS |
| 9 Katalogu nie da się utworzyć | Pasek z `Folder:`, po usunięciu przeszkody plik z całą sesją i `NEW LOG` | `error=File exists (os error 17)`, `entries=6`, jeden WARN z katalogiem i jeden INFO | PASS |
| 10 Oba paski przy 1024x700 | Oba teksty w całości, nic poza kolumną, bez poziomego przewijania, LAD wyższy od zera | `window=[1024,700]`, `viewport=[1024,668]`, FAULT 59.2, pasek dziennika 216.4, `Hide` 25, zakładki 31, obszar pod zakładkami 275.4, `ladCanvas=71.4` (px) | PASS |
| 11 Powtórzona ostatnia linia (dodatkowy) | Pasek i badge z linią kopii, tabela pokazuje oba egzemplarze | `line=25`, `badges=["BREAK AT LINE 25"]`, `rows=31`, `copies=2` | PASS |
| 12 Brak pliku, który był (dodatkowy) | Dziennik usunięty między startami: `NEW LOG`, bez paska. Dowiązanie do brakującego pliku: pasek U, cel nie powstaje | `badges=["NEW LOG"]`, `linkError=No such file or directory (os error 2)` | PASS |
| 13 Przycisk `Refresh` (dodatkowy) | Wpis dodany tuż po samoczynnym odczycie: bez kliknięcia tabela zostaje stara, po kliknięciu ma nowy wpis | dwie próby bez kliknięcia: 5 na 5 i 7 na 7 wierszy, 0 odczytów; dwie z kliknięciem: 6 na 7 i 8 na 9, obie komendy w 20 ms | PASS |
| 14 Eksport, gdy plik zniknął lub się zmienił (dodatkowy, `007c48d`) | Bez `Chain check passed.`, obca treść nietknięta, po odłożeniu oryginału znów zdane sprawdzenie | brak pliku: `The log file is missing now, so it is not checked.`; zmieniony: `The log file was changed while the app was running, so its current content is not checked.`; po powrocie `Chain check passed.` | PASS |

Krok 13 dodano po ponownym przeglądzie. Recenzent słusznie zauważył, że kroki 7b, 9, 11 i 12 przeszłyby także z martwym przyciskiem, bo widok sam czyta wpisy co 5 s, a stan co 1 s. Skrypt to `smoke-refresh.mjs`, wynik jest w `results-refresh.jsonl`.

Krok 14 sprawdza poprawkę po UAT (D-27) na nowo zbudowanej kopii. Skrypt to `smoke-export.mjs`, wynik jest w `results-export.jsonl`. Po poprawce pełny zestaw: 465 testów Vitest, 208 testów Rust, reszta bez uwag. Ostatni przebieg na `007c48d` obejmuje też przerwę łańcucha razem z brakującym plikiem: widok i eksport nie przeczą sobie. Kroków 1-13 nie powtarzano, bo zmieniły się tylko teksty. Próba sprawdza komunikat, a nie zapis pliku raportu: testowy katalog domowy nie miał folderu `Downloads`.

Stanu bez katalogu danych (N) i systemu Windows w oknie nie sprawdzono. Linuksa też nie.

Katalog `src-tauri/target/smoke-home-03/` zostaje: ma `results.jsonl`, skrypt `smoke.mjs` i dzienniki, z których czytają komendy `verify`. Po weryfikacji fazy można go usunąć.

Punkty `<human-check>` (czytelność obu pasków, `Hide` z klawiatury) czekają na UAT na końcu fazy.

## Files Created/Modified

- `docs/ARCHITECTURE.md` - sekcja `## Audit log`, komenda `get_audit_status`, poprawiony punkt w "Quality notes".
- `docs/SETUP.md` - jedna kopia aplikacji, nowy dziennik, tabela ostrzeżeń, wiersz w "Troubleshooting".
- `README.md`, `SECURITY.md` - zdanie o granicach z odnośnikiem.
- `.github/copilot-instructions.md`, `.github/instructions/rust.instructions.md` - reguła: dopisuj tylko do własnego końca pliku, nie zmieniaj formatu hasha.
- `.planning/ROADMAP.md` - liczby komend.

## Decisions Made

- Układ w kroku 10 jest mierzony przy stronie 1024x668, bo tyle daje okno 1024x700.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Błędna asercja rozmiaru w skrypcie testu**
- **Found during:** Task 3, krok 10
- **Issue:** dodałem asercję, która porównywała viewport strony z rozmiarem okna.
- **Fix:** dwie asercje w jej miejsce: narzędzie `window` podaje 1024x700, a strona ma dokładnie 1024x668. Pozostałe asercje bez zmian, kod aplikacji bez zmian. Krok 10 powtórzony (`ONLY=10`).
- **Files modified:** `smoke.mjs` (poza repozytorium)

### Dodane ponad plan

- Krok 11 (powtórzona linia w pliku), zlecony przez prowadzącego po commicie `e7e2bfd`.
- W kroku 10 dodatkowa wartość `withInstalledLengthPath` bez asercji.
- Ponowne uruchomienie kontroli z planów 03-01 do 03-03 przed ustawieniem statusów w `03-VALIDATION.md`.
- `deferred-items.md` na znaleziska spoza zakresu.

---

**Total deviations:** 1 auto-fixed (bug w skrypcie testu).
**Impact on plan:** zakres bez zmian.

## Issues Encountered

Jedna linia inna niż `PASS` w `results.jsonl`:

- **Krok 10, pierwsza próba: `FAIL`**, asercja `window is 1024x700: got [1024,668]`. Pozostałe 12 asercji przeszło, z tymi samymi wysokościami co w powtórce. Przyczyna leży w skrypcie, nie w aplikacji. Osobny start (`HOME` `probe-size`, usunięty po próbie) pokazał, że strona jest zawsze o 32 px niższa niż rozmiar okna podany przez `window`: 868 przy 900, 668 przy 700, 700 przy 732.

## Zauważone, nienaprawione

Szczegóły w `deferred-items.md`.

- `Export report`: ze źródeł wry wynikało, że plik może się nie zapisywać. **Sprawdzone później w oknie (2026-12-25, macOS): plik raportu powstaje**, więc to podejrzenie jest nieaktualne.
- Przy 1024x700, obu paskach i ścieżce o 244 znakach paski mają razem 275.6 px (UI-SPEC szacował najwyżej ok. 220), a obszar LAD 71 px. Ze ścieżką długości zwykłej instalacji (85 znaków, podstawioną w stronie) pasek dziennika ma 147.7 px, razem z FAULT 206.9 px, a LAD 140.1 px.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- Wszystkie cztery plany fazy 3 mają SUMMARY. Zostaje weryfikacja fazy i dwa punkty `<human-check>`.
- Faza 4 (AUDIT-04, AUDIT-05) może dodawać wpisy przez `AuditTrail::record`; reguły zapisu i format hasha zostają.

---
*Phase: 03-widoczne-awarie-dziennika-audytu*
*Completed: 2026-12-25*

## Self-Check: PASSED

Trzy commity zadań (`git merge-base --is-ancestor`), SUMMARY, `deferred-items.md`, `results.jsonl` i skrypt testu istnieją; `SMOKE-LOG-OK` i `SMOKE-PASS` wypisane.
