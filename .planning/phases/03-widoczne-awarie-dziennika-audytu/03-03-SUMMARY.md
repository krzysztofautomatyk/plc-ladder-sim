---
phase: 03-widoczne-awarie-dziennika-audytu
plan: 03
subsystem: ui
tags: [svelte, audit-log, banner, badges, export, polling, vitest]

requires:
  - phase: 03-01
    provides: get_audit_status, pasek AuditBanner, odpytywanie co 1 s
  - phase: 03-02
    provides: stany no_folder, folder, unreadable i break_line
provides:
  - teksty wszystkich stanów dziennika w auditText.ts (pasek, widok, badge, eksport)
  - przycisk Hide, ukrywający rodzaje problemów do końca sesji
  - widok Audit trail ze stanem dziennika zamiast verify_audit_chain
  - komunikat eksportu ze stanu pobranego po eksporcie
affects: [03-04]

actuals:
  tokens: 13199
  tasks: 2
  commits: 5
commits: 5
plan_head_before: db8c5157d852178314c7f6348792eb539fe74b98
plan_head_after: 706f1851315011f53bdc3c8e21ddd869165a63c7

tech-stack:
  added: []
  patterns:
    - "Teksty stanów jako czyste funkcje; komponenty tylko je rysują"
    - "Świeży stan na żądanie: refreshAudit czeka na trwające zapytanie i wysyła własne"
    - "Klucz ukrycia awarii zapisu niesie numer awarii, więc nic nie trzeba kasować po powrocie"

key-files:
  created:
    - src/features/audit/AuditNoticeBlock.svelte
    - src/features/audit/AuditPanel.test.ts
  modified:
    - src/shared/lib/auditText.ts
    - src/shared/lib/auditText.test.ts
    - src/shared/stores/plc.svelte.ts
    - src/shared/stores/plc.audit.test.ts
    - src/features/audit/AuditBanner.svelte
    - src/features/audit/AuditBanner.test.ts
    - src/features/audit/AuditPanel.svelte
    - src/app/App.svelte
    - src/app/app.css

key-decisions:
  - "Widok Audit trail ma jeden element główny: reguła .tia-center-body > * dawała każdemu z nich równy udział wysokości"
  - "Zielony badge powstaje w jednym miejscu (auditBadges): stan znany, bez problemu i bez przerwy"
  - "Raport z chain_valid false przy stanie bez przerwy daje tekst o nieznanym stanie, nigdy o zdanym sprawdzeniu"

requirements-completed: []

coverage:
  - id: D1
    description: "Pasek pokazuje każdy stan własnym tekstem, przy dwóch problemach jeden według kolejności N, F, U, W, D"
    requirement: AUDIT-03
    verification:
      - kind: unit
        ref: "src/shared/lib/auditText.test.ts"
        status: pass
      - kind: unit
        ref: "src/features/audit/AuditBanner.test.ts"
        status: pass
    human_judgment: true
    rationale: "Układ w oknie 1024x700 (długa ścieżka, oba paski) to pozycje backstop z planu; sprawdza je plan 03-04"
  - id: D2
    description: "Hide ukrywa aktywne rodzaje problemów; nowy rodzaj lub nowa awaria zapisu pokazuje pasek ponownie"
    requirement: AUDIT-01
    verification:
      - kind: unit
        ref: "src/shared/stores/plc.audit.test.ts#hiding the banner"
        status: pass
      - kind: unit
        ref: "src/features/audit/AuditBanner.test.ts#Hide in the audit warning"
        status: pass
    human_judgment: true
    rationale: "Kliknięcia, Enter/Space i przejścia fokusu na aktywną zakładkę testy w node nie sprawdzają"
  - id: D3
    description: "Widok Audit trail pokazuje badge, linię o sprawdzonym pliku albo bloki problemów z tego samego stanu co pasek"
    requirement: AUDIT-02
    verification:
      - kind: unit
        ref: "src/features/audit/AuditPanel.test.ts"
        status: pass
      - kind: unit
        ref: "src/shared/lib/auditText.test.ts#auditBadges"
        status: pass
    human_judgment: true
    rationale: "Zakaz zielonego wyniku ma weryfikację 'judgment'; wygląd, onMount i Refresh sprawdza dopiero prawdziwe okno"
  - id: D4
    description: "Refresh i eksport pokazują stan pobrany po ich wywołaniu, przy jednym żądaniu naraz"
    verification:
      - kind: unit
        ref: "src/shared/stores/plc.audit.test.ts#refreshAudit"
        status: pass
      - kind: unit
        ref: "src/shared/stores/plc.audit.test.ts#exportAudit"
        status: pass
      - kind: unit
        ref: "src/shared/lib/auditText.test.ts#auditExportText"
        status: pass
    human_judgment: false

