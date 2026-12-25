# Phase 3: Widoczne awarie dziennika audytu - Discussion Log

> **Audit trail only.** Do not use as input to planning, research, or execution agents.
> Decisions are captured in CONTEXT.md — this log preserves the alternatives considered.

**Date:** 2026-12-25
**Phase:** 3-Widoczne awarie dziennika audytu
**Mode:** `--auto`; użytkownik nie był pytany, wybierał agent
**Areas discussed:** Luka po nieudanym zapisie, Nieczytelny plik, Trwale uszkodzony plik, Pasek w oknie

---

## Luka po nieudanym zapisie

| Option | Description | Selected |
|--------|-------------|----------|
| Dopisać zaległe wpisy przy następnym zapisie | Plik zostaje ciągły, chwilowa awaria nie udaje manipulacji | ✓ |
| Zostawić lukę | Prościej, ale każdy następny start zgłasza uszkodzenie | |
| Ponawiać w tle | Szybszy powrót, dodatkowy wątek i stan | |

## Nieczytelny plik

| Option | Description | Selected |
|--------|-------------|----------|
| Nie pisać do pliku w tej sesji | Dobry plik z chwilowo złymi uprawnieniami nie zostaje uszkodzony | ✓ |
| Dopisywać od zera | Wpisy trafiają na dysk, ale łańcuch pęka na stałe | |
| Zacząć nowy plik obok | Nowa funkcja (rotacja) | |

## Trwale uszkodzony plik

| Option | Description | Selected |
|--------|-------------|----------|
| Zostawić i ostrzegać przy każdym starcie | Wymaga tego kryterium 3; plik jest dowodem | ✓ |
| Odłożyć automatycznie i zacząć nowy | Ostrzeżenie zniknęłoby po jednym starcie | |

## Pasek w oknie

| Option | Description | Selected |
|--------|-------------|----------|
| Pasek nad widokami, można go ukryć na sesję | Widoczny, a nie zajmuje miejsca na stałe | ✓ |
| Pasek bez ukrywania | Przy trwałym uszkodzeniu stale zabiera miejsce | |
| Tylko widok Audit trail i logi | Użytkownik może nie zauważyć | |

---

## Claude's Discretion

Kształt stanu dziennika, sposób uniknięcia urwanej linii, sposób testowania awarii.

## Deferred Ideas

Rotacja pliku, wykrywanie obcięcia, nowe wpisy (faza 4).
