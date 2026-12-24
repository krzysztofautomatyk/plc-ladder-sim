---
status: complete
phase: 01-punkt-odniesienia-i-awarie-silnika
source: [01-VERIFICATION.md]
started: 2026-12-24T06:30:00Z
updated: 2026-12-24T14:00:00Z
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

### 8. Człowiek: przebieg UAT 1 w aplikacji, powtórzony na obecnym kodzie
expected: `npm run tauri:dev`; nowy network, Math DIV (a = R200, b = R201, dest = R202), I0 = 1, RUN daje FAULT i `Fault 3: divide by zero`. Po zmianie na ADD i RUN błąd znika, licznik skanów rośnie, podświetlenie i panel pamięci się odświeżają, STOP daje STOP. Znane wady: CR-01, CR-05.
result: pass
note: Potwierdzone przez użytkownika w czacie 2026-12-24, zbiorczo („Potwierdzam wszystkie”). Przebiegu nie obserwowałem.

### 9. Człowiek: decyzja z punktu 2 (test z 267bcb4 zamiast override)
expected: Zgoda albo inna decyzja.
result: pass
note: Potwierdzone przez użytkownika w czacie 2026-12-24, zbiorczo („Potwierdzam wszystkie”).

### 10. Człowiek: zakaz 01-01 (a), punkt 3
expected: `01-BASELINE.md`, tabela "Stan przed zmianami": żadna nieprzechodząca lub nieuruchomiona kontrola nie jest opisana jako zielona, a liczby pochodzą z pomiaru.
result: pass
note: Potwierdzone przez użytkownika w czacie 2026-12-24, zbiorczo („Potwierdzam wszystkie”).

### 11. Człowiek: zakaz 01-01 (b), punkt 4
expected: `01-BASELINE.md` ("Po poprawkach drobnych") i `01-01-SUMMARY.md` ("Accomplishments") opisują svelte-ignore tylko jako wyciszenie.
result: pass
note: Potwierdzone przez użytkownika w czacie 2026-12-24, zbiorczo („Potwierdzam wszystkie”).

### 12. Człowiek: zakaz 01-02 (a), punkt 5
expected: Po wejściu w FAULT odczekać około 10 s; stan zostaje FAULT, licznik skanów nie rośnie.
result: pass
note: Potwierdzone przez użytkownika w czacie 2026-12-24, zbiorczo („Potwierdzam wszystkie”).

### 13. Człowiek: zakaz 01-02 (b), punkt 6, razem z WR-02
expected: Testy `spawn_failure_*` i `start()` w `plc.svelte.ts` przejrzane; wyjątek WR-02 (faza 2) przyjęty albo odrzucony.
result: pass
note: Potwierdzone przez użytkownika w czacie 2026-12-24, zbiorczo („Potwierdzam wszystkie”). Obejmuje przyjęcie wyjątku WR-02, odłożonego do fazy 2.

### 14. Człowiek: zakaz 01-03, punkt 7
expected: Wyjątki od lintów tylko na `mod tests`, brak pomijanych testów i ukrytych panik.
result: pass
note: Potwierdzone przez użytkownika w czacie 2026-12-24, zbiorczo („Potwierdzam wszystkie”).

### 15. Człowiek: decyzja o CR-02..CR-05 i o błędzie kompilacji w `start()`
expected: Każda pozycja przypisana do fazy albo świadomie przyjęta i zapisana w `01-REVIEW-DISPOSITION.md`. Przy okazji potwierdzenie ryzyk R-01 i R-02 z `01-SECURITY.md`.
result: pass
note: Decyzja użytkownika 2026-12-24: CR-03, CR-04, CR-05 i błąd kompilacji w `start()` (`plc.svelte.ts`) dołożyć do fazy 2. CR-02 naprawia osobna sesja. R-01 i R-02 potwierdzone zbiorczo.

## Summary

total: 15
passed: 15
issues: 0
pending: 0
skipped: 0
blocked: 0

## Gaps
