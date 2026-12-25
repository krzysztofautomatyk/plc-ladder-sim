---
phase: quick-261225-2q7
verified: 2026-12-25T03:22:50Z
status: human_needed
score: 8/10 must-haves verified
covered_files:
  - ".planning/ROADMAP.md"
  - ".planning/quick/261225-2q7-ochrona-niezapisanych-edycji-przed-nieza/261225-2q7-PLAN.md"
  - ".planning/quick/261225-2q7-ochrona-niezapisanych-edycji-przed-nieza/261225-2q7-SUMMARY.md"
  - "docs/ARCHITECTURE.md"
  - "docs/MODBUS.md"
  - "src-tauri/src/close_guard.rs"
  - "src-tauri/src/commands.rs"
  - "src-tauri/src/lib.rs"
  - "src/app/App.svelte"
  - "src/app/UnsavedChangesDialog.svelte"
  - "src/app/UnsavedChangesDialog.test.ts"
  - "src/app/closeGuard.test.ts"
  - "src/app/closeGuard.ts"
  - "src/features/memory/MemoryAllocationView.svelte"
  - "src/features/memory/allocationDraft.svelte.ts"
  - "src/features/memory/allocationDraft.test.ts"
  - "src/features/modbus/modbusDraft.svelte.ts"
  - "src/features/modbus/modbusDraft.test.ts"
  - "src/features/symbols/SymbolTableView.svelte"
  - "src/features/symbols/symbolDraft.svelte.ts"
  - "src/features/symbols/symbolDraft.test.ts"
  - "src/shared/lib/api.ts"
  - "src/shared/stores/plc.svelte.ts"
  - "src/shared/stores/plc.unsaved.test.ts"
  - "src/shared/stores/unsaved.svelte.ts"
  - "src/shared/stores/unsaved.test.ts"
covered_digest: "v4:sha256:47a196e773aaff9b5640c830ea1d8fb1854a431349ef253cdcb16a2bae4f330b"
behavior_unverified: 2
overrides_applied: 0
behavior_unverified_items:
  - truth: "Zamknięcie okna i ⌘Q przy niezapisanych edycjach pokazują pytanie; bez niezapisanych edycji okno zamyka się od razu"
    test: "Z niezapisaną edycją nacisnąć fizycznie ⌘Q, ⌘W i kliknąć X; potem to samo bez edycji"
    expected: "Z edycją: pytanie, okno zostaje. Bez edycji: aplikacja kończy się od razu"
    why_human: "Żądania wysyłano tylko przez WebviewWindow::close() i funkcję pozycji Quit. Skrót ⌘Q, ⌘W ani kliknięcie X nie były wykonane"
  - truth: "Prawy przycisk myszy nie daje pozycji Reload; w polach tekstowych i na zaznaczonym tekście menu z Copy i Paste działa"
    test: "Kliknąć prawym przyciskiem edytor, drzewo, pole wyboru, listę, pole tekstowe i zaznaczony tekst"
    expected: "Nigdzie nie ma Reload; w polu i na zaznaczeniu jest Copy (w polu także Paste)"
    why_human: "Sprawdzono tylko zdarzenie wysłane z kodu i czystą funkcję decyzji. Natywnego menu WKWebView nikt nie widział"
