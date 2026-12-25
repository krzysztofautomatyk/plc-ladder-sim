---
phase: 04-audyt-i-testy-zmian-stanu
reviewed: 2026-12-25T15:12:26Z
depth: deep
files_reviewed: 14
files_reviewed_list:
  - src-tauri/Cargo.toml
  - src-tauri/src/commands.rs
  - src-tauri/src/commands/tests.rs
  - src-tauri/src/lib.rs
  - src-tauri/src/logbuf.rs
  - src-tauri/src/plc/mod.rs
  - src-tauri/src/plc/modbus.rs
  - src-tauri/src/plc/symbols.rs
  - src-tauri/src/plc/write_log.rs
  - src/features/audit/AuditPanel.svelte
  - src/features/audit/AuditPanel.test.ts
  - docs/ARCHITECTURE.md
  - docs/MODBUS.md
  - .planning/phases/04-audyt-i-testy-zmian-stanu/04-04-window-trial.mjs
findings:
  critical: 0
  warning: 0
  info: 3
  total: 3
  necessity: 0
status: issues_found
---

# Faza 4: raport z przeglądu kodu

**Zakres:** `git diff 21b7fb7..HEAD` bez `.planning`; druga runda: poprawka `7f938b2`
**Status:** issues_found
**Werdykt:** GO (otwarte tylko uwagi IN-01, IN-02 i IN-03)

Liczby we frontmatter dotyczą tylko otwartych uwag. "Summary" i opisy uwag pochodzą z pierwszej rundy (numery linii też); przy każdej uwadze dopisany jest obecny stan.

## Druga runda: `7f938b2`

**Werdykt: GO.** WR-01 i WR-02 są naprawione. Nie znalazłem w poprawce zakleszczenia, porzuconego wątku ani wpisu na ścieżce błędu.

| Id | Stan |
|----|------|
| WR-01 | naprawione w `7f938b2`; reszta opisana w IN-03 |
| WR-02 | naprawione w `7f938b2` |
| IN-01 | podtytuł poprawiony po przeglądzie w `674deaf` (D-24); otwarty zostaje komentarz modułu w `audit.rs`, poza fazą |
| IN-02 | otwarte, świadomie bez zmian; komórki sprawdza próba w oknie |
| IN-03 | nowe, otwarte |

W tej rundzie tylko czytałem kod. Nic nie kompilowałem i nie uruchamiałem. Wyniku "20 z 20 przebiegów nie przeszło" po wyjęciu wpisu z domknięcia nie sprawdzałem.

Sprawdzone, bez znalezionych błędów:

- **Zapis wpisu pod `lifecycle`.** Domknięcia komend biorą tylko blokadę dziennika i `program_hash`. Żaden posiadacz tych blokad nie sięga po `lifecycle`, a domknięcia nie wołają metod kontrolera. Wątek serwera czeka na `may_serve.recv()` bez żadnej blokady.
- **`shut_down` w trakcie zapisu wpisu.** Czeka najwyżej 500 ms, potem woła `flush`. Nie robi `join`, więc nie czeka na zablokowany wątek. Liczników do zapisania wtedy nie ma: stary serwer opróżnił je przy zatrzymaniu, a nowy nikogo jeszcze nie obsłużył.
- **Nieudany start.** Błąd runtime albo `bind` kończy wątek przed `may_serve.recv()`, `spawn` robi `join` i nie woła `on_listening`.
- **Panika w `on_listening`.** Zniszczenie nadawcy `serve` zwalnia wątek, a zniszczenie `ServerThread` zamyka kanał `shutdown`, więc serwer się kończy. W wydaniu i tak jest `panic = "abort"`.
- **Start działającego serwera.** `start_locked` woła `record` i zwraca `Ok`, z tym samym wpisem co przed poprawką.
- **Ścieżki błędów.** Port 0 i zajęty port nie wołają `record`; komendy zapisują jak dotąd tylko `*_FAILED`. Zmiana portu zatrzymanego serwera zostawia jeden `MODBUS_SET_PORT`.
- **Kolejność przy zatrzymaniu.** Bez zmian: `flush` w wątku serwera przed końcem `join`, potem `MODBUS_STOP`.
- **Nowe testy.** `no_client_is_served_before_the_start_or_port_change_is_recorded` z kodu wynika, że padnie po usunięciu `may_serve.recv()` albo po wywołaniu `on_listening` za `serve.send`. `gate_command_and_writes_keep_their_order` steruje prawdziwą komendą i liczy wpisy przełączeń.

Poza uwagami:

