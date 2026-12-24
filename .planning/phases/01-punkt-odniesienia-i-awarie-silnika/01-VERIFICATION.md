---
phase: 01-punkt-odniesienia-i-awarie-silnika
verified: 2026-12-24T06:27:33Z
status: human_needed
score: 13/15 must-haves verified
covered_files:
  - ".planning/phases/01-punkt-odniesienia-i-awarie-silnika/01-01-PLAN.md"
  - ".planning/phases/01-punkt-odniesienia-i-awarie-silnika/01-01-SUMMARY.md"
  - ".planning/phases/01-punkt-odniesienia-i-awarie-silnika/01-02-PLAN.md"
  - ".planning/phases/01-punkt-odniesienia-i-awarie-silnika/01-02-SUMMARY.md"
  - ".planning/phases/01-punkt-odniesienia-i-awarie-silnika/01-03-PLAN.md"
  - ".planning/phases/01-punkt-odniesienia-i-awarie-silnika/01-03-SUMMARY.md"
  - ".planning/phases/01-punkt-odniesienia-i-awarie-silnika/01-BASELINE.md"
  - "src-tauri/src/plc/compiler.rs"
  - "src-tauri/src/plc/engine.rs"
  - "src-tauri/src/plc/memory.rs"
  - "src/features/ladder/components/LadderElementHost.svelte"
  - "src/features/ladder/components/LadderNetwork.svelte"
covered_digest: "v4:sha256:212bb4a6b81239c65a6f22cedac199dab93cb7aed708bdcdf005e6a37031cf5c"
behavior_unverified: 2
overrides_applied: 0
behavior_unverified_items:
  - truth: "D-04: aplikacja nadal dostaje plc://scan-tick, plc://memory i plc://fault z tym samym ładunkiem i w tej samej kolejności"
    test: "Uruchomić aplikację (npm run tauri:dev) i przejść scenariusz RUN, FAULT, RUN, STOP"
    expected: "UI aktualizuje licznik skanów, podświetlenie, pamięć i komunikat FAULT"
    why_human: "Testy używają atrapy ScanEvents; implementacji dla AppHandle nie wykonuje żaden test"
  - truth: "Kończący się wątek skanu nie nadpisuje stanu RUN ustawionego przez następny start"
    test: "Przyjąć na podstawie przeglądu kodu i sondy weryfikatora (override) albo zlecić test z dodatkowym szwem"
    expected: "running jest zwalniane dopiero po ustawieniu stanu, a przyszła zmiana tej kolejności jest wykrywana przez test"
    why_human: "Niezmiennik kolejności bez testu w repozytorium: odwrócenie kolejności przechodzi przez wszystkie testy silnika"
human_verification:
  - test: "Uruchom `npm run tauri:dev`. W edytorze wstaw element Math z operacją DIV (a = R0, b = R1, dest = R2) i kliknij RUN przy R1 = 0. Potem zmień operację na ADD i kliknij RUN ponownie. Na końcu kliknij STOP."
    expected: "Po pierwszym RUN stan zmienia się na FAULT, a stopka pokazuje `Fault 3: divide by zero`. Po zmianie na ADD stan wraca do RUN, tekst błędu znika, licznik skanów w stopce rośnie, a podświetlenie aktywnych elementów działa. STOP daje stan STOP."
    why_human: "Testy w Rust używają atrapy, a testowy runtime Tauri jest w tej fazie wykluczony (D-04), więc dostarczenie zdarzeń plc:// do okna aplikacji może potwierdzić tylko uruchomiona aplikacja."
  - test: "Niezmiennik: kończący się wątek skanu nie nadpisuje RUN następnego startu. Zdecyduj: override w tym pliku albo dodatkowy test z szwem."
    expected: "Zapisana decyzja; przy override wpis w frontmatter `overrides`"
    why_human: "Brak testu w repozytorium, który wykryłby odwrócenie kolejności"
  - test: "unverified-prohibition (01-01): zapis punktu odniesienia nie przedstawia nieprzechodzącej lub nieuruchomionej kontroli jako zielonej i nie powtarza liczb z RESEARCH zamiast zmierzonych. Ocena LLM (niewiążąca): dotrzymany."
    expected: "Potwierdzenie przez człowieka"
    why_human: "Zakaz o poziomie judgment"
  - test: "unverified-prohibition (01-01): zmiana komentarzy svelte-ignore nie jest opisana jako poprawa dostępności. Ocena LLM (niewiążąca): dotrzymany."
    expected: "Potwierdzenie przez człowieka"
    why_human: "Zakaz o poziomie judgment"
  - test: "unverified-prohibition (01-02): silnik nie wznawia sam skanu ze stanu FAULT. Ocena LLM (niewiążąca): dotrzymany."
    expected: "Potwierdzenie przez człowieka"
    why_human: "Zakaz o poziomie judgment"
  - test: "unverified-prohibition (01-02): nieudany start nie pokazuje symulacji jako działającej. Ocena LLM (niewiążąca): dotrzymany dla nieudanego utworzenia wątku; zastrzeżenie dla błędu budowy runtime w wątku (WR-02)."
    expected: "Potwierdzenie przez człowieka, razem z decyzją o WR-02"
    why_human: "Zakaz o poziomie judgment"
  - test: "unverified-prohibition (01-03): testów i lintów nie osłabiono po to, żeby przeszły. Ocena LLM (niewiążąca): dotrzymany."
    expected: "Potwierdzenie przez człowieka"
    why_human: "Zakaz o poziomie judgment"