human_verification:
  - test: "Fizyczne ⌘Q, ⌘W i kliknięcie X, z niezapisaną edycją i bez niej"
    expected: "Z edycją pytanie i okno zostaje; bez edycji zamyka od razu"
    why_human: "Nie wykonane (lista „Nie sprawdzono” w SUMMARY)"
  - test: "Prawy przycisk na edytorze, drzewie, polu wyboru, liście, polu tekstowym i zaznaczonym tekście"
    expected: "Brak Reload wszędzie; Copy i Paste tam, gdzie jest co kopiować"
    why_human: "Natywne menu, sprawdzone tylko zdarzeniem z kodu"
  - test: "Ze zmienionym programem, tagami i mapą: Water tank z toolbara, drzewa i menu Project, Demo, Import, Mapa rejestrów; raz Keep editing, raz Discard changes"
    expected: "Każde pyta przed skutkiem; po Keep editing nic się nie zmienia; po Discard changes paski znikają"
    why_human: "Testy wołają metody store, nie przyciski; w tabeli orkiestratora nie ma wiersza o tym"
  - test: "Edytować tag i alokację, przejść do innego widoku i wrócić; potem Save table i Save. Osobno: tylko niezapisana mapa, tylko niezapisana alokacja, i zamknięcie okna"
    expected: "Edycja i pasek zostają; Save gasi pasek; przy samej mapie lub samej alokacji zamknięcie pyta"
    why_human: "Zamontowanych widoków nikt nie klikał; w tabeli orkiestratora są tylko program i tagi"
  - test: "Przy otwartym pytaniu nacisnąć klawisze instrukcji i kliknąć w tło"
    expected: "Nic się nie wstawia; klik w tło działa jak Keep editing"
    why_human: "Zdarzeń klawiatury i myszy testy nie wykonują; w tabeli orkiestratora są Esc, Keep editing i Tab"
  - test: "W PLC tags wpisać nowy Address i bez opuszczania pola nacisnąć ⌘Q (to jedyna zmiana)"
    expected: "Pytanie przed utratą"
    why_human: "Z odczytu kodu pytania nie będzie (pole zatwierdza się przez onchange); trzeba potwierdzić w oknie i zdecydować, czy to poprawiać"
  - test: "Windows i Linux: kompilacja, zamknięcie z edycjami, F5 i Ctrl+R w WebView2"
    expected: "Kompiluje się; zamknięcie i przeładowanie nie gubią edycji po cichu"
    why_human: "Nie kompilowano ani nie uruchamiano"
---

# Zadanie 261225-2q7: Raport weryfikacji

**Cel:** żadna niezapisana edycja (program, tagi PLC, mapa Modbus, alokacja pamięci) nie ginie po cichu. Export zapisuje to, co widać w edytorze, akcje podmieniające i zamknięcie okna najpierw pytają, szkice przetrwają zmianę widoku.
**Sprawdzony kod:** commit `1861344` (HEAD; różnią się tylko pliki w `.planning/`).
**Status:** human_needed
**Ponowna weryfikacja:** nie, pierwsza.

Nie znalazłem luk blokujących. Kod i testy potwierdzają 8 z 10 prawd. Dwie zależą od natywnego zachowania okna, którego nikt nie sprawdził. Jest też jedna wąska ścieżka utraty edycji (pole Address w PLC tags), opisana niżej jako ostrzeżenie.

Źródła dowodów: **moje** (uruchomione lub przeczytane w tej weryfikacji) i **orkiestrator** (tabela „Sprawdzone w prawdziwym oknie” w SUMMARY, mierzona jego skryptami na macOS; nie powtarzałem tych pomiarów).

## Prawdy

