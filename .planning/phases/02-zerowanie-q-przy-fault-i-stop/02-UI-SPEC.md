---
phase: "02"
slug: "zerowanie-q-przy-fault-i-stop"
status: approved
shadcn_initialized: false
preset: none
created: "2026-12-24"
---

# Phase 02 — UI Design Contract

> Kontrakt wizualny i interakcji dla fazy "Zerowanie Q przy FAULT i STOP". Utworzony przez gsd-ui-researcher, weryfikowany przez gsd-ui-checker.

Faza utwardza istniejącą aplikację. Nie dodaje nowych ekranów, komponentów, kolorów ani zależności. Jedyna nowa kontrolka to klikalny bit Q w widoku Memory. Reszta kontraktu opisuje, jaki stan i jaki tekst użytkownik widzi w istniejących miejscach.

Powierzchnie objęte fazą:

| Powierzchnia | Plik | Zmiana |
|--------------|------|--------|
| Widok Memory, sekcja Outputs Q | `src/features/memory/MemoryView.svelte` | Bit Q klikalny poza RUN |
| Pasek narzędzi: RUN, STOP, badge stanu, `.msg-bar` | `src/app/App.svelte` | Bez zmian w znacznikach; zmienia się poprawność stanu i tekstów |
| Stopka statusu | `src/app/App.svelte` | Bez zmian w znacznikach |
| Store (komunikaty, odświeżanie) | `src/shared/stores/plc.svelte.ts` | Zachowanie |
| Paleta i wstawianie bloków T/C | `src/shared/stores/plc.svelte.ts` | Pierwszy wolny numer |
| Komunikaty błędów kompilacji | `src-tauri/src/plc/compiler.rs` | Nowe teksty |
| Widoki Watch i LAD | bez zmian w komponentach | Pokazują odświeżone wartości |

---

## Design System

| Property | Value |
|----------|-------|
| Tool | none |
| Preset | not applicable |
| Component library | none (własne komponenty Svelte 5, klasy `tia-*` w `src/app/app.css` i style scoped) |
| Icon library | none (znaki tekstowe, np. `▶`, `■`) |
| Font | `--font-ui`: "Segoe UI", "IBM Plex Sans", system-ui, sans-serif; `--font-mono`: "Consolas", "Cascadia Mono", "IBM Plex Mono", monospace |

Bramka shadcn: projekt to Svelte 5 na Vite, bez `components.json`. Inicjalizacji nie proponowano, bo zakres fazy wyklucza nowe zależności i bibliotekę komponentów (`AGENTS.md`, `.claude/CLAUDE.md`: bez zmiany stosu).

---

## Spacing Scale

Faza nie wprowadza żadnego nowego odstępu. Gdyby implementacja go wymagała, obowiązuje skala:

| Token | Value | Usage |
|-------|-------|-------|
| xs | 4px | Odstępy wewnątrz kontrolek |
| sm | 8px | Zwarte grupy elementów |
| md | 16px | Domyślny odstęp |
| lg | 24px | Wypełnienie sekcji |
| xl | 32px | Odstępy układu |
| 2xl | 48px | Duże przerwy sekcji |
| 3xl | 64px | Odstępy poziomu strony |

Exceptions: none.

Odstępy i wymiary istniejących komponentów są poza zakresem tego kontraktu: faza ich nie zmienia ani nie przeprojektowuje. Bit Q używa istniejącej klasy `.bit`, tak jak I i M.

---

## Typography

Kontrakt deklaruje dwie grubości: 400 i 700. Obejmuje teksty, które faza dodaje albo których treść lub stan zmienia. Nowych rozmiarów nie dodajemy.

| Role | Size | Weight | Line Height |
|------|------|--------|-------------|
| Body (komórki danych tabeli Q, bit Q) | 12px | 400 (bit: 700) | normal |
| Label (`.msg-bar`, badge stanu, tekst Fault w stopce) | 11px | 400 (badge RUN i FAULT: 700) | normal |
| Heading (tytuł sekcji `.sec-title`) | 12px | 700 | normal |
| Display (`h1` strony Process image) | 14px | 700 | normal |

Typografia pozostałych, niezmienianych elementów (np. przycisków paska narzędzi) jest poza kontraktem i faza jej nie rusza.

