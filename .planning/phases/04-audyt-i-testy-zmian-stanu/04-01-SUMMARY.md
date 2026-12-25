---
phase: 04-audyt-i-testy-zmian-stanu
plan: "01"
subsystem: audit
tags: [rust, tauri, mock-runtime, audit-trail, symbols, svelte]

requires:
  - phase: 03-widoczne-awarie-dziennika-audytu
    provides: "AuditTrail::record, który przy awarii zapisu nie blokuje operacji (D-01 fazy 3)"
provides:
  - "Wpisy SET_COIL, SET_HOLDING, SET_MEMORY_BIT, SET_MEMORY_WORD, UPSERT_SYMBOL, REMOVE_SYMBOL i CLEAR_LOGS"
  - "SET_SYMBOLS z listą dodanych, usuniętych i zmienionych tagów"
  - "Kolumna Actor w widoku Audit trail"
  - "commands/tests.rs: app, entries i fingerprint na prawdziwym AppState (mock_app)"
  - "address_text jako jedno miejsce z przedrostkami adresów"
affects: [04-02, 04-03, 04-04]

actuals:
  tokens: 8534
  tasks: 2
  commits: 4
plan_head_before: 9969c898bb0f77860364346959142ae1df4a002d
plan_head_after: 36ebb4ff12834f5d317b75c52850b899af5fcef6

tech-stack:
  added: ["cecha test pakietu tauri, tylko w [dev-dependencies]"]
  patterns:
    - "Testy komend wołają funkcje z commands.rs na AppState w mock_app(), bez AuditTrail::open"
    - "Test porównuje całą listę wpisów (autor, akcja, szczegóły), a przy odmowie także fingerprint stanu"

key-files:
  created:
    - src-tauri/src/commands/tests.rs
  modified:
    - src-tauri/Cargo.toml
    - src-tauri/src/commands.rs
    - src-tauri/src/plc/symbols.rs
    - src-tauri/src/logbuf.rs
    - src/features/audit/AuditPanel.svelte
    - src/features/audit/AuditPanel.test.ts

key-decisions:
  - "REMOVE_SYMBOL ma ograniczoną listę bez nawiasów, więc dla jednego tagu wygląda jak UPSERT_SYMBOL: Motor_Run Q0"
  - "Wpisy wymuszeń i SET_DISCRETE biorą przedrostki z address_text; teksty się nie zmieniły. Kompilator zostaje przy własnym mapowaniu, bo faza nie zmienia compiler.rs"
  - "Opis różnicy powstaje z tabeli zwróconej przez replace i tabeli przekazanej, więc dwa zapisy nie opiszą tej samej różnicy"

patterns-established:
  - "Nowa komenda zmieniająca stan: record w gałęzi powodzenia, po zmianie; odmowa bez wpisu"

requirements-completed: []  # AUDIT-04, TEST-01, TEST-02 i TEST-03 domykają plany 04-03 i 04-04

coverage:
  - id: D1
    description: "Udane wymuszenie Q, R, M i MR zostawia wpis operatora z adresem i wartością, a odmowa nie zostawia nic"
    requirement: "AUDIT-04"
    verification:
      - kind: unit
        ref: "cargo test --lib commands::tests (set_coil/set_holding_register/set_memory_bit/set_memory_word: _is_recorded i _refusal_changes_nothing)"
        status: pass
    human_judgment: false
  - id: D2
    description: "Zmiany tagów (SET_SYMBOLS, UPSERT_SYMBOL, REMOVE_SYMBOL) są czytelne w dzienniku i mają granice długości"
    requirement: "AUDIT-04"
    verification:
      - kind: unit
        ref: "cargo test --lib plc::symbols::tests oraz commands::tests (set_symbols_is_recorded, upsert_symbol_is_recorded, remove_symbol_is_recorded, remove_symbol_refusal_changes_nothing)"
        status: pass
    human_judgment: false
  - id: D3
    description: "Wyczyszczenie logów zostawia wpis CLEAR_LOGS z liczbą usuniętych linii"
    requirement: "AUDIT-04"
    verification:
      - kind: unit
        ref: "cargo test --lib commands::tests::clear_logs_is_recorded"
        status: pass
    human_judgment: true
    rationale: "Kolejność (wpis po czyszczeniu, linia zostaje w widoku Logs) nie jest sprawdzona testem, bo testy nie mają subskrybenta tracing. Sprawdza ją plan 04-04 w oknie."
  - id: D4
    description: "Tabela Audit trail pokazuje autora wpisu w kolumnie Actor między Time a Action"
    requirement: "AUDIT-04"
    verification:
      - kind: unit
        ref: "src/features/audit/AuditPanel.test.ts#lists who acted between the time and the action"
        status: pass
    human_judgment: true
    rationale: "Test widzi tylko nagłówki. Wiersze z autorem i układ przy 1024x700 sprawdza plan 04-04 w oknie."

