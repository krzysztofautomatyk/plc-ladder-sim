---
phase: 02-zerowanie-q-przy-fault-i-stop
plan: 04
subsystem: docs
tags: [docs, modbus, smoke-test, tauri, fault, stop, validation]

requires:
  - phase: 02-zerowanie-q-przy-fault-i-stop
    provides: zerowanie Q i końcowe zdarzenia (02-01), stan okna i komunikaty (02-02), reguły kompilatora (02-03)
provides:
  - opis wyjść Q przy STOP i FAULT i warunków ich wymuszenia (ARCHITECTURE, MODBUS, mapa Water Tank)
  - komplet kontroli fazy zielony na 766ac99 i dowód, że pliki spoza zakresu są nietknięte
  - siedem kroków testu dymnego w prawdziwym oknie z wynikiem PASS
affects: [verify-work fazy 2, code review fazy 2]

actuals:
  tokens: 3700
  tasks: 3
  commits: 3
commits: 3
plan_head_before: 799ae1c021745526cdd840bb180cc8a2dbf7fce7
plan_head_after: df1feb4a2f8caa827843c195510bdb5ca04c93b1

tech-stack:
  added: []
  patterns:
    - "Test dymny przez ui_eval z rejestrem zdarzeń isTrusted, który wykrywa ręczną ingerencję w okno testowe"

key-files:
  created: []
  modified:
    - docs/ARCHITECTURE.md
    - docs/MODBUS.md
    - docs/WATER_TANK_MODBUS_MAP.md
    - vitest.config.ts
    - .github/instructions/frontend.instructions.md
    - .planning/phases/02-zerowanie-q-przy-fault-i-stop/02-VALIDATION.md

key-decisions:
  - "Dokumentacja mówi wprost, że STOP nie chroni przed klientem Modbus z prawem zapisu i że timery i liczniki (także RTO) po RUN liczą od zera"
  - "SAFE-06 i SAFE-08 uznane za potwierdzone w oknie: kroki 2-4, 6 i 7 testu dymnego mają PASS"

patterns-established:
  - "Czekanie na przycisk w ukrytym oknie przez MutationObserver; setTimeout jest w nim spowalniany do ok. 1 s"

requirements-completed: [SAFE-03, SAFE-04, SAFE-06, SAFE-08]

coverage:
  - id: D1
    description: "Dokumentacja opisuje zerowanie Q przy STOP i FAULT, to, co zachowuje wartość, i warunki wymuszenia z okna i przez Modbus"
    requirement: SAFE-04
    verification:
      - kind: other
        ref: "plan 02-04 Task 1 verify: DOCS-OK, TEST-DOCS-OK"
        status: pass
    human_judgment: true
    rationale: "Grep sprawdza obecność haseł, nie prawdziwość zdań; treść ocenia przegląd (sonda brzegowa SAFE-04 pozostała nierozstrzygnięta)"
  - id: D2
    description: "Definicja ukończenia z AGENTS.md jest spełniona na jednym commicie, a pliki spoza zakresu są jak w f010e1b"
    verification:
      - kind: other
        ref: "plan 02-04 Task 2 verify: FRONTEND-OK, cargo fmt/clippy/test, FILTRY-OK, GRANICE-OK"
        status: pass
    human_judgment: false
  - id: D3
    description: "W oknie Tauri STOP i FAULT dają zgodny z silnikiem stan i zerowe Q; RUN zaraz po STOP działa"
    requirement: SAFE-06
    verification:
      - kind: automated_ui
        ref: "02-04-SUMMARY.md#test-dymny, kroki 2-4 (ui_eval)"
        status: pass
    human_judgment: true
    rationale: "ui_eval klika przez DOM; wygląd i klikanie myszą czekają na human-check"
  - id: D4
    description: "Wymuszenie Q z okna i przez Modbus działa tylko tam, gdzie pozwalają na to D-01..D-04, a wpis w polu R przetrwa odświeżanie"
    requirement: SAFE-08
    verification:
      - kind: automated_ui
        ref: "02-04-SUMMARY.md#test-dymny, kroki 2, 4, 6, 7 (ui_eval i klient TCP)"
        status: pass
    human_judgment: true
    rationale: "Pisanie z prawdziwej klawiatury podczas odświeżania to pozycja backstop z UI-SPEC"

duration: 10min
completed: 2026-12-24
status: complete
---

