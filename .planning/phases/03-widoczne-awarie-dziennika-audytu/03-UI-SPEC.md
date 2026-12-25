---
phase: "03"
slug: "widoczne-awarie-dziennika-audytu"
status: approved
reviewed_at: "2026-12-25"
shadcn_initialized: false
preset: none
created: "2026-12-25"
---

# Phase 03 — UI Design Contract

> Kontrakt wizualny i interakcji dla fazy "Widoczne awarie dziennika audytu". Utworzony przez gsd-ui-researcher, weryfikowany przez gsd-ui-checker.

Faza utwardza istniejącą aplikację. Nie dodaje ekranów, zależności, ikon ani rozmiarów pisma. Nowe elementy to pasek ostrzeżenia z przyciskiem `Hide`, wariant badge'a `.tia-badge.warn` i opis stanu w widoku Audit trail.

| Powierzchnia | Plik | Zmiana |
|--------------|------|--------|
| Pasek ostrzeżenia nad widokami | `src/app/App.svelte`, `src/app/app.css` | Nowy, pod paskiem FAULT |
| Widok Audit trail | `src/features/audit/AuditPanel.svelte` | Podtytuł, badge, opis stanu, komunikat po eksporcie |
| Store | `src/shared/stores/plc.svelte.ts` | Stan dziennika, ukrycie paska |
| Teksty | czysta funkcja w `src/shared/lib/` (testowana w vitest) | Jedno źródło dla paska i widoku |
| Mock przeglądarkowy | `src/shared/lib/api.ts` | Zwraca stan bez problemów |
| Logi (widok Logs) | `src-tauri/src/audit.rs`, `src-tauri/src/lib.rs` | Teksty i częstość |

---

## Design System

| Property | Value |
|----------|-------|
| Tool | none |
| Preset | not applicable |
| Component library | none (własne komponenty Svelte 5, klasy `tia-*` w `src/app/app.css` i style scoped) |
| Icon library | none (pasek nie ma ikony) |
| Font | `--font-ui`; ścieżka pliku w `--font-mono` |

Bramka shadcn: Svelte 5 na Vite, bez `components.json`. Inicjalizacji nie proponowano, bo zakres wyklucza nowe zależności.

---

## Spacing Scale

| Token | Value | Usage |
|-------|-------|-------|
| xs | 4px | Lewy akcent paska, odstęp między tytułem, treścią i ścieżką |
| sm | 8px | Wypełnienie pionowe paska i opisu stanu |
| md | 16px | Wypełnienie poziome, odstęp między tekstem a `Hide` |

Nowe wymiary: bez wyjątków. Istniejące wymiary spoza siatki 4px zostają, bo faza ich nie zmienia: `.fault-banner` 10px, `.tia-btn` 3px/10px, `.tia-badge` 2px/8px, `.tia-table td` 3px/6px.

---

## Typography

Trzy rozmiary i dwie grubości, wszystkie już używane. Rozmiary 11px i 12px zostają celowo: tak wygląda reszta aplikacji, a role rozróżnia grubość i kolor. Dotyczy tekstów dodawanych lub zmienianych przez fazę.

| Role | Size | Weight | Line Height |
|------|------|--------|-------------|
| Body (treść paska i opisu stanu, ścieżka, błąd systemowy) | 12px | 400 | 1.4 |
| Label (podtytuł, linia o pliku, komunikat po eksporcie, badge) | 11px | 400 (badge stanu: 700) | 1.4 |
| Heading (pierwsze zdanie paska i opisu stanu) | 12px | 700 | 1.4 |
| Display (`h1` `Audit trail`, istniejący) | 14px | 700 | normal |

---

## Color

| Role | Value | Usage |
|------|-------|-------|
| Dominant (60%) | `#ffffff` (`--tia-paper`), powłoka `#d4d8dc` (`--tia-bg`) | Widoki, tabela |
| Secondary (30%) | `#f0f2f4` (`--tia-panel`), `#e8eef2` (`--tia-toolbar`) | Panele, nagłówek strony, zakładki |
| Accent (10%) | `#005f87` (`--tia-blue`), `#007aaa` (`--tia-blue-mid`) | Patrz lista niżej |
| Destructive | `#c00000` (`--tia-fault`) | Tylko FAULT; faza nie dodaje akcji destrukcyjnych |

