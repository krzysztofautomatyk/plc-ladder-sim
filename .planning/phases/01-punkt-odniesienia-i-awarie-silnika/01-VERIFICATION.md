---
phase: 01-punkt-odniesienia-i-awarie-silnika
verified: 2026-12-24T06:54:20Z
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
  - ".planning/phases/01-punkt-odniesienia-i-awarie-silnika/01-UAT.md"
  - "src-tauri/src/plc/compiler.rs"
  - "src-tauri/src/plc/engine.rs"
  - "src-tauri/src/plc/memory.rs"
  - "src/features/ladder/components/LadderElementHost.svelte"
  - "src/features/ladder/components/LadderNetwork.svelte"
covered_digest: "v4:sha256:3ddfbe8d07de8e70e7124c839b5b5d62dfbc7a7f05ec111a9f8bd38635916d7c"
behavior_unverified: 0
overrides_applied: 0
re_verification:
  previous_status: passed
  previous_score: 13/15
  gaps_closed:
    - "D-04: aplikacja nadal dostaje plc://scan-tick, plc://memory i plc://fault (przebieg w aplikacji z 01-UAT.md i tymczasowa sonda weryfikatora)"
    - "Kończący się wątek skanu nie nadpisuje stanu RUN następnego startu (test z commita 267bcb4)"
  gaps_remaining: []
  regressions: []
---

# Faza 1: Punkt odniesienia i awarie silnika, raport weryfikacji

**Cel fazy:** Wiadomo, że obecny kod jest sprawny, a zachowanie silnika przy każdym błędzie jest potwierdzone testami. Pierwszy plan obejmuje wyłącznie BASE-01.
**Zweryfikowano:** 2026-12-24T06:54:20Z
**Status:** passed
**Ponowna weryfikacja:** tak, po zmianach od commita `2d94ed9`

## Wniosek

Cel fazy jest osiągnięty i nie znalazłem regresji. Oba punkty, które poprzednio były niepotwierdzone zachowaniem, mają teraz dowód.

Jedno zastrzeżenie: **pięciu zakazów o poziomie judgment nie potwierdził człowiek.** Według `01-UAT.md` sprawdził je Claude na polecenie użytkownika. Status `passed` przyjmuje to przekazanie; gdyby wymagane było potwierdzenie osobiste, właściwym statusem byłoby `human_needed`.

Sposób sprawdzenia: pełna analiza tylko dla zmian od `2d94ed9`; reszta to kontrole zbiorcze i wyrywkowe, a dowody dla prawd 1, 3-6 i 8-15 (poza nową próbą dla prawdy 10) pochodzą z poprzedniej weryfikacji oraz z ponownego przebiegu testów.

## Obserwowalne prawdy