# Phase 2 Plan 04: Dokumentacja wyjść Q i test w prawdziwym oknie Summary

**Trzy dokumenty opisują, co dzieje się z Q przy STOP i FAULT i kiedy można je wymusić, komplet kontroli jest zielony, a siedem kroków testu dymnego w oknie Tauri ma wynik PASS**

## Performance

- **Duration:** ok. 10 min
- **Started:** 2026-12-24T17:41:18Z
- **Completed:** 2026-12-24T17:51Z
- **Tasks:** 3
- **Files modified:** 6 (kod aplikacji bez zmian)

## Accomplishments

- `docs/ARCHITECTURE.md` ma sekcję "Outputs on STOP and FAULT", `docs/MODBUS.md` podsekcję "Forcing Q after STOP or FAULT", a mapa Water Tank akapit "Wymuszenie Q" (SAFE-04).
- Dwa zdania o testach komponentów mówią teraz prawdę: render do HTML przez `svelte/server`, bez sprawdzania kliknięć i wyglądu.
- Kolejność zdarzeń i odpowiedzi w prawdziwym WebView potwierdzona: STOP, FAULT w pierwszym skanie, RUN zaraz po STOP, zapis klienta Modbus przy STOP (SAFE-03, SAFE-06, SAFE-08).

## Task Commits

1. **Task 1: dokumentacja** - `766ac99` (docs)
2. **Task 2: kontrole i mapa walidacji** - `307b737` (docs)
3. **Task 3: statusy SAFE-06 i SAFE-08 po teście dymnym** - `df1feb4` (docs); wyniki testu są w tym pliku

## Kontrole fazy

Kod i dokumenty na `766ac99b92f948017cd7356350e8beff67b503a7`. Czasy przy rozgrzanym cache; budowania od zera nie mierzono.

| Komenda | Kod wyjścia | Wynik | Czas |
|---------|-------------|-------|------|
| `npm run build` | 0 | zbudowane | 1 s |
| `npm run test` | 0 | 235 passed, 20 plików | 1 s |
| `npm run check -- --output machine --fail-on-warnings` | 0 | 417 plików, 0 errors / 0 warnings | 2 s |
| `cargo fmt --all -- --check` | 0 | czyste | 1 s |
| `cargo clippy --all-targets --all-features -- -D warnings` | 0 | bez ostrzeżeń | poniżej 1 s |
| `cargo test --all-features` | 0 | 159 passed | 1 s |
| pętla filtrów z 02-VALIDATION.md | 0 | `FILTRY-OK`: fault 20, stop 20, forced 5, modbus 47, after_stop 9, runtime 2, word_operand 4, instance 5 | 4 s |
| strażnik granic względem `f010e1b` | 0 | `GRANICE-OK` | nie mierzono |
| pełny zestaw jednym poleceniem | 0 | zielony | 6 s |

Liczby testów: Rust 131 przed fazą, 159 po niej; Vitest 179 (po `ba9814e`), 235 po fazie. `cargo audit` i `cargo llvm-cov` nie były uruchamiane; faza nie zmienia zależności ani plików lock.

## Test dymny

Wersja debug z `--features dev-mcp` (commit `307b737`, kod jak w `766ac99`), frontend z `npm run dev`, `HOME=src-tauri/target/smoke-home-02`. Sterowanie przez `ui_eval`: kliknięcia DOM (`.click()`), nie mysz. Programy do kroków 4 i 5 przeszły przez pole pliku w pasku (`DataTransfer` i zdarzenie `change`).