Accent reserved for: przycisk `Export report`, aktywna zakładka, nazwa akcji w tabeli audytu, tytuł strony, obwódka fokusu `Hide`.

### Kolor ostrzeżenia

Pasek, opis stanu i badge ostrzeżenia używają jasnego stylu ostrzeżenia, który aplikacja ma już w pasku "Unsaved changes" i w Watch. Styl jest spokojny (stałe uszkodzenie widać przy każdym starcie) i nie da się go pomylić z czerwonym FAULT.

| Element | Wartość | Kontrast tekstu |
|---------|---------|-----------------|
| Tło | `#fff8e1` (jak "Unsaved changes") | |
| Tekst | `--tia-text` `#1a1a1a` | **16.38:1** na `#fff8e1` (wymóg 4.5:1) |
| Akcent paska i opisu stanu | lewa krawędź 4px `--tia-warn` `#e67e00` | dekoracyjny, znaczenie niesie tekst |
| Dolna krawędź | 1px `--tia-border` | |
| `.tia-badge.warn` | tło `#fff8e1`, obwódka `--tia-warn`, tekst `--tia-text`, 700 | **16.38:1** |
| Fokus `Hide` (`:focus-visible`) | `outline: 2px solid var(--tia-blue-mid); outline-offset: 1px` | 4.5:1 do tła |

Odrzucone warianty: biały tekst na `--tia-warn` ma 2.86:1 (poniżej wymogu), a pełne pomarańczowe tło (6.09:1 z `--tia-text`) jest zbyt głośne dla komunikatu, który potrafi wracać przy każdym starcie.

---

## Copywriting Contract

Teksty po angielsku.

| Element | Copy |
|---------|------|
| Primary CTA | `Export report` (istniejący, bez zmian) |
| Przycisk w pasku | `Hide`, `aria-label="Hide audit log warning"` |
| Podtytuł widoku (zamiast `Hash-chained operator actions (regulated-style log).`) | `Operator and system actions in a SHA-256 hash chain.` |
| Empty state | nieosiągalny: tabela ma zawsze co najmniej `APPLICATION_START`. Przed wczytaniem (stan ładowania) widać sam nagłówek tabeli, bez tekstu |
| Error state (wpisy nie dały się pobrać) | `Audit entries not loaded. Press Refresh. ({res.error})` |
| Error state (dziennik) | tabela "Pasek ostrzeżenia" |
| Destructive confirmation | brak. Aplikacja nie kasuje ani nie przenosi pliku (D-10); robi to użytkownik po jej zamknięciu |

### Pasek ostrzeżenia

Układ: tytuł (700) w osobnej linii, pod nim treść, potem `File:` lub `Folder:`, potem `Error:`. `Hide` po prawej, u góry.

| Przypadek | Tytuł | Treść | Linie techniczne |
|-----------|-------|-------|------------------|
| **W** — wpisy nie są zapisywane (AUDIT-01) | `Audit log is not being saved.` | `The app tries again with the next entry; entries still unsaved when you close it are lost. Free disk space or allow writing to this file.` | `File: {path}`, `Error: {error}` |
| **W, plik zniknął** (D-20) | `Audit log is not being saved.` | `The log file is missing, and the app does not start a new one while it is running. Put the file back, or restart the app to start a new log; entries still unsaved when you close it are lost.` | `File: {path}` |
| **W, plik zmieniony** (D-21, D-22) | `Audit log is not being saved.` | `The log file was changed while the app was running, for example by a second copy of the app, so nothing is added to it. Put the original file back, or restart the app to continue the current file; entries still unsaved when you close it are lost.` | `File: {path}` |
| **U** — plik nieczytelny (AUDIT-02) | `Audit log file cannot be read.` | `Nothing is written to it, so this session's entries are lost when you close the app. Close the app, fix access to the file and start it again.` | `File: {path}`, `Error: {error}` |
| **D** — łańcuch przerwany (AUDIT-03, D-19) | `Audit log: the hash chain breaks at line {line}.` | `New entries are still saved, but the file no longer passes the check. To start a new log, close the app and move the file.` | `File: {path}` |
| **D** w widoku Audit trail obok W | jak wyżej | `The file did not pass the check at startup. To start a new log, close the app and move the file.` (nic nie jest wtedy zapisywane) | jak wyżej |
| **F** — nie da się utworzyć katalogu danych (D-05) | `Audit log: the data folder cannot be created.` | `The app tries again with the next entry; entries still unsaved when you close it are lost. Check that you can write to this location.` | `Folder: {folder}`, `Error: {error}` |
| **N** — system nie podał katalogu danych (D-05) | `Audit log: no data folder.` | `This session's entries are not saved and are lost when you close the app. Check your user account, then restart the app.` | `Error: {error}` |

