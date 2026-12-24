---
status: complete
phase: 01-punkt-odniesienia-i-awarie-silnika
source: [01-VERIFICATION.md]
started: 2026-12-24T06:30:00Z
updated: 2026-12-24T07:00:00Z
---

## Current Test

[testing complete]

## Tests

### 1. Zdarzenia silnika docierają do okna aplikacji
Kroki: `npm run tauri:dev`; element Math z DIV (a = R0, b = R1, dest = R2), RUN przy R1 = 0; zmiana na ADD, RUN; STOP.
expected: Po pierwszym RUN stan zmienia się na FAULT, a stopka pokazuje `Fault 3: divide by zero`. Po zmianie na ADD stan wraca do RUN, tekst błędu znika, licznik skanów rośnie, a podświetlenie aktywnych elementów działa. STOP daje stan STOP.
result: pass
note: Wykonane przez Claude w działającej aplikacji przez deweloperski serwer MCP (quick task 261224-alu), na polecenie użytkownika. Po RUN z DIV: plakietka FAULT i `Fault 3: divide by zero`; po ADD i RUN: RUN, błąd znika, licznik skanów rośnie (92 -> 186), elementy są podświetlone; STOP: plakietka STOP. Znany błąd SAFE-06 (faza 2) potwierdzony: RUN pozostaje nieaktywny do drugiego kliknięcia STOP.

### 2. Kolejność zwalniania `running` bez testu w repozytorium
Kończący się wątek skanu nie nadpisuje RUN następnego startu. Do wyboru: override w `01-VERIFICATION.md` albo dodatkowy test ze szwem.
expected: Zapisana decyzja.
result: pass
note: Wybrany dodatkowy test ze szwem: `exiting_thread_does_not_overwrite_run_of_the_next_start` (commit 267bcb4). Sprawdzony: nie przechodzi po odwróceniu kolejności.

### 3. Zakaz (01-01): punkt odniesienia nie przedstawia nieprzechodzącej lub nieuruchomionej kontroli jako zielonej
Ocena weryfikatora (niewiążąca): dotrzymany.
expected: Potwierdzenie przez człowieka.
result: pass
note: Sprawdzone przez Claude na polecenie użytkownika, nie przez człowieka. `01-BASELINE.md` zapisuje `cargo audit` z kodem 1 i svelte-check z niespełnionym 0/0.

### 4. Zakaz (01-01): wyciszenie svelte-ignore nie jest opisane jako poprawa dostępności
Ocena weryfikatora (niewiążąca): dotrzymany.
expected: Potwierdzenie przez człowieka.
result: pass
note: Sprawdzone przez Claude na polecenie użytkownika, nie przez człowieka. `01-BASELINE.md` i `01-01-SUMMARY.md` mówią wprost, że dostępność się nie zmieniła.

### 5. Zakaz (01-02): silnik nie wznawia sam skanu ze stanu FAULT
Ocena weryfikatora (niewiążąca): dotrzymany.
expected: Potwierdzenie przez człowieka.
result: pass
note: Sprawdzone przez Claude na polecenie użytkownika, nie przez człowieka. Silnik uruchamia tylko komenda `start_simulation`, wywoływana z przycisków; w przebiegu na żywo po FAULT skan ruszył dopiero po kliknięciu RUN.

### 6. Zakaz (01-02): nieudany start nie pokazuje symulacji jako działającej
Ocena weryfikatora (niewiążąca): dotrzymany dla nieudanego utworzenia wątku; zastrzeżenie dla błędu budowy runtime w wątku (WR-02).
expected: Potwierdzenie przez człowieka, razem z decyzją o WR-02.
result: pass
note: Sprawdzone przez Claude na polecenie użytkownika, nie przez człowieka. Dotyczy nieudanego utworzenia wątku (testy `spawn_failure_*`). Wyjątek: błąd budowy runtime w wątku (WR-02) jest zastany, nie ma testu i pozostaje `open`.

### 7. Zakaz (01-03): testów i lintów nie osłabiono po to, żeby przeszły
Ocena weryfikatora (niewiążąca): dotrzymany.
expected: Potwierdzenie przez człowieka.
result: pass
note: Sprawdzone przez Claude na polecenie użytkownika, nie przez człowieka. Od `64820c2` brak `#[ignore]`, `.skip` i zmian konfiguracji testów; dodane `allow` dotyczą tylko `mod tests`.

## Summary

total: 7
passed: 7
issues: 0
pending: 0
skipped: 0
blocked: 0

## Gaps
