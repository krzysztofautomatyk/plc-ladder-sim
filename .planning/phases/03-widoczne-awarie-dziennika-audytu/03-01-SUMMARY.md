---
phase: 03-widoczne-awarie-dziennika-audytu
plan: 01
subsystem: audit
tags: [rust, audit-log, file-io, jsonl, tauri-command, svelte, polling]

requires: []
provides:
  - stan dziennika audytu pod jedną blokadą i kolejka niezapisanych wpisów
  - dopisywanie tylko do pliku w stanie, w jakim zostawiła go sesja
  - komenda get_audit_status (path, problem, break_line, unsaved, outage)
  - pasek ostrzeżenia o nieudanym zapisie nad każdym widokiem, pytanie co 1 s
affects: [03-02, 03-03, 03-04]

actuals:
  tokens: 15738
  tasks: 2
  commits: 4
commits: 4
plan_head_before: 5e11eaf9a8495e6f98c7e5484d5e0b86adced7bb
plan_head_after: 4735dfa42d62c81a0e42a5fa8a6c0f4df38fd65d

tech-stack:
  added: []
  patterns:
    - "Stan problemu zmienia jedna metoda (set_problem), która loguje tylko zmianę"
    - "Testy awarii zapisu przez pola #[cfg(test)] w Inner, bez chmod i bez roota"
    - "Stan bez zdarzeń (dziennik) okno odpytuje osobnym interwałem poza init()"

key-files:
  created:
    - src/shared/lib/auditText.ts
    - src/shared/lib/auditText.test.ts
    - src/shared/stores/plc.audit.test.ts
    - src/features/audit/AuditBanner.svelte
    - src/features/audit/AuditBanner.test.ts
  modified:
    - src-tauri/src/audit.rs
    - src-tauri/src/commands.rs
    - src-tauri/src/lib.rs
    - src/shared/lib/types.ts
    - src/shared/lib/api.ts
    - src/shared/lib/api.test.ts
    - src/shared/stores/plc.svelte.ts
    - src/app/App.svelte
    - src/app/app.css

key-decisions:
  - "Plik dziennika tworzy wyłącznie create_new i tylko wtedy, gdy przy starcie go nie było, a sesja nic do niego nie zapisała"
  - "Koniec pliku jest sprawdzany na uchwycie dopisującym; skraca tylko cut_back, który sprawdza jeszcze raz przez własny uchwyt read+write"
  - "Okno pyta o stan dziennika co 1 s z watchAudit(), poza init(); komenda kopiuje mały stan i nie dotyka pliku"

requirements-completed: [AUDIT-01, AUDIT-02]

coverage:
  - id: D1
    description: "Nieudany zapis nie przerywa operacji: wpis zostaje w pamięci, czeka i trafia do pliku po kolei przy następnym wpisie"
    requirement: AUDIT-01
    verification:
      - kind: unit
        ref: "src-tauri/src/audit.rs#failed_write_keeps_the_entry_and_is_reported"
        status: pass
      - kind: unit
        ref: "src-tauri/src/audit.rs#waiting_entries_are_written_in_order_after_recovery"
        status: pass
    human_judgment: false
  - id: D2
    description: "Dopisywanie tylko do własnego końca pliku: urwana linia przycinana, plik zniknięty, zmieniony, nieczytelny lub cudzy nietknięty"
    requirement: AUDIT-01
    verification:
      - kind: unit
        ref: "cargo test --lib --all-features audit:: (18 testów, macOS)"
        status: pass
    human_judgment: true
    rationale: "Zakaz z must_haves ma weryfikację 'judgment', zostaje okno mikrosekund, a na Windows kodu nie uruchomiono"
  - id: D3
    description: "Pasek ostrzeżenia o nieudanym zapisie pod paskiem FAULT, z przyczyną i ścieżką"
    requirement: AUDIT-01
    verification:
      - kind: unit
        ref: "src/features/audit/AuditBanner.test.ts"
        status: pass
      - kind: unit
        ref: "src/shared/stores/plc.audit.test.ts"
        status: pass
      - kind: unit
        ref: "src/shared/lib/auditText.test.ts"
        status: pass
    human_judgment: true
    rationale: "Testy SSR nie sprawdzają wyglądu, onMount ani rejestracji komendy w prawdziwym oknie; sprawdza to plan 03-04"
  - id: D4
    description: "Powtórzona awaria to jedno przejście stanu; teksty i poziomy logów według UI-SPEC"
    verification:
      - kind: unit
        ref: "src-tauri/src/audit.rs#each_new_failure_is_reported_once"
        status: pass
    human_judgment: true
    rationale: "Test sprawdza przejścia, nie treść logów; teksty porównuje plan 03-04 w działającej aplikacji"