duration: 5min
completed: 2026-12-25
status: complete
---

# Phase 3 Plan 03: Teksty stanów dziennika w oknie Summary

**Pasek, widok Audit trail i komunikat po eksporcie mówią o dzienniku to samo, pasek da się ukryć, a `CHECK PASSED` pojawia się tylko przy znanym stanie bez problemu.**

## Performance

- **Duration:** ok. 5 min od zapisu czasu startu (lektura plików przed nim nie jest liczona)
- **Started:** 2026-12-25T08:31:54Z
- **Completed:** 2026-12-25T08:36:37Z
- **Tasks:** 2
- **Files modified:** 11

## Accomplishments

- `auditNotices` obsługuje stany N, F, U, W i D z tekstami przepisanymi z UI-SPEC. Przy awarii zapisu i przerwie pasek dodaje zdanie o numerze linii.
- `Hide` ukrywa w pamięci klucze `no_folder`, `unreadable`, `chain` i `write:{outage}`. Po kliknięciu `App` przenosi fokus na aktywną zakładkę.
- Widok Audit trail nie pyta już o `verify_audit_chain`. Badge i opis biorą `plc.auditStatus` i `plc.auditUnknown`.
- `refreshAudit` i `exportAudit` dają stan pobrany po wywołaniu, także gdy trwa odpytywanie.

## Task Commits

1. **Task 1: Teksty wszystkich stanów w pasku i ukrywanie paska** - `aada541` (test), `4b1a424` (feat)
2. **Task 2: Widok Audit trail i eksport mówią prawdę o pliku** - `cb40271` (test), `cb6aeb1` (feat), `706f185` (fix)

## RED i GREEN

Commity testowe zawierają puste zaślepki, żeby testy padały na asercjach, a nie na `is not a function`.

**Zadanie 1, RED:** 22 padają, 17 przechodzi. Między innymi: `expected [] to deeply equal [ { …(3) } ]` dla stanów U, D, F i N, `expected [] to deeply equal [ 'write:1', 'chain' ]` dla kluczy, `expected '</div> ' to contain 'Audit log: the hash chain breaks at l…'` w oknie, `plc.auditBanner` niepuste po ukryciu.

**Zadanie 1, GREEN:** 39 testów w trzech plikach, `PASEK-OK`, build OK, 403 testy Vitest (30 plików), svelte-check 0/0.

**Zadanie 2, RED:** 47 padają, 39 przechodzi. Między innymi: brak badge'y w widoku (`expected [] to deeply equal [ [ 'CHECK PASSED', 'tia-badge run' ] ]`), pusty tekst eksportu, `expected "vi.fn()" to be called 2 times, but got 1 times` dla `refreshAudit`.

**Zadanie 2, GREEN:** 86 testów w czterech plikach, `WIDOK-OK`, build OK, 450 testów Vitest (31 plików), svelte-check 0/0. Po poprawce `706f185` te same trzy sprawdzenia powtórzone: tak samo zielone.

Klasyfikatora `check tdd-red-evidence` nie uruchomiono (`tdd_mode` nie jest włączony).

## Próby kontrolne

Każda na kodzie po `cb6aeb1`, z czterema plikami testów zadania 2; po próbie pliki przywrócone z kopii, `cmp` i `git diff` czyste.

| Próba | Wynik | Co padło |
|-------|-------|----------|
| 1. Zielony badge także przy `auditUnknown` | 5 padło, 81 przeszło | trzy testy `STATE UNKNOWN` w `auditBadges`, dwa w widoku |
| 2. Komunikat eksportu ze stanu sprzed eksportu | 1 padł, 85 przeszło | `takes the message from a state asked for after the export` |
| 3. Jeden klucz `write` bez numeru awarii | 4 padły, 82 przeszły | `shows a new failure even when the window saw no recovery`, trzy testy kluczy |
| 4. `refreshAudit` oddaje żądanie już trwające | 3 padły, 83 przeszły | dwa testy `refreshAudit` i test eksportu |
| 5. Zielony badge przy samym `break_line` | 2 padły, 84 przeszły | `describes a broken chain`, `shows what it knows 'for a break'` |