---

# Faza 1: Punkt odniesienia i awarie silnika, raport weryfikacji

**Cel fazy:** Wiadomo, że obecny kod jest sprawny, a zachowanie silnika przy każdym błędzie jest potwierdzone testami. Pierwszy plan obejmuje wyłącznie BASE-01.
**Zweryfikowano:** 2026-12-24T06:27:33Z
**Status:** human_needed
**Ponowna weryfikacja:** nie, to pierwsza weryfikacja

## Wniosek

Nie znalazłem luk blokujących. Pięć kryteriów sukcesu z ROADMAP ma pokrycie w kodzie i w testach, które uruchomiłem. Do zamknięcia fazy brakuje: sprawdzenia w uruchomionej aplikacji (nikt go nie wykonał), decyzji o jednym niezmienniku bez testu i potwierdzenia pięciu zakazów o poziomie judgment.

## Obserwowalne prawdy

| # | Prawda | Status | Dowód |
|---|--------|--------|-------|
| 1 | SC1: zapis wyników kontroli i zastanych błędów istnieje przed pierwszą zmianą kodu; drobne naprawione, większe rozstrzygnięte | VERIFIED | `9f4fb14` dodaje tylko `01-BASELINE.md` i poprzedza `698917a` oraz `08b6123`; między `64820c2` a `9f4fb14` poza `.planning/` jest tylko `.claude/CLAUDE.md`. Na kopii `64820c2` odtworzyłem: 104 testy Vitest, 72 testy Rust, 0 błędów i 7 ostrzeżeń svelte-check, fmt i clippy kod 0. Wybór `insert-phase` zapisany, faza 01.1 jest w ROADMAP |
| 2 | D-03: baseline podaje komendę, kod wyjścia, wynik i czas; `cargo audit` informacyjnie | VERIFIED | Tabela ma 8 wierszy. `cargo audit --no-fetch` daje 5 podatności i 15 ostrzeżeń, jak w zapisie. Czasów i liczb npm audit nie odtwarzałem |
| 3 | SC2: adres spoza zakresu, przepełnienie i dzielenie przez zero przełączają działający silnik w FAULT z kodem 1, 2, 3; osobny test na wariant | VERIFIED | `out_of_range_address_faults_engine`, `arithmetic_overflow_faults_engine`, `divide_by_zero_faults_engine` przechodzą na prawdziwym wątku skanu i sprawdzają kod, komunikat, IR0, IR5. Zmiana `code()` przepełnienia na 1 jest wykrywana |
| 4 | SC3: błędny program lub adres spoza zakresu nie zamyka aplikacji; testy obejmują wszystkie rodzaje elementów LAD | VERIFIED | `fuzz_scan_never_panics` obejmuje 18 wariantów. Wstrzyknięta panika w gałęzi resetu RTO i ładowania CTD jest wykrywana |
| 5 | SC4: po FAULT usunięcie przyczyny i RUN przywracają RUN, błąd znika, licznik rośnie, pamięć zostaje | VERIFIED | `restart_after_fault_returns_to_run`, `restart_after_program_fix_returns_to_run`. Usunięcie `clear_fault` jest wykrywane przez 4 testy. W UI tick ze stanem fault ustawia `running: false`, więc RUN jest aktywny |
| 6 | SC5: nieudane utworzenie wątku daje błąd, STOP i możliwość ponowienia | VERIFIED | `spawn_failure_*`; brak STOP lub brak zwolnienia `running` w cofnięciu jest wykrywany. `commands.rs` zwraca `CommandResult::err` |
| 7 | D-04: trait `ScanEvents`, atrapa bez runtime Tauri, aplikacja nadal dostaje trzy zdarzenia w tej samej kolejności | PRESENT_BEHAVIOR_UNVERIFIED | Trait i implementacja dla `AppHandle<R>` są podłączone (`commands.rs` woła `start(app)`), nazwy i kolejność jak w `64820c2`. Dostarczenia do okna nic nie wykonuje |
| 8 | D-05: RUN przy pozostawionej przyczynie kończy się ponownym FAULT | VERIFIED | `restart_with_cause_present_faults_again` |
| 9 | ERR-03: RUN przed końcem wątku po FAULT czeka na niego, najwyżej 500 ms | VERIFIED | `start_right_after_fault_event_returns_to_run` (sekwencja jak w `start_simulation`) i `start_after_fault_is_rejected_when_thread_hangs`. Usunięcie czekania z `is_running` jest wykrywane |
| 10 | Kończący się wątek skanu nie nadpisuje RUN następnego startu | PRESENT_BEHAVIOR_UNVERIFIED | Kolejność w `engine.rs:231-234` jest poprawna. Żaden test jej nie chroni: odwrócenie przechodzi przez testy silnika. Moja tymczasowa sonda z opóźnieniem (na kopii) przeszła z obecną kolejnością i nie przeszła z odwróconą |
| 11 | D-06: fuzz sam sprawdza, że każdy rodzaj się wykonał | VERIFIED | Asercje `ran`, `powered`, grupy zagnieżdżone, `or_branches`, trzy kody błędów. Wyłączenie RTO z generatora daje FAILED |
| 12 | Nowy wariant `LadderElement` bez uzupełnienia fuzza nie skompiluje się | VERIFIED | `kind_index` to `match` bez ramienia `_` |
| 13 | Adres spoza zakresu w każdym polu i obszarze daje `ScanError::Memory`; ostatni poprawny działa | VERIFIED | `out_of_range_address_is_memory_error`: 23 pola razy 6 obszarów i 5 indeksów; lista pól zgadza się z enumem |
| 14 | Zepsuty bytecode nie powoduje paniki | VERIFIED | `malformed_bytecode_scan_never_panics`: przypadki jawne i 500 mutacji |
| 15 | D-07: clippy kończy się błędem przy `unwrap`, `expect`, indeksowaniu w trzech modułach; wyjątek tylko dla testów | VERIFIED | Trzy atrybuty `deny`, trzy `allow` wyłącznie na `mod tests`. Na kopii clippy zatrzymał `unwrap_used`, `expect_used` i `indexing_slicing` |