duration: 10min
completed: 2026-12-25
status: complete
---

# Phase 3 Plan 01: Nieudany zapis dziennika audytu jest widoczny i nie psuje pliku

**Nieudany zapis wpisu daje w ciągu 1 s pasek w oknie, a `audit.rs` dopisuje tylko do pliku o takiej długości i takim końcu, jakie sam zostawił.**

## Performance

- **Duration:** ok. 10 min
- **Started:** 2026-12-25T08:06:36Z
- **Completed:** 2026-12-25T08:16:55Z
- **Tasks:** 2
- **Files modified:** 14

## Accomplishments

- `record` ma tę samą sygnaturę. Wpis trafia do pamięci, a niezapisane czekają i są dopisywane po kolei przy następnym wpisie. Problem znika sam po udanym zapisie.
- Plik powstaje tylko przez `create_new`. Zniknięty, podmieniony, skrócony, zapisany z CRLF, nieczytelny lub należący do drugiej kopii aplikacji zostaje nietknięty.
- Komenda `get_audit_status`, store (`watchAudit`, `auditBanner`) i pasek `AuditBanner` między paskiem FAULT a zakładkami.

## Task Commits

1. **Task 1 (tracer): Nieudany zapis od pliku do paska w oknie** - `986e3eb` (test), `3dfc4c2` (feat)
2. **Task 2: Dopisywanie tylko do własnego pliku** - `8121032` (test), `4735dfa` (feat)

## RED i GREEN

Punkt wyjścia na `5e11eaf`: 180 testów Rust, 363 testy Vitest, wszystkie zielone.

**Zadanie 1, RED** (commit `986e3eb`, z rusztowaniem: typy, `status()`, puste `auditNotices`, `watchAudit` i pasek, żeby testy kompilowały się i padały na asercjach):

- Rust: 4 padły, 4 istniejące przeszły. `problem: None` zamiast `not_saving`; na dysku `["FIRST", "THIRD"]` zamiast trzech wpisów; `outage` 0 zamiast 1.
- Vitest: 12 padło, 12 przeszło. `expected -1 to be greater than 2997` (brak paska), mock `get_audit_status` oddawał `data: null`, `auditNotices` oddawało `[]`, `getAuditStatus` wołane 0 razy.

**Zadanie 1, GREEN:** 184 testy Rust, 377 testów Vitest (30 plików), build OK, svelte-check 0/0, fmt i clippy czyste. Po commicie `<verify>` uruchomiony drugi raz jako bramka tracera: PASS.

**Zadanie 2, RED** (commit `8121032`, z rusztowaniem: `open` na starym odczycie, nowe warianty, haki testowe na starym zapisie): 9 padło na asercjach, 9 przeszło (4 stare, 4 z zadania 1 i `first_run_creates_the_file_without_a_problem`, które pilnuje istniejącego zachowania). Padły m.in.: przyczyna `io` zamiast `changed`, `(0, true)` zamiast `(0, false)` dla katalogu w miejscu pliku, sklejone linie `UNREADABLE ...`, plik utworzony mimo zniknięcia.

**Zadanie 2, GREEN:** 18 testów `audit::`, 194 testy Rust, fmt i clippy `-D warnings` czyste, `cargo +1.88.0 check --all-targets --all-features` przechodzi.

Klasyfikatora `check tdd-red-evidence` nie uruchomiono (`tdd_mode` nie jest włączony); dowodem RED są powyższe liczby i asercje.

## Próby kontrolne

Każda na kopii `audit.rs`; po próbie plik przywrócony i porównany przez `cmp`.

| Próba | Test, który miał paść | Wynik |
|-------|-----------------------|-------|
| 1. Bez porównania końca pliku | `changed_file_is_left_alone` | padł (17/1) |
| 2. Tworzenie pliku przy każdym otwarciu | `vanished_file_is_not_created_again` | padł, razem z `each_new_failure_is_reported_once` (16/2) |
| 3. Bez przycięcia po błędzie i przed następną próbą | `half_written_line_is_cut_back` | padł, razem z `piece_that_could_not_be_cut_...` i `foreign_line_...` (15/3) |
| 4. Przycięcie po błędzie bez sprawdzenia | `foreign_line_between_check_and_failed_write_survives` | padł (17/1) |

