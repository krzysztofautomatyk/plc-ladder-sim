# Symulator S7

Wykonuje w aplikacji program zaimportowany z TIA Portal: bez TIA Portal, bez PLCSIM i bez sterownika. Służy do nauki
i prób. Nie zastępuje testu na sterowniku ani odbioru programu Safety.
Po angielsku: [en/S7_SIMULATOR.md](en/S7_SIMULATOR.md).

## Jak używać

Bez TIA Portal: **Pomoc → Przykład S7: linia pakowania** zakłada projekt z programem w LAD, SCL i GRAPH, instalacją
i wizualizacją. Kliknij **Uruchom**, a potem **Rozruch linii**. Przykład powstaje w `src-tauri/src/s7/example.rs`.

Z własnym projektem:

1. Otwórz projekt z importem z TIA Portal i kliknij **Symuluj program**, a potem **Uruchom**.
2. Otwórz dowolny blok. Przewody i piny pokazują wartości, w SCL i STL stoją one obok linii, a w GRAPH świeci aktywny krok.
   Gdy blok jest wywoływany w wielu miejscach, wybierz wywołanie z listy **Podgląd wywołania**.
3. Wartości zmieniasz w tabelach tagów, blokach danych, na liście I/O i przy modułach: bit kliknięciem, resztę przez
   wpisanie. Kłódka wymusza wartość.
   Kliknięcie liczby w podglądzie bloku albo **AUTO** przy wartości wybiera zapis: dziesiętny, szesnastkowy albo binarny.
   W edytorze LAD i FBD prawy przycisk na stałej, na przykład `16#047E`, zapisuje ją dziesiętnie, szesnastkowo albo binarnie; wartość się nie zmienia.
   Wybór zostaje w projekcie, osobno dla każdej zmiennej. To samo działa w tabeli Watch i na blokach drabinki.
   Klik w element albo zmienną daje menu: ustaw, wymuś, **Dodaj do Watch**, **Zmień element…**. Zmienne S7 stoją na górze panelu Watch, liczby także z suwakiem.
4. Strona **Symulacja** w drzewie ma listę obserwowanych zmiennych z wykresem ostatniej minuty czasu CPU (rysuje go każdy cykl,
   więc widać też impuls jednego cyklu), zdarzenia CPU, wymuszenia oraz pełny
   spis tego, czego symulator nie robi albo robi inaczej.

Klient AI może przez MCP czytać program i wartości oraz sprawdzać program na osobnej kopii, a z dostępem „Pełny dostęp”
także sterować symulacją i zmieniać wartości startowe ([INDUSTRIAL_MCP.md](INDUSTRIAL_MCP.md)).

## Co jest wykonywane

- Języki: LAD, FBD, SCL, STL i GRAPH; bloki OB, FB, FC z multiinstancjami, DB, typy PLC, tablice, wycinki (`%X0`).
- OB startowe, cykliczne i `ProgramCycle`. OB cykliczny rusza pierwszy raz po swoim okresie i przesunięciu fazy. Bez `CyclicTime` w imporcie okres OB30-OB38 jest domyślny dla numeru.
- Timery i liczniki IEC (`Q` i `ET` odświeżają się także przy odczycie, nie tylko przy wywołaniu), timery S5, zbocza, matematyka, konwersje, teksty, czas, kopiowanie bloków, Serialize.
- GRAPH: tryby automatyczny, półautomatyczny (TAP, TOP) i ręczny, zdarzenia akcji, Interlock, Supervision i potwierdzanie.
- Z Safety: ESTOP1, FDBACK, SFDOOR, EV1oo2DI, TWO_HAND i ACK_GL, w uproszczonej postaci i jako zwykła logika.
  `DIAG` mówi, dlaczego blok nie zwalnia wyjścia; które bity działają, jest w [COMPATIBILITY.md](COMPATIBILITY.md).
- `DPRD_DAT` i `DPWR_DAT` przenoszą telegramy pod adresami modułów z konfiguracji.
- Bajt zegarowy i systemowy według ustawień CPU.
- Przypisanie SCL, które traci zakres albo ułamek (`Int := Real`), wykona się, ale raport zgodności je wymienia:
  TIA Portal takiego wiersza nie skompiluje.

## Czego nie ma

