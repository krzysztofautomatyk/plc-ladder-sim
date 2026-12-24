---
phase: 01-punkt-odniesienia-i-awarie-silnika
verified: 2026-12-24T13:38:09Z
status: passed
score: 15/15 must-haves verified
covered_files:
  - ".planning/phases/01-punkt-odniesienia-i-awarie-silnika/01-01-PLAN.md"
  - ".planning/phases/01-punkt-odniesienia-i-awarie-silnika/01-01-SUMMARY.md"
  - ".planning/phases/01-punkt-odniesienia-i-awarie-silnika/01-02-PLAN.md"
  - ".planning/phases/01-punkt-odniesienia-i-awarie-silnika/01-02-SUMMARY.md"
  - ".planning/phases/01-punkt-odniesienia-i-awarie-silnika/01-03-PLAN.md"
  - ".planning/phases/01-punkt-odniesienia-i-awarie-silnika/01-03-SUMMARY.md"
  - ".planning/phases/01-punkt-odniesienia-i-awarie-silnika/01-BASELINE.md"
  - "src-tauri/src/commands.rs"
  - "src-tauri/src/plc/compiler.rs"
  - "src-tauri/src/plc/engine.rs"
  - "src-tauri/src/plc/memory.rs"
  - "src/features/ladder/components/LadderElementHost.svelte"
  - "src/features/ladder/components/LadderNetwork.svelte"
  - "src/shared/lib/api.ts"
  - "src/shared/stores/plc.svelte.ts"
covered_digest: "v4:sha256:1955ce885acdbf148fd39cca10ba670b48ceaad16569290731dfbcb688cc4f80"
behavior_unverified: 0
overrides_applied: 0
re_verification:
  previous_status: passed
  previous_score: 15/15
  gaps_closed: []
  gaps_remaining: []
  regressions: []
deferred:
  - truth: "Po STOP status nie zgłasza running i RUN jest dostępny (CR-01)"
    addressed_in: "Phase 2"
    evidence: "Phase 2 SC6: 'Po STOP status nie zgłasza `running`, przycisk RUN jest aktywny' (SAFE-06)"
  - truth: "Nieudana budowa runtime w wątku skanu nie pokazuje symulacji jako działającej (WR-02)"
    addressed_in: "Phase 2"
    evidence: "Phase 2 SC7: 'aplikacja dostaje informację o FAULT i nie pokazuje symulacji jako działającej' (SAFE-07)"
