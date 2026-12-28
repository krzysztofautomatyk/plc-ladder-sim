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

## Co jest wykonywane

- Języki: LAD, FBD, SCL, STL i GRAPH; bloki OB, FB, FC z multiinstancjami, DB, typy PLC, tablice, wycinki (`%X0`).
- OB startowe, cykliczne i `ProgramCycle`. Bez `CyclicTime` w imporcie okres OB30-OB38 jest domyślny dla numeru.
- Timery i liczniki IEC, timery S5, zbocza, matematyka, konwersje, teksty, czas, kopiowanie bloków, Serialize.
- Z Safety: ESTOP1, FDBACK, SFDOOR, EV1oo2DI, TWO_HAND i ACK_GL, w uproszczonej postaci i jako zwykła logika.
- Bajt zegarowy i systemowy według ustawień CPU.

## Czego nie ma

- Sprzętu: wejścia mają wartości wpisane przez użytkownika, a wyjścia niczego nie poruszają.
- Komunikacji i diagnostyki (TCON, TSEND, RDREC, DeviceStates i podobne). Kończą się od razu, bez błędu i bez danych.
- Stałych sprzętowych: mają wartość 0.
- Bloków, których TIA Portal nie wydało. Wywoływane są z nich tylko te FC bez parametrów, które znają odsyłacze.

Błąd programu, na przykład indeks poza tablicą, zatrzymuje CPU i wyłącza wyjścia. Gdy projekt ma OB121, CPU działa dalej,
a błąd jest na liście zdarzeń. Pętla bez końca także zatrzymuje CPU.

## Jak to działa

Kod jest w `src-tauri/src/s7/`. `scl`, `graph`, `stl` i `seq` czytają języki, `lower` i `lib` ustalają znaczenie nazw
i instrukcji, wynikiem jest wspólny kod pośredni (`ir`), a `exec` go wykonuje. Pamięć ma układ bajtów bloku ze standardowym
dostępem. Czas symulacji biegnie krokami o długości cyklu, więc ten sam program i te same wejścia dają zawsze ten sam wynik.

Blok wykonuje się na dwa sposoby. Oglądany idzie instrukcja po instrukcji i zapamiętuje wartości do podglądu. Pozostałe mają
kod spłaszczony do małych kroków z jednym bitem pod ręką (`lean`, `fast`). Testy liczą każdy cykl oboma sposobami i porównują
całą pamięć, więc zmiana w jednym z nich, której nie ma w drugim, kończy się błędem.

Własny projekt sprawdza test `s7_lab`: `S7_PROJECT=<rozpakowany import .json> cargo test --lib s7_lab -- --ignored --nocapture`.
