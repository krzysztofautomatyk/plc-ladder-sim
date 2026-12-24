---
status: testing
phase: 02-zerowanie-q-przy-fault-i-stop
source: [02-VERIFICATION.md]
started: 2026-12-24T18:02:21Z
updated: 2026-12-24T18:02:21Z
---

## Current Test

number: 1
name: Uruchom `npm run tauri:dev`. W widoku Memory przy STOP kliknij Q5, wciśnij RUN, potem STOP, i patrz na kolumnę Value w sekcji Outputs Q.
expected: |
  Q5 zmienia się na zielone 1 i zostaje w RUN, a po STOP wszystkie Q pokazują 0. Wiersze nie skaczą przy przejściu między przyciskiem a tekstem, a RUN jest aktywny po jednym STOP.
awaiting: user response

## Tests

### 1. Uruchom `npm run tauri:dev`. W widoku Memory przy STOP kliknij Q5, wciśnij RUN, potem STOP, i patrz na kolumnę Value w sekcji Outputs Q.
expected: Q5 zmienia się na zielone 1 i zostaje w RUN, a po STOP wszystkie Q pokazują 0. Wiersze nie skaczą przy przejściu między przyciskiem a tekstem, a RUN jest aktywny po jednym STOP.
result: [pending]

### 2. Zmniejsz okno do 1024x700. Wstaw drugi TON, w jego właściwościach wpisz numer pierwszego i zatwierdź. Potem najedź na komunikat w pasku.
expected: W pasku widać rodzaj błędu i numer timera, a tooltip pokazuje cały tekst z numerami sieci, elementami i następnym krokiem.
result: [pending]

### 3. Przy STOP w widoku Memory wpisz z klawiatury wartość w pole R i odczekaj kilka sekund przed zatwierdzeniem. Powtórz dla pola MR.
expected: Wpis i kursor zostają na miejscu, a po Enter wartość się zapisuje.
result: [pending]

### 4. W oknie: RUN programu z dzieleniem przez zero; potem przy STOP zapis Q5 klientem Modbus (mapa z zapisem Q, zapis włączony).
expected: FAULT z komunikatem, Q = 0; po zapisie Modbus Q5 = 1 w widoku Memory w ciągu 1 s.
result: [pending]

### 5. Zakaz (02-01): zatrzymany silnik nie może sam załączyć Q ani przywrócić wartości sprzed STOP lub FAULT. Werdykt LLM (niewiążący): dotrzymany.
expected: Potwierdzenie albo odrzucenie przez człowieka.
result: [pending]

### 6. Zakaz (02-01): spóźnione zerowanie nie może skasować wyjścia wymuszonego po zatrzymaniu. Werdykt LLM (niewiążący): dotrzymany.
expected: Potwierdzenie albo odrzucenie przez człowieka.
result: [pending]

### 7. Zakaz (02-02): okno nie może pokazywać symulacji jako działającej, gdy silnik stoi. Werdykt LLM (niewiążący): dotrzymany w testowanych kolejnościach, z wąskim zastrzeżeniem o kolejności w init().
expected: Potwierdzenie albo odrzucenie przez człowieka.
result: [pending]

### 8. Zakaz (02-02): RUN po nieudanej kompilacji nie może po cichu wykonać poprzedniego programu. Werdykt LLM (niewiążący): dotrzymany.
expected: Potwierdzenie albo odrzucenie przez człowieka.
result: [pending]

### 9. Zakaz (02-03): kompilator nie może po cichu zmienić znaczenia programu (pominąć bitu, przenumerować bloku). Werdykt LLM (niewiążący): dotrzymany.
expected: Potwierdzenie albo odrzucenie przez człowieka.
result: [pending]

### 10. Zakaz (02-04): dokumentacja nie może obiecywać retencji timerów i liczników ani bezpieczeństwa Q wobec klienta z zapisem. Werdykt LLM (niewiążący): dotrzymany.
expected: Potwierdzenie albo odrzucenie przez człowieka po przeczytaniu trzech dokumentów.
result: [pending]

### 11. Zakaz (02-04): kontrola nieuruchomiona lub nieudana nie może być opisana w SUMMARY jako zielona. Werdykt LLM (niewiążący): dotrzymany dla sześciu kontroli (odtworzone); obserwacji z testu dymnego weryfikator nie mógł odtworzyć.
expected: Potwierdzenie albo odrzucenie przez człowieka.
result: [pending]

## Summary

total: 11
passed: 0
issues: 0
pending: 11
skipped: 0
blocked: 0

## Gaps
