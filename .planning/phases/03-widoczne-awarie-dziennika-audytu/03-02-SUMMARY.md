---
phase: 03-widoczne-awarie-dziennika-audytu
plan: 02
subsystem: audit
tags: [rust, audit-log, hash-chain, jsonl, startup]

requires:
  - phase: 03-01
    provides: stan dziennika pod jedną blokadą, AuditStatus, dopisywanie tylko do własnego końca pliku
provides:
  - stany no_folder i folder wraz z odzyskaniem zapisu po odblokowaniu katalogu
  - break_line, czyli numer linii pierwszej przerwy łańcucha
  - wpis AUDIT_CHAIN_WARNING i jeden WARN przy każdym starcie z przerwanym plikiem
  - wspólny wynik sprawdzenia dla verify_audit_chain i raportu, zgodny ze stanem pliku
  - AuditTrail::open(data_dir, program_hash) z liczbą wpisów i słowem stanu new, ok, broken, not_read
affects: [03-03, 03-04]

actuals:
  tokens: 8662
  tasks: 2
  commits: 4
commits: 4
plan_head_before: 8abb1c58ec4bb9957ea65cc380ea5482c42aa6a2
plan_head_after: 4aad810595b69a25f5df6b536c2e2b0009860f38

tech-stack:
  added: []
  patterns:
    - "Cała logika startu dziennika w AuditTrail::open, bo setup w lib.rs nie da się przetestować"
    - "Sprawdzanie łańcucha to czysta funkcja first_break bez logowania; loguje tylko open"

key-files:
  created: []
  modified:
    - src-tauri/src/audit.rs
    - src-tauri/src/lib.rs

key-decisions:
  - "Katalog i plik rozróżnia etap, na którym wystąpił błąd (WriteFail::Folder), a nie ErrorKind"
  - "break_line jest ustawiany raz, przy starcie: mniejszy z numerów pierwszej nieczytelnej linii i linii wpisu z first_break"
  - "Wynik sprawdzenia (Inner::passes_check) jest fałszem przy break_line, stanie unreadable albo niepasujących wpisach w pamięci; no_folder, folder i not_saving go nie zmieniają"

requirements-completed: []

coverage:
  - id: D1
    description: "Brak katalogu danych i niemożność jego utworzenia są w stanie dziennika, a wpisy czekają i trafiają do pliku po odblokowaniu katalogu"
    requirement: AUDIT-01
    verification:
      - kind: unit
        ref: "src-tauri/src/audit.rs#missing_data_folder_keeps_entries_in_memory"
        status: pass
      - kind: unit
        ref: "src-tauri/src/audit.rs#blocked_data_folder_is_reported_and_recovers"
        status: pass
      - kind: unit
        ref: "src-tauri/src/audit.rs#file_that_appears_in_a_created_folder_is_left_alone"
        status: pass
      - kind: unit
        ref: "src-tauri/src/audit.rs#folder_and_write_failure_are_one_outage"
        status: pass
    human_judgment: false
  - id: D2
    description: "Przerwany łańcuch jest rozpoznawany przy każdym starcie z numerem linii, także bez ani jednej czytelnej linii; plik nie jest naprawiany"
    requirement: AUDIT-03
    verification:
      - kind: unit
        ref: "src-tauri/src/audit.rs#break_is_the_first_line_that_does_not_fit"
        status: pass
      - kind: unit
        ref: "src-tauri/src/audit.rs#second_chain_in_one_file_breaks_where_it_starts"
        status: pass
      - kind: unit
        ref: "src-tauri/src/audit.rs#line_with_invalid_encoding_is_skipped_and_numbered"
        status: pass
      - kind: unit
        ref: "src-tauri/src/audit.rs#file_without_a_readable_line_warns_on_every_start"
        status: pass
      - kind: unit
        ref: "src-tauri/src/audit.rs#broken_file_keeps_its_lines_and_gets_new_entries"
        status: pass
    human_judgment: true
    rationale: "Treść wpisu i logu nie może wskazywać winnego (zakaz z must_haves, weryfikacja judgment); logów nie sprawdza test, porównuje je plan 03-04"
  - id: D3
    description: "verify_audit_chain i raport nie podają poprawnego łańcucha dla pliku przerwanego lub nieczytelnego"
    requirement: AUDIT-03
    verification:
      - kind: unit
        ref: "src-tauri/src/audit.rs#check_and_report_fail_for_a_broken_or_unreadable_file"
        status: pass
    human_judgment: false
  - id: D4
    description: "Format hasha bez zmian, a granice wykrywania są ustalone testem"
    verification:
      - kind: unit
        ref: "src-tauri/src/audit.rs#entries_of_earlier_versions_still_pass"
        status: pass
      - kind: unit
        ref: "src-tauri/src/audit.rs#chain_does_not_notice_what_the_docs_exclude"
        status: pass
    human_judgment: false