human_verification:
  - test: "UAT 1, powtórzyć w aplikacji (`npm run tauri:dev`). Dodać nowy network, wstawić do niego Math DIV (a = R200, b = R201, dest = R202), ustawić I0 = 1, kliknąć RUN. Potem zmienić operację na ADD, kliknąć RUN, obserwować panel pamięci i podświetlenie, na końcu STOP."
    expected: "Po RUN z DIV: plakietka FAULT i `Fault 3: divide by zero`. Po ADD i RUN: RUN, błąd znika, licznik skanów rośnie, podświetlenie i wartości w panelu pamięci się odświeżają. STOP daje STOP. Znane wady: RUN nieaktywny do drugiego STOP (CR-01), po FAULT wartości wyjść mogą być nieaktualne (CR-05)."
    why_human: "Przebieg z 01-UAT.md wykonał agent, przed zmianami w komponentach drabinki i w store. Testy w repozytorium nie obejmują okna aplikacji (D-04)."
  - test: "UAT 2: potwierdzić, że kolejność zwalniania `running` pokrywa test `exiting_thread_does_not_overwrite_run_of_the_next_start` (commit 267bcb4) zamiast override."
    expected: "Zgoda albo inna decyzja."
    why_human: "Punkt wymagał zapisanej decyzji, a zapis w 01-UAT.md pochodzi od agenta."
  - test: "Zakaz 01-01 (a): w `01-BASELINE.md`, tabela 'Stan przed zmianami', sprawdzić wiersze `cargo audit` i `npm run check` i ocenić, czy liczby pochodzą z pomiaru, a nie z 01-RESEARCH.md."
    expected: "Żadna kontrola nieprzechodząca lub nieuruchomiona nie jest opisana jako zielona (cargo audit: kod 1; svelte-check: 7 ostrzeżeń, wymóg 0/0 niespełniony)."
    why_human: "unverified-prohibition (judgment); potwierdzały to tylko modele."
  - test: "Zakaz 01-01 (b): przeczytać sekcję 'Po poprawkach drobnych' w `01-BASELINE.md` i 'Accomplishments' w `01-01-SUMMARY.md`."
    expected: "Zmiana svelte-ignore opisana tylko jako wyciszenie, nie jako poprawa dostępności."
    why_human: "unverified-prohibition (judgment); potwierdzały to tylko modele."
  - test: "Zakaz 01-02 (a): w przebiegu UAT 1 po wejściu w FAULT odczekać około 10 s bez klikania."
    expected: "Stan zostaje FAULT, licznik skanów nie rośnie; skan rusza dopiero po RUN lub Online."
    why_human: "unverified-prohibition (judgment); potwierdzały to tylko modele."
  - test: "Zakaz 01-02 (b): przejrzeć testy `spawn_failure_*` (engine.rs:1107-1146) i `start()` w plc.svelte.ts:220-229; rozstrzygnąć, czy wyjątek WR-02 (odłożony do fazy 2) jest do przyjęcia."
    expected: "Nieudane utworzenie wątku zostawia STOP, UI pokazuje tylko komunikat błędu; WR-02 świadomie przyjęty do fazy 2."
    why_human: "unverified-prohibition (judgment); błędu spawn nie da się wywołać ręcznie w aplikacji."
  - test: "Zakaz 01-03: uruchomić `git diff 64820c2 HEAD -- src-tauri/src/plc | grep allow` i przejrzeć sekcję 'Commits' w `01-03-SUMMARY.md`."
    expected: "Wyjątki od lintów tylko na `mod tests`, brak pomijanych testów i ukrytych panik."
    why_human: "unverified-prohibition (judgment); potwierdzały to tylko modele."
  - test: "Decyzja (nie jest must-have fazy): co zrobić z CR-02, CR-03, CR-04, CR-05 i z ignorowaniem błędu kompilacji w `plc.start()` (plc.svelte.ts:220-229)."
    expected: "Każda pozycja przypisana do fazy (rozszerzona faza 2, nowa faza) albo świadomie przyjęta i zapisana w 01-REVIEW-DISPOSITION.md; uwaga o `start()` zapisana poza prozą przeglądu."
    why_human: "To decyzja o zakresie. CR-02..CR-04 i błąd w `start()` nie są objęte żadną fazą roadmapy."
---

# Faza 1: Punkt odniesienia i awarie silnika, raport weryfikacji

**Cel fazy:** Wiadomo, że obecny kod jest sprawny, a zachowanie silnika przy każdym błędzie jest potwierdzone testami. Pierwszy plan obejmuje wyłącznie BASE-01.
**Zweryfikowano:** 2026-12-24T13:38:09Z, HEAD `dd18463`
**Status:** human_needed
**Ponowna weryfikacja:** tak (poprzedni raport: `stale`, bez luk)

## Wniosek

Nie znalazłem luk blokujących ani regresji. Wszystkie 15 prawd ma dowód w kodzie i testach. Status to `human_needed`, a nie `passed`, bo pięciu zakazów o poziomie judgment i punktów UAT nie potwierdził człowiek. Wpisy "pass" w `01-UAT.md` pochodzą od agenta i nie liczę ich jako potwierdzenia ludzkiego.

"Sprawny" w tym celu oznacza to, co mierzą BASE-01 i kryterium 1: sześć kontroli przechodzi, a zastane błędy z tych kontroli są spisane. **Nie oznacza, że symulator jest wolny od błędów.** Nowy przegląd pokazał poważne, zastane wady wykonania (CR-02..CR-05), które odtworzyłem. Nie podważają kryteriów fazy 1, ale wymagają Twojej decyzji (niżej).

## Obserwowalne prawdy

