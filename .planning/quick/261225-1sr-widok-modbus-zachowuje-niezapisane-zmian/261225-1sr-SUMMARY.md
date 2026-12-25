---
phase: quick-261225-1sr
plan: 01
subsystem: ui
tags: [svelte, svelte-runes, vitest, modbus, unsaved-edits]

requires: []
provides:
  - "ModbusDraft: szkic formularza Modbus TCP, który przeładowuje się tylko po zmianie treści w backendzie"
  - "normalizeEntry() i defaultLength() przeniesione z widoku do modbusDraft.svelte.ts"
affects: []

actuals:
  tokens: 4683
  tasks: 1
  commits: 2
commits: 2
plan_head_before: a9dc2fec01746a775bf475a440238eb348387ad2
plan_head_after: 8f3490d6eecf296e6bd68cfae137de6c93039e21

tech-stack:
  added: []
  patterns: ["Szkic formularza porównuje treść z backendu z ostatnio widzianą, a nie tożsamość obiektu"]

key-files:
  created:
    - src/features/modbus/modbusDraft.svelte.ts
    - src/features/modbus/modbusDraft.test.ts
  modified:
    - src/features/modbus/ModbusConfigView.svelte

key-decisions:
  - "Port i mapa mają osobne efekty i osobne ostatnio widziane wartości"
  - "Po udanym Save map i Apply port widok ładuje wartość z backendu jawnie (loadMap, loadPort)"

requirements-completed: [QUICK-261225-1sr]

duration: 3min
completed: 2026-12-25
status: complete
---

# Quick 261225-1sr: widok Modbus zachowuje niezapisane zmiany

**Niezapisane reguły, tryb ochrony zapisu, identity fallback i wpisany port zostają w widoku Modbus TCP po akcjach serwera, także odrzuconych, a rzeczywista zmiana mapy lub portu w backendzie nadal trafia do widoku.**

## Zadania i commity

| Zadanie | Etap | Commit | Pliki |
| ------- | ---- | ------ | ----- |
| 1 | RED (testy) | `c447a1d` `test(261225-1sr): cover unsaved Modbus edits across server actions` | `modbusDraft.test.ts` |
| 1 | GREEN (poprawka) | `8f3490d` `fix(261225-1sr): keep unsaved Modbus edits across server actions` | `modbusDraft.svelte.ts`, `ModbusConfigView.svelte` |

## Co się zmieniło

- `ModbusDraft` trzyma `port`, `identity`, `writeMode` i `entries` oraz ostatnio widziany port i treść mapy (JSON).
- `syncPort()` i `syncMap()` przeładowują szkic tylko wtedy, gdy wartość z backendu różni się od ostatnio widzianej. Żadna metoda nie czyta pól `$state`, więc efekt nie zależy od szkicu.
- Widok ma dwa efekty zamiast jednego.
- `saveMap()` po sukcesie wywołuje `draft.loadMap(plc.modbusMap)`, a `applyPort()` wywołuje `draft.loadPort()`, gdy backend ma żądany port.
- Store, `api.ts`, kod Rust i wartości domyślne (127.0.0.1, serwer wyłączony, zapis wyłączony) bez zmian.

## Przebieg RED (przed poprawką)

`npx vitest run src/features/modbus/modbusDraft.test.ts`, gdy `syncPort` i `syncMap` przeładowywały zawsze (jak dotychczasowy widok): `Test Files 1 failed (1)`, `Tests 10 failed | 2 passed (12)`. Wszystkie porażki to `AssertionError`.

| Test | Asercja |
| ---- | ------- |
| `unsaved edits > stay after 'Allow SCADA writes'` | `expected { port: 5021, identity: true, …(2) } to deeply equal { port: 1502, identity: false, …(2) }` |
| `unsaved edits > stay after 'Enable Modbus'` | jak wyżej |
| `unsaved edits > stay after 'Disable Modbus'` | jak wyżej |
| `unsaved edits > stay after 'refused Allow SCADA writes'` | jak wyżej |
| `unsaved edits > stay after 'refused Enable Modbus'` | jak wyżej |
| `unsaved edits > stay after 'refused Apply port'` | jak wyżej |
| `unsaved edits > stay after 'refused Save map'` | jak wyżej |
| `a change on the backend > shows another map and keeps the typed port` | `expected { port: 5021, identity: false, …(2) } to deeply equal { port: 1502, identity: false, …(2) }` |
| `a change on the backend > shows another port and keeps the edited map` | `expected { port: 1600, identity: true, …(2) } to deeply equal { port: 1600, identity: false, …(2) }` |
| `after a successful action > shows the saved map, also when the backend answers with the old content` | `expected { port: 5021, identity: true, …(2) } to deeply equal { port: 1502, identity: true, …(2) }` |