| Krok | Oczekiwanie | Obserwacja | Wynik |
|------|-------------|------------|-------|
| 1. Start | STOP, RUN aktywny, hash `5638be212b4f` | badge `STOP`, RUN aktywny, STOP nieaktywny, Scan 0, stopka `Hash 5638be212b4f`, edytor `Water_Tank_Dual_Pump`, 50 sieci | PASS |
| 2. Klik Q5, RUN, jeden STOP | Q5 = 1, w RUN brak przycisków Q, po STOP wszystkie Q 0 | przy STOP 64 przyciski Q, klik Q5 daje 1 (po 1,2 s nadal 1); w RUN Q5 = 1, przycisków 0, Scan 93; po jednym STOP badge `STOP`, RUN aktywny, 64 wyświetlane Q = 0, także po 2 s | PASS |
| 3. STOP i RUN pięć razy, start z pominięciem przycisku | za każdym razem `Simulation RUN` i rosnący Scan; po `invoke` badge RUN; po STOP zostaje STOP | RUN klikany z obserwatora DOM w chwili odblokowania (35-107 ms po STOP): 5/5 razy `Simulation RUN`, badge `RUN`, Scan 833→853, 853→873, 873→893, 894→914, 915→935; `start_simulation` przez `__TAURI_INTERNALS__`: `run_state: run`, badge `RUN`, Scan 804→832; po STOP i 2 s później badge `STOP`, Scan 832 | PASS |
| 4. Dzielenie przez zero, RUN dziesięć razy | po każdym FAULT, RUN aktywny, STOP nieaktywny, komunikat, wpis w stopce | 10/10: badge `FAULT`, RUN aktywny, STOP nieaktywny, pasek `FAULT 3: divide by zero. Outputs Q cleared: fix the cause and press RUN.`, stopka `Fault 3: divide by zero`; w każdej próbie widać przejście przez `Program loaded` | PASS |
| 5. Powtórzony numer timera, potem Demo | błąd importu bez zmiany programu; błąd po edycji i RUN zostaje; Demo ładuje program | pasek `Import failed: timer T0 used twice: network 1, element ton_b (first: network 0, element ton_a)`, nagłówek, schemat i hash `2fcae426827f` bez zmian; po imporcie T0 i T1 (`767a990b9f66`) i ustawieniu `Timer index` 0: po `Zastosuj` i po RUN `timer T0 used twice: network 1, … Not loaded: fix the program and press RUN.`, badge `STOP`, Scan 0 także po 2 s, tekst zostaje; `Demo`: `Demo program loaded`, `Demo_Start_Stop`, hash `bfba235db3ff` | PASS |
| 6. Modbus przy STOP | FC05 ustawia Q5 w ciągu 1 s; potem 0x04 i 0x02 | po odznaczeniu WProt na `DO_BITS`, zapisaniu mapy, włączeniu zapisu i serwera (nasłuch tylko `127.0.0.1:5020`): FC05 `ff00` potwierdzone, Q5 = 1 po 0,771 s (okno ukryte), komunikat `Modbus ON · port 5020` bez zmian; zapis wyłączony: `85 04`, Q5 = 1; po wczytaniu Water Tank WProt wróciło, przy włączonym zapisie FC05 `0000` i `ff00`: `85 02`, Q5 = 1; na końcu zapis i serwer wyłączone | PASS |
| 7. Wpis w R10 bez `change` | po 2 s wpis i fokus zostają | `4321` w polu R10, po 2,5 s wartość i fokus te same, ten sam element DOM, 0 zdarzeń `change`; w tym czasie Q7 zmienione w backendzie pojawiło się w widoku (0→1); próba bez fizycznego wejścia | PASS |

Komenda z `verify` zadania 3 na dzienniku testowym wypisała `SMOKE-LOG-OK`. Dziennik ma 24 wpisy `START_SIMULATION`: 1 (krok 2), 7 (krok 3), 6 (powtórka kroku 3), 10 (krok 4).

**Dodatkowy pomiar (poza krokami).** Czas od zapisu cewki z pominięciem store do pokazania jej w widoku, 10 próbek przy widocznym oknie: od 0,04 do 0,50 s. Jedyny pomiar przy ukrytym oknie to 0,771 s z kroku 6.

**Ingerencja w okno testowe.**

1. Pierwsza instancja: dziennik ma `START_SIMULATION` o 17:44:45 UTC i wczytanie Demo o 17:44:48, choć moje skrypty do tej chwili tylko czytały DOM. Wniosek: ktoś kliknął w oknie (rejestru zdarzeń fizycznych jeszcze wtedy nie było). Instancję zatrzymałem i zacząłem wszystkie kroki od nowa z nowym, pustym `HOME`. Dziennik przerwanej próby jest w `src-tauri/target/smoke-home-02-przerwany`.
2. Po kroku 6 (od 17:48:50): zarejestrowane zdarzenia z `isTrusted` (przewijanie, klik `Enable Modbus` o 17:48:54, przełączanie widoków). Krok 7 powtarzałem, aż próba przeszła bez fizycznego wejścia. Wpis `MODBUS_START` o 17:48:55 pochodzi z tego kliknięcia; zapis był wyłączony, serwer wyłączyłem przed zamknięciem.

Kroki 1-6 drugiej instancji nie miały żadnych zdarzeń fizycznych.

