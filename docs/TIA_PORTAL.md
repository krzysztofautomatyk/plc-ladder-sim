# Projekty Siemens i transfer do TIA Portal

Projekt może być napisany dla **PLC Sim** albo dla **Siemens S7-1200 / S7-1500**. Wybiera się to
przy tworzeniu projektu. Projekt Siemens używa adresów, tagów i bloków jak w TIA Portal, a jego
program można przenieść do TIA Portal i pobrać z powrotem. Po angielsku: [en/TIA_PORTAL.md](en/TIA_PORTAL.md).

> Transfer zmienia tylko projekt inżynierski. Aplikacja łączy się ze sterownikiem tylko w „Porównaj ze sterownikiem”, wyłącznie do odczytu,
> i niczego do niego nie wgrywa. Kompilacja bez błędów nie zastępuje odbioru programu na obiekcie.

## Wymagania

1. Windows i TIA Portal **V17–V20** ze STEP 7 i składnikiem **TIA Portal Openness**.
2. Konto Windows w grupie `Siemens TIA Openness`. Przycisk **Sprawdź dostęp** w widoku TIA Portal
   sprawdza to, dodaje konto (Windows pyta o zgodę administratora) i proponuje ponowne uruchomienie
   komputera. Samo wylogowanie też wystarczy: Windows uwzględnia nową grupę dopiero przy logowaniu.
   Ręcznie, w PowerShell uruchomionym jako administrator:

   ```powershell
   net localgroup 'Siemens TIA Openness' $env:USERNAME /add
   ```

Przy pierwszym połączeniu TIA Portal pokazuje okno **Openness access** z pytaniem o dostęp dla
`TiaBridge.exe`. Wybierz **Yes to all**, żeby nie pytało za każdym razem. Okno bywa ukryte pod innymi;
sprawdź pasek zadań. Po aktualizacji aplikacji pytanie może wrócić.

## Co chcesz zrobić?

Widok **TIA Portal** w drzewie projektu zaczyna od tego pytania:

- **Utwórz projekt w TIA Portal:** nowy projekt z wybranym CPU i programem z aplikacji. Zajęta nazwa
  dostaje numer, np. `Linia_2`.
- **Wyślij do TIA Portal:** program do projektu, który jest tam otwarty. Najpierw plan: co powstanie, co
  zostanie zastąpione, co zostaje. Bloki, które są już takie same, zostają nietknięte. Zastąpienie
  wymaga zgody, a kopie starych bloków zostają na dysku.