duration: 7min
completed: 2026-12-25
status: complete
---

# Phase 3 Plan 02: Stany przy starcie i numer linii przerwy Summary

**Brak katalogu danych, nieczytelny plik i przerwany łańcuch są rozpoznawane przy starcie, przerwa ma numer linii pliku, a raport i komenda sprawdzająca nie podają już poprawnego łańcucha dla pliku, który taki nie jest.**

## Performance

- **Duration:** ok. 7 min
- **Started:** 2026-12-25T08:21:06Z
- **Completed:** 2026-12-25
- **Tasks:** 2
- **Files modified:** 2

## Accomplishments

- `open` przyjmuje wynik `app_data_dir()` i sam obsługuje katalog. Zablokowany katalog daje stan `folder`, a po usunięciu przeszkody następny wpis tworzy katalog i dopisuje całą sesję.
- `break_line` podaje numer linii pliku (od 1, razem z pustymi). Każdy start z przerwanym plikiem nagrywa `AUDIT_CHAIN_WARNING` i jeden `WARN`, także gdy żadna linia nie jest czytelna.
- `verify_chain` i `report().chain_valid` uwzględniają stan pliku i niczego nie logują.
- `APPLICATION_START` mówi `log=new|ok|broken|not_read` zamiast `chain_intact=true/false`.
- Opisy w `audit.rs` i `lib.rs` nie obiecują już więcej, niż robi kod. `compute_hash` i pola `AuditEntry` bez zmian.

## Task Commits

1. **Task 1: Brak katalogu danych i niemożność jego utworzenia** - `864f787` (test), `bf9c33c` (feat)
2. **Task 2: Numer linii przerwy i wynik zgodny ze stanem pliku** - `ced20b4` (test), `4aad810` (feat)

## RED i GREEN

Testy Rust są w `audit.rs` i bez nowej sygnatury się nie kompilują, więc commity testowe zawierają rusztowanie ze starym zachowaniem. RED to padające asercje, nie błąd kompilacji.

**Zadanie 1, RED:** 18 przechodzi, 4 pada:

- `missing_data_folder_keeps_entries_in_memory`: `problem` to `Null` zamiast `no_folder`;
- `blocked_data_folder_is_reported_and_recovers`: `unreadable` ("Not a directory") zamiast `folder`;
- `folder_and_write_failure_are_one_outage`, `file_that_appears_in_a_created_folder_is_left_alone`: brak stanu `folder` po pierwszym wpisie.

Czwarty test w pierwszej wersji przechodził na starym kodzie (odczyt od razu dawał `unreadable`), więc dostał asercję stanu `folder` przed przejściem.

**Zadanie 1, GREEN:** 22 testy `audit::`, 198 testów Rust, fmt i clippy czyste.

**Zadanie 2, RED:** 20 przechodzi, 10 pada:

- 6 nowych testów: `break_line` to `None` zamiast 1, 2, 3 i 4; brak `AUDIT_CHAIN_WARNING` przed `AFTER`, `LATER`; `"ok"` zamiast `"new"`;
- 4 testy z zadania 1: `(0, "ok")` zamiast `(0, "not_read")`.

Dwa nowe testy przeszły już w RED zgodnie z oczekiwaniem, bo pilnują zachowania, które ma się nie zmienić (`entries_of_earlier_versions_still_pass`, `chain_does_not_notice_what_the_docs_exclude`). Że gryzą, pokazują próby 6 i 7 poniżej.

**Zadanie 2, GREEN:** 30 testów `audit::`, 206 testów Rust, `TESTY-OK`, `OPISY-OK`, `HASH-OK`, fmt i clippy `-D warnings` czyste, `cargo +1.88.0 check --all-targets --all-features` przechodzi. Po cargo, osobno: Vitest 377/377, svelte-check 0/0, `npm run build` udany.

Klasyfikatora `check tdd-red-evidence` nie uruchomiono (`tdd_mode` nie jest włączony).

## Próby kontrolne