Jedyna zmiana stylu: regule `.bit` w `MemoryView.svelte` dodać `font-size: inherit`. Bez tego `<button class="bit">` i `<span class="bit">` mają inny domyślny rozmiar pisma i wiersze Q skaczą przy przejściu między RUN a STOP.

---

## Color

Tokeny z `src/app/app.css`. Faza nie dodaje kolorów.

| Role | Value | Usage |
|------|-------|-------|
| Dominant (60%) | `#ffffff` (`--tia-paper`), tło powłoki `#d4d8dc` (`--tia-bg`) | Widok roboczy, tabele |
| Secondary (30%) | `#f0f2f4` (`--tia-panel`), `#e8eef2` (`--tia-toolbar`) | Drzewo projektu, panel Watch, pasek narzędzi |
| Accent (10%) | `#005f87` (`--tia-blue`), `#007aaa` (`--tia-blue-mid`), `#003d5c` (`--tia-blue-dark`) | Patrz lista niżej |
| Destructive | `#c00000` (`--tia-fault`) | Stan FAULT; faza nie dodaje akcji destrukcyjnych |

Accent reserved for: aktywna zakładka, zaznaczony element drzewa, obwódka fokusu pól, przycisk `.tia-btn-primary`, tytuły sekcji i stron.

Kolory stanu (istniejące, bez zmian):

| Znaczenie | Wygląd |
|-----------|--------|
| Bit = 1 | tło `#00a651` (`--tia-online`), biały tekst (`.bit.on`) |
| Bit = 0 | tło `#eef2f5`, obwódka `--tia-border` |
| Badge RUN | `.tia-badge.run`: tło `#e6f7ed`, obwódka `#00a651`, tekst `#006633` |
| Badge STOP | `.tia-badge.stop`: tło `#f5f5f5`, tekst `#666` |
| Badge FAULT | `.tia-badge.fault`: tło `#fde8e8`, obwódka i tekst `#c00000` |
| Fault w stopce | tekst `#ffaaaa` |

Q wymuszone i Q ustawione przez program wyglądają tak samo. Nie ma osobnego oznaczenia "forced" (D-04: tak jak M).

---

## Copywriting Contract

Język każdej powierzchni zostaje: widok Memory, pasek komunikatów i błędy kompilatora po angielsku.

| Element | Copy |
|---------|------|
| Primary CTA | `▶ RUN` (istniejący, bez zmian); `■ STOP` bez zmian |
| Nowa kontrolka: bit Q (STOP/FAULT) | treść `0` lub `1`, `title="Click to force"`, `aria-label="Q{i}"`, `aria-pressed` = wartość bitu |
| Nagłówek sekcji Q przy STOP/FAULT | `Outputs Q ({rangeNote} · click = force)` |
| Nagłówek sekcji Q w RUN | `Outputs Q ({rangeNote})` |
| Empty state heading | `Outputs Q (none allocated · click = force)` przy STOP/FAULT, bez dopisku w RUN |
| Empty state body | Sama linia nagłówka tabeli; następny krok to istniejący przycisk `Memory allocation` w nagłówku strony |
| RUN udany | `Simulation RUN` |
| RUN zakończony FAULT | komunikat FAULT z tabeli błędów niżej; nigdy `Simulation RUN` |
| RUN po błędzie kompilacji | błąd kompilacji z tabeli błędów niżej, bez nadpisania innym komunikatem (D-13) |
| STOP udany | `Simulation STOP` |
| STOP, gdy odpowiedź ma `run_state: "fault"` | komunikat FAULT zostaje |
| Import odrzucony przez backend (np. program się nie kompiluje) | `Import failed: {res.error}`, w edytorze zostaje poprzedni program; nigdy `Imported program (client parse)` (zachowanie od `ba9814e`, bez zdania o następnym kroku) |
| Error state | tabela "Komunikaty błędów" niżej |
| Destructive confirmation | brak. STOP działa od razu (zeruje Q z założenia), klik bitu Q działa od razu jak dla M |

### Komunikaty błędów

Każdy komunikat w pasku mówi, jaki jest skutek i co zrobić. Dopisek ` ({res.error})` pojawia się tylko wtedy, gdy backend zwrócił `res.error`; bez niego zostaje pełne zdanie.