- Serwer zaczyna teraz obsługiwać klientów dopiero po zapisaniu wpisu. Wolny katalog dziennika opóźni więc pierwsze odpowiedzi. Nieudany zapis wraca od razu i niczego nie blokuje (D-07).
- `MODBUS_STOP` i wpisy `*_FAILED` nadal powstają po zwolnieniu `lifecycle`. Przestawić je mogłyby tylko dwie równoczesne komendy operatora. Tak było przed poprawką.
- Komentarze przy `ModbusController` i `Lifecycle` nadal wymieniają `start` i `set_port`, które są już tylko opakowaniami testowymi.

## Summary

Zakres to `git diff 21b7fb7..HEAD` bez `.planning` oraz skrypt próby w oknie (jako narzędzie dowodowe). Błędów krytycznych nie znalazłem. Są dwa ostrzeżenia (rzadki błąd kolejności wpisów i luka w testach) oraz dwie drobne uwagi.

Sprawdzone i bez uwag:

- **Blokady.** Kolejność to `lifecycle` -> (join wątku serwera) oraz `tally` -> blokady obrazu, `program_hash`, dziennik. Nie znalazłem ścieżki odwrotnej. Skan nie bierze `tally`. `shut_down` czeka na `lifecycle` najwyżej 500 ms.
- **Liczniki.** Serwer kończy zadania klientów przed `flush`, więc przy zatrzymaniu nic nie ginie ani nie liczy się podwójnie.
- **Odpowiedzi Modbus.** Porównane z `21b7fb7`: te same kody wyjątków, ta sama kolejność sprawdzeń i te same zapisy.
- **Dane w dzienniku.** Od klienta trafiają tylko liczby, listy są ucięte do 8 pozycji. Nazwy tagów są ucięte do 40 znaków i do 10 pozycji na sekcję. Znaki sterujące przechodzą bez zmian, ale `serde_json` koduje je w pliku, więc format linii się nie psuje.
- **Arytmetyka i panic.** W nowym kodzie poza testami nie ma indeksowania, `unwrap` ani niesprawdzanego odejmowania.
- **Cecha `test` pakietu `tauri`** nie wchodzi do zwykłego buildu (`cargo tree -e features --edges normal`).

Uruchomienia w pierwszej rundzie, na kopii crate'a w katalogu tymczasowym: `cargo test --all-features` 15 razy (za każdym razem 282/282), `cargo clippy --all-targets --all-features -- -D warnings` i `cargo fmt --check` bez uwag. Aplikacji nie uruchamiałem. Nie uruchamiałem też `npm run build`, `npm run check` ani całego Vitest (tylko `AuditPanel.test.ts` na kopii).

## Narrative Findings (AI reviewer)

## Warnings

### WR-01: Wpis o zapisie klienta może wyprzedzić `MODBUS_START` i `MODBUS_SET_PORT`

**Stan:** naprawione w `7f938b2`.

**File:** `src-tauri/src/commands.rs:537-546`, `src-tauri/src/commands.rs:573-582`, `src-tauri/src/plc/modbus.rs:810-818`

**Issue:** Wątek serwera wysyła `report.send(Ok(()))` i od razu wchodzi w `run_server`. Wątek komendy dopiero po obudzeniu i powrocie z `start()` / `set_port()` zapisuje swój wpis. Między jednym a drugim klient może się połączyć, zapisać i zostawić `MODBUS_WRITE`. Dziennik pokazuje wtedy zapis przez sieć przed włączeniem serwera albo na nowym porcie przed zmianą portu, i tak zostaje w łańcuchu hashy. D-15 wymaga, żeby kolejność wpisów odpowiadała kolejności zdarzeń. Przełącznik zapisu jest przed tym chroniony (wpis powstaje pod blokadą `tally`), te dwie komendy nie.

**Dowód:** test tymczasowy, w którym wątek klienta ponawia połączenie i zapis w pętli, a test woła `start_modbus`, potem `set_modbus_port`, i sprawdza kolejność wpisów. W 9 przebiegach po 200 rund (1800 rund na komendę) zapis wyprzedził `MODBUS_START` 4 razy (ok. 0,2%), a `MODBUS_SET_PORT` 6 razy (ok. 0,3%). Okno jest wąskie i wymaga klienta, który ponawia połączenie bez przerwy.

**Fix:** Zapisać wpis, zanim serwer zacznie przyjmować połączenia. Na przykład `ServerThread::spawn` po `report.send(Ok(()))` czeka na drugi kanał (`go`), komenda zapisuje wpis i dopiero wtedy zwalnia wątek; klienci czekają w tym czasie w kolejce gniazda. Praktycznie: `start` i `set_port` przyjmują domknięcie `record`, wołane po udanym `bind`, a przed `go`. Uwaga: nie wystarczy wziąć blokady `tally` wokół `set_port`, bo wątek zatrzymywanego serwera bierze ją w `flush` i powstałoby zakleszczenie.