Przeszły: `opening the view > shows the backend values` oraz `shows the port again after Apply port with the port that the server already has`.

## Weryfikacja po poprawce

- `modbusDraft.test.ts`: 12/12; całość Vitest: 191/191 w 18 plikach
- `npm run check`: 0 błędów, 0 ostrzeżeń
- `npm run build`: ok
- `cargo fmt --check`, `cargo clippy -D warnings`: ok; `cargo test --all-features`: 131 przeszło, 0 nieudanych
- Trzy `grep -cF` z kryteriów akceptacji: po 1
- `git diff --name-only a9dc2fe -- src src-tauri`: dokładnie trzy pliki z planu

Nie uruchamiałem `cargo audit`, `npm audit` ani `cargo llvm-cov` (zależności i Rust bez zmian).

**Niesprawdzone przez testy:** dwa efekty oraz `saveMap()` i `applyPort()` w widoku nie są wykonywane przez testy. Sprawdzenie w przeglądarce należy do orkiestratora (punkt 3 sekcji `<verification>` planu). Ja go nie robiłem.

Bramka tracer: automatyczna weryfikacja przeszła, zadań rozszerzających nie ma.

## Sprawdzenie w przeglądarce (orkiestrator, po poprawce)

Dev server Vite z atrapą backendu wstrzykniętą w stronę (stan serwera i mapy w pamięci, akcje udane i odmowne). Nie jest to uruchomienie w aplikacji Tauri.

- Przed poprawką (`a9dc2fe`, zwykły mock): po `Allow SCADA writes` nowa reguła znikała (1 → 0), a port wracał z 1502 na 5020.
- Po poprawce: odznaczony `WProt`, tryb `silent_drop`, wyłączony identity fallback i port 1502 przetrwały `Allow SCADA writes` (włączenie i wyłączenie), `Enable`, `Disable`, odmówione `Enable` i odmówione `Save map`.
- `Apply port` ustawił 1502 w atrapie, a `Save map` wysłał regułę z `is_write_protected: false`.
- Mapa zmieniona po stronie atrapy (pojawienie się `DO_BITS`) odświeżyła widok. Konsola bez błędów.

## Odstępstwa od planu

W kodzie brak: plan wykonany zgodnie z opisem.

Uwagi do przebiegu:

- Pierwsze uruchomienie pełnej weryfikacji po zmianie widoku nie przeszło: `svelte-check` zgłosił 3 błędy, bo przy podmianie dwóch atrybutów zniknęła spacja za `}`. Poprawiłem przed commitem, a całe polecenie uruchomiłem ponownie.
- Strażnik przed commitem z protokołu wykonawcy dopuszcza w powiązanym worktree bez trybu sekwencyjnego tylko gałęzie `agent-*`. Orkiestrator zlecił tryb sekwencyjny na `claude/sharp-lichterman-bd0773`, więc commity są na tej gałęzi. Nic nie zostało wypchnięte ani scalone.

## Poza zakresem tego zadania

- Opuszczenie widoku Modbus TCP nadal odrzuca niezapisane zmiany, bo `src/app/App.svelte` odmontowuje komponent.
- Przy pustym polu portu `Apply port` wysyła 5020, a nie bieżący port serwera. Tak było wcześniej i nie zmieniałem tego. Test z `null` wywołuje `setModbusPort(5021)` bezpośrednio, więc sprawdza `loadPort`, a nie tę ścieżkę widoku.

## Known Stubs

Brak.

## Self-Check: PASSED

- FOUND: `src/features/modbus/modbusDraft.svelte.ts`, `src/features/modbus/modbusDraft.test.ts`, `src/features/modbus/ModbusConfigView.svelte`
- FOUND: `c447a1d`, `8f3490d` (oba są przodkami `HEAD`)
