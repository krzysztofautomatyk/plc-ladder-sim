---
phase: 04-audyt-i-testy-zmian-stanu
plan: "04"
subsystem: docs
tags: [audit-trail, modbus, documentation, window-trial, dev-mcp, verification]

requires:
  - phase: 04-audyt-i-testy-zmian-stanu (plan 01)
    provides: "kolumna Actor i wpisy komend operatora"
  - phase: 04-audyt-i-testy-zmian-stanu (plan 02)
    provides: "wpisy MODBUS_* z licznikami co 60 s i przed zmianą ustawień serwera"
  - phase: 04-audyt-i-testy-zmian-stanu (plan 03)
    provides: "testy 23 komend zmieniających stan i strażnik listy komend"
provides:
  - "Bloki What leaves an entry / What leaves no entry w docs/ARCHITECTURE.md i sekcja Writes in the audit log w docs/MODBUS.md"
  - "Komplet kontroli fazy na jednym commicie (282 testy Rust, 466 Vitest)"
  - "Skrypt próby w oknie z wynikami dziesięciu kroków"
affects: [verify-work fazy 04, UAT fazy 04]

actuals:
  tokens: 13892
  tasks: 3
  commits: 3
plan_head_before: bc887a49cd946c27b8d2e6889f906fb797be385e
plan_head_after: 22066b51b9972ac16d3e349d70e6077816d8579e

tech-stack:
  added: []
  patterns:
    - "Próba w oknie: skrypt steruje kopią przez dev MCP, pisze surowym Modbus TCP i sam liczy werdykty"

key-files:
  created:
    - .planning/phases/04-audyt-i-testy-zmian-stanu/04-04-window-trial.mjs
    - .planning/phases/04-audyt-i-testy-zmian-stanu/04-04-window-trial.jsonl
  modified:
    - docs/ARCHITECTURE.md
    - docs/MODBUS.md
    - .planning/phases/04-audyt-i-testy-zmian-stanu/04-VALIDATION.md

key-decisions:
  - "Dokumentacja mówi wprost, czego w dzienniku nie ma, w tym o żądaniach, których biblioteka Modbus nie potrafi odczytać, i o zabitym procesie"

patterns-established:
  - "Rachunek dziennika: liczba wpisów MODBUS_WRITE plus suma z MODBUS_WRITE_COUNT równa się liczbie potwierdzonych zapisów; tak samo dla każdego powodu odmowy"

requirements-completed: [AUDIT-04, AUDIT-05, TEST-01, TEST-02, TEST-03]

coverage:
  - id: D1
    description: "Dokumentacja opisuje, co zostawia wpis w dzienniku, a co nie"
    requirement: "AUDIT-05"
    verification:
      - kind: other
        ref: "04-04-PLAN.md zadanie 1: DOCS-OK i KOMENDY-OK (komend: 41)"
        status: pass
    human_judgment: false
  - id: D2
    description: "Definicja ukończenia z AGENTS.md spełniona na jednym commicie (33af76d)"
    requirement: "TEST-01"
    verification:
      - kind: other
        ref: "FRONTEND-OK; cargo fmt, clippy -D warnings, cargo test --all-features; KOMENDY-TESTY-OK; GRANICE-OK; CECHA-OK"
        status: pass
    human_judgment: false
  - id: D3
    description: "W działającej aplikacji każda zmiana z okna i z sieci ma w tabeli autora i treść, a rachunek zapisów i odmów się zgadza"
    requirement: "AUDIT-04"
    verification:
      - kind: e2e
        ref: ".planning/phases/04-audyt-i-testy-zmian-stanu/04-04-window-trial.mjs (kroki 1-10); SMOKE-LOG-OK; SMOKE-PASS"
        status: pass
    human_judgment: false
  - id: D4
    description: "Tabela Audit trail i teksty wpisów są zrozumiałe dla człowieka"
    requirement: "AUDIT-04"
    verification: []
    human_judgment: true
    rationale: "Skrypt porównuje teksty i mierzy szerokości, ale nie ocenia czytelności; to dwa punkty human-check z planu"

duration: 12min
completed: 2026-12-25
status: complete
---

# Phase 4 Plan 04: Dokumentacja dziennika, komplet kontroli i próba w oknie Summary

