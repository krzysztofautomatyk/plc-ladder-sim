# Podręcznik użytkownika

English: [MANUAL.md](MANUAL.md)

Aplikacja służy do nauki i prób logiki sterownika na zwykłym komputerze. Nie steruje maszyną i **nie jest certyfikowanym
sterownikiem ani narzędziem bezpieczeństwa**. Czego nie robi albo robi inaczej niż sprzęt: [Znane ograniczenia](OGRANICZENIA.md).

## 1. Pierwsze pięć minut

1. Po pierwszym uruchomieniu kliknij **Zacznij od pierwszego ćwiczenia**. Otworzy się zadanie i pusty program.
2. **Dodaj sieć** (klawisz `N`), potem wstaw styki i cewkę z paska nad siecią albo klawiszami `1`–`8`. Kliknij adres, żeby go zmienić.
3. Uruchom PLC przyciskiem ▶ (F5, na Macu ⌘R). Wyjścia liczą się tylko w stanie RUN.
4. W panelu **Watch / Force** klikaj wejścia. Gruba linia w drabince to miejsce, przez które płynie sygnał.
5. **Sprawdź** uruchamia próbę na osobnej kopii PLC i mówi, w którym kroku program zawiódł. **Podpowiedź** pomaga, gdy utkniesz.

Wszystkie zadania: **Pomoc → Ćwiczenia…**. Gotowe projekty stoją w nawigatorze po lewej.

## 2. Okno

| Miejsce | Co tam jest |
| --- | --- |
| Pasek na górze | nowy, otwórz, zapisz, cofnij, start, stop i skróty do widoków; każda ikona ma podpis po najechaniu |
| Nawigator po lewej | projekty, programy, tabele Watch, tagi |
| Środek | karty z programami i widokami |
| Watch / Force po prawej | wartości na żywo; w oknie węższym niż 1200 px jest zwinięty do paska na krawędzi |
| Pasek stanu na dole | stan PLC, czas cyklu, Modbus, MCP, zapis projektu i **Komunikaty** |

Udane działania aplikacja ogłasza na kilka sekund. **Problem zostaje na ekranie, aż go zamkniesz**, a potem czeka na liście pod
**Komunikaty**. Rozmiar całego okna zmieniasz w **Widok → Powiększenie** (Ctrl `+`, Ctrl `-`, Ctrl `0`; na Macu ⌘). Domyślny
język i motyw, autozapis, kopia robocza bloków i skróty klawiszy są w **Ustawieniach aplikacji** (Ctrl `,`; na Macu ⌘ `,`).

## 3. Program w drabince

- **Adresy:** `I` wejścia, `Q` wyjścia, `M` bity, `R` rejestry, `R0.3` bit rejestru. Projekt Siemensa ma adresy `%I0.0`, `%Q0.0`, `%MW10`.
- **Styk normalnie zwarty na maszynie** (na przykład Stop): sygnał jest równy 1, gdy nikt nie naciska. W programie wstaw wtedy
  zwykły styk zwierny.
- **Gałąź równoległa** i zmiana kolejności: przeciągnij element. Wszystko cofa Ctrl+Z.
- **Zmiana w stanie RUN** działa od razu, jeśli program się kompiluje. Jeśli nie, dalej pracuje poprzedni, a aplikacja mówi dlaczego.
- **Dlaczego jest wyłączone?** (klawisz `?`) pokazuje, który styk przerywa sygnał.
- **Suwak:** w trybie edycji tabeli Watch zaznacz przy rejestrze **Suwak** i podaj **Min** i **Max**. Suwak i przyciski ±1, ±10, ±100 zapisują wartość od razu.
  Te same przyciski są w oknie **Force…**. Zakres obowiązuje tylko w tej tabeli.
- **Wymuszenie** trzyma wartość mimo programu. W panelu Watch jest oznaczone. Zdejmij je, zanim zaczniesz szukać błędu.
  STOP i FAULT same zdejmują wymuszenia wyjść `Q`, żeby wszystkie wyjścia były wyłączone.

Gdy program zrobi coś, czego PLC nie może policzyć (dzielenie przez zero, adres poza pamięcią), PLC przechodzi w **FAULT**
i wyłącza wyjścia. Pasek stanu mówi, co się stało. Popraw program i uruchom go jeszcze raz.

## 4. Projekty i pliki

- Projekt zapisuje się w pliku `.plcproj` (Ctrl+S). Przenosi się go jak każdy inny plik.
  **Plik → Eksportuj kopię projektu** daje plik dla innej osoby, a **Importuj projekt jako osobny** nie zastępuje żadnego projektu.
- Przy każdym zapisie poprzednia wersja zostaje obok jako `.bak`. Gdy plik jest uszkodzony, aplikacja czyta kopię i mówi o tym.
- Wersje projektu i porównanie zmian: [GitHub](GITHUB.md). Nic nie jest wysyłane bez Twojego kliknięcia.

## 5. Modbus TCP

**Komunikacja → Modbus TCP**. Serwer jest wyłączony, dopóki go nie włączysz, słucha tylko na tym komputerze (`127.0.0.1:5020`), a zapis
z zewnątrz wymaga osobnej zgody. Funkcje, mapa adresów i kody błędów: [MODBUS.md](MODBUS.md).

Dla komputera bez użytkownika jest [start ze zmiennej środowiskowej](SIEC_POMPOWNI.md#start-bez-użytkownika), pokazany na przykładzie
ośmiu pompowni, które tłoczą jedna do drugiej.

## 6. Projekt z TIA Portal i symulator S7

Wymiana z TIA Portal działa tylko w Windows z zainstalowanym TIA Portal i Openness: [TIA_PORTAL.md](TIA_PORTAL.md). Pracuj zawsze na kopii projektu.
Przeczytany projekt działa potem na każdym komputerze: [S7_SIMULATOR.md](S7_SIMULATOR.md). Bez TIA Portal zacznij od
**Pomoc → Przykład S7: linia pakowania**.

## 7. Gdy coś nie działa

| Objaw | Co zrobić |
| --- | --- |
| Wyjście się nie załącza | sprawdź, czy PLC jest w RUN, potem klawisz `?` na sieci, potem wymuszenia |
| Druga kopia programu się nie otwiera | działa jedna na użytkownika; poszukaj otwartego okna |
| Klient Modbus się nie łączy | czy serwer działa i na jakim porcie (pasek stanu); z innego komputera się nie połączy |
| Klient Modbus dostaje błąd przy zapisie | włącz zgodę na zapis; adres może być chroniony w mapie |
| „Ten widok przestał działać” | program i symulacja działają dalej; **Otwórz widok ponownie** |
| Aplikacja zakończyła się awarią | przy następnym starcie powie, gdzie jest opis |

**Pomoc → Zapisz diagnostykę…** zbiera dziennik i opisy awarii w jednym pliku ZIP. Nie ma w nim programów ani Twojej nazwy
użytkownika. Plik zostaje u Ciebie; komu i jak go wysłać: [WSPARCIE.md](WSPARCIE.md).