| # | Prawda | Status | Dowód |
|---|--------|--------|-------|
| 1 | SC1: zapis wyników kontroli i zastanych błędów istnieje przed pierwszą zmianą kodu | VERIFIED | Bez zmian od poprzedniej weryfikacji (`9f4fb14` przed `698917a` i `08b6123`) |
| 2 | D-03: baseline podaje komendę, kod wyjścia, wynik i czas; `cargo audit` informacyjnie | VERIFIED | `01-BASELINE.md`, wyrywkowo |
| 3 | SC2: trzy warianty `ScanError` dają FAULT z kodem 1, 2, 3 i osobny test | VERIFIED | Testy przechodzą |
| 4 | SC3: błędny program lub adres nie zamyka aplikacji, testy obejmują wszystkie elementy LAD | VERIFIED | Testy przechodzą; `compiler.rs` i `memory.rs` objęte clippy z `deny` |
| 5 | SC4: po FAULT i usunięciu przyczyny RUN przywraca RUN | VERIFIED | Testy przechodzą; przebieg w aplikacji (UAT 1) |
| 6 | SC5: nieudane utworzenie wątku daje błąd, STOP i możliwość ponowienia | VERIFIED | `spawn_failure_*` przechodzą |
| 7 | D-04: aplikacja dostaje trzy zdarzenia `plc://`, z tym samym ładunkiem i w tej samej kolejności | VERIFIED | UAT 1: licznik skanów rósł 92 -> 186 i elementy były podświetlone, a UI nie odpytuje stanu, więc `scan-tick` dociera do okna. Sonda na kopii (testowy runtime Tauri): `scan-tick`, `memory` po udanym skanie, `scan-tick`, `fault` przy błędzie, z właściwym ładunkiem |
| 8 | D-05: RUN przy pozostawionej przyczynie kończy się ponownym FAULT | VERIFIED | Test przechodzi |
| 9 | ERR-03: RUN przed końcem wątku po FAULT czeka najwyżej 500 ms | VERIFIED | Testy przechodzą |
| 10 | Kończący się wątek skanu nie nadpisuje RUN następnego startu | VERIFIED | `exiting_thread_does_not_overwrite_run_of_the_next_start`; na kopii odwrócenie kolejności w `finish_scan_thread` daje FAILED (granice testu niżej) |
| 11 | D-06: fuzz sprawdza, że każdy rodzaj się wykonał | VERIFIED | Test przechodzi |
| 12 | Nowy wariant `LadderElement` bez uzupełnienia fuzza nie skompiluje się | VERIFIED | Bez zmian |
| 13 | Adres spoza zakresu daje `ScanError::Memory` | VERIFIED | Test przechodzi |
| 14 | Zepsuty bytecode nie powoduje paniki | VERIFIED | Test przechodzi |
| 15 | D-07: clippy odrzuca `unwrap`, `expect`, indeksowanie w trzech modułach | VERIFIED | clippy kod 0; atrybuty bez zmian |

**Wynik:** 15/15.

## Zmiany od `2d94ed9`

### `267bcb4`: test kolejności zwalniania `running`

Ostatni krok wątku skanu trafił do `finish_scan_thread(release)`; zachowanie jest takie samo. Test uruchamia następny start dokładnie w chwili zwolnienia `running`. Próby na kopii (34 testy `plc::engine`):

| Zmiana | Wykryta |
|--------|---------|
| `release()` przed sprawdzeniem stanu w `finish_scan_thread` | tak |
| zwolnienie `running` w miejscu wywołania, przed `finish_scan_thread` | nie |
| odwrócona kolejność na ścieżce nieudanego utworzenia wątku | nie |
| usunięte zerowanie stanu RUN w `finish_scan_thread` | nie |

Test chroni kolejność wewnątrz funkcji, czyli to, czego dotyczy prawda 10. Trzy pozostałe przypadki to luki w testach (ostrzeżenie, nie blokuje).

### `ae697de`, `04b907f`, `e040fcd`: deweloperski serwer MCP (poza celem fazy)

| Sprawdzenie | Wynik |
|-------------|-------|
| Te commity zmieniają `src-tauri/src/plc`, `src`, `Cargo.lock`, `tauri.conf.json`, capabilities, `.github`, `package.json` | nie |
| Moduł i wywołanie bez feature | wycięte przez `cfg(all(feature = "dev-mcp", debug_assertions))` |
| `cargo check --release --all-features`: `dev_mcp.rs` w dep-info | brak |
| `dev-mcp` w workflowach, `package.json`, `tauri.conf.json` | brak |

Serwer nie wpływa na fazę. Jego jakości i bezpieczeństwa nie oceniałem. Kroki CI z `--all-features` kompilują go w trybie debug.

## Kontrole