Reguły:

- **D nie orzeka o przyczynie.** Nie używa słów `tampered`, `modified`, `corrupted`, `evidence`, `attack`. Prawdziwy plik użytkownika jest przerwany, bo dawne wersje zaczynały nowy łańcuch przy każdym starcie.
- "W, plik zniknął" i "W, plik zmieniony" to ten sam rodzaj problemu co W (badge, ukrywanie i logi bez różnic), tylko z inną treścią, także po eksporcie (D-27). Backend oznacza przyczynę osobnym polem; okno nie rozpoznaje go po tekście błędu, bo ten zależy od systemu i języka.
- D nie ma linii `Error:`, bo przerwa nie jest błędem systemu.
- `{line}` to numer linii w pliku liczony od 1, razem z pustymi (tak jak w edytorze tekstu). Jest to pierwsza linia, której nie da się odczytać albo która nie pasuje do poprzedniej (`prev_hash`, `entry_hash` lub `sequence`). Ten sam numer pojawia się w pasku, w widoku, w logu i w komunikacie po eksporcie. Gdy żadna linia nie jest czytelna, `{line}` to pierwsza niepusta.
- `{path}` i `{folder}` to pełna ścieżka bezwzględna, bez skracania i bez `~`, możliwa do zaznaczenia i skopiowania.
- `{error}` to tekst błędu systemu bez zmian (np. `Permission denied (os error 13)`). Na Windows może być w języku systemu. Bez tekstu błędu cała linia `Error:` znika.

### Dwa problemy naraz

Pasek jest jeden i pokazuje jeden tekst. Pierwszeństwo: N, F, U, W, D.

- Jedyna zwykła para to **W + D** (np. uszkodzony plik tylko do odczytu). Pasek pokazuje tekst W, a na końcu treści dodaje: `The file also has a chain break at line {line}.` Trwająca utrata wpisów jest ważniejsza niż stan zastany. Po udanym zapisie pasek przechodzi na tekst D.
- N, F i U wykluczają się z W i D: w tych stanach nie ma czego sprawdzić albo nic się nie zapisuje.
- F: jeżeli po pojawieniu się katalogu plik w nim już istnieje, to nie był wczytany przy starcie, więc stan przechodzi w U i nic nie jest do niego dopisywane (logika D-07).

### Widok Audit trail

Widok pokazuje stan zawsze, także po ukryciu paska (D-13). Badge i opis biorą stan z tego samego pola store co pasek; wynik `verify_audit_chain` sam nie wystarcza do zielonego badge'a.

Badge w nagłówku zastępuje `CHAIN VALID` i `CHAIN BROKEN`:

| Stan | Badge | Klasa |
|------|-------|-------|
| Brak problemów, plik wczytany przy starcie | `CHECK PASSED` | `.tia-badge.run` |
| Brak problemów, przy starcie nie było pliku (D-26) | `NEW LOG` | `.tia-badge` |
| Brak problemów i brak ścieżki (tryb przeglądarkowy) | brak badge'a | |
| D | `BREAK AT LINE {line}` | `.tia-badge.warn` |
| U | `FILE NOT READ` | `.tia-badge.warn` |
| W, F, N | `NOT SAVING` | `.tia-badge.warn` |
| W + D | oba: `BREAK AT LINE {line}` i `NOT SAVING` | `.tia-badge.warn` |
| Zapytanie o stan się nie powiodło | `STATE UNKNOWN` | `.tia-badge` |
| Przed pierwszą odpowiedzią | brak badge'a | |

