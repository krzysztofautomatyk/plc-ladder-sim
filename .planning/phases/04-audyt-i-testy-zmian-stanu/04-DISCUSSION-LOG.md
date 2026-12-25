# Phase 4: Audyt i testy zmian stanu - Discussion Log

> **Audit trail only.** Do not use as input to planning, research, or execution agents.
> Decisions are captured in CONTEXT.md — this log preserves the alternatives considered.

**Date:** 2026-12-25
**Phase:** 4-Audyt i testy zmian stanu
**Mode:** `--auto`; użytkownik zlecił ustalenie szczegółów, wybierał agent
**Areas discussed:** Liczenie zapisów Modbus, Odmowy, Tagi, Autor w widoku, Testy komend

---

## Kiedy zapisywać liczbę zapisów Modbus

| Option | Description | Selected |
|--------|-------------|----------|
| Co 60 s i na końcu serii | Liczba widoczna w trakcie pracy, najwyżej jeden wpis na minutę | ✓ |
| Tylko przy zatrzymaniu serwera | Najmniej wpisów, ale zabicie procesu gubi wszystko, a w trakcie nic nie widać | |
| Co N zapisów | Tempo wpisów zależy od klienta | |

## Zakres licznika

| Option | Description | Selected |
|--------|-------------|----------|
| Cały serwer | Klient łączący się przy każdym zapisie nie zalewa dziennika | ✓ |
| Każde połączenie osobno | Widać, który klient pisze, ale liczba wpisów rośnie z połączeniami | |

## Powtarzające się odmowy

| Option | Description | Selected |
|--------|-------------|----------|
| Pierwsza na powód, reszta liczona | Widać każdy rodzaj odmowy, liczba wpisów ma granicę | ✓ |
| Każda odmowa jako wpis | Klient przy wyłączonym zapisie zalewa dziennik | |

## Tagi zapisywane całą tabelą

| Option | Description | Selected |
|--------|-------------|----------|
| Różnice w treści SET_SYMBOLS | Okno działa jak dotąd, wpis mówi co dodano i usunięto | ✓ |
| Okno wysyła osobne komendy dla tagów | Zmiana działania Save table, wiele wpisów przy wczytaniu projektu | |

## Autor wpisu w widoku

| Option | Description | Selected |
|--------|-------------|----------|
| Kolumna Actor | Spełnia kryterium wprost | ✓ |
| Autor doklejony do akcji | Bez nowej kolumny, mniej czytelne | |

## Testy komend

| Option | Description | Selected |
|--------|-------------|----------|
| Prawdziwe komendy na atrapie okna z `tauri::test` | Sprawdza to, co wywołuje okno; cecha tylko w testach | ✓ |
| Logika wydzielona do funkcji bez Tauri | Bez cechy, ale dużo przenoszenia kodu i nieprzetestowana cienka warstwa | |

## Claude's Discretion

Nazwy akcji Modbus, układ szczegółów, podział kodu, limity list.

## Deferred Ideas

Wpis przy FAULT, filtry w widoku, rotacja dziennika.