| Przypadek | Copy w `.msg-bar` |
|-----------|-------------------|
| Błąd kompilacji, silnik nie jest w RUN | `{res.error}. Not loaded: fix the program and press RUN.` |
| Błąd kompilacji w RUN (`Apply`, `Edit`) | `{res.error}. Not loaded, previous program still running: fix it and apply again.` |
| Ładowanie programu nieudane bez `res.error`, silnik nie jest w RUN | `Program not loaded. Press RUN again or restart the app.` |
| Ładowanie programu nieudane bez `res.error`, w RUN | `Program not loaded, previous program still running. Apply again or restart the app.` |
| RUN odrzucony przez backend | `Simulation not started. Press RUN again or restart the app. ({res.error})` |
| STOP nieudany | `Simulation not stopped. Press STOP again or close the app. ({res.error})` |
| FAULT ze skanu (kody 1, 2, 3) | `FAULT {code}: {message}. Outputs Q cleared: fix the cause and press RUN.` |
| Błąd budowy runtime (kod 100) | `FAULT 100: runtime: {e}. Outputs Q cleared: press RUN again or restart the app.` |
| Nieudane wymuszenie Q (wartość bitu bez zmian) | `Q{i} not changed. Click the bit again or restart the app. ({res.error})` |
| Import: nie da się odczytać pliku jako programu | `Program not imported. Choose a valid program JSON file. ({res.error})` |

Teksty składa store; komenda i jej odpowiedź się nie zmieniają. Ten sam przypadek daje ten sam tekst niezależnie od tego, czy przyszedł z odpowiedzi komendy, czy ze zdarzenia. Stopka `Fault {code}: {message}` to istniejące pole stanu i zostaje bez zmian. Komunikaty z miejsc, których faza nie dotyka (`Reset I/O`, Modbus, Memory allocation, ładowanie Water Tank), są poza kontraktem.

### Komunikaty błędów kompilacji

To treść `{res.error}` z kompilatora; skutek i następny krok dopisuje store (tabela wyżej). Teksty zaczynają się od istoty błędu, bez prefiksu `rung {id}: invalid element:`, bo `.msg-bar` pokazuje tylko początek (pełny tekst jest w `title`).

| Przypadek | Wzór `{res.error}` |
|-----------|------|
| Powtórzony numer timera (TON/TOF/RTO) | `timer T{n} used twice: network {i}, element {id} (first: network {j}, element {first_id})` |
| Powtórzony numer licznika (CTU/CTD) | `counter C{n} used twice: network {i}, element {id} (first: network {j}, element {first_id})` |
| Adres z bitem jako słowo | `bit address {addr} used as word: network {i}, element {id} ({MOVE\|MATH\|CMP} {source\|dest\|a\|b})` |

Reguły:

- `{i}` i `{j}` to indeks sieci liczony od 0 po wszystkich sieciach, także wyłączonych. Musi być równy numerowi w nagłówku `Network {i}` na schemacie. Identyfikator rungu (`rung_…`) nie jest widoczny w interfejsie i nie zastępuje numeru.
- `{id}` to identyfikator elementu, taki jak w podtytule okna właściwości elementu.
- `{addr}` w zapisie interfejsu: `R1.3`, `MR1.3`, `IW4.2`.

---

## Interaction Contract

### Hierarchia wizualna

Punkt skupienia bez zmian: w pasku narzędzi przycisk RUN/STOP i badge stanu, w widoku Memory kolumna `Value`. Nowa kontrolka nie konkuruje z nimi, bo używa stylu `.bit`.

### Stan silnika w oknie

Stan końcowy po każdym zdarzeniu (niezależnie od kolejności odpowiedzi komendy i zdarzeń):

| Stan | Badge | `▶ RUN` | `■ STOP` | Pasek komunikatów | Stopka | Bity Q w Memory |
|------|-------|---------|----------|-------------------|--------|-----------------|
| STOP | `STOP` | aktywny (poza `busy`) | nieaktywny | `Simulation STOP` | bez wpisu Fault | przyciski |
| RUN | `RUN` | nieaktywny | aktywny | `Simulation RUN` | bez wpisu Fault | tylko odczyt |
| FAULT | `FAULT` | aktywny (poza `busy`) | nieaktywny | komunikat FAULT z tabeli błędów | `Fault {code}: {message}` | przyciski |