**Wynik:** 13/15 (2 obecne i podłączone, zachowanie niepotwierdzone testem).

## Artefakty i powiązania

`verify.artifacts` i `verify.key-links` dla trzech planów: wszystkie przeszły (7 pozycji artefaktów, 5 powiązań). Fazy nie dotyczą nowe źródła danych renderowanych w UI, więc śledzenie przepływu danych (poziom 4) nie ma zastosowania.

`commands.rs`, `Cargo.toml`, `Cargo.lock`, `.github/`, `package.json`, `package-lock.json` są identyczne jak w `64820c2`. W `memory.rs` i `compiler.rs` doszły tylko atrybuty lintów, w Svelte zmieniły się tylko linie `svelte-ignore`. Z istniejących testów zniknęła tylko stara wersja fuzza, zastąpiona pod tą samą nazwą.

## Kontrole i próby behawioralne

| Sprawdzenie | Wynik |
|-------------|-------|
| `npm run build` | kod 0 |
| `npm run test` | 104/104 |
| `npm run check -- --fail-on-warnings` | 0 błędów, 0 ostrzeżeń |
| `cargo fmt --all -- --check` | kod 0 |
| `cargo clippy --locked --all-targets --all-features -- -D warnings` | kod 0 |
| `cargo test --locked --all-features` | 86/86 |
| testy `plc::engine` 20 razy z rzędu | 20/20 |