- Sprzętu poza opisem instalacji (niżej). Wejścia, których opis nie zna, mają wartości wpisane przez użytkownika.
- Komunikacji i diagnostyki (TCON, TSEND, RDREC, DeviceStates i podobne). Kończą się od razu, bez błędu i bez danych.
- Stałych sprzętowych, poza adresami modułów: mają wartość 0.
- `GET_ERROR`, czasu nadzoru cyklu w milisekundach, przerwań opóźnionych, pamięci trwałej po zaniku zasilania, pasywacji F-I/O.
- Pozostałych OB zdarzeń (na przykład OB82, OB83, OB86): sprzęt niczego nie zgłasza. Raport zgodności je wymienia.
- Bloków, których TIA Portal nie wydało. Wywoływane są z nich tylko te FC bez parametrów, które znają odsyłacze.

Błąd programu, na przykład indeks poza tablicą, zatrzymuje S7-1500 i wyłącza wyjścia. Gdy projekt ma OB121, CPU działa
dalej, a błąd jest na liście zdarzeń. S7-1200 (`6ES7 21…`) nie ma OB121 i działa dalej zawsze, jak podaje pomoc STEP 7. Pętla bez końca
najpierw wywołuje OB80, jeśli projekt go ma, a cykl dostaje swój czas jeszcze raz; potem zatrzymuje CPU.

Co z tego sprawdzono i czym, mówi [COMPATIBILITY.md](COMPATIBILITY.md).

## Instalacja

Strona **Instalacja** łączy wyjścia programu z jego wejściami, więc linia odpowiada tak, jakby stała obok. **Edytuj opis**
pokazuje tabele napędów, torów, wózków, powiązań, impulsów i wartości początkowych; karta **JSON** ma cały opis jako tekst. Można go też
wczytać z pliku (**Wczytaj opis…**). Zapisuje się z projektem i ma te części:

| Część | Co robi |
| --- | --- |
| `initial` | wartości wejść od początku, na przykład zamknięte osłony |
| `start` | przyciski, które kolejno naciska **Rozruch linii** (`at` i `hold` w ms) |
| `links` | sygnał `to` idzie za wyrażeniem `when` w składni SCL, z opóźnieniami `onMs` i `offMs` |
| `drives` | napędy SINAMICS G120: słowa telegramu wskazane w opisie, słowo sterujące, stany, rampy, hamowanie, STO |
| `pulses` | impulsy zależne od drogi napędu |
| `controls` | sygnały, którymi obsługuje się linię: `switch`, `button` albo `value`; `inverted` to styk rozwierny |
| `ready` | warunki startu w kolejności szukania; z `withinMs` dopiero po takim czasie od rozruchu |
| `tracks`, `carriers` | tory ze stoperami, czujnikami i wyjazdami oraz wózki, które ustawiają się w kolejce |

Napęd można wprowadzić w usterkę, a wózek przestawić na inny tor. Opis jest modelem: pokazuje logikę programu, a nie
mechanikę ani czasy prawdziwej maszyny.

## Sygnały

Strona **Sygnały** pokazuje ten sam opis od strony obsługi, a **Edycja** zmienia go bez pisania pliku:

- **Dlaczego linia nie rusza**: warunki startu, a przy niespełnionym nazwy sygnałów, których brakuje. **Co to ustawia?**
  prowadzi od takiego sygnału do sieci, która go ustawia, z jej warunkiem i następnymi brakującymi sygnałami. Przycisk
  z nazwą bloku otwiera tę sieć. Gdy nic w programie sygnału nie ustawia albo robi to blok bez kodu, można go stąd
  dopisać do wartości początkowych jako założenie.
- **Obsługa**: przełączniki, przyciski i wartości. Przycisk działa, dopóki się go trzyma, co najmniej przez dwa cykle.
- **Muszą być od początku**: wartości wpisywane przy każdym starcie sterownika, ich pochodzenie i znacznik „założenie”,
  gdy program ich nie potwierdza. **Zapisz obecną** robi z bieżącej wartości początkową.
- **Zestawy zmiennych**: wiele wartości, które wpisuje jeden przycisk na wizualizacji.
- **Rozruch**: przyciski, które po kolei naciska **Rozruch linii**.

Śledzenie nie obejmuje wskaźników, adresów bezwzględnych ani warunków `IF` wokół przypisań SCL. W bloku wywoływanym
wiele razy zmienne lokalne zostają pod swoją nazwą, bo nie wiadomo, o które wywołanie chodzi.