duration: 7min
completed: 2026-12-25
status: complete
---

# Phase 4 Plan 01: Wpisy audytu dla wymuszeń, tagów i czyszczenia logów Summary

**Osiem komend zostawia czytelny wpis autora `operator`, widok Audit trail pokazuje autora, a testy komend działają na prawdziwym `AppState` bez pliku dziennika.**

## Performance

- **Duration:** około 7 min
- **Started:** 2026-12-25T14:11:34Z
- **Completed:** 2026-12-25T14:18Z
- **Tasks:** 2
- **Files modified:** 8 (1 nowy)

## Accomplishments

- `set_coil`, `set_holding_register`, `set_memory_bit` i `set_memory_word` zapisują wpis także wtedy, gdy wartość się nie zmienia.
- `SET_SYMBOLS` wymienia dodane, usunięte i zmienione tagi: najwyżej 10 na listę, nazwa najwyżej 40 znaków i `...`.
- `remove_symbol` dla nieznanego `id` zwraca `no tag with id "x"` i nie zostawia wpisu.
- `clear_logs` czyści bufor, a potem zapisuje `removed=N`.
- `commands/tests.rs` daje pomocniki `app`, `entries` i `fingerprint` dla planów 04-02 i 04-03.

## Task Commits

1. **Task 1 (tracer):** `3992a66` (test, RED), `45f399f` (feat, GREEN)
2. **Task 2:** `182b5ef` (test, RED), `36ebb4f` (feat, GREEN)

## RED i GREEN

| Etap | Wynik |
|------|-------|
| Task 1 RED, Vitest (`AuditPanel.test.ts`) | 1 nieudany, 10 przeszło; nagłówki bez `Actor` |
| Task 1 RED, `cargo test commands::` | 5 nieudanych, 5 przeszło; cztery `*_is_recorded` z pustą listą wpisów, test awarii zapisu z `FIRST` jako ostatnim wpisem |
| Task 1 GREEN | 217 testów Rust, 466 Vitest |
| Task 2 RED, `cargo test --lib` | 10 nieudanych, 217 przeszło |
| Task 2 GREEN | 227 testów Rust, 466 Vitest, svelte-check 0/0 |

Asercje RED zadania 2: `describe_changes` i `describe_tag` zwracały `""`, `SET_SYMBOLS` miał `count=12`, `UPSERT_SYMBOL`, `REMOVE_SYMBOL` i `CLEAR_LOGS` dawały pustą listę wpisów, a `remove_symbol("x")` odpowiadał `ok`.

Testy odmów czterech wymuszeń przeszły już w RED, bo opisują dotychczasowe zachowanie, które miało zostać. Commit `182b5ef` zawiera puste zaślepki `describe_tag` i `describe_changes`, żeby testy się kompilowały; sam ten commit nie przechodzi `clippy -D warnings` (nieużywane funkcje).

## Próby kontrolne

Na `commands.rs` przed commitem zadania 1, przywrócone z zapisanej kopii (`cmp` i `git diff --stat` zgodne):

