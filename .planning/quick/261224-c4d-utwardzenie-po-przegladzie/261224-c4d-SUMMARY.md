---
phase: quick-261224-c4d
plan: 01
subsystem: frontend
tags: [ipc, mock, a11y, vitest, mutation-testing, docs]
requires: []
provides:
  - "api.invoke() wybiera mock albo IPC przez isTauri(), nigdy po treści błędu"
  - "Testy store, które wykrywają włączenie, start i zatrzymanie Modbus (także opóźnione)"
  - "Wybór gałęzi OR i równoległej z klawiatury (.branch-sel)"
  - "npm run check kończy się błędem przy ostrzeżeniu"
affects: [modbus, ladder-editor, ci]
tech-stack:
  added: []
  patterns: ["dowód mutacyjny na czystej kopii z git archive"]
key-files:
  created:
    - src/shared/lib/api.test.ts
    - src/shared/stores/plc.modbus.test.ts
  modified:
    - src/shared/lib/api.ts
    - src/features/ladder/components/LadderNetwork.svelte
    - src/features/ladder/components/LadderElementHost.svelte
    - src/features/ladder/components/ElementPropertiesDialog.svelte
    - src/features/watch/WatchPanel.svelte
    - package.json
    - src-tauri/src/lib.rs
    - README.md
    - docs/SETUP.md
    - .planning/PROJECT.md
    - .planning/STATE.md
decisions:
  - "Wykonawca nie commitował (asercja HEAD #3819 na main); commity utworzył orkiestrator, bo zadanie przewiduje commity w tym folderze"
requirements: [QUICK-261224-c4d]
status: complete
actuals:
  tokens: 3800
  tasks: 3
  commits: 6
commits: 6
plan_head_before: d6e8725f026d9c6cebad106352e388f8f6a67808
plan_head_after: 2f8cc12
metrics:
  completed: 2026-12-24
---

# Quick Task 261224-c4d: Utwardzenie po przeglądzie - Summary

Mock działa tylko poza Tauri, gałęzie można wybierać z klawiatury, ostrzeżenie `svelte-check` zatrzymuje CI, a testy store wykrywają wszystkie mutacje M1-M8.

## Commity