## Decisions Made

- Przed zapisem koniec pliku sprawdza `piece_after_own_end` na uchwycie, którym potem idzie zapis. `cut_back` jest wołany tylko wtedy, gdy jest co uciąć, oraz po błędzie zapisu; sprawdza jeszcze raz przez własny uchwyt i jako jedyny zmienia długość pliku. Zwykły zapis nie wymaga więc prawa do zapisu poza dopisywaniem.
- Nazwy wewnętrzne dodane poza listą z planu: `open_for_append`, `write_line`, `piece_after_own_end`, `parse_lines`, `WriteFail::into_problem`; długość z prototypu (`good_len`) nazywa się `own_len`.

## Deviations from Plan

Rules 1-4 nie były potrzebne. Drobne różnice:

- Commity RED zawierają minimalne rusztowanie, bo testy Rust są w `audit.rs` i bez nowych typów się nie kompilują.
- Trzy istniejące testy `audit.rs` dostały ten sam katalog tymczasowy z `Drop` co nowe testy (zamiast `temp_log()` i ręcznego `remove_file`). Asercje bez zmian.
- `vanished_file_is_not_created_again` sprawdza dodatkowo, że plik utworzony, ale nigdy niezapisany, może powstać ponownie.
- `requirements-completed` przepisano z planu, jak każe szablon, ale AUDIT-01 i AUDIT-02 **nie są ukończone**: domykają je plany 03-02 i 03-03. `REQUIREMENTS.md` bez zmian.

## Known Stubs

Zamierzone, z planem, który je domyka (nie dopisane do rejestru `WINDOWS.md`):

| Miejsce | Co jest puste | Plan |
|---------|---------------|------|
| `src/shared/lib/auditText.ts` | `no_folder`, `folder`, `unreadable` i przerwa łańcucha nie dają tekstu, więc stan `unreadable` z zadania 2 **nie pokazuje jeszcze paska** | 03-03 |
| `src-tauri/src/audit.rs` | `break_line` zawsze `None` | 03-02 |

## Issues Encountered

None.

## Zauważone, nienaprawione (zakres planów 03-02 do 03-04)

- `verify_chain` nadal loguje ostrzeżenie przy każdym wywołaniu (widok Audit woła co 5 s).
- Błąd `app_data_dir` nie ustawia problemu: wpisy są tylko w pamięci i pasek się nie pokazuje (D-05).
- Błąd `create_dir_all` jest ignorowany: gdy w miejscu katalogu danych stoi plik, macOS pokaże `unreadable` zamiast stanu folderu (RESEARCH Pitfall 5).
- Nagłówek `audit.rs` i komentarz w `lib.rs` nadal obiecują za dużo (D-18).
- Obcy, urwany w pierwszych kilku bajtach wiersz (`{"id":"`) jest jednocześnie początkiem naszej linii, więc zostałby przycięty. Dotyczy najwyżej kilku bajtów niedokończonej linii innego procesu.

## Nie sprawdzono

- Kodu nie uruchomiono na Windows ani na Linuksie. Zmiana długości przez drugi uchwyt na Windows wynika ze źródeł std, nie z próby.
- Aplikacji nie uruchamiano: wygląd paska, `onMount` z `watchAudit()`, rejestracja komendy w działającym oknie (sprawdzona tylko grepem) i treść logów czekają na plan 03-04.
- Zostaje okno mikrosekund między sprawdzeniem końca pliku a zapisem albo przycięciem (Flagged assumptions w planie).

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- 03-02 może rozszerzać `open` i `AuditProblem`; testy otwierają dziennik przez wspólny pomocnik `open_log`.
- 03-03 dostaje pełny kształt stanu w TypeScript; `auditNotices` obsługuje na razie tylko `not_saving`.
- Zależności, `capabilities/`, `tauri.conf.json` i pliki lock bez zmian.

---
*Phase: 03-widoczne-awarie-dziennika-audytu*
*Completed: 2026-12-25*

## Self-Check: PASSED

Pliki utworzone przez plan i cztery commity zadań istnieją (`git merge-base --is-ancestor`).