| Mutacja | Wynik |
|---------|-------|
| usunięty `record` z `set_coil` | `set_coil_is_recorded` i `failed_audit_write_does_not_change_the_answer` nie przechodzą (8/2) |
| dodany `record` w gałęzi błędu `set_coil` | `set_coil_refusal_changes_nothing` nie przechodzi (9/1) |

## Kontrole

- Wszystkie polecenia `<verify>` obu zadań uruchomione dosłownie, po kolei: `TESTY-OK` (oba), `PANEL-OK`, `CECHA-OK`, `FRONTEND-OK`, fmt, clippy i `cargo test --all-features` zielone.
- Bramka tracera: tryb `end-of-phase`, samo `<automated>`; po commicie `45f399f` całe `<verify>` przeszło ponownie.
- `Cargo.lock`, `audit.rs`, `lib.rs`, `types.ts` i `api.ts` bez zmian.
- Obciążenie maszyny było wysokie (load 12-33, inna praca w tle). Żaden test nie padł z tego powodu.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Przedrostki adresów także w compiler.rs i w set_discrete_input**
- **Found during:** Task 2, sprawdzanie kryterium "przedrostki w jednym miejscu"
- **Issue:** `bit_address_label` w `compiler.rs` miał własne mapowanie jeszcze przed planem, a wpisy wymuszeń w `commands.rs` miały przedrostki w tekście.
- **Fix:** oba miejsca używają `address_text`. `compiler.rs` nie był na liście `files_modified`.
- **Verification:** testy kompilatora zielone; tekst `SET_DISCRETE` `I7=true` sprawdzony tymczasowym testem, który potem usunąłem (stały test daje plan 04-03).
- **Committed in:** `36ebb4f`
- **Cofnięte w `compiler.rs` po przeglądzie:** zakres fazy (`GRANICE-OK` w planie 04-04) nie obejmuje kompilatora, a zmiana dawała zależność w kółko między `compiler.rs` i `symbols.rs`. Kryterium planu "przedrostki w jednym miejscu" jest więc spełnione poza kompilatorem: `bit_address_label` ma nadal własne mapowanie, takie jak przed fazą. Po cofnięciu fmt i clippy są czyste, a `cargo test` daje 227 zaliczonych.

**2. [Rule 1 - Bug] Poprawki testów pod clippy**
- **Found during:** Task 1
- **Issue:** `cloned_ref_to_slice_refs` w czterech asercjach nowych testów.
- **Fix:** `std::slice::from_ref`; asercje sprawdzają to samo.
- **Committed in:** `45f399f`

---

**Total deviations:** 2 (1 blocking, 1 bug w testach)
**Impact on plan:** Bez rozszerzenia zakresu. Nazwy akcji i teksty szczegółów są zgodne z planem.

## Zauważone, nie poprawione

- Domyślne komentarze mapy w `modbus_map.rs` (`I{i} → DI{i} (RO)` i podobne) mają przedrostki w zwykłym tekście. To opisy, nie zapis adresu, więc zostały.
- Przy powtórzonym `id` parowanie po kolei sprawia, że usunięcie pierwszego z dwóch różnych wierszy wygląda jak `changed=1 removed=1`. Okno nie tworzy powtórzonych `id`.
- `upsert_symbol` może zastąpić tag o tej samej nazwie i innym `id`; wpis podaje tylko zapisany tag (zgodnie z D-02).

## Nie sprawdzone

- Wiersze z kolumną `Actor` i układ w prawdziwym oknie (plan 04-04).
- Linia o wyczyszczeniu w widoku Logs (plan 04-04).
- `cargo llvm-cov` z cechą `test` oraz Linux i Windows (dopiero CI po wysłaniu gałęzi).

## Known Stubs

Brak.

## Issues Encountered

None.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

Plany 04-02 i 04-03 mogą korzystać z `app`, `entries`, `fingerprint` i `address_text`. Blokad brak.

## Self-Check: PASSED

Wszystkie wymienione pliki istnieją, a commity `3992a66`, `45f399f`, `182b5ef` i `36ebb4f` są w historii gałęzi.

---
*Phase: 04-audyt-i-testy-zmian-stanu*
*Completed: 2026-12-25*