Faza nie deklaruje skryptów `probe-*.sh`. Mutacje i sondy wykonałem na kopiach w katalogu tymczasowym; źródeł w repozytorium nie zmieniałem. CI (Node 20, Ubuntu) nie było sprawdzane.

## Pokrycie wymagań

| Wymaganie | Plan | Status | Dowód |
|-----------|------|--------|-------|
| BASE-01 | 01-01 | SATISFIED | Prawdy 1-2 |
| ERR-01 | 01-02 | SATISFIED | Prawda 3 |
| ERR-02 | 01-03 | SATISFIED | Prawdy 4, 11-15 |
| ERR-03 | 01-02 | SATISFIED | Prawdy 5, 8, 9 |
| ERR-04 | 01-02 | SATISFIED | Prawda 6 |

`REQUIREMENTS.md` przypisuje do fazy 1 dokładnie te pięć identyfikatorów; osieroconych nie ma.

## Ostrzeżenia (nie blokują celu fazy)

W plikach fazy nie ma znaczników TBD, FIXME, XXX ani TODO.

| Źródło | Problem | Skutek |
|--------|---------|--------|
| CR-01 (przegląd, odtworzone sondą) | Zaraz po `stop()`: `running=true`, `state=Stop`, ponowny start `AlreadyRunning`, brak dalszych ticków. Błąd zastany | UI po STOP zostawia RUN nieaktywny do drugiego kliknięcia STOP. SAFE-05 (faza 2) obejmuje odrzucone RUN, nie nieaktualny stan UI. Wymaga decyzji; w rejestrze przeglądu ma status `open` |
| WR-01 (potwierdzone) | Usunięcie czekania w `start_with` oraz odwrócenie kolejności zwalniania `running` przechodzą przez testy | Regresja nie zostanie wykryta |
| Nowe | Zamiana kolejności `memory` i `scan_tick` po udanym skanie przechodzi przez testy silnika, mimo asercji w `divide_by_zero_faults_engine` (`engine.rs:1067-1068`) | Część D-04 o kolejności chroni tylko przegląd kodu |
| WR-02 | Błąd budowy runtime w wątku (kod 100) daje FAULT bez zdarzenia i bez testu | Cel mówi o "każdym błędzie", a kryteria i plan 01-02 zawężają do wariantów `ScanError` i utworzenia wątku. UI może pokazywać RUN |
| WR-03 | `stop()` może w wąskim wyścigu nadpisać FAULT stanem STOP (z analizy kodu, nieodtworzone) | Błąd może zniknąć po cichu |

## Wymagana weryfikacja człowieka

1. **Aplikacja:** DIV przez zero, FAULT, zmiana na ADD, RUN, STOP (dokładne kroki we frontmatter). Uwaga spoza oczekiwanego wyniku: z powodu CR-01 po STOP sprawdź także, czy przycisk RUN znów jest aktywny. Z analizy kodu wynika, że nie będzie.
2. **Niezmiennik kolejności (prawda 10):** override albo test z dodatkowym szwem. Przykładowy override:

```yaml
overrides:
  - must_have: "Kończący się wątek skanu nie nadpisuje stanu RUN ustawionego przez następny start"
    reason: "Kolejność wynika z kodu i została potwierdzona tymczasową sondą; deterministyczny test wymaga dodatkowego szwu"
    accepted_by: "{imię}"
    accepted_at: "{ISO timestamp}"
```

3. **Pięć zakazów o poziomie judgment:** lista we frontmatter, każdy oznaczony `unverified-prohibition` (human review recommended).

---

_Weryfikator: Claude (gsd-verifier)_
