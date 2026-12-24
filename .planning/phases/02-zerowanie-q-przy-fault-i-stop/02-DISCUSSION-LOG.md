# Phase 2: Zerowanie Q przy FAULT i STOP - Discussion Log

> **Audit trail only.** Do not use as input to planning, research, or execution agents.
> Decisions are captured in CONTEXT.md — this log preserves the alternatives considered.

**Date:** 2026-12-24
**Phase:** 02-zerowanie-q-przy-fault-i-stop
**Areas discussed:** Wymuszanie Q (SAFE-03), RUN po wymuszeniu, Timery i adresy bitowe

---

## Wymuszanie Q (SAFE-03) — Modbus

| Option | Description | Selected |
|--------|-------------|----------|
| Mapa zostaje | Zapis Q tylko gdy aktywna mapa na to pozwala; Water Tank odmawia | ✓ |
| Water Tank: cewki Q R/W | Zapis cewek 0–15 przy włączonym zapisie | |
| Zapis Q tylko gdy stoi | Nowa reguła zależna od stanu silnika | |

## Wymuszanie Q (SAFE-03) — interfejs

| Option | Description | Selected |
|--------|-------------|----------|
| Klik w widoku Memory | Przy STOP/FAULT, w RUN tylko odczyt | ✓ |
| Memory i Watch, także w RUN | Oba widoki, zawsze | |
| Tylko komenda, bez UI | Trzeba przeformułować wymaganie | |

## RUN po wymuszeniu

| Option | Description | Selected |
|--------|-------------|----------|
| Q5 zostaje | RUN nie czyści wyjść | ✓ |
| RUN zeruje Q | Każdy RUN od zera | |

## Podgląd Q przy zatrzymanym silniku

| Option | Description | Selected |
|--------|-------------|----------|
| Tak, na bieżąco | Okno pokazuje rzeczywisty stan Q niezależnie od źródła zapisu | ✓ |
| Nie trzeba | Odświeżenie tylko po FAULT, STOP i własnym kliknięciu | |

## Numery timerów i liczników (CR-04)

| Option | Description | Selected |
|--------|-------------|----------|
| Błąd + wolny numer | Kompilator odrzuca powtórkę, paleta nadaje wolny numer | ✓ |
| Błąd, ale CTU+CTD razem | Wymaga naprawy wykrywania zbocza | |
| Tylko błąd kompilacji | Paleta bez zmian | |

## Adres z bitem (CR-03)

| Option | Description | Selected |
|--------|-------------|----------|
| Błąd kompilacji | Komunikat wskazuje element | ✓ |
| Błąd też przy wpisywaniu | Dodatkowo blokada w oknie edycji | |

---

## Rozstrzygnięte bez pytania

- Kliknięcie STOP przy stojącym silniku nie kasuje wymuszenia (D-09).
- Po nieudanej kompilacji RUN nic nie uruchamia (D-13).

## Claude's Discretion

Mechanizm odporności na wyścig STOP, odświeżanie okna, poprawki SAFE-05..07, zachowanie przy nieudanym starcie, ewentualne zamknięcie WR-03.

## Deferred Ideas

- Para CTU+CTD na wspólnym liczniku.
- WR-01, WR-04..WR-12 z przeglądu fazy 1.