## Decisions Made

- `auditExportText` przyjmuje cały wynik eksportu, więc obejmuje też wiersz o nieudanym eksporcie. `status` równy `null` znaczy stan nieznany.
- Linie tylko dla widoku są w polu `AuditNotice.viewLines`; pasek go nie rysuje.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Widok Audit trail dostał jeden element główny**
- **Found during:** Task 2
- **Issue:** `AuditPanel` miał kilka elementów głównych, a `.tia-center-body > *` daje każdemu `flex: 1` i `overflow: auto`. Nowe bloki opisu dostałyby równe części wysokości i byłyby przycięte.
- **Fix:** `<div class="audit-view">` wokół całości. Skutek uboczny: nagłówek widoku ma teraz wysokość z treści. Wynika to z CSS; w oknie tego nie oglądano.
- **Files modified:** src/features/audit/AuditPanel.svelte
- **Committed in:** `cb6aeb1`

**2. [Rule 1 - Bug] Fałszywy błąd pobierania w trybie przeglądarkowym**
- **Found during:** po Task 2, przy sprawdzaniu mocka
- **Issue:** mock oddaje dla `get_audit_entries` `{ ok: true, data: null }`, więc widok pokazywał `Audit entries not loaded. Press Refresh.`
- **Fix:** błędem jest tylko `ok: false`.
- **Files modified:** src/features/audit/AuditPanel.svelte
- **Verification:** build, Vitest i svelte-check; samego zachowania test nie obejmuje, bo `onMount` nie działa w `svelte/server`
- **Committed in:** `706f185`

### Drobne różnice

- Trzy akapity pod nagłówkiem (sprawdzony plik, komunikat eksportu, błąd pobierania) mają wspólną klasę `.audit-line` zamiast stylu w linii; wypełnienie 8px 16px.
- `role="status"` ma stale obecny kontener wokół akapitu z komunikatem, jak w pasku, żeby pojawienie się tekstu było ogłaszane.
- Testy W z planu 03-01 oczekują teraz także `viewLines`.
- Bez tekstu błędu komunikaty o nieudanym eksporcie i pobieraniu nie mają nawiasu.

---

**Total deviations:** 2 auto-fixed (1 blocking, 1 bug).
**Impact on plan:** zakres bez zmian; `api.ts`, `src-tauri/`, `src/features/ladder/` i pliki lock bez zmian.

## Issues Encountered

None.

## Zauważone, nienaprawione

- W trybie przeglądarkowym `Export report` pokazuje `Report not exported. Press Export report again.`, bo mock nie ma raportu (wcześniej `export failed`).
- `api.verifyAudit` i komenda `verify_audit_chain` nie mają już użytkownika w oknie (tak każe plan).

## Nie sprawdzono

- Aplikacji ani serwera deweloperskiego nie uruchamiano.
- Układu w oknie 1024x700 (oba paski, długa ścieżka, `Hide`, dwa badge'e) i ruchu fokusu po `Hide` testy w `node` nie sprawdzają; robi to plan 03-04.
- Bez prawdziwego okna zostają też: kliknięcie `Refresh` i `Export report`, pobranie pliku, odświeżanie wpisów co 5 s, akapit o błędzie pobierania i obwódka fokusu.
- Rust się nie zmienił i nie był uruchamiany.

## Known Stubs

Brak.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- 03-04 może sprawdzać w prawdziwym oknie: oba paski przy 1024x700, fokus po `Hide`, widok Audit trail w stanach U i D, eksport i logi.
- AUDIT-01, AUDIT-02 i AUDIT-03 nie są oznaczone jako ukończone; `REQUIREMENTS.md` bez zmian.

---
*Phase: 03-widoczne-awarie-dziennika-audytu*
*Completed: 2026-12-25*

## Self-Check: PASSED

Utworzone pliki i pięć commitów zadań istnieją (`git merge-base --is-ancestor`).