**Dziennik audytu ma opisany zakres (co zostawia wpis, a co nie), faza przechodzi komplet kontroli na jednym commicie, a próba na osobnej kopii aplikacji z prawdziwym klientem Modbus przeszła we wszystkich dziesięciu krokach.**

## Performance

- **Duration:** około 12 min
- **Started:** 2026-12-25T14:42:40Z
- **Completed:** 2026-12-25
- **Tasks:** 3
- **Files modified:** 5 (poza SUMMARY)

## Task Commits

1. **Task 1: dokumentacja dziennika** - `33af76d` (docs)
2. **Task 2: kontrole fazy w mapie walidacji** - `6db6ce4` (docs)
3. **Task 3: próba w oknie** - `22066b5` (test)

SUMMARY, STATE.md, ROADMAP.md i REQUIREMENTS.md idą w osobnym commicie metadanych.

## Kontrole fazy

Commit `33af76d13815a995cb6275247ae5aaf133aef24c`. Kod był już skompilowany, więc czasy nie obejmują pełnej kompilacji. Komputer był mocno obciążony (load averages około 28/40/52).

| Kontrola | Kod wyjścia | Wynik | Czas |
|----------|-------------|-------|------|
| `npm run build && npm run test && npm run check` | 0 | FRONTEND-OK; Vitest 466 testów w 31 plikach; svelte-check 0 błędów, 0 ostrzeżeń | 4 s |
| `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test --all-features` | 0 | 282 testy zaliczone, 0 nieudanych | 3 s |
| KOMENDY-TESTY-OK | 0 | zaliczone | poniżej 1 s |
| GRANICE-OK | 0 | zaliczone | poniżej 1 s |
| CECHA-OK | 0 | zaliczone | 1 s |
| DOCS-OK, KOMENDY-OK (zadanie 1) | 0 | zaliczone; komend: 41 | nie mierzono |

Liczba testów przed fazą i po niej: Rust 208 → 282, Vitest 465 → 466 (31 plików przed i po).

Komendy `verify` z planów 04-01, 04-02 i 04-03 powtórzone na tym samym commicie, wszystkie z kodem 0: TESTY-OK, PANEL-OK, CECHA-OK, ASERCJE-OK, WYJSCIE-OK, KOMENDY-TESTY-OK, POWTORZENIA-OK.

Nie uruchamiano: Windows, Linux i pomiaru pokrycia (`cargo llvm-cov`). Robi to tylko CI.

## Gdzie w kodzie stoją zdania z dokumentacji

| Zdanie dotyczy | Kod i testy |
|----------------|-------------|
| komendy zmieniające stan i wpisy `_FAILED` | `src-tauri/src/commands.rs`; `_FAILED` mają tylko UPDATE_PROGRAM, START_SIMULATION, MODBUS_START i MODBUS_SET_PORT; nieudany `import_program_bytecode` nie zostawia wpisu |
| eksporty | `commands.rs`: EXPORT_JSON, EXPORT_BYTECODE, EXPORT_AUDIT |
| start aplikacji i ostrzeżenie o łańcuchu | `lib.rs` (APPLICATION_START), `audit.rs` (AUDIT_CHAIN_WARNING) |
| teksty wpisów Modbus, serie co 60 s | `plc/write_log.rs` (`REPORT_PERIOD`; testy `written_values_are_listed_with_plc_addresses`, `refusals_name_the_reason_and_the_request`, `a_quiet_minute_ends_the_series`) |
| zrzut liczników przed zmianą ustawień i przy wyjściu | `plc/modbus.rs` (`CLOCK_PERIOD` 1 s; `set_write_enabled`, `stop`, `shut_down`) |
| co liczy serwer, a czego nie | `plc/modbus.rs` (testy `first_write_is_recorded_with_its_target`, `writes_over_new_connections_share_one_series`, `reads_leave_no_entry`, `empty_accepted_write_leaves_no_entry`, `all_write_functions_are_counted_as_refusals`, `silent_drop_counts_dropped_values`, `partly_dropped_*`, `diagnostics_leave_no_entry`) |
| żądania nieczytelne dla biblioteki | `tokio-modbus` dekoduje ramkę przed `Service::call`, więc serwer ich nie widzi |

README, SECURITY, SETUP, ROADMAP z `docs/` i kod aplikacji nie były zmieniane.

