# Znane ograniczenia

Stan na 2026-12-31. Lista jest po to, żeby nikt nie odkrywał tego na zajęciach albo przy maszynie. Zachowanie poszczególnych instrukcji:
[COMPATIBILITY.md](COMPATIBILITY.md). Po angielsku: [en/LIMITATIONS.md](en/LIMITATIONS.md).

## Do czego aplikacja się nie nadaje

- Do sterowania czymkolwiek prawdziwym i do sprawdzania funkcji bezpieczeństwa. Bloki Safety liczą się jak zwykła logika.
- Do odbioru programu. **Wyników nie porównano z PLCSIM ani ze sterownikiem.** Program na maszynę sprawdza się tam.
- Do pomiaru czasu cyklu sterownika. Czas zależy od tego komputera.

## Zwykły PLC

- Dzielenie przez zero i wynik poza zakresem zatrzymują program (FAULT). S7-1500 liczyłby dalej z `ENO` = 0. Tak jest celowo: uczący się ma to zobaczyć.
- Cykl od 5 do 100 ms. System operacyjny nie jest systemem czasu rzeczywistego: pojedynczy skan może się spóźnić, ale timery idą według zegara.
- Po ponownym uruchomieniu wartości zaczynają od zera albo od wartości startowych. Pamięci trwałej nie ma.

## Symulator S7

- Zmienne *retain* przetrwają STOP i ponowne RUN, ale nie zamknięcie aplikacji. Nie ma `GET_ERROR`, OB zdarzeń sprzętowych, komunikacji między CPU i diagnostyki sprzętu.
- OB cykliczne nie przerywają OB1 w środku, tylko wykonują się między cyklami.
- Zmienne tymczasowe zaczynają od zera; w sterowniku bez przypisania mają wartość przypadkową. Program, który tego nie ustawia, tutaj zadziała, a na maszynie może nie.
- Adresowanie bezwzględne bloku DB o dostępie zoptymalizowanym tutaj przejdzie, w sterowniku jest błędem.
- Pętla bez końca jest zatrzymywana po liczbie kroków, a nie po czasie, żeby próba dawała ten sam wynik na każdym komputerze.
- Napędy i czujniki są uproszczone.
- Scenariusze testów i nagranie przebiegów pokazują zachowanie symulatora. Z prawdziwym sterownikiem ich nie porównano.
- Aplikacja symuluje jeden CPU naraz, także gdy projekt ma ich kilka.

## TIA Portal

- Tylko Windows, TIA Portal V17–V20 z Openness i użytkownik w grupie *Siemens TIA Openness*. Sprawdzona jest tylko V19 Update 3; V21 nie działa.
- Bloki chronione hasłem nie są czytane. Program bezpieczeństwa z hasłem też nie.
- Nic nie jest wgrywane do sterownika.
- Zmiany tagów PLC zostają w aplikacji. Do TIA Portal trzeba je przepisać.
- Instrukcji, której nie ma jeszcze żaden blok tego CPU, aplikacja nie wyśle, bo nie zna jej wersji. Wstaw ją raz w TIA Portal.

## Modbus TCP i MCP

- Tylko ten sam komputer. Bez szyfrowania i bez logowania w Modbus: taki jest protokół.
- Najwyżej 32 klientów naraz; bezczynne połączenie kończy się po 15 minutach.

## Aplikacja

- Jedna kopia na konto użytkownika. Bez wspólnej pracy na żywo w jednym projekcie.
- Część komunikatów z rdzenia i komunikaty systemu są po angielsku także w polskim oknie.
- Instalatory nie mają certyfikatu Apple ani Microsoft, więc system ostrzega przy pierwszym uruchomieniu.
- Dziennik audytu nie ma klucza. Kto może zapisać plik, może go też przepisać. To pomoc w odtworzeniu zdarzeń, nie dowód.
- Czytnik ekranu nazywa elementy drabinki i ich stan. Pełnego sprawdzenia z VoiceOver ani NVDA nie było.
