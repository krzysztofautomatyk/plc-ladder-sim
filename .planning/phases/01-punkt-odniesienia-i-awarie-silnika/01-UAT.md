---
status: testing
phase: 01-punkt-odniesienia-i-awarie-silnika
source: [01-VERIFICATION.md]
started: 2026-12-24T06:30:00Z
updated: 2026-12-24T06:30:00Z
---

## Current Test

number: 1
name: Zdarzenia silnika docierają do okna aplikacji
expected: |
  Po pierwszym RUN stan zmienia się na FAULT, a stopka pokazuje `Fault 3: divide by zero`. Po zmianie na ADD stan wraca do RUN, tekst błędu znika, licznik skanów rośnie, a podświetlenie aktywnych elementów działa. STOP daje stan STOP.
awaiting: user response

## Tests

### 1. Zdarzenia silnika docierają do okna aplikacji
Kroki: `npm run tauri:dev`; element Math z DIV (a = R0, b = R1, dest = R2), RUN przy R1 = 0; zmiana na ADD, RUN; STOP.
expected: Po pierwszym RUN stan zmienia się na FAULT, a stopka pokazuje `Fault 3: divide by zero`. Po zmianie na ADD stan wraca do RUN, tekst błędu znika, licznik skanów rośnie, a podświetlenie aktywnych elementów działa. STOP daje stan STOP.
result: [pending]

### 2. Kolejność zwalniania `running` bez testu w repozytorium
Kończący się wątek skanu nie nadpisuje RUN następnego startu. Do wyboru: override w `01-VERIFICATION.md` albo dodatkowy test ze szwem.
expected: Zapisana decyzja.
result: [pending]

### 3. Zakaz (01-01): punkt odniesienia nie przedstawia nieprzechodzącej lub nieuruchomionej kontroli jako zielonej
Ocena weryfikatora (niewiążąca): dotrzymany.
expected: Potwierdzenie przez człowieka.
result: [pending]

### 4. Zakaz (01-01): wyciszenie svelte-ignore nie jest opisane jako poprawa dostępności
Ocena weryfikatora (niewiążąca): dotrzymany.
expected: Potwierdzenie przez człowieka.
result: [pending]

### 5. Zakaz (01-02): silnik nie wznawia sam skanu ze stanu FAULT
Ocena weryfikatora (niewiążąca): dotrzymany.
expected: Potwierdzenie przez człowieka.
result: [pending]

### 6. Zakaz (01-02): nieudany start nie pokazuje symulacji jako działającej
Ocena weryfikatora (niewiążąca): dotrzymany dla nieudanego utworzenia wątku; zastrzeżenie dla błędu budowy runtime w wątku (WR-02).
expected: Potwierdzenie przez człowieka, razem z decyzją o WR-02.
result: [pending]

### 7. Zakaz (01-03): testów i lintów nie osłabiono po to, żeby przeszły
Ocena weryfikatora (niewiążąca): dotrzymany.
expected: Potwierdzenie przez człowieka.
result: [pending]

## Summary

total: 7
passed: 0
issues: 0
pending: 7
skipped: 0
blocked: 0

## Gaps