Pod nagłówkiem, bez problemów, jedna linia w `--tia-muted` 11px (5.95:1 na białym):

`File checked at startup: {path}. The check finds entries changed or removed inside the file, not a rewritten file or a cut-off end.`

Gdy przy starcie nie było pliku (D-26): `No log file was found at startup, so this session started a new one: {path}. The next start checks it.`

Z problemem w jej miejscu jest opis stanu w stylu ostrzeżenia: dla każdego aktywnego problemu osobny blok z tytułem, treścią i liniami technicznymi z tabeli paska (W + D to dwa bloki, bez zdania łączącego), bez przycisku `Hide`. Dodatkowe linie:

| Stan | Dodatkowa linia |
|------|-----------------|
| W, F | `Entries not saved yet: {k}.` |
| D | `A break does not show who or what caused it. Older app versions started a new chain at every launch.` |

Tabela pokazuje wpisy z pamięci jak dotąd, także niezapisane, bez osobnego oznaczenia wierszy i bez wyróżniania linii przerwy.

### Komunikat po eksporcie raportu

Istniejący akapit pod nagłówkiem, z dodanym `role="status"`. Store najpierw odświeża stan dziennika, potem składa tekst. `{n}` to `entry_count` raportu, `{k}` to liczba niezapisanych wpisów.

| Stan | Copy |
|------|------|
| Brak problemów | `Report exported. Entries: {n}. Chain check passed.` |
| Brak pliku przy starcie (D-26) | `No log file was found at startup to check.` w miejscu `Chain check passed.`, także przy W i F; gdy plik potem zniknął lub się zmienił (D-27), przed zdaniem o pliku |
| W, F | `Report exported. Entries: {n}. Chain check passed. Entries not saved to the log file: {k}.` |
| W, plik zniknął (D-27) | `Report exported. Entries: {n}. The log file is missing now, so it is not checked. Entries not saved to the log file: {k}.` |
| W, plik zmieniony (D-27) | `Report exported. Entries: {n}. The log file was changed while the app was running, so its current content is not checked. Entries not saved to the log file: {k}.` |
| D razem z plikiem, który zniknął lub się zmienił (D-27) | jak wyżej, z `At startup the chain check failed at line {line} of the log file.` przed zdaniem o pliku |
| D | `Report exported. Entries: {n}. Chain check failed at line {line} of the log file.` |
| W + D | `Report exported. Entries: {n}. Chain check failed at line {line} of the log file. Entries not saved to the log file: {k}.` |
| U | `Report exported. Entries: {n}, this session only. The log file could not be read.` |
| N | `Report exported. Entries: {n}, this session only. They are not saved to a log file.` |
| Stan nieznany | `Report exported. Entries: {n}. Log file state unknown.` |
| Eksport nieudany | `Report not exported. Press Export report again. ({res.error})` |

W raporcie JSON i we wpisie `EXPORT_AUDIT` `chain_valid` jest `false` w stanach D i U (D-11).

### Logi

| Zdarzenie | Poziom | Komunikat | Pola |
|-----------|--------|-----------|------|
| W, F | WARN | `audit log not saved` | `path`, `error` |
| Powrót zapisu | INFO | `audit log saved again` | `path`, `entries` |
| U | WARN | `audit log cannot be read, this session is not written to it` | `path`, `error` |
| D | WARN | `audit log hash chain breaks` | `path`, `line` |
| N | WARN | `audit log has no data folder` | `error` |

Każdy problem jest logowany raz przy wejściu w stan (ponownie tylko przy innym błędzie lub po powrocie). D jest logowany raz na start: nie przy każdej nieczytelnej linii i nie przy każdym sprawdzeniu z widoku (dziś `verify_chain` ostrzega przy każdym wywołaniu, czyli co 5 s).

---

## Interaction Contract

### Hierarchia wizualna

Przy FAULT punkt skupienia to czerwony pasek (14px, 700, pełne tło). Pasek audytu jest drugorzędny (12px, jasne tło, akcent z lewej). Bez FAULT nie odbiera uwagi od RUN/STOP. W widoku Audit trail punktem skupienia jest badge stanu w nagłówku, potem opis stanu, potem tabela.