⌘Z cofa na stronach Sygnały, Wizualizacja i Instalacja zmiany opisu, a nie programu LAD. Wczytywany plik jest najpierw
sprawdzany w całości: z nieznanym polem albo złą wartością nie zmienia niczego. Import trafia do dziennika audytu
(`S7_SCENE_IMPORT`) z liczbą założeń, osobno dla sygnałów bezpieczeństwa.

## Wizualizacja

Strona **Wizualizacja** pokazuje linię na ekranach 2D. **Podgląd** żyje razem z symulacją, **Edycja** zmienia rysunek:

- Elementy: symbol SVG, tekst, wartość zmiennej i tor, na którym wózki, stopery i czujniki rysują się same.
- Każdy symbol ma parametry (na przykład `on`), a element wpisuje w nie bit albo warunek SCL. Napęd z opisu instalacji
  daje warunki `@run`, `@ready`, `@fault`, `@dead` i wartość `@speed`.
- **Edytuj symbol** pokazuje warstwy rysunku i reguły: gdy warunek jest spełniony, warstwa zmienia kolor, miga, znika,
  przesuwa się albo obraca. Z kilku pasujących reguł wygrywa ostatnia. Można wczytać własny plik `.svg`.
- Kliknięcie elementu może nacisnąć przycisk, przełączyć bit, wpisać wartość albo cały zestaw wartości,
  otworzyć inny ekran albo zrobić rozruch.
- Szare kreskowanie znaczy, że zmiennej z warunku nie ma w programie. To nie to samo co FALSE.

- Biblioteka ma symbole maszyn i transportu (przenośniki, Power & Free, stopery, podnośniki, roboty, czujniki,
  sygnalizację), ikony Siemens iX i wybrane znaki ISO 7010. Ikony są na licencji MIT, znaki w domenie publicznej albo
  na CC0; teksty pokazuje okno **O programie**. Znak na rysunku nie zastępuje oznakowania maszyny.

### Przycisk „Ustaw zmienne”

W edycji **Przycisk „Ustaw zmienne”** wstawia przycisk razem z pustym zestawem. Każdy inny element też może ustawiać
zestaw: wybierz to w polu **Kliknięcie**. Projekt mieści 20 zestawów, a zestaw 100 zmiennych.

- **Więcej** obok przycisku pokazuje wszystkie zmienne zestawu: wartość teraz i po kliknięciu, skąd pochodzi i dlaczego
  taka. Lista mówi, co się zmieni, a co stoi na przeszkodzie. Nazwa zmiennej prowadzi do tego, co ją ustawia.
- Zestaw wpisuje się w całości albo wcale. Gdy jednej zmiennej nie ma w programie, jest wymuszona albo wartość nie pasuje
  do typu, nie zmienia się nic.
- Wartości wpisują się raz, między cyklami, i nie są wymuszane. To, co zapisuje program albo powiązanie z instalacji,
  w następnym cyklu wraca; lista pokazuje wtedy, że zmienna ma już inną wartość.
- **Przywróć poprzednie** wpisuje wartości sprzed kliknięcia. Tego, co program zrobił w międzyczasie, nie cofa. O sygnały safety pyta także wtedy, gdy zestaw zmieniono lub usunięto po kliknięciu.
- Przycisk działa w RUN i w pauzie. Sygnały chwilowe, na które program czeka zboczem, należą do rozruchu i obsługi.
- Przy sygnałach safety aplikacja pyta za każdym razem i wymienia je z nazwy. Rozpoznaje je po module, po pochodzeniu
  i po nazwie, więc może któregoś nie znać.
- Zestaw od AI albo z pliku to propozycja: przycisk zaczyna działać po **Zatwierdź zestaw**.

Dziennik audytu dostaje wpisy `S7_SET_APPLY` i `S7_SET_BACK` z wartościami przed i po oraz `S7_SET_APPROVED`.
Zestawy są od wersji 1.13. Starsza wersja nie odczyta opisu instalacji, w którym jest zestaw.

### Sygnały na rysunku

**Mapa wszystkich sygnałów** tworzy ekran z każdym użytym wejściem i wyjściem: przy urządzeniach, które pokazują ekrany
paneli, a resztę obok, według szafy i stacji. Położenia aplikacja nie zgaduje, więc układ jest schematyczny. Nowe grupy to
propozycje (przerywana ramka) do poprawienia i zatwierdzenia. Pasek nad rysunkiem liczy, ile sygnałów ma już miejsce,
i włącza warstwy. W edycji reszta czeka na liście **Bez miejsca**, skąd się ją przeciąga.