- STOP działa po jednym kliknięciu. Spóźnione zdarzenie ze skanu nie przywraca stanu RUN (SAFE-06).
- Przycisk `Online` w pasku menu używa tego samego warunku co RUN/STOP.
- Po STOP i FAULT podświetlenie przepływu (aktywne elementy, aktywne sieci, szyny zasilania) znika, a bloki funkcyjne wychodzą z trybu online. Statyczne podświetlenie elementów według wartości pamięci zostaje, więc wymuszone Q jest widoczne także na schemacie.
- Po STOP i FAULT wszystkie Q pokazują 0 od razu, bez czekania na akcję użytkownika. I, M, R, MR oraz obraz timerów i liczników zachowują wartości (D-08).

### Bit Q w widoku Memory (D-04)

- Warunek klikalności: `plc.status?.run_state !== "run"`. W RUN renderowany jest obecny `<span class="bit">`.
- Klik woła `set_coil` z wartością przeciwną do wyświetlanej. Po udanym zapisie widok pokazuje nową wartość od razu.
- Kontrolka to natywny `<button type="button" class="bit">`, więc działa z klawiatury i ma domyślną obwódkę fokusu.
- `toggleCoil` sam też sprawdza stan i w RUN nic nie robi.
- STOP wciśnięty przy stojącym silniku nie kasuje wymuszenia (D-09). RUN go nie kasuje; wymuszone Q, którego program nie steruje, pozostaje widoczne jako `1` w trybie tylko do odczytu (D-06).
- `Reset I/O` zachowuje dotychczasowe działanie (czyści obraz procesu przy stojącym silniku), bez nowego potwierdzenia.
- Widok Watch i schemat LAD nie dostają możliwości wymuszania Q (D-05).

### Odświeżanie przy zatrzymanym silniku (D-07)

- Store pobiera obraz pamięci co 500 ms tylko wtedy, gdy stan silnika nie jest `run`; najwyżej jedno żądanie w locie.
- Odpowiedź, która przyszła po starcie RUN, jest odrzucana.
- Zapis klienta Modbus przy STOP lub FAULT pojawia się w Memory, Watch i na schemacie w ciągu 1 s.
- Odświeżanie jest niewidoczne: nie pisze do paska komunikatów, nie pokazuje wskaźnika, nie zabiera fokusu i nie kasuje częściowo wpisanej wartości w polach R/MR, jeśli ich wartość w pamięci się nie zmieniła.
- W trybie przeglądarkowym (mock) odświeżanie nie nadpisuje ręcznie przełączonych wartości zerami.

### RUN po błędzie kompilacji (SAFE-09, D-13)

- `start()` sprawdza wynik załadowania programu (`ok`). Przy błędzie nie woła startu symulacji.
- Zostaje: badge `STOP` (lub `FAULT`, jeśli taki był), aktywny `▶ RUN`, poprzedni hash w stopce, tekst błędu w pasku.
- Komunikat znika dopiero po kolejnej akcji użytkownika, która ustawia inny komunikat.
- Nie dochodzi okno modalne ani osobny kolor błędu w pasku.

### Numery timerów i liczników z palety (D-11)

- Nowy TON/TOF/RTO dostaje pierwszy wolny numer od 0 ze wspólnej puli timerów; nowy CTU/CTD pierwszy wolny od 0 z puli liczników.
- Zajęte numery liczone są ze wszystkich sieci (także wyłączonych), gałęzi OR i grup równoległych.
- Obowiązuje dla każdej drogi wstawienia: pasek instrukcji, paleta przy sieci, gałąź OR, gałąź równoległa.
- Numer widać od razu na bloku (`T{n}` / `C{n}`). Komunikat o wstawieniu bez zmian. Domyślne `done_address` i pozostałe parametry bloku bez zmian.
- Numer poza przydziałem z Memory allocation nie blokuje wstawienia; obowiązuje istniejąca walidacja okna właściwości (`Timer T{n} exceeds allocation …`).
- Okno właściwości nie dostaje nowej blokady (D-12). Powtórzony numer lub adres z bitem daje błąd kompilacji w pasku po `Apply`, imporcie albo RUN. Blok nie jest dodatkowo oznaczany na schemacie.

---

## UI Considerations

Applicable state considerations resolved: 13 covered, 2 backstop, 2 dismissed, 0 unresolved.