Każda na kopii `audit.rs`; po próbie plik przywrócony i porównany przez `cmp`, `git diff` pusty.

| Próba | Wynik | Test, który padł |
|-------|-------|------------------|
| 1. Łańcuch od nowa (sequence 1, genesis) uznany za poprawny | 29/1 | `second_chain_in_one_file_breaks_where_it_starts` |
| 2. Pozycja wpisu zamiast numeru linii | 29/1 | `break_is_the_first_line_that_does_not_fit` |
| 3. Sprawdzenie bez warunku `break_line` | 29/1 | `check_and_report_fail_for_a_broken_or_unreadable_file` |
| 4. Ostrzeżenie tylko gdy coś wczytano | 29/1 | `file_without_a_readable_line_warns_on_every_start` |
| 5. Sprawdzenie bez warunku `unreadable` | 29/1 | `check_and_report_fail_for_a_broken_or_unreadable_file` |
| 6. Czas wchodzi do hasha z `Z` zamiast `+00:00` | 29/1 | `entries_of_earlier_versions_still_pass` |
| 7. Obce pole w linii odrzucane | 29/1 | `chain_does_not_notice_what_the_docs_exclude` |

Próby 1-4 zlecił plan wykonania, 5-7 dodałem.

## Decisions Made

- Warunek sprawdzenia jest w jednej metodzie `Inner::passes_check`, używanej przez `verify_chain` i `report`, więc próba 3 dotyczy obu naraz.
- Nazwy dodane poza listą z planu: `LOG_FILE`, `WriteFail::Folder`, `passes_check`, `Parsed`.

## Deviations from Plan

Rules 1-4 nie były potrzebne. Drobne różnice:

- Commity RED zawierają rusztowanie (nowa sygnatura, warianty i wywołanie w `lib.rs`), bo inaczej testy się nie kompilują.
- W testach z planu 03-01 asercje bez zmian; zmienił się tylko pomocnik `open_log`, który woła nową sygnaturę i zamienia słowo stanu na dawne `true/false`.
- `requirements-completed` celowo puste, mimo że szablon każe przepisać listę z planu: AUDIT-01, AUDIT-02 i AUDIT-03 domyka dopiero okno (03-03). `REQUIREMENTS.md` bez zmian.

## Known Stubs

Nowych brak. Zostaje z 03-01: `src/shared/lib/auditText.ts` nie ma tekstów dla `no_folder`, `folder`, `unreadable` i przerwy łańcucha, więc **te stany nie pokazują jeszcze paska** (plan 03-03).

## Issues Encountered

None.

## Zauważone, nienaprawione

- Gdy w katalogu utworzonym później leży już plik, stan `unreadable` niesie jako `error` tekst z `create_new` ("File exists"). Pasek U z UI-SPEC pokazałby go pod tytułem "Audit log file cannot be read.", co jest prawdą o skutku, ale mylącym opisem przyczyny. Tak samo przy drugiej kopii aplikacji startującej bez pliku. Pochodzi z 03-01; do rozważenia w 03-03.
- `AuditPanel.svelte` nadal pisze "regulated-style log" i pyta o sprawdzenie co 5 s (03-03).
- `README.md`, `docs/`, `SECURITY.md` i pliki w `.github/` nie opisują jeszcze granic łańcucha (03-04).

## Nie sprawdzono

- Kodu nie uruchomiono na Windows ani na Linuksie.
- Aplikacji nie uruchamiano: wywołanie `open` z `lib.rs`, wpisy `APPLICATION_START` i `AUDIT_CHAIN_WARNING` w działającym programie oraz teksty, poziomy i pola logów czekają na plan 03-04.
- Stanu `no_folder` nie da się wywołać w prawdziwym oknie na macOS; sprawdza go tylko test.
- Prawdziwego dziennika użytkownika nie otwierano.
- Sonda brzegowa dla AUDIT-03 pozostaje nierozstrzygnięta (Flagged assumptions w planie).

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- 03-03 dostaje w `get_audit_status` wszystkie stany i `break_line`; `verify_audit_chain` można czytać razem ze stanem.
- Zależności, `capabilities/`, `commands.rs`, `tauri.conf.json` i pliki lock bez zmian.

---
*Phase: 03-widoczne-awarie-dziennika-audytu*
*Completed: 2026-12-25*

## Self-Check: PASSED

Zmienione pliki i cztery commity zadań istnieją (`git merge-base --is-ancestor`).