## Test w oknie

Kopia z identyfikatorem `com.plc-ladder-sim.verify`, porty Modbus 5031 i 5033, dev MCP 5032. Ścieżka dziennika odczytana z okna przed pierwszą zmianą:
`src-tauri/target/smoke-home-04/home/Library/Application Support/com.plc-ladder-sim.verify/audit_trail.jsonl`

| Krok | Oczekiwanie | Obserwacja | Wynik |
|------|-------------|------------|-------|
| 1 | Start i wymuszenia mają autora i treść | 24 wiersze na starcie, `count=41 added=41`, `removed=12`; `SET_COIL Q5=true`, `SET_MEMORY_BIT M5=true`, `SET_HOLDING R60=888`, `SET_MEMORY_WORD MR5=12`; `outputsOn` [5] | PASS |
| 2 | Cztery wpisy o tagach | `added=1 [Trial_Tag I0]`, `changed=1 [Trial_Tag I0 -> Trial_Tg2 I0]`, `removed=1 [Trial_Tg2 I0]`, `count=41 no changes` | PASS |
| 3 | `Clear` zostawia wpis jako najstarszą linię logów | `removed=38`, po czyszczeniu 1 linia: `action=CLEAR_LOGS` | PASS |
| 4 | Przy wyłączonym zapisie 5 odmów daje jeden wiersz | na 5031 słucha PID kopii; `hr102` 32 (M5); odpowiedzi 4, 4, 4, 4, 4; R100 bez zmian (500); wierszy `modbus`: 1 | PASS |
| 5 | 65 s zapisów daje dwa wiersze | 1300 zapisów, 1300 potwierdzonych w 64,955 s; liczba po 60,3 s: `requests=1197`; przyrosty `scan_count` co 5 s: 230, 192, 171, 223, 226, 78, 219, 216, 90, 96, 94, 145, 74 | PASS |
| 6 | Trzy kolejne powody odmowy | wyjątki 2, 2, 1 po trzy razy; wiersze `protected`, `unmapped`, `unsupported`; HR105 i HR107 bez zmian (150, 6) | PASS |
| 7 | Liczniki stoją przed zmianą portu | `requests=102` i trzy razy `requests=2` przed `MODBUS_SET_PORT 5033`; rachunek: 1301 potwierdzonych, 5/3/3/3 odmów; `FC16 addr=104 qty=3 R100=1 R101=2 R102=3` | PASS |
| 8 | Liczba przed `MODBUS_STOP` | `MODBUS_WRITE_COUNT requests=4`, potem `MODBUS_STOP port=5033`; połączenie: `ECONNREFUSED` | PASS |
| 9 | Zamknięcie z działającym serwerem nie gubi zapisu | zamknięcie w 70 ms, kod 0; ostatnia linia `MODBUS_WRITE_COUNT requests=2`; 56 wpisów, rachunek 1308 i 5/3/3/3; po restarcie `CHECK PASSED` | PASS |
| 10 | Widok mieści się przy 1024x700 | okno 1024x700; tabela 996,5 px w obszarze 524 px; kolumny `#` 28,5, `Time` 85,9, `Actor` 61,4, `Action` 229, `Detail` 499,5, `Hash` 91,3; 80 wierszy, autorzy `modbus`, `operator`, `system` | PASS |

Windows i Linux nie były sprawdzone w oknie. Próba nie obejmuje zamknięcia przez Dock, wylogowania ani zabicia procesu.

Po próbie nie działał żaden jej proces (`pgrep` i `lsof` na 5031-5033 puste), a plik z tokenem został usunięty. Tokenu nie ma w skrypcie, wynikach ani logach kopii. Katalog `src-tauri/target/smoke-home-04` można usunąć po weryfikacji fazy.

`SMOKE-LOG-OK` i `SMOKE-PASS` są wypisane przez komendy `verify` zadania 3.

**Powtórka po przeglądzie kodu.** Poprawka WR-01 (`7f938b2`) zmieniła uruchamianie serwera, więc orkiestrator zbudował kopię od nowa i powtórzył całą próbę: 10/10 `PASS` (drugie dziesięć wierszy w `04-04-window-trial.jsonl`). 1300 zapisów potwierdzonych, liczba po 60,0 s (`requests=1199`), zamknięcie w 90 ms.