**Po teście.** Zatrzymane po PID tylko własne procesy (aplikacja, `npm run dev` i jego `vite`), porty 1500, 5020 i 5030 wolne, plik z tokenem usunięty. Dziennik użytkownika w `~/Library/Application Support/com.plc-ladder-sim.pro/` bez zmian (rozmiar 728796, ten sam czas modyfikacji i SHA-256 przed i po). Katalogi `src-tauri/target/smoke-home-02` i `smoke-home-02-przerwany` zostały dla weryfikacji fazy; potem można je usunąć.

## Human-check: do wykonania przez człowieka

Żaden z trzech nie został wykonany.

1. `npm run tauri:dev`, widok Memory przy STOP: klik Q5, RUN, STOP. Oczekiwane: Q5 zielone 1 i zostaje w RUN, po STOP wszystkie Q = 0, wiersze nie skaczą, RUN aktywny po jednym STOP.
2. Okno 1024x700: drugi TON z numerem pierwszego, zatwierdzić, najechać na komunikat. Oczekiwane: w pasku rodzaj błędu i numer timera, w tooltipie cały tekst.
3. Przy STOP wpisać z klawiatury wartość w pole R, odczekać kilka sekund, zatwierdzić; powtórzyć dla MR. Oczekiwane: wpis i kursor zostają, po Enter wartość się zapisuje.

## Decisions Made

- Dokumentacja nazywa oba ograniczenia wprost: STOP nie chroni przed klientem z prawem zapisu, a timery i liczniki po RUN zaczynają od zera.
- Akapit o mapie Water Tank rozróżnia 0x02 (zapis włączony) i 0x04 (zapis wyłączony); plan mówił o 0x02 "także przy włączonym zapisie", a przy wyłączonym bramka globalna odpowiada wcześniej.

## Deviations from Plan

Bez poprawek z reguł 1-3 i bez zmian w kodzie aplikacji. Różnice w sposobie wykonania testu dymnego:

- Restart aplikacji z nowym `HOME` po ingerencji (opis wyżej).
- Krok 3 wykonany dwa razy: w pierwszym przebiegu RUN był klikany 0,35-1 s po odblokowaniu, bo WebView spowalnia `setTimeout` w ukrytym oknie. Wynik liczony z powtórki; start przez `invoke` pochodzi z pierwszego przebiegu.
- Przed krokiem 5 kliknięte `Reset I/O`, bo po kroku 4 silnik stał w FAULT, a krok oczekuje badge `STOP`.
- W `docs/ARCHITECTURE.md` dopisek o widoku Memory podaje też, że pokazuje najwyżej 64 wyjścia i że komenda `set_coil` sama nie sprawdza stanu silnika.

## Issues Encountered

Kroki testu przeszły. Obserwacje do wiadomości, bez zmian w kodzie:

- Zaraz po RUN licznik Scan w stopce potrafi na chwilę cofnąć się o 1 (np. 95→94), bo odpowiedź komendy start jest starsza niż pierwszy tick (`this.status = res.data` w `start()`).
- Po kliknięciu STOP końcowy tick dociera przed odpowiedzią komendy, więc przez kilka ms badge `STOP` i aktywny RUN stoją obok tekstu `Simulation RUN`. RUN kliknięty w tym oknie kończy się poprawnie (5 prób).
- Przy ukrytym oknie zegary WebView są spowalniane, więc odświeżanie co 500 ms bywa wtedy rzadsze. Granicy 1 s przy ukrytym oknie nie potwierdza więcej niż jeden pomiar.
- Założenie z 02-02 (badge `STOP` po nowym starcie do pierwszego ticku) nie wystąpiło.
- Znalezisko z 01.1-03 (hash programu demo w stopce przed pierwszym RUN) już nie występuje: po starcie stopka pokazuje `5638be212b4f`.

## Known Stubs

Brak.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- Wszystkie wymagania fazy 2 mają w `02-VALIDATION.md` status `✅ green`.
- Zostały trzy human-checki i przegląd treści dokumentacji (SAFE-04) na końcu fazy.

---
*Phase: 02-zerowanie-q-przy-fault-i-stop*
*Completed: 2026-12-24*

## Self-Check: PASSED

Pliki, katalogi testowe i 3 commity zadań sprawdzone na gałęzi `gsd/phase-02-zerowanie-q-przy-fault-i-stop`; `SMOKE-PASS`.