- Koło to wejście, kwadrat wyjście, romb sieć. Pełny znak to 1, pusty 0, kreskowany nie ma danych.
- Ośmiokąt z **F** oznacza sygnał safety: ciągły, gdy moduł jest bezpieczny w konfiguracji sprzętu, przerywany, gdy
  wskazuje na to tylko nazwa lub komentarz. Taki sygnał potwierdza człowiek w panelu; zapis obejmuje datę i adres
  i trafia do dziennika audytu (`S7_SAFETY_SIGNAL`). Po zmianie adresu potwierdzenie przestaje obowiązywać.
- Dwa kanały jednego urządzenia to jeden znak. Różne wartości kanałów pokazuje **≠**.

Kliknięcie znaku otwiera panel, a nie przełącza sygnału: opis, moduł, wartość, miejsca w programie i to, co ustawia
sygnał. Na stronie Sygnały przycisk **Pokaż na linii** prowadzi do znaku. ⌘ (Ctrl) z kółkiem myszy przybliża.

### Strefy i skutki safety

**Policz skutki** otwiera po kolei każdy styk obwodu z opisu instalacji na kopii sterownika i zapisuje, które napędy
tracą moment. Styki o tym samym skutku tworzą strefę. **Przewidź, co stanie** to ćwiczenie na tych wynikach.

To model, nie dowód bezpieczeństwa. Obwód pochodzi z opisu instalacji; bloki F bez kodu w eksporcie nie są wykonywane,
a kwitowanie i czasy reakcji nie są sprawdzane. Wynik dotyczy stanu z chwili próby i pojedynczych styków, a napędu,
który nie miał wtedy momentu, próba nie ocenia. Styk powiązany z sygnałem tylko po nazwie jest tak opisany.

Rysunki przechodzą przez listę dozwolonych elementów i atrybutów (`src/features/hmi/svgAllowed.json`). Skrypty, obrazy,
odnośniki i adresy z zewnątrz są usuwane.

Opis i wizualizacja zapisują się w projekcie, więc plik `.plcproj` wystarczy, żeby ktoś inny z nich korzystał.
**Eksportuj…** zapisuje same sygnały, instalację i wizualizację (`.plcscene.json`) dla osoby, która ma ten sam program.
Obie strony mają własne **Cofnij**. Może je też przygotować [AI podłączone przez MCP](INDUSTRIAL_MCP.md).

## Scenariusze testów

Strona **Scenariusze testów** sprawdza program tak samo za każdym razem. Scenariusz ma kroki: co ustawić, co wymusić, ile czasu ma
minąć i jakie wartości mają być na końcu. Każdy zaczyna od wartości początkowych na osobnej kopii sterownika, w czasie wirtualnym,
więc symulacja w oknie pracuje dalej bez zmian. **Zapisz raport** daje wynik jako plik. Scenariusze zapisują się w projekcie.
Sprawdzane są zapisane bloki: niezastosowanej zmiany scenariusz nie widzi.

## Nagranie przebiegów

Strona **Nagranie przebiegów** zapisuje do 16 zmiennych cykl po cyklu, razem do 10 000 próbek, wokół wybranej chwili. Wyzwalaczem jest
zmienna, która osiąga próg albo spada poniżej niego; bez wyzwalacza nagranie rusza od razu. Część próbek może pochodzić sprzed wyzwolenia.
Nagranie zapisuje się do pliku.

## Edytory

Kliknięty blok otwiera się od razu do zmian, a w trakcie symulacji pokazuje wartości; między jednym a drugim przełączają
**Edycja** i **Symulacja**. W symulacji kliknięcie zmienia zmienną: bit od razu, liczbę po wpisaniu wartości; prawy przycisk
wymusza, zwalnia, dodaje do Watch i pokazuje użycia. Zmienną, którą program zapisuje w każdym cyklu (cewka, wyjście bloku), kliknięcie wymusza, a następne zwalnia; w rysunku stoi przy niej **F**. Kliknięcie parametru bloku zmienia zmienną, którą podłączył blok wywołujący. Styki, cewki i ramki świecą jak w TIA Portal: zielona linia ciągła to stan spełniony, niebieska przerywana niespełniony, szara to sieć, której program nie wykonał. Wartość stoi w kolorowym polu tuż nad nazwą zmiennej: zielonym (TRUE), niebieskim (FALSE) albo fioletowym (liczba); nazwa nie ma pola. Wymuszenie trzyma wartość także między sieciami i instrukcjami SCL; w prawdziwym S7-1500 wymusza się tylko wejścia i wyjścia. Gdy wartość nadpisze coś innego, aplikacja to mówi. Nic nie otwiera się samo. **Nowy blok…** w drzewie tworzy FB, FC, OB, DB albo typ danych.