Wykonawca ich nie utworzył: jego asercja HEAD (#3819) odmawia commitów na `main`. Utworzył je orkiestrator, po jawnych ścieżkach, bez zmiany `.planning/config.json` i bez pusha.

| Commit | Treść |
|--------|-------|
| `6f3a83b` | test: mock or IPC by environment (RED) |
| `c22ec73` | fix: choose the mock backend by environment |
| `cc404ac` | test: Modbus side effects |
| `2577ac3` | feat: keyboard branch selection |
| `7eccfd3` | chore: dead suppressions, fail on warnings |
| `2f8cc12` | docs: stale startup and environment notes |

## Co się zmieniło

- `api.ts`: `isTauri()` sprawdzane przed `invoke()`; `catch` tylko zamienia wyjątek na `{ ok: false, error }`.
- `LadderNetwork.svelte`: przycisk `.branch-sel` z `aria-pressed` i `aria-label` w każdym wierszu gałęzi; `.branch-rm` widoczny także przy fokusie z klawiatury.
- Wyciszenia a11y: zostało 8 żywych kodów, każdy z powodem; martwe usunięte.
- `package.json`: `check` ma `--fail-on-warnings`.
- Opisy w `README.md`, `docs/SETUP.md`, komentarz w `lib.rs`, `PROJECT.md` i `STATE.md` zgadzają się ze stanem faktycznym.

## Dowód mutacyjny M1-M8

Mutacje szły tylko na czystych kopiach. Liczby to nieudane przypadki z 29. Kolumna `d6e8725` to store z planu, kolumna `f859f95` to store po commitach drugiej sesji.

| Mutacja | Grupy, które padły | `d6e8725` | `f859f95` |
|---------|--------------------|-----------|-----------|
| M1 `startModbus()` w pięciu ścieżkach | pięć grup ścieżek (Demo ok i błąd, import ok, błąd z poprawnym i niepoprawnym JSON) | 20 | 20 |
| M2 `setModbusWriteEnabled(true)` w pięciu ścieżkach | pięć grup ścieżek | 20 | 20 |
| M3 `stopModbus()` w `init()` | cold start | 4 | 4 |
| M4 `startModbus()` po 1500 ms w `init()` i ścieżkach | cold start i pięć grup ścieżek | 24 | 24 |
| M5 to samo opóźnienie po zapisie mapy | cold start, Water Tank load | 9 | 5 |
| M6 `startModbus()` w obietnicy bez `await` (miejsca M4) | cold start i pięć grup ścieżek | 24 | 24 |
| M7 to samo w miejscu M5 | cold start, Water Tank load | 9 | 5 |
| M8 `writes ON` w komunikacie błędu mapy | Water Tank load (test odrzuconej mapy) | 1 | 1 |

W `f859f95` M5 i M7 padają rzadziej, bo mapa jest tam zapisywana tylko przy wyłączonym zapisie.

## Weryfikacja

Pełny przebieg na wspólnym drzewie (HEAD `f859f95` plus zmiany tego zadania), wszystkie z kodem 0:

| Kontrola | Wynik |
|----------|-------|
| `npm run build` | ok |
| `npm run test` | 15 plików, 163 testy |
| `npm run check` | 0 błędów, 0 ostrzeżeń |
| `cargo fmt --all -- --check` | ok |
| `cargo clippy --all-targets --all-features -- -D warnings` | ok |
| `cargo test --all-features` | 116 testów, 0 nieudanych |

- RED przed poprawką `api.ts`: 4 nieudane, 4 zielone, wszystkie porażki na asercjach. Ostateczna wersja testu na `api.ts` z HEAD daje to samo.
- Skrypt porównujący wyciszenia z ostrzeżeniami kompilatora: `suppressed: 8`, `dead: []`, `open: []`.
- Kryteria `grep` z zadań 1-3 są spełnione; `git diff d6e8725 -- src-tauri/src/lib.rs` pokazuje tylko komentarz.
- Kryteriów o `git log` (commit RED przed poprawką) nie da się sprawdzić przed utworzeniem commitów.

## Deviations from Plan

1. **Commity przez orkiestratora.** Opisane wyżej.
2. **Mutacje wstawiane skryptem, nie narzędziem Edit.** Skrypt w katalogu scratchpad sprawdzał, że każda kotwica występuje dokładnie raz, pisał tylko do kopii i przywracał plik po rundach.
3. **[Rule 1 - Bug] Błąd typu w nowym `api.test.ts`.** `svelte-check` odrzucił typ mocka `console.warn`; poprawiłem i powtórzyłem RED.
4. **Dodatkowa runda mutacji na `f859f95`**, bo druga sesja zmieniła store w trakcie zadania.

## Sprawdzenia orkiestratora po wykonaniu

- Wszystkie sześć kontroli na HEAD `2f8cc12`: kod 0 (163 testy frontendu, 116 testów Rust, `check` 0/0).
- Mutacje powtórzone wyrywkowo na kopii: `loadDemo` włącza zapis, import startuje Modbus, `stopModbus()` w `init()`, opóźniony `startModbus`, `writes ON` przy błędzie mapy. Każda wywraca testy.
- Przeglądarka (`npm run dev`): start z `MB OFF :5020 · writes OFF`; widoki z drzewa projektu, RUN, STOP, Reset I/O i Demo bez błędów w konsoli.
- Klawiatura: Tab pokazuje przycisk z obrysem, Enter (OR) i Spacja (równoległa) wybierają gałąź, `1` wstawia styk do gałęzi OR; kliknięcie myszą w wiersz też wybiera.
- Prawdziwa aplikacja (`npm run tauri:dev -- --features dev-mcp`): `window.isTauri === true`, hash programu `bfba235db3ff` (nie `mock`), start z `MB OFF :5020 · writes OFF`, port 5020 nie nasłuchuje, 13 przycisków `.branch-sel` w oknie. Klawiatury w oknie aplikacji (WebKit) nie sprawdzano, tylko w przeglądarce.

## Known Stubs

Brak.

## Self-Check: PASSED

Oba nowe pliki testów i wszystkie zmienione pliki są w sześciu commitach powyżej.