| Sprawdzenie | Wynik |
|-------------|-------|
| `cargo fmt --all -- --check` | kod 0 |
| `cargo clippy --locked --all-targets --all-features -- -D warnings` | kod 0 |
| `cargo test --locked --all-features` | 99/99 |
| `cargo test --locked` (bez feature) | 87/87 |
| `npm run test` | 104/104 |
| `npm run check -- --fail-on-warnings` | 0 błędów, 0 ostrzeżeń |
| `npm run build` | powodzenie |
| `verify.artifacts`, `verify.key-links` (3 plany) | 7/7 i 5/5 |

Kompilacje, mutacje i sonda poszły na kopii w katalogu tymczasowym; źródeł w repozytorium nie zmieniałem. CI (Node 20, Ubuntu) nie było sprawdzane. Aplikacji nie uruchamiałem; przebieg na żywo pochodzi z `01-UAT.md`.

## Wyniki UAT i zakazy

| Punkt UAT | Ocena |
|-----------|-------|
| 1. Zdarzenia w oknie aplikacji | Przyjęty: wykonany w prawdziwej aplikacji przez serwer MCP. Zapis nie wspomina o panelu pamięci; dostarczenie `plc://memory` pokrywa moja sonda po stronie Rust |
| 2. Kolejność zwalniania `running` | Przyjęty, sprawdzony samodzielnie (wyżej) |

Zakazy (`unverified-prohibition`, sprawdzone tylko przez modele, nie przez człowieka):

| Zakaz | Moja kontrola wyrywkowa |
|-------|-------------------------|
| 01-01: baseline nie przedstawia nieprzechodzącej kontroli jako zielonej | dotrzymany: `cargo audit` z kodem 1, svelte-check "wymóg 0/0 niespełniony" |
| 01-01: wyciszenie svelte-ignore nie jest opisane jako poprawa dostępności | dotrzymany: `01-BASELINE.md` mówi, że nie poprawia |
| 01-02: silnik nie wznawia sam skanu z FAULT | dotrzymany: jedyne wywołanie `engine.start` to `start_simulation` |
| 01-02: nieudany start nie pokazuje symulacji jako działającej | dotrzymany dla nieudanego utworzenia wątku; WR-02 poza zakresem testów |
| 01-03: testów i lintów nie osłabiono | dotrzymany: od `64820c2` brak nowych `ignore`, `skip`, `only` |

## Pokrycie wymagań

BASE-01 (prawdy 1-2), ERR-01 (3), ERR-02 (4, 11-15), ERR-03 (5, 8, 9), ERR-04 (6): wszystkie SATISFIED. Osieroconych identyfikatorów nie ma.

## Ostrzeżenia (nie blokują celu fazy)

W plikach zmienionych od `2d94ed9` nie ma znaczników TBD, FIXME, XXX, TODO ani HACK.

| Źródło | Problem | Stan |
|--------|---------|------|
| CR-01 / SAFE-05, SAFE-06 | Po STOP RUN pozostaje nieaktywny do drugiego kliknięcia STOP (potwierdzone w UAT 1) | Przeniesione do fazy 2 (kryteria 5 i 6) |
| WR-02 | Błąd budowy runtime w wątku (kod 100) daje FAULT bez zdarzenia i bez testu; zastany w `64820c2` | `open`. UAT 6 miał zawierać decyzję; nie zapadła. Cel mówi o "każdym błędzie", kryteria zawężają do `ScanError` i utworzenia wątku |
| WR-03 | `stop()` może w wąskim wyścigu nadpisać FAULT stanem STOP (z analizy kodu) | `open` |
| WR-01 | Część gwarancji bez testu: czekanie w `start_with`, trzy przypadki z tabeli przy `267bcb4`, kolejność `scan_tick` przed `memory` | `open`, częściowo zamknięte przez `267bcb4` |
| D-04 | Dostarczania zdarzeń przez `AppHandle` nie chroni żaden test w repozytorium (decyzja D-04 wyklucza testowy runtime Tauri) | Przyjęte w planie |

## Nowe ustalenia bez dowodu blokującego (advisory)

Brak.

---

_Weryfikator: Claude (gsd-verifier)_
