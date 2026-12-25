---
status: testing
phase: 02-zerowanie-q-przy-fault-i-stop
source: [02-VERIFICATION.md]
started: 2026-12-24T18:02:21Z
updated: 2026-12-25T00:26:48.698Z
---

## Current Test

number: 12
name: Wywołaj FAULT (import programu z dzieleniem przez zero i RUN) przy oknie 1024x700.
expected: |
  Czerwony pasek z pełnym tekstem FAULT jest czytelny nad każdym widokiem i znika po udanym RUN.
awaiting: user response

## Tests

### 1. Uruchom `npm run tauri:dev`. W widoku Process image przy STOP kliknij Q5, wciśnij RUN, potem STOP, i patrz na kolumnę Value w sekcji Outputs Q.
expected: Q5 zmienia się na zielone 1 i zostaje w RUN, a po STOP wszystkie Q pokazują 0. Wiersze nie skaczą przy przejściu między przyciskiem a tekstem, a RUN jest aktywny po jednym STOP.
result: pass

### 2. Zmniejsz okno do 1024x700. W Network 0 otwórz blok TON, wpisz Timer index 14 (zajęty w Network 33) i kliknij Zastosuj.
expected: Okno zostaje otwarte i podaje, kto ma ten numer (sieć, element) i pierwszy wolny numer; program się nie zmienia.
result: pass
first_attempt: issue (major)
reported: "ten komunikat powinien pojawić się w danym networku bo jest niewidoczny: timer T14 used twice: network 33, element ton_135 (first: network 0, element ton_2). Not loaded: fix the program and press RUN."
fixed_in: be8ea36 (komunikat w obu sieciach; użytkownik potwierdził, że widzi go w sieci)
second_report: "gdy edytuję aplikacja nie powinna mi pozwolić ich użyć, a nie że aplikacja pozwala mi użyć i później error"
second_fix: bff0bd0 (okno właściwości odrzuca zajęty numer; potwierdzone przez użytkownika)
also_fixed: 3125635 (ta sama wada dla adresu bitowego w MATH, MOVE i CMP, na prośbę użytkownika)

### 3. Przy STOP w widoku Process image wpisz z klawiatury wartość w pole R i odczekaj kilka sekund przed zatwierdzeniem. Powtórz dla pola MR.
expected: Wpis i kursor zostają na miejscu, a po Enter wartość się zapisuje.
result: pass

### 4. W oknie: RUN programu z dzieleniem przez zero; potem przy STOP zapis Q5 klientem Modbus (mapa z zapisem Q, zapis włączony).
expected: FAULT z komunikatem, Q = 0; po zapisie Modbus Q5 = 1 w widoku Process image w ciągu 1 s.
result: pass
note: "FAULT z komunikatem i Q5 = 0 potwierdzone w oknie. Zapis Modbus sprawdzony zastępczo na R100 (HR104), nie na Q5: zapis Q5 był odrzucany, bo DO_BITS pozostało chronione (przyczyna niewyjaśniona). Po RUN i STOP użytkownik potwierdził R100 = 888 w oknie. Zapis Q5 przy STOP sprawdzał wtedy tylko test Rust client_forces_output_after_stop_with_writable_map; późniejszą próbę w oknie opisuje agent_check."
reported: "wszystko działa jak opisałeś, ale ten komunikat jest nieczytelny, niech pojawi się to jakoś czytelnie"
fixed_in: 5145693 (pełny tekst FAULT w czerwonym pasku nad każdym widokiem)
agent_check: "Sprawdzone przez agenta 2026-12-25 na a05fc7b, w osobnej kopii aplikacji i klientem Modbus: po odznaczeniu ochrony DO_BITS, zapisaniu mapy (Save map) i włączeniu zapisu zapis Q5 przy STOP jest przyjęty i widać go w widoku Process image po 215 ms, a w FAULT po 127 ms. Przy zasłoniętym oknie macOS spowalnia odświeżanie i trwa to dłużej (zmierzone do 1008 ms). Bez Save map obowiązuje poprzednia, chroniona mapa; to możliwa przyczyna odmowy z pierwszej próby, bo widok gubił wtedy niezapisane zmiany (naprawione w 8f3490d i 7416db9)."

### 5. Zakaz (02-01): zatrzymany silnik nie może sam załączyć Q ani przywrócić wartości sprzed STOP lub FAULT. Werdykt LLM (niewiążący): dotrzymany.
expected: Potwierdzenie albo odrzucenie przez człowieka.
result: pass

### 6. Zakaz (02-01): spóźnione zerowanie nie może skasować wyjścia wymuszonego po zatrzymaniu. Werdykt LLM (niewiążący): dotrzymany.
expected: Potwierdzenie albo odrzucenie przez człowieka.
result: pass

### 7. Zakaz (02-02): okno nie może pokazywać symulacji jako działającej, gdy silnik stoi. Werdykt LLM (niewiążący): dotrzymany w testowanych kolejnościach, z wąskim zastrzeżeniem o kolejności w init().
expected: Potwierdzenie albo odrzucenie przez człowieka.
result: pass

### 8. Zakaz (02-02): RUN po nieudanej kompilacji nie może po cichu wykonać poprzedniego programu. Werdykt LLM (niewiążący): dotrzymany.
expected: Potwierdzenie albo odrzucenie przez człowieka.
result: pass

### 9. Zakaz (02-03): kompilator nie może po cichu zmienić znaczenia programu (pominąć bitu, przenumerować bloku). Werdykt LLM (niewiążący): dotrzymany.
expected: Potwierdzenie albo odrzucenie przez człowieka.
result: pass

### 10. Zakaz (02-04): dokumentacja nie może obiecywać retencji timerów i liczników ani bezpieczeństwa Q wobec klienta z zapisem. Werdykt LLM (niewiążący): dotrzymany.
expected: Potwierdzenie albo odrzucenie przez człowieka po przeczytaniu trzech dokumentów.
result: pass

### 11. Zakaz (02-04): kontrola nieuruchomiona lub nieudana nie może być opisana w SUMMARY jako zielona. Werdykt LLM (niewiążący): dotrzymany dla sześciu kontroli (odtworzone); obserwacji z testu dymnego weryfikator nie mógł odtworzyć.
expected: Potwierdzenie albo odrzucenie przez człowieka.
result: pass

### 12. Wywołaj FAULT (import programu z dzieleniem przez zero i RUN) przy oknie 1024x700.
expected: Czerwony pasek z pełnym tekstem FAULT jest czytelny nad każdym widokiem i znika po udanym RUN.
result: [pending]
source_fix: 5145693
agent_check: "Agent sprawdził 2026-12-25 w prawdziwym oknie 1024x700, że pełny tekst mieści się w pasku, pasek jest w widokach i znika po udanym RUN. Czytelność ocenia użytkownik."

## Summary

total: 12
passed: 11
issues: 0
pending: 1
skipped: 0
blocked: 0

## Gaps