- **Networki:** przycisk **Dodaj nowy network** pod ostatnim; obok LAD, FBD, STL i SCL. Network przenosi się za nazwę.
- **Panel po prawej** ma zakładki **Instrukcje** i **Watch / Force**. Szerokość zmienia się myszą. Aby widzieć oba naraz, odepnij Watch jako osobne okno.
- **LAD i FBD:** instrukcje przeciąga się z listy po prawej, a bloki także z drzewa projektu. Zielone kwadraty pokazują, gdzie
  można upuścić. Elementy przenosi się między networkami, z Ctrl kopiuje. Timer, licznik i FB dostają instancję same.
  Network zmienia język między LAD i FBD.
- **STL i SCL:** podpowiedzi, wywołanie bloku z parametrami, błędy w trakcie pisania, znajdź i zamień (Ctrl+F).
- **Podpowiedzi SCL:** od pierwszej litery szablony (`IF`, `CASE`, `FOR`…), słowa, funkcje i zmienne. Tab albo Enter wstawia zaznaczoną pozycję;
  po całym słowie Enter zaczyna nowy wiersz, a szablon wstawia wtedy Tab. W nawiasach widać parametry funkcji albo bloku. Ctrl+Spacja otwiera listę.
- **Błędy SCL:** funkcja, której nie ma (z podpowiedzią właściwej), brakujący parametr, średnik albo wartość, nazwa bez `#` lub cudzysłowu.
  Funkcja, którą zna tylko TIA Portal, jest ostrzeżeniem.
- **SCL dodatkowo:** ostrzeżenie, gdy wartość nie pasuje do typu zmiennej albo parametru; `REGION`, `IF`, `CASE` i pętle zwija strzałka
  obok wiersza albo Ctrl+Shift+[ i ]; w czasie symulacji zmienna pod myszą albo kursorem pokazuje swoją wartość.
- **GRAPH:** schemat z gałęziami alternatywnymi i równoległymi, skokami i końcem; obok kroku tabela akcji, Interlock
  i Supervision. Krok przenosi się myszą.
- **Interfejs, DB i typ danych:** tabela z typami, wartościami początkowymi i kolejnością zmienianą myszą.

| Klawisz | Co robi w LAD i FBD |
| --- | --- |
| F9, F10, Shift+F7 | styk zwierny, rozwierny, cewka (w FBD: bramki & i >=1) |
| F8 | pusty blok, wpisz jego nazwę |
| Shift+F8, Shift+F9, Shift+F10 | otwórz gałąź, zamknij gałąź, styk równolegle |
| Alt+F9 | negacja |
| Enter albo pisanie | zmienna przy zaznaczonym elemencie; Enter prowadzi do następnego pustego miejsca |
| Ctrl+F | szukaj w całym projekcie (też **Edycja → Szukaj w całym projekcie**; obok **Szukaj w sieciach** otwartego bloku), a w tekście STL i SCL znajdź i zamień |
| Ctrl+R | nowy network za obecnym |

Na Macu zamiast Ctrl jest ⌘.

**Zastosuj** (Ctrl+S) zapisuje blok w aplikacji i ładuje program do symulatora.

- **W RUN i w pauzie** sterownik nie staje. Program jest najpierw budowany i próbowany na kopii z obecnymi wartościami (sekunda czasu CPU).
  Jeżeli jest w porządku, zmienne, timery, liczniki, sekwencje, wymuszenia i instalacja przechodzą po nazwach między dwoma cyklami.
  Wartość początkową dostają tylko zmienne nowe albo ze zmienionym typem; komunikat je wymienia. OB rozruchu nie wykonuje się drugi raz.
- **Gdy program jest zły**, nic się nie zmienia: sterownik i projekt zostają przy starej wersji, szkic zostaje w edytorze, a nad blokiem są
  powody z numerem networku. Powodem jest nowe niezrozumiałe miejsce, błąd, który zatrzymałby CPU, albo wymuszona zmienna, której już nie ma.
  **Zapisz i wczytaj od nowa** zapisuje blok mimo to, a program zaczyna od wartości początkowych.