### Położenie i układ

- Kolejność w `main.tia-center`: pasek FAULT, pasek audytu, zakładki, widok. Jak pasek FAULT, nie zachodzi na drzewo projektu ani panel Watch.
- `flex-shrink: 0`. Tekst w kolumnie z `min-width: 0` i `overflow-wrap: anywhere`; `Hide` nie zwęża się i nie łamie.
- Ścieżka i błąd zawijają się w całości. Bez wielokropka, przewijania i stałej wysokości.
- Budżet przy 1024x700 z otwartym drzewem (kolumna 524px) i domyślną ścieżką na macOS (szacunek): D ok. 100px, W ok. 135px, pasek FAULT 60–80px. Oba razem nie więcej niż ok. 220px, więc widok pod nimi ma co najmniej ok. 350px.

### Dostępność

- W DOM zawsze jest pusty kontener `role="status"` pod paskiem FAULT; pasek renderuje się w nim. Dzięki temu pojawienie się tekstu jest ogłaszane bez przerywania. Pasek FAULT zachowuje `role="alert"`.
- `Hide` to natywny `<button type="button" class="tia-btn">`: osiągalny klawiszem Tab przed zakładkami (na macOS zgodnie z ustawieniem nawigacji klawiaturą), działa przez Enter i Space, które nie są skrótami edytora LAD. Bez skrótu `Esc`.
- Po `Hide` fokus przechodzi na aktywną zakładkę widoku.
- Informacji nie niesie sam kolor: tytuł zaczyna się od `Audit log`.

### Kiedy pasek znika i wraca

| Problem | Znika sam | `Hide` | Wraca |
|---------|-----------|--------|-------|
| W, F (jeden rodzaj: zapis) | Po udanym dopisaniu zaległości (D-04) | Do końca sesji | Po powrocie zapisu i kolejnej awarii |
| U | Nie (do restartu) | Do końca sesji | Po następnym starcie, jeśli trwa |
| D | Nie (do przeniesienia pliku i restartu) | Do końca sesji | Po każdym starcie, dopóki plik jest przerwany (D-09) |
| N | Nie (do restartu) | Do końca sesji | Po następnym starcie, jeśli trwa |

- `Hide` ukrywa te rodzaje problemów, które pasek w tej chwili pokazuje (przy W + D oba).
- Pasek wraca, gdy aktywny staje się rodzaj, który nie jest ukryty (D-13). Przykład: D ukryty, potem zapis zawodzi: pasek pokazuje W ze zdaniem o D; po powrocie zapisu znika, bo D jest ukryty.
- Ten sam rodzaj z innym tekstem błędu, bez powrotu po drodze, zostaje ukryty.
- Powrót zapisu kasuje ukrycie rodzaju "zapis", więc nowa awaria nie przechodzi po cichu.
- Ukrycie żyje w store, nie jest zapisywane na dysk.

### Odświeżanie stanu (D-14)

- Store pyta o stan przy starcie okna i potem co 1 s w każdym stanie silnika, najwyżej jedno żądanie w locie. Zdarzenie może to uzupełniać. Pasek pojawia się i znika w ciągu 1 s od zmiany stanu.
- Nieudane zapytanie zostawia pasek bez zmian, a badge pokazuje `STATE UNKNOWN`.
- `Refresh` odświeża wpisy i stan.
- Odświeżanie i pasek nie piszą do `.msg-bar`, nie zabierają fokusu, nie otwierają okien i nie blokują RUN, STOP ani zamknięcia aplikacji. Operacja, której wpis się nie zapisał, pokazuje swój zwykły komunikat powodzenia (D-01).

### Dane potrzebne oknu

