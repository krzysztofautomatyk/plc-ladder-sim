---
status: complete
date: 2026-12-30
---

# Audyt 360°, Faza 3: silnik S7 i mostek TIA Portal

Każde ustalenie zostało najpierw sprawdzone w kodzie. Fazy 4–6 nie są zaczęte.

| Punkt | Zmiana | Gdzie |
| --- | --- | --- |
| 3.2.4 | CTUD, CONV, DINT i REAL przenoszą się w obie strony: tagi `%MD/%ID/%QD`, zmienne DInt i Real w `Data_block_1`, wartości początkowe; konflikty (jeden adres jako DINT i REAL, rejestr jako słowo i połowa liczby) zatrzymują transfer z opisem. Tabele tagów w oknie znają DInt i Real | `tia/export/`, `tia/import/`, `plc/siemens.rs`, `TagTableView.svelte` |
| 3.2.5 | wersję instrukcji, której blok jeszcze nie ma, daje inny blok tego samego CPU; wzór z typem tylko dla zmiennych tego typu | `tia/write/samples.rs` |
| 3.2.1 | OB80: za długi cykl dostaje czas jeszcze raz, potem STOP | `s7/exec.rs`, `s7/build.rs` |
| 3.2.2 | bajt `DIAG` w ESTOP1, FDBACK, SFDOOR, EV1oo2DI, TWO_H_EN; raport zgodności ostrzega o modułach F-I/O bez pasywacji | `s7/exec/system.rs` |
| 3.2.3 | wykres zmiennych liczy każdy skan (najmniejsza, największa i ostatnia wartość co 250 ms), okno tylko go pobiera | `s7/sim/chart.rs`, `sim7/` |
| 3.1.2 | zapis projektu Multiuser przez sesję lokalną; po błędach kompilacji okno mówi, że projekt nie jest zapisany i że import cofa jedno Cofnij | `80-import.cs`, `TiaResultCard.svelte` |
| 3.1.1 | sama wersja spoza V17–V20 daje komunikat „nieobsługiwana” zamiast „nie znaleziono” | `tia/bridge.rs`, `tia/service.rs` |

## Czego nie wdrożono i dlaczego

- **Praca z V21 (3.1.1).** Ma inne biblioteki, których nie ma na tym komputerze; łącznika nie da się skompilować ani sprawdzić.
- **Samoczynne wycofanie importu (3.1.2).** Projekt po błędach i tak nie jest zapisywany, a import to w TIA Portal jedna czynność do cofnięcia. Wycofywanie trzeba by sprawdzić na żywym TIA Portal.
- **Tytuły okna zgody w innych językach (3.1.3).** Ustalenie się nie potwierdziło: w V19 ten tekst jest tylko po angielsku, bez wersji de, es, fr, it, zh.
- **OB3x przerywające OB1 i oddzielne `:P` (3.2.1).** Skan nie ma długości w czasie symulacji, więc miejsce przerwania byłoby zgadywaniem. Wejścia zmieniają się tylko między skanami, więc `:P` i obraz procesu są zawsze równe.
- **Pasywacja F-I/O (3.2.2).** Wymaga powiązania bloków danych modułów z adresami i opisu, którego nie sprawdzono w dokumentacji. Jest ostrzeżenie.
- **Bity DIAG „ACK stale 1”, bit 4 ESTOP1, bit 2 FDBACK, cały DIAG w ACK_OP (3.2.2).** Pomoc nie mówi dokładnie, kiedy powstają, albo jej nie sprawdzono. TWO_HAND i ACK_GL nie mają wyjścia DIAG.
- **Pułapki i krok po sieciach (3.2.3).** Skan trzyma blokadę maszyny do końca; zatrzymanie w środku wymaga przebudowy obu wykonawców. Krok całego skanu działa.

## Niesprawdzone, potrzebny właściciel

- 3.1.4: porównanie z PLCSIM (licencja) i testy `tia_lab_*` na kopii projektu (zgoda w oknie TIA Portal). Żaden z nowych eksportów nie był jeszcze zaimportowany do TIA Portal.
- Kroki są w `docs/WINDOWS_HANDOFF.md`, kroki 7 i 8.

## Weryfikacja (2026-12-30, Windows 11)

- `node scripts/checks.mjs`: wszystko przeszło. Wykresu, tabeli tagów i nowych komunikatów nie oglądano w działającym oknie; ostrzeżenie o F-I/O nie ma własnego testu.
- Pliki z CTUD, CONVERT, DInt i Real przeszły schematy XSD z V19; celowo zepsuty plik został odrzucony.
- Łącznik kompiluje się z V17, V18 i V19.
- Źródła DIAG i OB80: pomoc STEP 7 Safety V20 (docs.tia.siemens.cloud) i podręcznik S7-1500 *Cycle and response times*, wydanie 10/2018 (kopia w manualslib).