- **Próba nie jest dowodem.** Błąd w gałęzi, do której program jeszcze nie wszedł, pojawi się później. Wyjście, którego nikt już nie zapisuje,
  trzyma ostatnią wartość. Zapamiętany stan i cofnięcie zestawu zmiennych przepadają, bo znają stary układ pamięci.
- **W STOP** program zaczyna od wartości początkowych.
- **Kilka bloków naraz:** gdy zmienionych jest więcej, **Wszystkie** zapisuje je jako jedną zmianę. Jeżeli jeden jest zły, nie zapisuje się żaden.
- **Zmieniony interfejs:** **Więcej → Zaktualizuj wywołania…** dopasowuje ramki wywołań w innych blokach LAD, FBD i GRAPH i wymienia piny, które
  straciły zmienną. Wywołania w STL i SCL poprawia się ręcznie.
- **Więcej → Pokaż zmiany…** stawia obok siebie blok przed zmianą i po niej. To samo widać przed cofnięciem bloku i przed wysłaniem do TIA Portal.
- **Skąd ta wartość?** w menu zmiennej, na przykład cewki, mówi podczas symulacji, co ją ustawia i których warunków brakuje.
- **Kopia robocza:** niezastosowane zmiany kopiują się co kilka sekund na dysk. Po awarii aplikacja pyta, czy je odzyskać. Autozapis ich nie
  zapisuje w projekcie ani nie ładuje do sterownika. Odstęp ustawia się w **Ustawieniach aplikacji**.
- **Tagi PLC:** **Edytuj** w tabeli tagów zmienia nazwy, typy, adresy i komentarze. Zmiana nazwy nie zmienia bloków, a do TIA Portal tagi trzeba przepisać.
- **Kilka CPU w projekcie:** wybór na pasku symulacji mówi, który z nich jest symulowany.

Miejsca, których symulator nie rozumie, są wypisane nad blokiem. **Cofnij do TIA** przywraca blok z importu, po pytaniu. Kolejny import
nie usuwa zmian zrobionych tutaj.

**Więcej → Wyślij do TIA…** zapisuje zmieniony blok LAD, FBD, STL, SCL, GRAPH albo DB w projekcie otwartym w TIA Portal:
[jak to działa i czego nie wyśle](TIA_PORTAL.md#zmienione-bloki-z-powrotem). Bloki SCL, DB i typy danych można też przenieść
plikiem (**Źródło dla TIA…**, w TIA Portal *External source files*).

Czego w edytorze GRAPH brakuje wobec TIA Portal: tryb nauki (*learning mode*), trwałe przetwarzanie blokad, domyślne czasy
kroków, parametry `EN_SSKIP` i `DISP_*`, zmienne kroku `T_PREV`, `T_NEXT` i `T_NO`, gotowy element `CMP>T_MAX`
(wpisz zwykłe porównanie z czasem kroku).

## Jak to działa

Kod jest w `src-tauri/src/s7/`. `scl`, `graph`, `stl` i `seq` czytają języki, `lower` i `lib` ustalają znaczenie nazw
i instrukcji, wynikiem jest wspólny kod pośredni (`ir`), a `exec` go wykonuje. Pamięć ma układ bajtów bloku ze standardowym
dostępem. Czas symulacji biegnie krokami o długości cyklu, więc ten sam program i te same wejścia dają zawsze ten sam wynik.

Blok wykonuje się na dwa sposoby. Oglądany idzie instrukcja po instrukcji i zapamiętuje wartości do podglądu. Pozostałe mają
kod spłaszczony do małych kroków z jednym bitem pod ręką (`lean`, `fast`). Testy liczą każdy cykl oboma sposobami i porównują
całą pamięć, więc zmiana w jednym z nich, której nie ma w drugim, kończy się błędem.

To, co tworzą edytory, jest w `src/features/step7/model/edited.blocks.json`: pisze go test okna, a wykonuje test symulatora.

Podstawą zachowania są podręczniki Siemensa: STEP 7 (pomoc do instrukcji LAD, FBD, SCL, STL i GRAPH), *SIMATIC Safety –
Configuring and Programming* oraz SINAMICS G120 (wpisy 109757227 i 109817921). Wyników nie porównano z PLCSIM ani ze sterownikiem.

Własny projekt sprawdza test `s7_lab`: `S7_PROJECT=<rozpakowany import .json> cargo test --lib s7_lab -- --ignored --nocapture`.