### WR-02: Żaden test nie zauważa, że wpis o przełączeniu zgody wyszedł spod blokady

**Stan:** naprawione w `7f938b2` (`assert_gate_order` wspólne, nowy test `gate_command_and_writes_keep_their_order`).

**File:** `src-tauri/src/commands.rs:601-608`, `src-tauri/src/commands/tests.rs:514-539`, `src-tauri/src/plc/modbus.rs:2640`

**Issue:** Kolejność z D-15 przy przełączaniu zgody zależy od tego, że `state.audit.record` jest wewnątrz domknięcia przekazanego do `set_write_enabled`. `gate_change_and_writes_keep_their_order` sprawdza tę kolejność z własnym domknięciem, nie z komendą. Testy komendy nie mają zapisów równoległych z przełączaniem.

**Dowód:** w kopii zmieniłem komendę na `set_write_enabled(allow, || ());` i zapis wpisu po powrocie. Wszystkie 282 testy przeszły. Po takiej zmianie zapis przyjęty przy wyłączonej lub włączonej zgodzie może trafić w dzienniku na złą stronę wpisu `MODBUS_SET_WRITE_ENABLED`.

**Fix:** Przenieść sprawdzenie kolejności (klienci zapisują w pętli, zgoda przełącza się wielokrotnie, potem analiza wpisów) także do testu komendy, który woła `set_modbus_write_enabled` i po nazwie akcji `MODBUS_SET_WRITE_ENABLED` śledzi stan zgody.

## Info

### IN-01: Opis widoku i nagłówek `audit.rs` nadal mówią tylko o operatorze i systemie

**Stan:** podtytuł poprawiony po przeglądzie w `674deaf`, decyzją użytkownika przy UAT (D-24). Otwarty zostaje tylko komentarz w `audit.rs:2`, bo plik jest poza fazą.

**File:** `src/features/audit/AuditPanel.svelte:67`, `src-tauri/src/audit.rs:2`

**Issue:** Widok pokazuje pod tytułem "Operator and system actions in a SHA-256 hash chain.", a tabela zawiera od tej fazy także wpisy autora `modbus`. `docs/ARCHITECTURE.md` zostało poprawione, te dwa miejsca nie.

**Fix:** "Operator, system and Modbus client actions in a SHA-256 hash chain." i tak samo w komentarzu modułu.

### IN-02: Test kolumny `Actor` przechodzi po usunięciu komórki z autorem

**Stan:** otwarte, świadomie bez zmian (próba w oknie sprawdza komórki). Środowisko DOM nie jest jedyną drogą: wiersz wydzielony do komponentu da się sprawdzić obecnym renderem po stronie serwera, bez nowej zależności.

**File:** `src/features/audit/AuditPanel.test.ts:175-180`

**Issue:** Test czyta tylko nagłówki `<th>`. Po usunięciu `<td>{e.actor}</td>` (wtedy autora nie widać, a kolumny się rozjeżdżają) `AuditPanel.test.ts` nadal przechodzi: 11/11, sprawdzone na kopii. Komórki sprawdza tylko skrypt próby w oknie, którego CI nie uruchamia.

**Fix:** Sprawdzić też wiersz z wpisem (autor w trzeciej komórce). Jeśli render po stronie serwera nie ładuje wpisów, wydzielić wiersz do osobnego komponentu albo przekazać wpisy w teście.

### IN-03: Testy komend nie pilnują, że wpisy o starcie i zmianie portu są w domknięciu

**Stan:** nowe w drugiej rundzie, otwarte.

**File:** `src-tauri/src/commands.rs:538-545`, `src-tauri/src/commands.rs:574-581`, `src-tauri/src/commands/tests.rs:980`, `src-tauri/src/commands/tests.rs:1042`

**Issue:** `no_client_is_served_before_the_start_or_port_change_is_recorded` sprawdza kontroler z własnym domknięciem, nie komendy. `start_modbus_is_recorded` i `set_modbus_port_is_recorded` porównują wpisy bez równoległego klienta. Gdyby komenda wróciła do `start_and_record(|_| ())` i zapisu po powrocie, błąd z WR-01 wróciłby, a z kodu testów wynika, że żaden by nie padł. To wniosek z czytania, bez mutacji.

**Fix:** Do decyzji. Deterministyczny test komendy wymaga możliwości wstrzymania zapisu do dziennika z testu, której dziś nie ma, a test z klientem w pętli łapie błąd w ok. 0,2% rund. Wystarczy komentarz przy obu wywołaniach, że wpis musi być w domknięciu.

---

_Sprawdzono: 2026-12-25T15:12:26Z_
_Recenzent: Claude (gsd-code-reviewer)_
_Głębokość: deep_