| # | Prawda | Status | Dowód |
|---|--------|--------|-------|
| 1 | Export zapisuje program z edytora; komunikat mówi, że nie jest w PLC; brak wpisu audytu z cudzym hashem | VERIFIED (uwaga I-1) | `exportJson()` woła `api.exportJson` tylko przy treści równej ostatnio przyjętej, inaczej zapisuje `editorText`; `check_program` tylko kompiluje, bez audytu; `plc.unsaved.test.ts` przechodzi. Orkiestrator: plik w `~/Downloads` z treścią edytora |
| 2 | Water Tank, Demo i Import pytają, zanim cokolwiek zrobią | VERIFIED | `confirmDiscard` jest pierwszą instrukcją w `loadDemo`, `importJsonFile`, `loadWaterTank` (przed STOP i zmianą widoku); testy store |
| 3 | Water Tank pyta o tagi, o mapę tylko przy wyłączonym zapisie; Mapa rejestrów pyta o mapę | VERIFIED | `loadWaterTank`: lista `program`, `tags` i warunkowo `modbusMap`; `applyWaterTankMap`: `["modbusMap"]`; testy store i `modbusDraft.test.ts` |
| 4 | Keep editing, Esc i klik w tło nic nie zmieniają; po Discard changes szkice pokazują stan backendu | VERIFIED | Testy `unsaved`, store i trzech szkiców; `reload` po udanej podmianie. Obsługa Esc i kliknięcia w tło przeczytana w `UnsavedChangesDialog.svelte`; Esc także orkiestrator. Klik w tło w oknie niesprawdzony |
| 5 | Nieudana akcja zostawia program i szkice bez zmian | VERIFIED | `showLoadedProgram` i `reload` tylko po sukcesie; testy odmowy `update_program`, `set_symbols`, `set_modbus_map` |
| 6 | Tagi i alokacja trzymają edycje po zmianie widoku i mają pasek; pasek Modbus bez zmian | VERIFIED | `symbolDraft.test.ts`, `allocationDraft.test.ts` (powrót do widoku i wyrenderowany pasek); moja próba w kliencie Svelte: efekty `sync` nie cofają edycji; `git diff b5b9eae 1861344 -- ModbusConfigView.svelte` pusty |
| 7 | Zamknięcie i ⌘Q pytają przy edycjach, bez nich zamykają od razu | PRESENT_BEHAVIOR_UNVERIFIED | Logika przetestowana (5 testów Rust, `closeGuard.test.ts`), orkiestrator potwierdził drogę przez `close()` i funkcję Quit. Fizyczne ⌘Q, ⌘W i X niewykonane |
| 8 | Przy działającym UI kolejne żądanie nie zamyka okna z otwartym pytaniem; martwe UI da się zamknąć | VERIFIED | `a_working_window_with_an_open_question_is_never_closed`, `closes_a_window_that_has_not_reported_for_five_seconds` (przeszły u mnie). Orkiestrator: żądania po 6 i 12 s; zablokowane UI zamyka po 5 s |
| 9 | Prawy przycisk nie daje Reload; Copy i Paste działają w polach i na zaznaczeniu | PRESENT_BEHAVIOR_UNVERIFIED | `keepsContextMenu` i `isOnSelection` przetestowane, `oncontextmenu` podpięte w `App.svelte`. Natywnego menu nikt nie widział |
| 10 | Start, wczytanie bez zmian i RUN nie pytają | VERIFIED | `init()` woła `installWaterTank` bez pytania, `start()` nie woła `confirmDiscard`; test „bez zmian żadna akcja nie pyta”. Orkiestrator: bez zmian zamyka od razu. RUN w oknie niesprawdzony |

**Wynik:** 8/10 (2 obecne i podpięte, zachowanie niesprawdzone).

## Artefakty i połączenia

`verify.artifacts`: 6/6. `verify.key-links` zgłosił 0/5 („Target not referenced in source”), bo szuka pełnej ścieżki, a kod importuje względnie. Sprawdziłem ręcznie, wszystkie są podpięte:

| Od | Do | Status |
|----|----|--------|
| `plc.svelte.ts` | `unsaved.svelte.ts` (cztery akcje, `register("program")`) | WIRED |
| trzy moduły szkiców | `unsaved.register` (`tags`, `modbusMap`, `allocation`) | WIRED |
| `App.svelte` | `closeGuard.ts` (`$derived`, `$effect`, nasłuch, `svelte:window`) | WIRED |
| `closeGuard.ts` | `api.ts`, potem `set_unsaved_changes` i `discard_and_close` | WIRED |
| `lib.rs` | `close_guard.rs` (`manage`, `on_window_event`, `replace_quit_item`, komendy) | WIRED |

Przepływ flagi w kliencie: testy Vitest kompilują Svelte w trybie serwerowym i go nie wykonują. Zbudowałem store i trzy szkice w trybie klienckim (kopia `1861344` w katalogu tymczasowym). `$derived(unsaved.anyDirty)` przełączył się poprawnie dla programu, tagów, mapy i alokacji, także po cofnięciu edycji.

## Decyzje D-01..D-15

