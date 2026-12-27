---
phase: quick-261227-lad
plan: 01
status: complete
completed: 2026-12-27
requirements: [QUICK-261227-lad]
---

# Edytor LAD jak w TIA Portal

## Zrobione
1. Zaznaczanie: klik, Shift+klik, strzałki; dwuklik lub Enter otwiera właściwości.
2. Przeciąganie z zielonymi miejscami wstawienia, także do gałęzi, innej sieci i z paska.
3. Schowek dla elementów i sieci, także między programami; wolne numery T/C.
4. Układ na jednej osi przewodu, bez nakładania.
5. Właściwości: jedno pole adresu, podpowiedzi tagów, sprawdzanie w trakcie pisania.
6. Edycja adresu, PT i PV na schemacie.
7. Wspólny Dialog dla wszystkich okien, po polsku, bez confirm i prompt przeglądarki.
8. Menu elementu i sieci: wstaw, przenieś, zwiń, zmień typ.
9. Pasek z grupami i zawijaniem, błędy przy elemencie i przycisk „Błędy”.

## Sprawdzenie
vitest 653/653, svelte-check 0/0, build, e2e 36 kontroli (Chrome), próby na żywo w jasnym i ciemnym motywie oraz w oknie 1024x700. Rust bez zmian, więc cargo nie było uruchamiane.

## Ograniczenia
- Bez zagnieżdżonych gałęzi w gałęzi.
- Zwinięcie sieci trwa do zamknięcia aplikacji.
- Menu główne, nawigator i widok Main są nadal po angielsku.
- Undo i Redo z paska menu macOS nie cofają zmian w schemacie; robią to skróty i menu Edit w oknie.

## Próba w oknie desktopowym (macOS, WebKit)
Osobna kopia z własnym identyfikatorem i danymi. Znalezione i poprawione:
- Przewody wystawały za prawą szynę i za złącze gałęzi: WebKit nie liczy `flex-basis` pustego elementu do szerokości.
- Select All z menu Edit zaznaczał tekst okna zamiast elementów.
- Numer timera był nieczytelny w trybie pracy, a pola w bloku miały różne szerokości (uwagi użytkownika).
- Końcówka przewodu za blokiem była zielona także bez zasilania.

Sprawdzone: przeciąganie, F2, podpowiedzi, właściwości, menu sieci, skróty i menu Edit (Cut, Copy, Paste, Select All). Schowek systemowy bez zmian.
Po poprawkach: vitest 655/655, svelte-check 0/0, e2e 37 kontroli.

## Pola nie przyjmują niemożliwych wartości
Uwaga użytkownika: okna pozwalały wpisać tekst tam, gdzie możliwa jest tylko liczba.
- Wspólny filtr `shared/lib/onlyAllowed.ts` z regułami `typingRules.ts` i `ladder/lib/fieldTyping.ts`: pisanie, wklejanie i upuszczanie. Kasowanie i cofanie działają zawsze. Odrzucony znak daje czerwone mignięcie i powód.
- `NumberInput.svelte` zamiast `type="number"`, które w WebKit wpuszcza litery, a wszędzie liczby spoza zakresu.
- Listy w regułach Modbus i w tagach nie dają wybrać połączeń, które backend odrzuca.
- Zajęta nazwa projektu lub programu jest zgłaszana w oknie.
- IW powyżej 1023 jest błędem adresu: taki rejestr nie istnieje.

Sprawdzenie: vitest 721/721, svelte-check 0/0, e2e 52 kontrole, wszystkie widoki w oknie WebKit. Rust bez zmian.
Niesprawdzone na żywo: pisanie z klawiatury IME oraz okna Windows i Linux.
