---
status: complete
date: 2026-12-30
---

# Audyt 360°, Faza 4: dostępność, układ, sklep okna i języki

Każde ustalenie zostało najpierw sprawdzone w kodzie. Fazy 5–6 nie są zaczęte.

| Punkt | Zmiana | Gdzie |
| --- | --- | --- |
| 4.1 | jeden obszar, przez który rysunki mówią czytnikowi; sieci S7, sekwencje GRAPH, wizualizacja i wykres ogłaszają, na czym stoi zaznaczenie | `announce.svelte.ts`, `ladfbd/told.ts`, `SequenceEditor`, `Canvas`, `TrendChart` |
| 4.1 | bez myszy: łączenie pinów FBD i zamykanie gałęzi z listy celów, wybór i rozmiar elementów wizualizacji, sygnały w grupie strzałkami, przestawianie wózków, przyciski chwilowe Watch | `NetworkEditor`, `Canvas`, `Group`, `PlantView`, `WatchCell` |
| 4.2 | zmiana języka nie buduje okna od nowa, więc fokus i okna dialogowe zostają; 34 stałe z tekstami są teraz reaktywne i pilnuje tego test | `App.svelte`, `check-language.test.ts` |
| 4.2 | każdy pasek, menu i drabinka to jedno wejście Tab; karty bez przycisku w przycisku, z Delete i Alt+Shift+strzałkami; nazwy opcji na listach podpowiedzi; powrót fokusu | `roving.ts`, `EditorTabs`, `MenuBar`, `QuickAccess` i inne |
| 4.3 | przy 683×467 (1024×700 i 150%) menu, komunikaty i zegar zostają w oknie; strona wizualizacji bierze tyle miejsca, ile jest; cele 24×24 px | `responsive.css`, `StatusBar`, `HmiPage` |
| 4.3 | RUN jest zajęty od kliknięcia do odpowiedzi; słuchacze po zamknięciu okna są od razu zatrzymywani; kopia projektu do cofnięcia nie zmienia się przy edycji; obraz pamięci bez głębokiej reaktywności; licencje jako plik; atrapa przeglądarki poza głównym pakietem i bez cichego „ok” | `stores/plc/`, `ipc/` |
| 4.4 | błędy kompilatora, silnika i pamięci mają kod i wartości; okno mówi je w swoim języku i bez wyrażeń regularnych znajduje sieć; okna wyboru plików po angielsku w trybie EN | `fault.rs`, `ipc/faults.ts`, `files.rs` |

**Znaleziony po drodze błąd:** dwa znaki w bibliotece symboli (P004 i W018) miały uszkodzone ścieżki. Naprawione, a test sprawdza całą bibliotekę.

## Czego nie wdrożono i dlaczego

- **`--cds-focus` dla ramek wizualizacji.** W ciemnym motywie jest biały, a rysunek ma jasny papier: zaznaczenie by zniknęło.
- **`aria-modal` i pułapka w pływającym Watch.** To okno pracuje obok edytora i nie może zabierać fokusu.
- **`aria-activedescendant` na rysunkach.** Zdanie w obszarze ogłoszeń mówi więcej niż nazwa węzła, a oba naraz czytałyby się podwójnie.
- **Ustalenia, które się nie potwierdziły:** błąd IPC nie kończył pytania o Modbus (`invoke` zamienia go na odpowiedź; `finally` i tak dodano), `O` tworzy gałąź równoległą z klawiatury, `ValueInput` miał `aria-activedescendant`, uchwyt Watch miał granice, edycja drabinki jest ogłaszana.
- **Kody dla mapy Modbus, konfiguracji pamięci, polityki, aktualizacji i MCP (4.4.2).** Te funkcje zwracają zwykły tekst; zostają angielskie zdania.
- **Wycofanie wszystkich `--tia-*` i ostrzeżenie o pakietach ponad 500 kB (4.3).** Tokeny już wskazują na Carbon, a pakiet wczytuje się z dysku. Plik licencji nie jest już skryptem.
- **Obraz procesu i ocenianie ćwiczeń w przeglądarce (4.3.4).** To zadanie WASM z Fazy 5.

## Weryfikacja (2026-12-30, Windows 11)

- `node scripts/checks.mjs`: wszystko przeszło, w tym nowe kontrole powłoki i mówiącego edytora sieci w teście okna. Test Rust z odmową drugiego startu po poprawce zdania uruchomiono razem ze wszystkimi testami Rust jeszcze raz.
- Obejrzane w przeglądarce: powłoka z drabinką przy 1024×700 i 683×467, wizualizacja w podglądzie i edycji.
- Nie sprawdzono: prawdziwy NVDA, okna plików po angielsku w Windows, edytor GRAPH i wózki instalacji na żywo (przykład w przeglądarce ich nie ma), skala 125–150% w prawdziwym oknie. Kroki są w `docs/WINDOWS_HANDOFF.md`, krok 10.
