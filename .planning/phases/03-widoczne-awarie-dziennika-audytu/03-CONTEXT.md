# Phase 3: Widoczne awarie dziennika audytu - Context

**Gathered:** 2026-12-25
**Status:** Ready for planning
**Tryb:** `--auto`. Decyzje wybrał agent na podstawie kryteriów fazy, wartości rdzeniowej projektu i wcześniejszych decyzji użytkownika. Użytkownik nie potwierdzał ich pojedynczo.

<domain>
## Phase Boundary

Użytkownik zawsze wie, że dziennik audytu nie zapisuje się, nie daje się odczytać albo jest uszkodzony. Symulacja i operacje działają mimo to.

Wymagania: AUDIT-01, AUDIT-02, AUDIT-03, AUDIT-06.

Poza fazą: nowe wpisy audytu dla kolejnych komend i zapisów Modbus (AUDIT-04, AUDIT-05 to faza 4), HMAC, rotacja i naprawa pliku.

</domain>

<decisions>
## Implementation Decisions

### Nieudany zapis (AUDIT-01)
- **D-01:** Operacja kończy się powodzeniem, silnik skanuje dalej, wpis zostaje w pamięci i w widoku Audit trail, a użytkownik widzi ostrzeżenie. (Decyzja użytkownika z PROJECT.md: "ostrzegaj i działaj dalej".)
- **D-02:** Wpisy, których nie udało się zapisać, czekają i są dopisywane w kolejności przy następnym zapisie. Plik jest dzięki temu zawsze początkiem łańcucha: chwilowa awaria nie zostawia dziury, którą następny start zgłosiłby jako uszkodzenie.
- **D-03:** Zapis urwany w połowie linii (np. pełny dysk) nie może zostawić śmieci psujących łańcuch na stałe ani skleić się z następnym wpisem.
- **D-04:** Po udanym dopisaniu zaległości ostrzeżenie o zapisie znika samo, a powrót trafia do logów. Bez ponawiania w tle: próba odbywa się przy następnym wpisie. Wpisy niezapisane do zamknięcia aplikacji przepadają i ostrzeżenie to mówi.
- **D-05:** Brak katalogu danych aplikacji albo niemożność jego utworzenia to też awaria zapisu, dziś przechodzi po cichu.

- **D-20:** Plik jest tworzony tylko wtedy, gdy przy starcie go nie było i sesja jeszcze nic do niego nie zapisała. Jeśli zniknie w trakcie pracy, aplikacja nie zakłada nowego od środka łańcucha: zapis się nie udaje i działa D-01. Tak samo utworzony później katalog nie pozwala dopisywać do istniejącego pliku, którego sesja nie wczytała (D-07).

- **D-24:** D-03 dotyczy błędów, które aplikacja widzi. Linia urwana przez zanik zasilania lub zabicie procesu to zastana treść pliku: następny start zgłasza przerwę (D-09) i nic nie przycina (D-10). Dokumentacja wymienia tę przyczynę.
- **D-25:** Zniknięcie lub zmianę pliku w trakcie pracy aplikacja zauważa przy następnym wpisie, nie w zapytaniu o stan. Bez nowego wpisu nic nie ginie, a widok mówi, że plik sprawdzono przy starcie. Dlatego `CHECK PASSED` zostaje.
- **D-21:** Aplikacja dopisuje tylko do pliku, który ma taką długość i taki koniec, jakie zostawiła. Plik podmieniony, skrócony, opróżniony albo zmieniony w trakcie pracy nie jest ruszany: wpisy czekają w pamięci, a pasek mówi, że plik się zmienił (osobna treść, nie tekst błędu systemu). Ten sam plik odłożony z powrotem dostaje zaległości po kolei.
- **D-22:** Skutek D-21 przy dwóch kopiach aplikacji naraz: kopia, która zobaczy cudzy wpis, przestaje zapisywać i ostrzega. Dziś obie piszą i rozwidlają łańcuch. Blokady jednej instancji nie dodajemy (nowa funkcja). Dokumentacja mówi, żeby uruchamiać jedną kopię.