| Decyzje | Status | Uwagi |
|---------|--------|-------|
| D-01..D-06 | wykonane | Okno: `role="alertdialog"`, fokus na Keep editing, bez `window.confirm` |
| D-07 | wykonane z odstępstwem | Eksport programu, który się nie kompiluje, nie liczy się jako zapis (`1861344`). Chroni bardziej niż litera decyzji; opisane w `docs/ARCHITECTURE.md` |
| D-08, D-09, D-10 | wykonane | |
| D-11 | wykonane | `git diff` dla `capabilities/`, `tauri.conf.json`, `Cargo.*`, `package*.json` pusty; `forbid(unsafe_code)` jest |
| D-12 | wykonane w kodzie | Fizyczne ⌘Q niesprawdzone; orkiestrator widział jedno, własne Quit |
| D-13 | wykonane w kodzie | WebView2 niesprawdzony |
| D-14 | wykonane | ROADMAP: „23 z 40”, `lib.rs` ma 40 komend |
| D-15 | wykonane w kodzie | Natywne menu niesprawdzone |

## Uruchomione przeze mnie

| Polecenie | Wynik |
|-----------|-------|
| `npx vitest run` | 362/362 w 27 plikach |
| `npm run check` | 0 błędów, 0 ostrzeżeń |
| `cargo test --manifest-path src-tauri/Cargo.toml --all-features close_guard` | 5/5 |
| `npx vitest run` na commitach RED (`baf36a6`, `0913df7`, `aa6e071`) w kopiach | odpowiednio 23, 18 i 19 nie przechodzi, zgodnie z SUMMARY |

Nie uruchamiałem: `npm run build`, `cargo fmt`, `clippy`, pełnego `cargo test` (SUMMARY podaje zielone, 176/176), RED testów Rust, aplikacji ani serwerów.

## Ostrzeżenia i uwagi

| # | Waga | Miejsce | Opis |
|---|------|---------|------|
| W-1 | ostrzeżenie | `src/features/symbols/SymbolTableView.svelte:127` | Pole Address zatwierdza wartość przez `onchange`. Wpisana, niezatwierdzona liczba nie czyni szkicu zmienionym, więc ⌘Q, ⌘W lub X zamkną okno bez pytania, jeśli to jedyna zmiana. Wniosek z kodu, nie odtworzony. Możliwa poprawka: `oninput` |
| I-1 | informacja | `src/shared/stores/plc.svelte.ts:765` | Dla programu, który się nie kompiluje, komunikat mówi „Exported editor program · Import refuses this file…”, bez „not loaded into the PLC” z prawdy 1 |
| I-2 | informacja | szkice i widok Modbus | Edycja zrobiona w trakcie trwania Save jest nadpisywana po sukcesie. Znane i przyjęte (IN-01) |
| I-3 | informacja | SUMMARY, „Nie sprawdzono” | Lista jest niepełna. Tabela pomiarów nie ma też wierszy dla: kliknięcia w tło, klawiszy instrukcji, pytania z przycisków Water Tank, Demo, Import i Mapy rejestrów, przetrwania szkicu po zmianie widoku, zamknięcia przy samej mapie lub alokacji, RUN. Traktuję je jako niesprawdzone |

Znaczników `TBD`, `FIXME`, `XXX`, `TODO` w plikach zadania brak. Ograniczenia przyjęte decyzjami (Quit z Docka, wylogowanie, zabicie procesu, pola otwartego okna Element properties, port Modbus, programowe przeładowanie na macOS) są poza zakresem i nie liczą się jako luki.

## Do sprawdzenia przez człowieka

1. Fizyczne ⌘Q, ⌘W i X, z edycją i bez. Z edycją: pytanie; bez: zamyka od razu.
2. Prawy przycisk na edytorze, drzewie, polu wyboru, liście, polu i zaznaczeniu. Nigdzie nie ma Reload.
3. Water tank (trzy wejścia), Demo, Import, Mapa rejestrów przy niezapisanych edycjach. Pytają; po Discard changes paski znikają.
4. Edycje tagu i alokacji po zmianie widoku; Save table i Save; zamknięcie przy samej mapie i samej alokacji.
5. Przy otwartym pytaniu klawisze instrukcji nic nie wstawiają; klik w tło to Keep editing.
6. W-1: wpisać Address, nie opuszczać pola, nacisnąć ⌘Q.
7. Windows i Linux: kompilacja, zamknięcie, F5 i Ctrl+R.

---

_Verifier: Claude (gsd-verifier)_