**Wolniejsze skany w pierwszej próbie** wynikały z obciążenia komputera, a nie z zapisów Modbus. W powtórce przy load 4 na początku kroku 5 `scan_count` rósł o 205-230 na 5 s przy tych samych zapisach. Osobny pomiar w kopii dał około 46 skanów na sekundę bez ruchu, przy 20 zapisach i przy 20 odczytach na sekundę. Podczas tych pomiarów kopia dwa razy zastygła (raz ponad 20 s, raz prawie 8 s) przy load 88-179. Zrzut wątków z drugiego zastoju pokazał same wątki czekające na zdarzenia i żadnego na blokadzie aplikacji, a aplikacja sama ruszyła dalej.

## Do oceny przez użytkownika (UAT na końcu fazy)

Te dwa punkty `<human-check>` nie są oznaczone jako zaliczone.

1. Przy oknie 1024x700 otwórz Audit trail z wpisami autorów `operator`, `system` i `modbus`. Czy od razu widać, kto zrobił każdą zmianę, i czy nowa kolumna nie utrudnia czytania akcji i szczegółów? Z pomiaru: widać 524 px z około 1005 px szerokości, więc część tabeli wymaga przewijania w poziomie w obszarze widoku.
2. Przeczytaj w tabeli wiersze `MODBUS_WRITE`, `MODBUS_WRITE_COUNT`, `MODBUS_WRITE_REFUSED` i `SET_SYMBOLS` bez zaglądania do dokumentacji. Czy wiadomo, co klient zapisał, ile razy, dlaczego dostał odmowę i które tagi się zmieniły?

## Decisions Made

- Dokumentacja wymienia także to, czego dziennik nie widzi: odczyty, żądania nieczytelne dla biblioteki i utratę niezapisanych liczników po zabiciu procesu.

## Deviations from Plan

1. **Pliki zadania 3 są w dwóch commitach.** Skrypt, wyniki i `04-VALIDATION.md` są w `22066b5`, a SUMMARY w commicie metadanych. Dzięki temu `commits:` jest zmierzone, a nie zgadnięte.
2. **Prawdziwy dziennik użytkownika został raz odczytany.** Plan mówi, żeby go nie otwierać. Przed próbą policzyłem jego SHA-256 (tylko odczyt), żeby mieć punkt porównania. Po próbie sprawdziłem już tylko metadane: rozmiar 769413 B i czas modyfikacji 2026-12-25 05:03:04, takie same jak przed próbą. Niczego w nim nie zmieniono.

Kodu aplikacji plan nie zmieniał, więc poprawek według reguł 1-3 nie było.

## Issues Encountered

Próba przeszła za pierwszym razem: w pliku wyników jest dziesięć linii i wszystkie mają `PASS`.

Zauważone, nie poprawiane i nie badane:

- W kroku 5 `scan_count` rósł w każdej próbce, ale od 74 do 230 na 5 s przy cyklu 20 ms (nominalnie około 250). Komputer był obciążony (load averages 46/31/41). Przyczyny nie ustaliłem i nie mierzyłem tego bez obciążenia.
- W kroku 10 tabela (996,5 px) jest prawie dwa razy szersza niż obszar widoku (524 px). Kryteria planu są spełnione; ocena czytelności należy do punktu 1 powyżej. Układu sprzed fazy nie mierzyłem.
- Zdanie pod nagłówkiem widoku Audit trail ("Operator and system actions in a SHA-256 hash chain.") nie wspomina o Modbus. D-08 nie dopuszcza tu innych zmian.

Założenia z planu, które zostają otwarte:

- Sonda brzegowa nie rozpoznała kształtu danych dla AUDIT-04, AUDIT-05, TEST-01, TEST-02 i TEST-03.
- Zepsuta ramka Modbus może zamknąć aplikację. Błąd istniał przed fazą, jest poza jej zakresem i ta próba takich ramek nie wysyłała.

## Next Phase Readiness

Faza 04 ma wszystkie cztery plany wykonane. Zostaje weryfikacja fazy i dwa punkty do oceny przez użytkownika.

## Self-Check: PASSED

Pliki z tego planu istnieją, a commity `33af76d`, `6db6ce4` i `22066b5` są w historii `HEAD`.
