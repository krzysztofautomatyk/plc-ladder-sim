# Zgodność z prawdziwym sterownikiem

Symulator służy do nauki i do prób logiki. **Żadnego wyniku z tej strony nie porównano z PLCSIM ani ze sterownikiem S7.**
Zachowanie wzięto z normy IEC 61131-3 i z pomocy STEP 7, a testy pilnują, żeby się nie zmieniło. Program na maszynę
sprawdza się w PLCSIM albo na sterowniku. Po angielsku: [en/COMPATIBILITY.md](en/COMPATIBILITY.md).

Znaczenie kolumny „Podstawa”:

- **test**: jest test w Rust, który opisuje oczekiwane zachowanie,
- **opis**: różnica jest znana i opisana, ale nikt jej nie usuwa,
- **brak**: symulator tego nie robi.

## Zwykły edytor LAD

| Element | Zachowanie | Podstawa |
| --- | --- | --- |
| Kolejność skanu | wejścia raz na początku, sieci od góry, wyjścia na końcu; wymuszenia na wejściach i wyjściach | test |
| Bit w słowie (`R0.3`) | zmienia się tylko ten bit, także gdy słowo jest wymuszone albo pisze je klient Modbus | test |
| TON, TOF, RTO | w skanie ze zboczem `ET` = 0, czas liczy się od następnego skanu | test |
| `ET` w rejestrze | jedno słowo bez znaku: najwyżej 65 535 ms, dłuższe czasy odmierza dokładnie, ale pokazuje 65 535 | opis |
| Rozdzielczość czasu | jeden skan; timer kończy w pierwszym skanie po upływie `PT` | opis |
| TP | impuls ma zawsze długość `PT`; nowy zaczyna się dopiero po końcu poprzedniego i nowym zboczu | test |
| CTUD | zbocza `CU` i `CD` w jednym skanie znoszą się; `R` ma pierwszeństwo przed `LD` | test |
| INT, DINT, REAL | DINT i REAL zajmują dwa rejestry, starsze słowo pierwsze; REAL → INT zaokrągla do parzystej | test |
| CTU, CTD | `Q` porównuje się w każdym skanie: CTU `CV >= PV`, CTD `CV <= 0`, także przed pierwszym `LD` | test |
| Zakres liczników | jak INT w S7: od −32 768 do 32 767, także poniżej zera; przy `PV` powyżej 32 767 od 0 do 65 535. Rejestr `CV` ma te same 16 bitów, więc −1 czytane jako WORD to 65 535 | test |
| Zmiana programu w RUN | nowy program przechodzi najpierw 20 skanów na kopii pamięci; gdy zatrzymałby sterownik, zostaje stary | test |
| MIN, MAX, MOD, AND, OR, XOR | jak w STEP 7; MOD i działania na bitach nie mają typu REAL | test |
| SHL, SHR, ROL, ROR | `IN2` to liczba miejsc; SHR na INT i DINT zachowuje znak; ujemna liczba miejsc to FAULT | test |
| LIMIT | gdy `MN` > `MX`, wynikiem jest `IN` | test |
| SEL, MUX | MUX ma dwa wejścia i `ELSE`; bez `ELSE` inny numer nie zmienia wyniku | test |
| NORM_X, SCALE_X | gdy `MIN` >= `MAX`, NORM_X nic nie zapisuje; wynik SCALE_X poza typem to FAULT | test |
| SR, RS | wygrywa wejście z cyfrą 1: `R1` w SR, `S1` w RS; dalej idzie stan bitu | test |
| P_TRIG, N_TRIG | zbocze zasilania sieci, przez jeden skan; pamięć ma element, nie adres | test |
| Dzielenie przez zero, wynik poza zakresem | CPU przechodzi w FAULT i wyłącza wyjścia; S7-1500 liczy dalej z `ENO` = 0 | test |

## Symulator S7 (kopia projektu TIA)

| Element | Zachowanie | Podstawa |
| --- | --- | --- |
| Liczby całkowite | przekroczenie zakresu zawija jak w S7-1500 | test |
| Zaokrąglanie | do parzystej (`ROUND`, konwersja REAL → INT) | test |
| Timery i liczniki IEC | czas od zegara CPU, nie od liczby cykli | test |
| `PT` timera IEC | przejmowany przy zboczu `IN`, zgodnie z pomocą TIA Portal V20; trwający impuls TP zachowuje swoją długość | test |
| TONR, którego wywołanie jest pomijane | liczy dalej, gdy ostatnie `IN` było 1 i ktoś czyta `Q` albo `ET`; pomoc TIA Portal tego nie rozstrzyga | niesprawdzone |
| Tryb ręczny | instrukcja **Krok** wykonuje jeden cykl i nie wstrzymuje okna programu | test |
| GRAPH: kroki, zdarzenia, tryby | kwalifikatory, zdarzenia i kolejność działań według pomocy TIA Portal V21 | test |
| GRAPH: tryb nauki, `T_PREV`, `T_NEXT`, `EN_SSKIP`, `DISP_*`, domyślne czasy kroków | nie ma | brak |
| Zmiana programu w RUN | wartości przechodzą po nazwie i typie, a program jest najpierw próbowany na kopii. Prawdziwy CPU próby nie robi, a zmiana struktury może w nim wyzerować cały blok danych; komunikat wymienia takie bloki | test |
| OB121 | błąd programu wywołuje OB121 i CPU działa dalej | test |
| OB zdarzeń sprzętu | nie wykonują się, raport zgodności je wymienia | test |
| OB80 | za długi cykl wywołuje OB80 i dostaje czas jeszcze raz; drugi raz w tym samym cyklu albo bez OB80 CPU przechodzi w STOP. Miarą jest liczba kroków, nie milisekundy | test |
| Priorytety OB | OB cykliczne wykonują się między cyklami, nie przerywają OB1 w środku | opis |
| Czas cyklu | zależy od komputera, nie od CPU w projekcie | opis |
| Safety | uproszczona zwykła logika; nie jest programem bezpieczeństwa | opis |
| `DIAG` bloków Safety | ESTOP1: bity 0, 6, 7; FDBACK: 0, 1, 6, 7; SFDOOR: 1, 2, 3, 6, 7; EV1oo2DI: 0, 1, 2, 6, 7; TWO_H_EN: 0, 1, 4, 5, 7, według pomocy STEP 7 Safety V20. Bity „ACK stale 1” (5), bit 4 ESTOP1 i bit 2 FDBACK zostają 0: pomoc nie podaje, kiedy powstają | test |
| Pasywacja F-I/O | nie ma; raport zgodności wymienia moduły, których bloki danych program czyta | brak |
| Komunikacja, diagnostyka, `GET_ERROR`, pamięć trwała | nie ma | brak |

## Jak dopisać wynik porównania

Porównanie wymaga Windows, TIA Portal i PLCSIM z licencją. Ten sam program i te same wejścia uruchamia się w obu, a w
tabeli zapisuje się wersję PLCSIM, datę i różnicę. Do repozytorium trafia tylko program napisany na potrzeby próby, nigdy
dane z zakładu.
