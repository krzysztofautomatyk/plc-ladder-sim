# Projekt Siemens i transfer do TIA Portal

Cel: nowy projekt jako PLC Sim albo Siemens; w Siemens notacja TIA, transfer w obie strony
przez Openness, to samo w MCP. Gałąź: `feat/siemens-tia`.

## Zrobione
- Stałe w MOVE/MATH/CMP (`MemArea::Constant`), notacja `plc/siemens.rs` + `siemensAddress.ts`
- `src-tauri/src/tia/`: eksport i import SimaticML, plan, porównanie, most C# (`tia-bridge/`)
- Komendy okna, 5 narzędzi MCP, store `tia.svelte.ts`, okno nowego projektu

- Widok TIA Portal, tabela tagów Siemens, dokumentacja `docs/TIA_PORTAL.md`

## Sprawdzone 2026-12-28 na TIA V19 Update 3
- `tia_lab_new` dla CPU 1511 i CPU 1214C, `tia_lab_transfer` także z obcymi blokami (SCL, FB, Real)
- okno aplikacji: połączenie, plan, transfer do świeżego projektu, pobranie jako nowy projekt

- synchronizacja (`tia_lab_sync` i okno), tworzenie projektu z otwarciem TIA obok, przykład przepompowni

## Decyzje
- pliki robocze w folderze tymczasowym: danych aplikacji w pakiecie Windows TIA nie widzi
- zgoda „Openness access” należy do użytkownika; łącznik tylko wyciąga okno na wierzch

## Niesprawdzone
- dodanie do grupy i restart z okna (konto już było w grupie)
- narzędzia MCP `tia_*` z prawdziwym TIA (tylko testy jednostkowe), V17/V18/V20, PLCSIM, duże projekty

## Drzewo bloków, DB i tabele tagów (2026-12-28)
Numery, grupy, edytor DB z kolumnami TIA, tabele tagów: `src/features/siemens/`, metadane `tia:*`,
`PlcSymbol.siemens`. Sprawdzone z TIA V19: `tia_lab_tree`.