| Category | Element(s) | Status | Resolution / Reason |
|----------|------------|--------|---------------------|
| empty | Tabela Outputs Q | ✅ covered | Przy 0 wyjściach nagłówek mówi `none allocated`, tabela ma tylko wiersz nagłówka |
| loading | Tabela Outputs Q | ✅ covered | Przed pierwszym obrazem pamięci bity pokazują `0`, bez wskaźnika ładowania |
| error | Tabela Outputs Q | ✅ covered | Nieudane `set_coil` zostawia wartość i pokazuje komunikat w pasku |
| populated | Tabela Outputs Q | ✅ covered | Do 64 wierszy z adresem, nazwą, bitem i komentarzem; poza RUN bit jest przyciskiem |
| partial | Tabela Outputs Q | ✅ covered | Wyjście bez tagu ma puste `Name` i `Comment`, a bit działa normalnie |
| overflow | Tabela Outputs Q | ✅ covered | Powyżej 64 wyjść widok pokazuje Q0–Q63 z dopiskiem `showing 0–63`; Q64+ też są zerowane, ale nie da się ich wymusić z okna |
| zero-one-many | Tabela Outputs Q | ✅ covered | Zakres `Q0–Q{n-1}` z `rangeNote`, przy zerze `none allocated` |
| loading | RUN, STOP | ✅ covered | RUN nieaktywny przy `busy`; STOP może czekać do ok. 100 ms na koniec skanu, bez wskaźnika |
| error | RUN, STOP, badge | ✅ covered | Błąd kompilacji zostawia STOP i aktywny RUN; FAULT pokazuje badge i komunikat według tabeli stanów |
| error | Wstawianie T/C | ✅ covered | Powtórzony numer po ręcznej edycji lub imporcie daje błąd kompilacji ze wskazaniem obu elementów |
| long-text | Komunikat w `.msg-bar` | 🧪 backstop | Przy oknie 1024x700 rodzaj błędu i numer T/C lub adres są widoczne, a pełny tekst jest w tooltipie |
| partial | Pola R/MR przy odświeżaniu | 🧪 backstop | Przy STOP da się wpisać wartość w polu R lub MR, a odświeżanie co 500 ms nie kasuje wpisu |
| overflow | Komunikat w `.msg-bar` | ✅ covered | Istniejące obcięcie wielokropkiem (`max-width: 320px`) i `title` |
| long-text | Bit Q, RUN, STOP | ✅ covered | Teksty stałe (`0`/`1`, `▶ RUN`, `■ STOP`), nie rosną |
| error | Edycja w RUN z błędem kompilacji | ✅ covered | Silnik dalej wykonuje poprzedni program, choć schemat pokazuje nowy; komunikat w pasku mówi to wprost (`previous program still running`). Zachowanie silnika się nie zmienia |
| loading | Wstawianie T/C | ➖ dismissed | Wstawienie bloku z palety jest synchroniczne, nie ma stanu oczekiwania |
| long-text | Wstawianie T/C | ➖ dismissed | Numer timera i licznika to krótka liczba, układ bloku się nie zmienia |

---

## Registry Safety

| Registry | Blocks Used | Safety Gate |
|----------|-------------|-------------|
| brak (Tool: none) | brak | not applicable |

Faza nie instaluje pakietów.

---

## Źródła

| Źródło | Co z niego pochodzi |
|--------|---------------------|
| `02-CONTEXT.md` D-04..D-13 | Klikalność Q, Watch bez zmian, odświeżanie, zerowanie, numery T/C, błąd bitu, błąd `start()` |
| `02-RESEARCH.md` | Odświeżanie co 500 ms, końcowe zdarzenia, mock, STOP przy FAULT, import z błędem kompilacji |
| Kod: `app.css`, `App.svelte`, `MemoryView.svelte`, `plc.svelte.ts` | Tokeny, klasy, istniejące teksty |
| Domyślne researchera | Wzory komunikatów błędów ze skutkiem i następnym krokiem, `aria-label`/`aria-pressed`, `font-size: inherit` |

---

## Checker Sign-Off

- [x] Dimension 1 Copywriting: PASS
- [x] Dimension 2 Visuals: PASS
- [x] Dimension 3 Color: PASS
- [x] Dimension 4 Typography: PASS
- [x] Dimension 5 Spacing: PASS
- [x] Dimension 6 Registry Safety: PASS
- [x] Dimension 7 Inventory Provenance: PASS

**Approval:** approved 2026-12-24 (gsd-ui-checker)