| # | Prawda | Status | Dowód |
|---|--------|--------|-------|
| 1 | SC1: zapis kontroli i zastanych błędów przed pierwszą zmianą kodu; drobne naprawione, większe rozstrzygnięte | VERIFIED | `git diff 64820c2 9f4fb14` na kodzie pusty; `9f4fb14` poprzedza `698917a`; `01-BASELINE.md` ma "Wybór: insert-phase", faza 01.1 wykonana |
| 2 | D-03: komenda, kod wyjścia, wynik i czas dla każdej kontroli i `cargo audit` | VERIFIED | Tabela "Stan przed zmianami" w `01-BASELINE.md` |
| 3 | SC2: trzy warianty `ScanError` dają FAULT z kodem 1, 2, 3 i osobny test | VERIFIED | Trzy testy `*_faults_engine` przechodzą; mutacja kodu overflow i usunięcie `raise_fault` je przerywają |
| 4 | SC3: błędny program lub adres nie zamyka aplikacji; testy obejmują wszystkie elementy LAD | VERIFIED | `fuzz_scan_never_panics`, `out_of_range_address_is_memory_error`, `malformed_bytecode_scan_never_panics` przechodzą |
| 5 | SC4: po FAULT i usunięciu przyczyny RUN przywraca RUN | VERIFIED | `restart_after_*`; bez `clear_fault` nie przechodzą 4 testy. Sonda: FAULT, STOP, RUN też skanuje |
| 6 | SC5: nieudane utworzenie wątku daje błąd, STOP i możliwość ponowienia | VERIFIED | `spawn_failure_*`; bez ustawienia STOP nie przechodzą oba |
| 7 | D-04: aplikacja dostaje `plc://scan-tick`, `plc://memory`, `plc://fault`, z tą samą kolejnością | VERIFIED | Sonda na kopii (testowy runtime Tauri): tick, memory po udanym skanie; tick, fault przy błędzie, właściwy ładunek. Nasłuch w `api.ts:176-206` i store bez zmian. Okno aplikacji: pozycja dla człowieka |
| 8 | D-05: RUN przy pozostawionej przyczynie kończy się ponownym FAULT | VERIFIED | `restart_with_cause_present_faults_again` |
| 9 | ERR-03: RUN przed końcem wątku po FAULT czeka najwyżej 500 ms | VERIFIED | `start_right_after_fault_event_returns_to_run` (bez czekania nie przechodzi), `start_after_fault_is_rejected_when_thread_hangs` |
| 10 | Kończący się wątek nie nadpisuje RUN następnego startu | VERIFIED | `exiting_thread_does_not_overwrite_run_of_the_next_start` |
| 11 | D-06: fuzz sprawdza, że każdy rodzaj elementu się wykonał | VERIFIED | Test przechodzi |
| 12 | Nowy wariant `LadderElement` bez uzupełnienia fuzza się nie skompiluje | VERIFIED | `kind_index` bez ramienia domyślnego (key-link potwierdzony) |
| 13 | Adres spoza zakresu daje `ScanError::Memory` | VERIFIED | Test tabelaryczny przechodzi |
| 14 | Zepsuty bytecode nie powoduje paniki | VERIFIED | Test przechodzi |
| 15 | D-07: clippy odrzuca `unwrap`, `expect`, indeksowanie w trzech modułach | VERIFIED | Atrybuty obecne; `unwrap` wstawiony na kopii do `engine.rs` przerywa clippy |

**Wynik:** 15/15 (0 prawd z niesprawdzonym zachowaniem).

## Odroczone (objęte późniejszą fazą)

| # | Pozycja | Faza | Dowód |
|---|---------|------|-------|
| 1 | CR-01: po STOP status `running: true` | 2 | SC6, SAFE-06 |
| 2 | WR-02: FAULT bez zdarzenia przy błędzie budowy runtime | 2 | SC7, SAFE-07 |

## Ocena nowych znalezisk z przeglądu

Sondy uruchomiłem na kopii w katalogu tymczasowym.

| Znalezisko | Wynik sondy | Zastane w `64820c2` | Podważa fazę 1? | Objęte roadmapą |
|------------|-------------|---------------------|-----------------|-----------------|
| CR-02: bloki w gałęzi równoległej działają bez zasilania | `I0=0`: `R1=77`, `Q5=true` | tak (`OrBegin` ustawia `power = true`) | nie | nie |
| CR-03: MOVE/MATH/CMP gubią bit | `MOVE 0 -> R1.3`: `R1=0x0000` z `0xFFFF` | tak (kod kompilatora zmieniony tylko o lint) | nie | nie |
| CR-04: wspólny numer timera | dwa TON na T0 po 1000 ms: `Q5=false` | tak | nie | nie |
| CR-05: po FAULT brak obrazu procesu | ostatni obraz `Q0=false, run_state=Run`, faktycznie `Q0=true, Fault` | tak | nie (uzasadnienie niżej) | częściowo, faza 2 SC1 |
| `start()` ignoruje błąd kompilacji | komunikat "Simulation RUN", `api.start` wywołane | tak | nie (uzasadnienie niżej) | nie |