### Nieczytelny plik przy starcie (AUDIT-02)
- **D-06:** Tylko brak pliku (`NotFound`) jest pierwszym uruchomieniem i nie daje ostrzeżenia. Każdy inny błąd odczytu je daje.
- **D-26 (po przeglądzie fazy, WR-01):** Pierwsze uruchomienie nadal nie daje ostrzeżenia ani paska, ale okno nie twierdzi wtedy, że plik sprawdzono. Widok pokazuje neutralny badge `NEW LOG` i zdanie, że przy starcie nie było pliku, a eksport mówi to samo. Dzięki temu widać, że historia zniknęła. Dowiązanie do nieistniejącego pliku to nie pierwsze uruchomienie, tylko plik nieczytelny (IN-01).
- **D-07:** Gdy pliku nie da się w ogóle odczytać (brak uprawnień, katalog zamiast pliku, błąd I/O), sesja do niego **nie pisze**. Nowe wpisy zaczęłyby w nim drugi łańcuch od zera i uszkodziłyby dobry plik. Wpisy sesji są tylko w pamięci, a ostrzeżenie to mówi.
- **D-08:** Niepoprawne kodowanie to uszkodzona treść, nie błąd odczytu: czytelne linie są wczytywane, nieczytelne liczą się jak nieparsowalne, a łańcuch jest zgłoszony jako uszkodzony.

### Uszkodzony łańcuch (AUDIT-03)
- **D-09:** Ostrzeżenie pojawia się po każdym starcie, dopóki plik jest uszkodzony, także gdy nie ma w nim ani jednej poprawnej linii. Wpis `AUDIT_CHAIN_WARNING` powstaje w obu przypadkach.
- **D-10:** Aplikacja nie naprawia, nie przenosi i nie kasuje uszkodzonego pliku, bo jest on dowodem. Nowe wpisy są dopisywane za ostatnim czytelnym. Dokumentacja mówi, jak zacząć od nowa: zamknąć aplikację i przenieść plik.
- **D-11:** Widok Audit trail i eksport raportu nie mogą pokazać "CHAIN VALID", gdy plik na dysku był uszkodzony lub nieczytelny. Dziś pokazują, jeśli czytelne wpisy same do siebie pasują.
- **D-27 (decyzja użytkownika przy UAT, IN-02):** Gdy plik zniknął lub zmienił się w trakcie pracy, eksport nie pisze `Chain check passed.`, tylko że plik nie jest sprawdzony. Założenie agenta, nie decyzja użytkownika: `chain_valid` w raporcie JSON zostaje bez zmian, bo opisuje wpisy zawarte w raporcie.

- **D-19:** Ostrzeżenie w logach i widok Audit trail podają numer linii pierwszej przerwy. Sam `sequence` nie wystarcza: w prawdziwym pliku użytkownika wartość 1 występuje 14 razy.

### Ostrzeżenie w oknie
- **D-12:** Pasek nad każdym widokiem, pod paskiem FAULT, w kolorze ostrzeżenia (nie czerwony), z tekstem: co się stało, jaki jest skutek i gdzie jest plik. Teksty po angielsku, jak reszta interfejsu.
- **D-13:** Pasek można ukryć do końca sesji, bo trwałe uszkodzenie pokazywałoby go bez przerwy w małym oknie. Nowy rodzaj awarii pokazuje go ponownie. Widok Audit trail pokazuje stan zawsze, także po ukryciu paska.
- **D-14:** Okno pyta backend o stan dziennika, a nie tylko słucha zdarzeń, bo weryfikacja przy starcie kończy się, zanim okno powstanie.
- **D-15:** Pasek mieści się w oknie 1024x700 razem z paskiem FAULT, a długa ścieżka się zawija.

### Logi
- **D-16:** Awaria i powrót trafiają do logów z przyczyną i ścieżką. Powtarzająca się ta sama awaria nie zalewa bufora logów.

### Dokumentacja (AUDIT-06)
- **D-17:** Dokumentacja mówi, że łańcuch wykrywa zmianę lub usunięcie wpisów w środku pliku, a nie wykrywa przepisania całego pliku ani obcięcia końca. Opisuje też D-02, D-07 i D-10.
- **D-23:** Obietnica z D-17 dotyczy tylko pól objętych hashem. Hash nie obejmuje `id` ani obcych pól, a przesunięcie `|` między sąsiednimi polami też nie wychodzi (sprawdzone próbą). Dokumentacja to mówi. Formatu hasha nie zmieniamy, bo unieważniłoby to istniejące dzienniki.
- **D-18:** Opisy obiecujące więcej (nagłówek `audit.rs`: "military/medical grade", "regulated-style log" w widoku, komentarz `load_persisted` o wykrywaniu obcięcia, "tamper-evidence") zostają poprawione do stanu faktycznego.