Kształt i sposób przekazania wybiera planista (Claude's Discretion). Okno potrzebuje: aktywnych rodzajów problemu, ścieżki pliku lub katalogu (także bez problemu), tekstu błędu, przyczyny nieudanego zapisu: błąd systemu, plik zniknął (D-20) albo plik zmieniony (D-21), numeru linii przerwy i liczby niezapisanych wpisów.

---

## UI Considerations

Applicable state considerations resolved: 13 covered, 2 backstop, 2 dismissed, 0 unresolved.

| Category | Element(s) | Status | Resolution / Reason |
|----------|------------|--------|---------------------|
| empty | Tabela audytu | ✅ covered | W praktyce zawsze jest `APPLICATION_START`; przed wczytaniem sam nagłówek tabeli |
| loading | Tabela audytu | ✅ covered | Bez wskaźnika; `Refresh` nieaktywny podczas pobierania |
| error | Tabela audytu | ✅ covered | Komunikat `Audit entries not loaded. Press Refresh.`, poprzednie wiersze zostają |
| populated | Tabela audytu | ✅ covered | Ostatnie 100 wpisów, od najnowszego, jak dotąd |
| partial | Tabela audytu | ✅ covered | W U i N są tylko wpisy sesji, a opis stanu to mówi |
| overflow | Tabela audytu | ✅ covered | Widok przewija się w pionie, komórki `Detail` się zawijają |
| zero-one-many | Tabela audytu, komunikat eksportu | ✅ covered | Forma `Entries: {n}` nie wymaga liczby mnogiej |
| long-text | Pasek ostrzeżenia | 🧪 backstop | W prawdziwym oknie 1024x700 długa ścieżka zawija się w całości, bez poziomego przewijania, a `Hide` zostaje widoczny |
| overflow | Pasek ostrzeżenia z paskiem FAULT | 🧪 backstop | W prawdziwym oknie 1024x700 przy obu paskach widać w całości oba teksty, a pod nimi zakładki i obszar sieci LAD |
| long-text | Badge stanu | ✅ covered | Stałe krótkie teksty; rośnie tylko numer linii |
| overflow | Nagłówek widoku z dwoma badge'ami | ✅ covered | `.tia-actions` ma `flex-wrap: wrap` |
| loading | `Hide` | ➖ dismissed | Działanie synchroniczne, w samym oknie |
| error | `Hide` | ➖ dismissed | Nie woła backendu |
| long-text | `Hide` | ✅ covered | Stały tekst |
| loading | `Export report` | ✅ covered | Bez wskaźnika, jak dotąd |
| error | `Export report` | ✅ covered | Komunikat o nieudanym eksporcie z następnym krokiem |
| long-text | `Export report` (komunikat) | ✅ covered | Akapit się zawija |

---

## Registry Safety

| Registry | Blocks Used | Safety Gate |
|----------|-------------|-------------|
| brak (Tool: none) | brak | not applicable |

Faza nie instaluje pakietów i nie poszerza uprawnień Tauri.

---

## Źródła

| Źródło | Co z niego pochodzi |
|--------|---------------------|
| `03-CONTEXT.md` D-01..D-23, Specific Ideas | Stany, pasek, ukrywanie, numer linii, brak przypisywania winy |
| `02-UI-SPEC.md` | Struktura, tokeny, dwie grubości pisma |
| Kod: `app.css`, `App.svelte`, `AuditPanel.svelte`, `MemoryAllocationView.svelte`, `audit.rs`, `commands.rs` | Kolory, klasy, istniejące teksty i zachowanie |
| Domyślne researchera (do zmiany przez użytkownika) | Jasny styl ostrzeżenia; dokładne teksty; pierwszeństwo i zdanie o D przy W + D; F jako rodzaj "zapis" z ponowieniem; ponowne pokazanie po powrocie i kolejnej awarii; odpytywanie co 1 s; `role="status"`; fokus po `Hide`; badge `STATE UNKNOWN`; komunikat o niepobranych wpisach |

---

## Checker Sign-Off

- [x] Dimension 1 Copywriting: FLAG, poprawione po kontroli
- [x] Dimension 2 Visuals: FLAG, poprawione po kontroli
- [x] Dimension 3 Color: PASS
- [x] Dimension 4 Typography: FLAG, poprawione po kontroli
- [x] Dimension 5 Spacing: FLAG, poprawione po kontroli
- [x] Dimension 6 Registry Safety: PASS
- [x] Dimension 7 Inventory Provenance: PASS

**Approval:** approved 2026-12-25 (gsd-ui-checker: bez BLOCK; uwagi FLAG wprowadzone po kontroli, bez ponownej kontroli. `Hide` zostaje: jest krótki, a `aria-label` mówi, co ukrywa)
