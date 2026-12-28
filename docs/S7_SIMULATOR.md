# Symulator S7

Wykonuje w aplikacji program zaimportowany z TIA Portal: bez TIA Portal, bez PLCSIM i bez sterownika. Służy do nauki
i prób. Nie zastępuje testu na sterowniku ani odbioru programu Safety.

## Jak używać

1. Otwórz projekt z importem z TIA Portal i kliknij **Symuluj program**, a potem **Uruchom**.
2. Otwórz dowolny blok. Przewody i piny pokazują wartości, w SCL i STL stoją one obok linii, a w GRAPH świeci aktywny krok.
   Gdy blok jest wywoływany w wielu miejscach, wybierz wywołanie z listy **Podgląd wywołania**.
3. Wartości zmieniasz w tabelach tagów, blokach danych, na liście I/O i przy modułach: bit kliknięciem, resztę przez
   wpisanie. Kłódka wymusza wartość.
4. Strona **Symulacja** w drzewie ma listę obserwowanych zmiennych z wykresem, zdarzenia CPU, wymuszenia oraz pełny
   spis tego, czego symulator nie robi albo robi inaczej.

Klient AI może przez MCP czytać program i wartości oraz sprawdzać program na osobnej kopii, a z dostępem „Pełny dostęp”
także sterować symulacją i zmieniać wartości startowe ([INDUSTRIAL_MCP.md](INDUSTRIAL_MCP.md)).

## Co jest wykonywane

- Języki: LAD, FBD, SCL, STL i GRAPH; bloki OB, FB, FC z multiinstancjami, DB, typy PLC, tablice, wycinki (`%X0`).
- OB startowe, cykliczne i `ProgramCycle`. Bez `CyclicTime` w imporcie okres OB30-OB38 jest domyślny dla numeru.
- Timery i liczniki IEC, timery S5, zbocza, matematyka, konwersje, teksty, czas, kopiowanie bloków, Serialize.
- GRAPH: tryby automatyczny, półautomatyczny (TAP, TOP) i ręczny, zdarzenia akcji, Interlock, Supervision i potwierdzanie.
- Z Safety: ESTOP1, FDBACK, SFDOOR, EV1oo2DI, TWO_HAND i ACK_GL, w uproszczonej postaci i jako zwykła logika.
- `DPRD_DAT` i `DPWR_DAT` przenoszą telegramy pod adresami modułów z konfiguracji.
- Bajt zegarowy i systemowy według ustawień CPU.

## Czego nie ma

- Sprzętu poza opisem instalacji (niżej). Wejścia, których opis nie zna, mają wartości wpisane przez użytkownika.
- Komunikacji i diagnostyki (TCON, TSEND, RDREC, DeviceStates i podobne). Kończą się od razu, bez błędu i bez danych.
- Stałych sprzętowych, poza adresami modułów: mają wartość 0.
- `GET_ERROR`, OB80 i czasu nadzoru cyklu, przerwań opóźnionych, pamięci trwałej po zaniku zasilania, pasywacji F-I/O.
- Bloków, których TIA Portal nie wydało. Wywoływane są z nich tylko te FC bez parametrów, które znają odsyłacze.

Błąd programu, na przykład indeks poza tablicą, zatrzymuje CPU i wyłącza wyjścia. Gdy projekt ma OB121, CPU działa dalej,
a błąd jest na liście zdarzeń. Pętla bez końca także zatrzymuje CPU.

## Instalacja

Strona **Instalacja** łączy wyjścia programu z jego wejściami, więc linia odpowiada tak, jakby stała obok. Opis jest plikiem
JSON (**Wczytaj opis…**), zapisuje się z projektem i ma te części:

| Część | Co robi |
| --- | --- |
| `initial` | wartości wejść od początku, na przykład zamknięte osłony |
| `start` | przyciski, które kolejno naciska **Rozruch linii** (`at` i `hold` w ms) |
| `links` | sygnał `to` idzie za wyrażeniem `when` w składni SCL, z opóźnieniami `onMs` i `offMs` |
| `drives` | napędy SINAMICS G120: słowa telegramu wskazane w opisie, słowo sterujące, stany, rampy, hamowanie, STO |
| `pulses` | impulsy zależne od drogi napędu |
| `tracks`, `carriers` | tory ze stoperami, czujnikami i wyjazdami oraz wózki, które ustawiają się w kolejce |

Napęd można wprowadzić w usterkę, a wózek przestawić na inny tor. Opis jest modelem: pokazuje logikę programu, a nie
mechanikę ani czasy prawdziwej maszyny.

## Edytory

**Edytuj** przy bloku otwiera go do zmian, a **Nowy blok…** w drzewie tworzy FB, FC, OB, DB albo typ danych.

- FBD i LAD: instrukcja z palety, kliknięcie pinu wpisuje zmienną, neguje albo prowadzi przewód. Pola układają się same.
- SCL i STL: kolorowanie i podpowiedzi nazw po `#` oraz `"`.
- GRAPH: kroki, akcje z kwalifikatorami, przejścia, warunki, rozgałęzienia przez listę kroków przed przejściem i za nim.
- Interfejs bloku, zmienne DB i pola typu danych.

**Zastosuj** (Ctrl+S) zapisuje blok w aplikacji i ładuje program do symulatora, który zaczyna od wartości startowych.
Miejsca, których symulator nie rozumie, są wypisane nad blokiem. **Cofnij do TIA** przywraca blok z importu. Kolejny import
nie usuwa zmian zrobionych tutaj.

Aplikacja nie zapisuje tych zmian w projekcie TIA Portal. Bloki SCL, DB i typy danych można przenieść plikiem
(**Źródło dla TIA…**, w TIA Portal *External source files*). LAD, FBD, STL i GRAPH trzeba przenieść ręcznie.

## Jak to działa

Kod jest w `src-tauri/src/s7/`. `scl`, `graph`, `stl` i `seq` czytają języki, `lower` i `lib` ustalają znaczenie nazw
i instrukcji, wynikiem jest wspólny kod pośredni (`ir`), a `exec` go wykonuje. Pamięć ma układ bajtów bloku ze standardowym
dostępem. Czas symulacji biegnie krokami o długości cyklu, więc ten sam program i te same wejścia dają zawsze ten sam wynik.

Blok wykonuje się na dwa sposoby. Oglądany idzie instrukcja po instrukcji i zapamiętuje wartości do podglądu. Pozostałe mają
kod spłaszczony do małych kroków z jednym bitem pod ręką (`lean`, `fast`). Testy liczą każdy cykl oboma sposobami i porównują
całą pamięć, więc zmiana w jednym z nich, której nie ma w drugim, kończy się błędem.

To, co tworzą edytory, jest w `src/features/mirror/edited.blocks.json`: pisze go test okna, a wykonuje test symulatora.

Podstawą zachowania są podręczniki Siemensa: STEP 7 (pomoc do instrukcji LAD, FBD, SCL, STL i GRAPH), *SIMATIC Safety –
Configuring and Programming* oraz SINAMICS G120 (wpisy 109757227 i 109817921). Wyników nie porównano z PLCSIM ani ze sterownikiem.

Własny projekt sprawdza test `s7_lab`: `S7_PROJECT=<rozpakowany import .json> cargo test --lib s7_lab -- --ignored --nocapture`.