### Claude's Discretion
- Kształt stanu dziennika i sposób przekazania go do okna (osobna komenda, pole statusu, zdarzenie jako uzupełnienie).
- Sposób spełnienia D-03 (przycięcie pliku do poprzedniej długości, zapis od nowej linii itp.).
- Sposób testowania awarii zapisu i odczytu na macOS, Linux i Windows bez zależności od uprawnień roota.
- Czy zmieniać uprawnienia Tauri: nie wolno ich poszerzać.

</decisions>

<canonical_refs>
## Canonical References

**Downstream agents MUST read these before planning or implementing.**

### Reguły projektu
- `AGENTS.md` — ścieżka skanu nigdy nie panikuje; definicja ukończenia
- `.github/instructions/rust.instructions.md` — reguły dla kodu Rust
- `.github/instructions/frontend.instructions.md` — reguły dla frontendu

### Zakres
- `.planning/ROADMAP.md` — kryteria sukcesu fazy 3
- `.planning/REQUIREMENTS.md` — AUDIT-01, AUDIT-02, AUDIT-03, AUDIT-06
- `.planning/STATE.md` — "Blockers/Concerns", wpisy [Phase 3]

### Dokumentacja do aktualizacji
- `docs/ARCHITECTURE.md` — "Quality notes", punkt o dzienniku audytu
- `docs/SETUP.md` — "Audit log location"
- `README.md` — punkt "Audit trail"
- `SECURITY.md` — jeśli opisuje ochronę danych

</canonical_refs>

<code_context>
## Existing Code Insights

### Reusable Assets
- `src-tauri/src/audit.rs`: `AuditTrail` z `record`, `load_persisted`, `verify_chain`, `report`; testy używają pliku w katalogu tymczasowym.
- `src/app/App.svelte` i `.fault-banner` w `src/app/app.css`: pasek nad każdym widokiem; `plc.faultBanner` w store.
- `src/features/audit/AuditPanel.svelte`: odświeża wpisy i wynik weryfikacji co 5 s.
- `src-tauri/src/dev_mcp.rs`: `logs` i `ui_eval` do sprawdzenia w prawdziwym oknie.

### Established Patterns
- Komendy zwracają `CommandResult<T>`; `api.ts` ma odpowiednik w mocku przeglądarkowym.
- Store czyta obraz pamięci co 500 ms, gdy silnik stoi (`refreshIdleMemory`), jedno żądanie naraz.
- Testy frontendu działają w środowisku `node`; render komponentów przez `svelte/server`.

### Integration Points
- `lib.rs` `setup`: katalog danych, `set_log_path`, `load_persisted`, warunek `restored > 0 && !chain_intact`.
- `audit.rs` `record`: błędy `OpenOptions::open`, `to_string` i `writeln!` są ignorowane; zapis odbywa się pod blokadą `entries`.
- `audit.rs` `load_persisted`: każdy błąd odczytu zwraca `(0, true)`.
- `commands.rs`: `verify_audit_chain`, `export_audit_report`, `get_audit_entries` oraz wszystkie wywołania `audit.record`.

</code_context>

<specifics>
## Specific Ideas

- Prawdziwy przypadek (odczyt 2026-12-25, bez zmian w pliku): dziennik użytkownika ma 1774 poprawne linie i 14 miejsc, w których `prev_hash` nie pasuje. 13 z nich to starty z 19-20 lipca 2026: ówczesna wersja nie wczytywała pliku i zaczynała łańcuch od zera przy każdym uruchomieniu. Ostatnie to `AUDIT_CHAIN_WARNING` w linii 526 z numerem liczonym od całego pliku. Od tej linii łańcuch jest ciągły. Po fazie 3 ten użytkownik zobaczy ostrzeżenie przy każdym starcie, dopóki nie przeniesie pliku, więc tekst nie może sugerować, że ktoś na pewno zmienił wpisy; dokumentacja wymienia tę przyczynę.
- Użytkownik w fazie 2 uznał komunikat w dolnym pasku za nieczytelny i chciał pełnego tekstu w widocznym miejscu. To samo dotyczy tego ostrzeżenia.

</specifics>

<deferred>
## Deferred Ideas

- Przycisk "zacznij nowy dziennik" lub rotacja pliku — nowa funkcja.
- Wykrywanie obcięcia końca lub przepisania pliku (HMAC, kotwica poza plikiem) — poza zakresem etapu.
- Wpisy audytu dla wymuszeń, symboli i Modbus — faza 4.

</deferred>

---

*Phase: 3-Widoczne awarie dziennika audytu*
*Context gathered: 2026-12-25*