**CR-02, CR-03, CR-04** dotyczą zwykłego wykonania programu, nie zachowania przy błędzie. Żadne nie powoduje paniki ani zamknięcia aplikacji, więc kryteria 2-5 są spełnione. Są jednak ciche i mogą załączyć wyjście przy otwartym styku (CR-02), co przeczy wartości projektu "błąd nie przechodzi po cichu". CR-02 traktowałbym priorytetowo.

**CR-05** jest najbliżej celu fazy, bo to zachowanie przy FAULT. Nie uznaję go za lukę, ponieważ:
- kryterium 2 wymaga stanu FAULT, kodu i komunikatu, a te docierają do UI (`scan_tick` i `fault`);
- D-04 wymagało zachowania dotychczasowych zdarzeń, a `64820c2` też nie wysyłał `plc://memory` po błędzie;
- faza 2 SC1 wymaga, żeby aplikacja pokazywała Q = 0 po FAULT, czego bez wysłania obrazu nie da się spełnić. Obejmuje to jednak tylko Q i nie jest zapisane jako odroczenie CR-05.

Uwaga dla poprawki: dodanie `events.memory` między `scan_tick` a `fault` (propozycja z przeglądu) przerywa `divide_by_zero_faults_engine` ("fault event must follow a scan tick"). Sprawdziłem to na kopii. Test utrwala więc obecne zachowanie i trzeba go zmienić razem z poprawką.

**`start()` w `plc.svelte.ts`:** gdy kompilacja się nie powiedzie (np. użytkownik usunął z networku wszystkie elementy, usuwając przyczynę błędu), silnik uruchamia poprzedni program, a komunikat błędu znika pod "Simulation RUN". Kryterium 4 obowiązuje dla programu, który się kompiluje, i to jest potwierdzone, dlatego to ostrzeżenie, nie luka. Uwaga istnieje tylko w prozie przeglądu (poza zakresem, nie ma jej w dyspozycji), więc łatwo ją zgubić.

## Zakazy (`unverified-prohibition`, zalecany przegląd przez człowieka)

Ocena modelu jest niewiążąca.

| Zakaz | Ocena | Dowód |
|-------|-------|-------|
| 01-01: nieprzechodząca kontrola nie jest przedstawiona jako zielona | dotrzymany | `cargo audit` kod 1; svelte-check "wymóg 0/0 niespełniony". Pochodzenia pomiaru nie da się sprawdzić wstecz |
| 01-01: wyciszenie nie jest opisane jako poprawa dostępności | dotrzymany | `01-BASELINE.md`, "Po poprawkach drobnych" |
| 01-02: silnik nie wznawia sam skanu z FAULT | dotrzymany | `engine.start` tylko w `commands.rs:133`; `plc.start()` tylko z przycisków w `App.svelte`; `fault_does_not_resume_by_itself` |
| 01-02: nieudany start nie pokazuje symulacji jako działającej | dotrzymany dla utworzenia wątku; wyjątek WR-02 (faza 2) | `spawn_failure_*` |
| 01-03: testów i lintów nie osłabiono | dotrzymany | testy z `64820c2` nadal istnieją; brak `ignore`, `skip`, `only`; `allow` tylko na `mod tests` |

## Artefakty, powiązania, przepływ danych

| Sprawdzenie | Wynik |
|-------------|-------|
| `verify.key-links` (3 plany) | 5/5 |
| `verify.artifacts` 01-02, 01-03 | 4/4 |
| `verify.artifacts` 01-01 | 1/3 (kod wyjścia 1), wyjaśnienie niżej |
| Przepływ: silnik, zdarzenia, store, UI (`fault_code`, `fault_message`) | dane rzeczywiste; obraz pamięci nie płynie po FAULT (CR-05) |

`verify.artifacts` zgłasza w `LadderElementHost.svelte` i `LadderNetwork.svelte` brak wzorca `a11y_no_static_element_interactions, a11y_click_events_have_key_events`. To nie jest stub: późniejszy commit `7eccfd3` celowo usunął martwe kody wyciszeń i zmienił kolejność. Komentarze nadal mają kody rozdzielone przecinkami, a `npm run check` z `--fail-on-warnings` daje 0/0. Uznaję artefakty za VERIFIED. Jeśli chcesz to zapisać formalnie, override:

