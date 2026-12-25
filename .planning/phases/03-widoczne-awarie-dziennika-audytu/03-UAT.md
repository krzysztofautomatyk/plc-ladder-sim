---
status: testing
phase: 03-widoczne-awarie-dziennika-audytu
source: [03-VERIFICATION.md]
started: 2026-12-25T09:23:09Z
updated: 2026-12-25T09:23:09Z
---

## Current Test

number: 1
name: Przy oknie 1024x700 popatrz na czerwony pasek FAULT razem z paskiem o dzienniku pod nim, a potem na widok Audit trail z badge'em ostrzeżenia (przewiń też ten widok).
expected: |
  FAULT jest wyraźnie ważniejszy, tekst o dzienniku czyta się bez wysiłku, ostrzeżenie nie wygląda jak awaria sterownika, obszar sieci LAD pod paskami jest do przyjęcia.
awaiting: user response

## Tests

### 1. Przy oknie 1024x700 popatrz na czerwony pasek FAULT razem z paskiem o dzienniku pod nim, a potem na widok Audit trail z badge'em ostrzeżenia (przewiń też ten widok).
expected: FAULT jest wyraźnie ważniejszy, tekst o dzienniku czyta się bez wysiłku, ostrzeżenie nie wygląda jak awaria sterownika, obszar sieci LAD pod paskami jest do przyjęcia.
result: [pending]

### 2. Przy widocznym pasku o dzienniku dojdź klawiszem Tab do Hide i naciśnij Enter. Powtórz ze Spacją (na macOS z włączoną nawigacją klawiaturą).
expected: Na Hide widać niebieską obwódkę, pasek znika, fokus lub następny Tab zaczyna od aktywnej zakładki, schemat się nie zmienia.
result: [pending]

### 3. Zakaz 03-01: aplikacja nie zmienia, nie skraca, nie zastępuje ani nie usuwa w pliku dziennika treści, której sama w tej sesji nie zapisała.
expected: Użytkownik potwierdza albo odrzuca.
result: [pending]

### 4. Zakaz 03-02: wpis AUDIT_CHAIN_WARNING i log o przerwie nie stwierdzają, że ktoś zmienił wpisy.
expected: Użytkownik potwierdza albo odrzuca.
result: [pending]

### 5. Zakaz 03-03: okno nie pokazuje zielonego wyniku ani napisu o zdanym sprawdzeniu, gdy stan dziennika jest nieznany albo plik był przerwany lub nieczytelny.
expected: Użytkownik potwierdza albo odrzuca; przy okazji decyduje o IN-02 (po zmianie pliku w trakcie pracy eksport nadal mówi 'Chain check passed.').
result: [pending]

### 6. Zakaz 03-03: żaden tekst w oknie nie sugeruje, że ktoś zmienił wpisy lub że plik jest dowodem ingerencji.
expected: Użytkownik potwierdza albo odrzuca (w tym tekst 'The log file was changed while the app was running...').
result: [pending]

### 7. Zakaz 03-04: dokumentacja nie obiecuje ochrony, której łańcuch bez klucza nie daje, ani nie nazywa dziennika zabezpieczonym przed zmianą.
expected: Użytkownik potwierdza albo odrzuca (docs/ARCHITECTURE.md, sekcja Audit log).
result: [pending]

### 8. Zakaz 03-04: kontrola, której nie uruchomiono lub która nie przeszła (w tym każda na Windows), nie jest opisana w SUMMARY jako zielona.
expected: Użytkownik potwierdza albo odrzuca.
result: [pending]

## Summary

total: 8
passed: 0
issues: 0
pending: 8
skipped: 0
blocked: 0

## Gaps
