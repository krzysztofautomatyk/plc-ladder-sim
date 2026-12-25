---
status: testing
phase: 04-audyt-i-testy-zmian-stanu
source: [04-VERIFICATION.md]
started: 2026-12-25T15:45:00Z
updated: 2026-12-25T15:45:00Z
---

## Current Test

number: 1
name: Czytelność tabeli Audit trail przy 1024x700
expected: |
  Od razu widać, kto zrobił każdą zmianę, a nowa kolumna nie utrudnia czytania akcji i szczegółów.
awaiting: user response

## Tests

### 1. Przy oknie 1024x700 otwórz Audit trail z wpisami autorów operator, system i modbus.
expected: Od razu widać, kto zrobił każdą zmianę, a nowa kolumna nie utrudnia czytania akcji i szczegółów. Przy okazji decyzja o IN-01: podtytuł widoku mówi tylko o operatorze i systemie.
result: [pending]

### 2. Przeczytaj wiersze MODBUS_WRITE, MODBUS_WRITE_COUNT, MODBUS_WRITE_REFUSED i SET_SYMBOLS bez zaglądania do dokumentacji.
expected: Wiadomo, co klient zapisał, ile razy, dlaczego dostał odmowę i które tagi się zmieniły.
result: [pending]

### 3. Zakazy 04-01 nr 1, 04-03 nr 2, 04-04 nr 1: testy i próby nie naruszyły dziennika, okna ani portów użytkownika.
expected: Użytkownik potwierdza albo odrzuca.
result: [pending]
note: "SHA-256 dziennika policzył orkiestrator przed planem 04-04, po nim i po powtórce próby: za każdym razem b7ae27fc...511221. Wykonawca 04-04 też raz odczytał plik do policzenia sumy, choć plan mówił, żeby go nie otwierać."

### 4. Zakazy 04-01 nr 2, 04-02 nr 3: nieudana operacja nie zostawia wpisu o powodzeniu, a skan nie czeka na dziennik ani licznik.
expected: Użytkownik potwierdza albo odrzuca.
result: [pending]

### 5. Zakazy 04-04 nr 2 i 3: dokumentacja nie obiecuje więcej, niż dziennik widzi, a kontrole nieuruchomione nie są opisane jako zielone.
expected: Użytkownik potwierdza albo odrzuca.
result: [pending]
note: "Rozbieżność z weryfikacji jest wyjaśniona: wykonawca po próbie sprawdził tylko rozmiar i czas pliku, a zgodność SHA-256 przed i po sprawdził orkiestrator."

## Summary

total: 5
passed: 0
issues: 0
pending: 5
skipped: 0
blocked: 0

## Gaps