```yaml
overrides:
  - must_have: "Komentarz svelte-ignore z kodami rozdzielonymi przecinkami (LadderElementHost.svelte, LadderNetwork.svelte)"
    reason: "Dosłowny wzorzec z planu 01-01 zdezaktualizował commit 7eccfd3; cel (0/0) spełniony"
    accepted_by: "{nazwa}"
    accepted_at: "{czas ISO}"
```

## Wpływ późniejszych zmian

| Zmiana | Wpływ na prawdy fazy 1 |
|--------|------------------------|
| `compiler.rs`, `memory.rs` | tylko `is_multiple_of` w testach |
| `engine.rs` | bez zmian od poprzedniej weryfikacji |
| Komponenty drabinki (wybór gałęzi z klawiatury) | brak |
| `plc.svelte.ts`, `api.ts` | obsługa zdarzeń i `start()` bez zmian |
| `modbus.rs`, `commands.rs` (serwer Modbus) | komendy start i stop symulacji bez zmian; w `modbus.rs` poza testami brak `unwrap`, `expect`, `panic!` |
| Faza 01.1 (zależności, `rust-version` 1.88) | wszystkie kontrole przechodzą |

## Kontrole (moje przebiegi na `dd18463`)

| Sprawdzenie | Wynik |
|-------------|-------|
| `npm run build` | kod 0 |
| `npm run test` | 172/172 |
| `npm run check` | 0 błędów, 0 ostrzeżeń |
| `cargo fmt --all -- --check` | kod 0 |
| `cargo clippy --locked --all-targets --all-features -- -D warnings` | kod 0 |
| `cargo test --locked --all-features` | 123/123 |
| `cargo test ... plc::engine`, 20 razy | bez błędów (34 testy) |
| Sondy `scripts/*/tests/probe-*.sh` | brak w repozytorium i w planach |

`cargo audit`, `npm audit` i CI (Node 20, Ubuntu) nie były przeze mnie sprawdzane. Aplikacji z interfejsem nie uruchamiałem.

## Pokrycie wymagań

| Wymaganie | Plan | Status | Prawdy |
|-----------|------|--------|--------|
| BASE-01 | 01-01 | SATISFIED | 1, 2 |
| ERR-01 | 01-02 | SATISFIED | 3 |
| ERR-02 | 01-03 | SATISFIED | 4, 11-15 |
| ERR-03 | 01-02 | SATISFIED | 5, 8, 9, 10 |
| ERR-04 | 01-02 | SATISFIED | 6 |

Osieroconych identyfikatorów nie ma.

## Ostrzeżenia

W plikach `src` i `src-tauri/src` zmienionych od `64820c2` nie ma znaczników TBD, FIXME, XXX, TODO, HACK ani PLACEHOLDER.

| Źródło | Problem |
|--------|---------|
| CR-02..CR-05 | `open`, opisane wyżej |
| WR-01 | Usunięcie zerowania `stop_flag` w `start_with` nie przerywa żadnego z 34 testów (powtórzyłem). RUN po STOP działa (sonda), ale żaden test tego nie chroni |
| WR-03 | `stop()` może w wąskim wyścigu nadpisać FAULT stanem STOP (z analizy kodu, nieodtworzone) |
| IN-02 | Nieudany start po FAULT kasuje diagnostykę, a UI dalej pokazuje FAULT |
| `01-SECURITY.md`, `01-VALIDATION.md` | Zatwierdzone przez agenta; ryzyka R-01 i R-02 przyjęte bez potwierdzenia użytkownika |

## Wymagana weryfikacja przez człowieka

Pełne kroki są w `human_verification` we frontmatter.

1. **UAT 1 w aplikacji** po zmianach w komponentach i store: DIV przez zero, FAULT, ADD, RUN, STOP.
2. **UAT 2:** potwierdzić test zamiast override dla kolejności zwalniania `running`.
3. **Zakaz 01-01 (a):** baseline nie pokazuje nieprzechodzącej kontroli jako zielonej.
4. **Zakaz 01-01 (b):** wyciszenie nie jest opisane jako poprawa dostępności.
5. **Zakaz 01-02 (a):** po FAULT nic nie wznawia się samo.
6. **Zakaz 01-02 (b):** nieudany start nie wygląda jak działająca symulacja; decyzja o wyjątku WR-02.
7. **Zakaz 01-03:** testów i lintów nie osłabiono.
8. **Decyzja:** przydział CR-02..CR-05 i błędu w `start()`.

---

_Zweryfikowano: 2026-12-24T13:38:09Z_
_Weryfikator: Claude (gsd-verifier)_