- **Wyślij zmienione bloki:** bloki z importu całego projektu, które zmieniłeś albo dodałeś w edytorach S7, z powrotem
  do projektu w TIA Portal ([szczegóły](#zmienione-bloki-z-powrotem)).
- **Pobierz program do edycji:** cały program CPU jako nowy projekt albo w miejsce otwartego. Poprzedni
  stan zostaje na liście projektów.
- **Synchronizuj:** porównanie blok po bloku i tag po tagu. Gdzie zmieniły się obie strony, wybierasz
  wersję; co jest tylko po jednej stronie, pojawia się po drugiej. Nic nie jest usuwane. Gdy obie strony
  dodały timer o tej samej nazwie, ten z aplikacji dostaje nowy numer. Jeśli TIA Portal zmieni się po
  porównaniu, synchronizacja odmówi i poprosi o nowe porównanie.

Zapis do TIA Portal odbywa się w jednej transakcji: przy błędzie nic się nie zmienia. Potem TIA Portal
kompiluje program, a aplikacja odczytuje go z powrotem i porównuje sieci. Zmiany w otwartym projekcie są
zapisywane tylko wtedy, gdy zaznaczysz zapis.

Po zakończeniu okna aplikacji i TIA Portal ustawiają się obok siebie, a **Przebieg** pokazuje każdy krok
z czasem, każdy blok i komunikaty kompilacji. Log można skopiować lub zapisać.

## Przykład: przepompownia ścieków

W oknie nowego projektu (Siemens → Przepompownia ścieków) albo przyciskiem w widoku TIA Portal. Dwie
pompy pracują na zmianę między poziomami, druga pomaga przy dużym dopływie i przejmuje pracę po awarii.
Zbiornik liczy sam program, więc działa od razu po **Start PLC**, także w PLCSIM. Na obiekcie ustaw
`Symulacja` = 0: poziom przychodzi wtedy z sondy `%IW64`, a praca pomp ze styczników.

## Co czemu odpowiada

| Aplikacja | TIA Portal |
|---|---|
| Main | OB1 |
| program | FC w LAD |
| `%I0.0`, `%Q0.0`, `%M0.0`, `%IW64`, `%QW64`, `%MW10` | tagi PLC (bez nazwy: `Tag_I0_0`) |
| `%DB1.DBW4` | zmienna w `Data_block_1` o dostępie standardowym |
| tag `Motor.Predkosc` | zmienna `Predkosc` w DB `Motor` |
| TON, TOF, RTO, TP, CTU, CTD | TON, TOF, TONR, TP, CTU, CTD z DB instancji `IEC_Timer_0_DB` itd. |
| MATH, MOVE i CMP typu INT, DINT i REAL | te same instrukcje typu Int, DInt i Real |
| CONV | CONVERT z typem źródła i celu |
| CTUD | CTUD z DB instancji; `zero=` staje się cewką za `QD` |
| liczba 32-bitowa w `%MW20` | tag `%MD20` typu DInt albo Real (bez nazwy: `Tag_MD20`) |
| liczba 32-bitowa w `%DB1.DBW4` | zmienna DInt albo Real w `Data_block_1`, zajmuje dwa rejestry |
| styk zbocza | P/N z pamięcią w `PLC_Sim_Edges` |
| SR, RS, P_TRIG, N_TRIG, MIN do ROR, LIMIT, SEL, MUX, NORM_X, SCALE_X | jeszcze się nie przenoszą: transfer mówi, w której sieci stoją |

## Cały projekt do przeglądania

**TIA Portal → Importuj cały projekt** wczytuje projekt tak, jak wygląda w TIA Portal:

- **Devices & networks:** podsieci, urządzenia, moduły, adresy IP i I/Q, nazwy PROFINET.
- **Topology:** kable między portami, od sterownika w prawo.
- **Program blocks:** wszystkie grupy i bloki: LAD i FBD jako schemat, SCL i STL jako tekst, GRAPH jako kroki i
  przejścia. Kliknięcie nazwy bloku albo DB w sieci otwiera go. Szukanie działa w drzewie i w sieciach bloku.
- **PLC data types, PLC tags, Watch tables** oraz lista bloków systemowych.

Źródłem jest projekt otwarty w TIA Portal albo plik `.apNN`, który wybierasz w oknie systemu lub z listy ostatnich. TIA
Portal otwiera go w tle i zamyka bez zapisu.

- **Zmienna:** kliknięcie zaznacza ją w całym programie i pokazuje listę miejsc z odczytem i zapisem. Dwuklik otwiera jej
  DB, `Esc` odznacza.
- **Bloki danych** rozwijają się do końca, także przez typy PLC, tablice i multiinstancje. Ścieżka nad tabelą i **Rodzic**
  prowadzą w górę; na klawiaturze służą do tego strzałki. `Alt+←` i `Alt+→` wracają do poprzednich miejsc.
- **Hierarchia:** kliknięcie nazwy FB lub FC wchodzi do bloku. Zaznaczona zmienna staje się tam parametrem, do którego jest
  podłączona. Na górze jest ścieżka od OB, **W górę**, **Wywoływany przez** i **Wywołuje**; całość pokazuje **Call structure**.
- **Obrazki urządzeń** są czytane z TIA Portal na tym komputerze i z plików GSD projektu. Program ich nie rozprowadza.
- **GSD files:** pliki GSD używanych urządzeń, zapisane razem z importem. Można je wyeksportować.
- **Szukaj w całym projekcie** (`Ctrl+F`): zmienne, bloki, komentarze we wszystkich językach, adresy, urządzenia, IP i
  elementy ekranów. Kilka słów zawęża wynik.
- **Adresy:** `%I12.3` stoi przed nazwą tagu w sieci. Po kliknięciu zmiennej widać na dole urządzenie, slot, moduł i
  kanał, a **Pokaż moduł** otwiera stację.
- **Komentarze:** język wybiera się nad blokiem, gdy projekt ma ich kilka.
- **Lista I/O** i **Raport problemów** zapisują się do Excela. Raport pokazuje: bit przypisywany (`=`) w kilku sieciach,
  bloki, DB i tagi bez użycia oraz wejścia i wyjścia bez modułu. To podpowiedzi: adresowania pośredniego raport nie widzi.
- **Stacja** jest pokazana jak na szynie, ze slotami i adresami. Kliknięty moduł pokazuje parametry i ustawienia kanałów,
  a napęd swoje dane, jeśli zostały odczytane.
- **Panele HMI** (WinCC Comfort i Advanced): układ ekranów, zmienne z przejściem do DB, listy tekstów i połączenia.
  Ekran pokazuje położenie, kolory i teksty; grafik i wnętrza faceplate'ów nie ma.
- **Alarmy HMI:** Openness ich nie udostępnia. W TIA Portal wyeksportuj *HMI alarms* do Excela, a tutaj na dowolnym obiekcie panelu
  kliknij **Wczytaj alarmy z Excela…**. Każdy alarm dostaje bit w sterowniku.
- **Drukuj / PDF…** drukuje blok, folder albo cały program z sieciami. Duży program dzieli się na części po 120 bloków.

### Zmienione bloki z powrotem

Zmiany z [edytorów S7](S7_SIMULATOR.md#edytory) wysyła **TIA Portal → Wyślij zmienione bloki** albo w bloku
**Więcej → Wyślij do TIA…**. Pracuj na kopii projektu.

1. Wybierz projekt otwarty w TIA Portal i zaznacz bloki. Blok, którego używa inny wysyłany blok, idzie pierwszy.
2. **Pokaż plan zmian** czyta TIA Portal na nowo i mówi, co powstanie i które networki się zmienią. Jeśli ktoś zmienił blok
   w TIA Portal po imporcie, plan ostrzega, że ta zmiana zostanie zastąpiona.
3. Po zgodzie blok jest zapisywany na podstawie tego, co TIA Portal ma w tej chwili, więc niezmienione networki i ustawienia,
   których edytor nie pokazuje, zostają. Stara wersja trafia do kopii na dysku.
4. TIA Portal kompiluje, a aplikacja czyta bloki z powrotem i porównuje. Dopiero wtedy przestają być „zmienione w aplikacji”.

Czego nie wyśle i mówi o tym w planie, zanim cokolwiek zapisze: typy danych (przez **Źródło dla TIA…**), bloki
chronione i Safety, nowy blok GRAPH (utwórz pusty w TIA Portal i odśwież import), nowe OB inne niż cykliczne oraz
instrukcje, których wersję zna tylko TIA Portal, a nie ma ich jeszcze żaden blok tego CPU (np. pierwsze `LIMIT` albo
`INT_TO_REAL` w SCL: wstaw je raz w TIA Portal). Wzór instrukcji z typem, takiej jak `LIMIT`, pasuje tylko do zmiennych
tego samego typu.

Pliki sprawdzono schematami XSD z Openness V19 i odczytem zwrotnym w testach. **Importu do działającego TIA Portal
jeszcze nie sprawdzono**; robi to test `tia_lab_blocks`.

### Narzędzia TIA

**Narzędzia TIA** w drzewie importu używają projektu otwartego w TIA Portal albo jego pliku. Zaznacz kilka rzeczy naraz: TIA
Portal otwiera się wtedy raz. Wyniki są tabelami w drzewie, z filtrem i zapisem do Excela, i zostają w projekcie.

- **Odsyłacze** (od V18): każde użycie według TIA Portal i lista obiektów nieużywanych.
- **Sumy kontrolne** i **Safety**: **Ustaw jako odbiór** zapamiętuje stan, a następny odczyt pokazuje, co się od niego
  zmieniło. Sygnatury bloków F i ustawienia Safety są czytane bez hasła, więc czasem nie wszystkie.
- **Obiekty technologiczne** z parametrami.
- **Alarmy sterownika** i listy tekstów (od V18).
- **Do plików:** AML dla EPLAN, teksty projektu do Excela (jeden plik na język), archiwum `.zapNN`. Pliki mają w nazwie datę i
  godzinę, więc niczego nie nadpisują. Archiwum powstaje tylko z zapisanego projektu.
- **Do projektu w TIA:** przetłumaczone teksty i urządzenia z AML, tylko do otwartego projektu i bez zapisu. Istniejące
  urządzenia nie są nadpisywane: nowe trafiają na listę do rozmieszczenia (parking lot).
- **Porównaj ze sterownikiem:** jedyne miejsce, w którym aplikacja łączy się ze sterownikiem. Czyta program i pokazuje
  różnice, potem się rozłącza. Hasła i certyfikatu nie przyjmie: połącz się wtedy sam w TIA Portal i porównaj ponownie.

Podczas importu widać postęp, przybliżony czas do końca etapu i **Przerwij**. **Odśwież zmienione** pobiera tylko bloki o
nowej dacie zmiany i wypisuje, co jest nowe, zmienione i usunięte. Panele nie mają takiej daty, więc odświeża się je w całości,
na życzenie.

- Import jest kopią. Wykonuje go [symulator S7](S7_SIMULATOR.md), a zmiany wracają tylko przez [wysłanie](#zmienione-bloki-z-powrotem).
  Projekt S7 ma w drzewie jeden sterownik. Drabinka narysowana obok niego stoi na dole jako **Dodatkowa drabinka**, a pusta jest ukryta.
  Tabele Watch / Force i mapa Modbus mają własną pamięć i nie pokazują zmiennych programu S7.
- TIA Portal nie wydaje bloków nieskompilowanych ani chronionych. Są w drzewie z kłódką i powodem. Program Safety z
  hasłem kompiluje się tylko w TIA Portal.
- Schemat jest rozmieszczany na nowo, bo TIA Portal nie zapisuje położenia elementów. Połączenia, operandy i
  kolejność są te same.
- Panele WinCC Unified i ekrany Runtime Professional nie są importowane; urządzenia są na liście.
- Import jest częścią pliku projektu `.plcproj`, więc działa też na innym komputerze.

### Program dla ChatGPT, Claude lub Gemini

**File → Eksport dla AI (Markdown)…** zapisuje sprzęt, tagi, typy, bloki z kodem i wartości startowe w jednym pliku
tekstowym. Duży projekt nie zmieści się w jednej rozmowie: wtedy użyj **Dla AI…** w otwartym bloku. Plik zawiera
program instalacji, a wysłany do usługi AI opuszcza komputer.

## Bloki, grupy i atrybuty

Drzewo projektu Siemens jest ułożone jak w TIA Portal:

- **Program blocks:** OB1, FC i DB z numerami, w grupach. Grupę lub blok dodaje **+** albo menu pod prawym
  przyciskiem; blok przenosi się do grupy myszą. Numer jest automatyczny albo ręczny.
- **System blocks:** DB instancji timerów i liczników z wartościami na żywo. Powstają razem z blokiem w
  programie.
- **PLC tags:** wszystkie tagi albo tabela tagów. Nowe tabele dodaje **+**.

Blok danych ma kolumny z TIA Portal: typ, wartość początkową, wartość bieżącą, Retain, dostęp, zapis i
widoczność dla HMI/OPC UA/Web API, Setpoint i komentarz. Tagi PLC mają te same kolumny dostępu.

- **Typy danych:** wszystkie typy podstawowe z TIA Portal, `Array[0..9] of Real`, `String[20]` i typy PLC z projektu
  (nazwa w cudzysłowie). Symulator liczy Bool, Int, UInt i Word. Pozostałe typy są tylko zadeklarowane: trafiają
  do TIA Portal z wartością początkową i wracają, ale w programie tutaj nie można ich użyć.
- Wartości elementów tablic i pól timerów ustawia się w TIA Portal. Kolejne transfery ich nie zmieniają.
- W `Data_block_1` takie zmienne (tam także Bool) stoją za rejestrami, żeby adresy `%DB1.DBW` się nie przesunęły.
- Retain w strukturze (`Grupa.Czas`) obejmuje całą strukturę, jak w TIA Portal.
- W programie zmienną z DB wpisuje się nazwą, np. `Receptura.Czas`. Bloki mają dostęp zoptymalizowany,
  tylko `Data_block_1` ma stałe adresy `%DB1.DBW`, a w nim Retain obejmuje cały blok.
- **Wpisz wartości początkowe** przepisuje je do pamięci symulatora, jak wgranie bloku do sterownika.
- Retain, dostęp i Setpoint są przenoszone, ale symulator ich nie odtwarza.
- Retain markerów (`%M`) ustawia się w TIA Portal jako zakres pamięci, nie przy tagu.
- Blok, który już jest w TIA Portal, zostaje w swojej grupie. Grupa z aplikacji dotyczy nowych bloków.

## Czego edytor nie zna

Nic nie znika po cichu; każdy taki element jest na liście po pobraniu.

- **Sieci** z parametrami bloku, typami Real, DInt, Time, tablicami lub instrukcjami spoza palety są
  zachowane jako XML: nie działają w symulacji, a do TIA Portal wracają bez zmian.
- **FB, bloki SCL/STL/FBD/GRAPH, inne OB, bloki chronione, UDT** zostają w TIA Portal nietknięte.
  Przy transferze do *innego* projektu trzeba je skopiować w TIA Portal.
- **Zmienne DB z kropką w nazwie** widać na szaro i wracają bez zmian.

## Różnice między symulatorem a S7

- Słowa są tu bez znaku (0–65535), dopóki w bloku nie wybierzesz typu INT. Słowo bez tagu dostaje więc w TIA Portal
  typ `UInt`, a `Int` tylko wtedy, gdy spotyka się w bloku z liczbą `Int`. Plan ostrzega, gdy zmienia to wynik powyżej 32767.
- `%M20.0` i `%MW20` to tutaj osobna pamięć, a w S7 wspólna. Plan ostrzega, gdy program używa obu.
- Przepełnienie i dzielenie przez 0 zatrzymują symulator, a S7 nie.
- CTD: w S7 wyjście Q jest włączone już przed pierwszym LD.

## Budowa

`src-tauri/src/tia/` zawiera model, zapis i odczyt SimaticML oraz plan. Z TIA Portal rozmawia
osobny proces `TiaBridge.exe`. Jego źródło (części w `src-tauri/tia-bridge/`) jest częścią aplikacji,
a kompiluje je na komputerze użytkownika kompilator z .NET Framework względem zainstalowanego Openness,
więc aplikacja nie rozpowszechnia bibliotek Siemensa. Proces przyjmuje jedno polecenie na wejściu
standardowym, nie otwiera portu i kończy się po odpowiedzi.

Klient MCP z dostępem „Programowanie” może obejrzeć TIA Portal i **poprosić** o transfer. Uruchamia go
wyłącznie użytkownik w widoku TIA Portal ([INDUSTRIAL_MCP.md](INDUSTRIAL_MCP.md)).

## Testy z prawdziwym TIA Portal

Nie działają w zwykłym `cargo test`, bo wymagają TIA Portal:

```bash
# nowy projekt; TIA_ORDER wybiera CPU
TIA_LAB=<pusty folder> TIA_NAME=Lab cargo test --lib tia_lab_new -- --ignored --nocapture
# pełna droga przez uruchomione TIA Portal, którego projekt leży w TIA_LAB
TIA_LAB=<folder> cargo test --lib tia_lab_transfer -- --ignored --nocapture
# zmiany po obu stronach i ich połączenie
TIA_LAB=<folder> cargo test --lib tia_lab_sync -- --ignored --nocapture
# zmienione bloki każdego języka z powrotem do projektu
TIA_LAB=<folder> cargo test --lib tia_lab_blocks -- --ignored --nocapture
```

Sprawdzone: **V19 Update 3**. V17, V18 i V20 korzystają z tego samego API, ale nie były sprawdzone. V21 ma inne
biblioteki i nie jest obsługiwane; aplikacja mówi to wprost, gdy znajdzie tylko tę wersję.

Projekt wielu osób (Multiuser) jest zapisywany przez sesję lokalną. Gdy import skończy się błędami kompilacji, projekt nie jest
zapisywany, a całość cofa w TIA Portal jedno **Cofnij**.
