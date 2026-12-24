# Faza 1: punkt odniesienia (BASE-01)

Zapis stanu kodu przed pierwszą zmianą w fazie 1 (D-01). Wszystkie liczby zostały zmierzone w tym środowisku.

## Środowisko

| Element | Wartość |
|---------|---------|
| Data | 2026-12-24 |
| Commit | `cafa9aa2e85d0da2bfeb58fc5793831572b4c139` (kod aplikacji identyczny z `64820c2`) |
| System | Darwin arm64 |
| node | v26.15.1 |
| npm | 11.21.3 |
| rustc | 1.97.1 (8bab26f4f 2026-07-14) |
| cargo | 1.97.1 (c980f4866 2026-06-30) |
| clippy | 0.1.97 |
| rustfmt | 1.9.0-stable |
| cargo-audit | 0.22.2 |

CI (`.github/workflows/ci.yml`) używa Node 20 i systemu Ubuntu, więc ten wynik lokalny nie zastępuje przebiegu CI.

Przed pomiarem nie było katalogów `node_modules` ani `src-tauri/target`.

Uwaga o środowisku (nie jest to błąd żadnej kontroli): `npm ci` z npm 11 ostrzega, że skrypty instalacyjne `esbuild@0.25.12` (`postinstall`) i `fsevents@2.3.3` (`install`) nie są objęte `allowScripts`. Build i testy przechodzą.

## Stan przed zmianami

| Komenda | Kod wyjścia | Wynik | Czas |
|---------|-------------|-------|------|
| `npm ci` | 0 | OK, 96 pakietów; zgłasza 9 podatności npm | 1,87 s |
| `npm run build` | 0 | OK, build gotowy; wypisuje ostrzeżenia a11y z vite-plugin-svelte | 1,27 s |
| `npm run test` | 0 | OK, 12 plików i 104 testy przeszły | 0,46 s |
| `npm run check` | 0 | 0 błędów, 7 ostrzeżeń w 2 plikach (407 plików); wymóg 0/0 niespełniony | 1,64 s |
| `cargo fmt --all -- --check` | 0 | OK, brak różnic | 0,08 s |
| `cargo clippy --all-targets --all-features -- -D warnings` | 0 | OK, brak ostrzeżeń (pierwsza kompilacja) | 16,92 s |
| `cargo test --all-features` | 0 | OK, 72 testy przeszły, 0 nieudanych (z kompilacją profilu test) | 29,02 s |
| `cargo audit` | 1 | 5 podatności i 15 ostrzeżeń w 443 zależnościach (informacyjnie, D-03) | 1,42 s |

Komendy `cargo` uruchomiono w `src-tauri/`, pozostałe w katalogu głównym. `cargo llvm-cov` celowo nie instalowano ani nie uruchamiano (D-03).

Porównanie z próbnym przebiegiem z `01-RESEARCH.md` (kopia commita `7693f92`): liczby pakietów, testów, ostrzeżeń i podatności są takie same, różnic nie stwierdzono.

## Zastane błędy drobne

Formatowanie (`cargo fmt`) i lint Rust (`cargo clippy`): błędów nie ma.

Ostrzeżenia svelte-check (7), wszystkie z kategorii a11y. Numery w postaci linia:kolumna wskazują element `div` pod komentarzem `svelte-ignore`:

| Plik | Linia | Kod ostrzeżenia |
|------|-------|-----------------|
| `src/features/ladder/components/LadderElementHost.svelte` | 121:5 | `a11y_click_events_have_key_events` |
| `src/features/ladder/components/LadderElementHost.svelte` | 121:5 | `a11y_no_noninteractive_element_interactions` |
| `src/features/ladder/components/LadderNetwork.svelte` | 169:1 | `a11y_click_events_have_key_events` |
| `src/features/ladder/components/LadderNetwork.svelte` | 169:1 | `a11y_no_noninteractive_element_interactions` |
| `src/features/ladder/components/LadderNetwork.svelte` | 247:21 | `a11y_click_events_have_key_events` |
| `src/features/ladder/components/LadderNetwork.svelte` | 247:21 | `a11y_no_noninteractive_element_interactions` |
| `src/features/ladder/components/LadderNetwork.svelte` | 316:23 | `a11y_click_events_have_key_events` |

## Zastane błędy większe

Build, testy Vitest, `cargo fmt`, clippy i `cargo test` przeszły, więc żadna kontrola nie zawiodła z powodu błędu w kodzie. Większe zastane problemy to podatne zależności.

### Podatności Rust (`cargo audit`, 5)

| Advisory | Crate i wersja | Waga | Opis | Naprawione w |
|----------|----------------|------|------|--------------|
| RUSTSEC-2026-0594 | `cookie` 0.18.1 | 6.5 (medium) | Private cookie nonces can repeat in processes that fork | >= 0.18.3 |
| RUSTSEC-2026-0650 | `serde_json` 1.0.150 | nie podano | Parsing Value from untrusted input can overflow stack | >= 1.0.157 |
| RUSTSEC-2026-0649 | `serde_json` 1.0.150 | nie podano | Deserializing RawValue from Map skips JSON validation | >= 1.0.157 |
| RUSTSEC-2026-0659 | `serde_json` 1.0.150 | nie podano | Deserialization of `bool` in a map key can produce non-UTF-8 error message | >= 1.0.156 |
| RUSTSEC-2026-0592 | `url` 2.5.8 | nie podano | Stack overflow in `Url::origin()` on nested `blob:` URLs | >= 2.5.9 |

### Ostrzeżenia `cargo audit` (15, nie są liczone jako podatności)

| Rodzaj | Crate i wersja | Advisory |
|--------|----------------|----------|
| unmaintained | `bincode` 1.3.3 | RUSTSEC-2025-0141 |
| unmaintained | `chrono` 0.4.45 | RUSTSEC-2026-0543 |
| unmaintained | `proc-macro-error` 1.0.4 | RUSTSEC-2024-0370 |
| unmaintained | `unic-char-property` 0.9.0 | RUSTSEC-2025-0081 |
| unmaintained | `unic-char-range` 0.9.0 | RUSTSEC-2025-0075 |
| unmaintained | `unic-common` 0.9.0 | RUSTSEC-2025-0080 |
| unmaintained | `unic-ucd-ident` 0.9.0 | RUSTSEC-2025-0100 |
| unmaintained | `unic-ucd-version` 0.9.0 | RUSTSEC-2025-0098 |
| unsound | `glib` 0.18.5 | RUSTSEC-2024-0429 |
| unsound | `tao` 0.35.3 | RUSTSEC-2026-0717 |
| unsound | `tokio` 1.53.0 | RUSTSEC-2026-0386 |
| yanked | `pin-project-lite` 0.2.17 | brak |
| yanked | `serde` 1.0.229 | brak |
| yanked | `serde_core` 1.0.229 | brak |
| yanked | `serde_derive` 1.0.229 | brak |

### Podatności npm (9: 1 critical, 3 high, 5 moderate)

Liczby wypisał `npm ci`; nazwy pakietów i poziomy pochodzą z `npm audit`, wersje z `package-lock.json`. Wszystkie te pakiety są w lockfile oznaczone jako zależności deweloperskie. `npm audit` podaje dla nich "fix available via `npm audit fix`".

| Poziom | Pakiet i wersja |
|--------|-----------------|
| critical | `vite` 6.4.3 |
| high | `devalue` 5.8.1 |
| high | `nanoid` 3.3.16 |
| high | `source-map-js` 1.2.1 |
| moderate | `vitest` 4.1.10 |
| moderate | `@vitest/mocker` 4.1.10 |
| moderate | `@vitest/coverage-v8` 4.1.10 |
| moderate | `postcss` 8.5.20 |
| moderate | `semver` 7.8.5 |

## Po poprawkach drobnych

Commit poprawki: `698917a`. Zmieniono tylko cztery linie z komentarzami `svelte-ignore` w `LadderElementHost.svelte` i `LadderNetwork.svelte`: kody rozdzielono przecinkami i uzupełniono listę.

Poprawka uruchamia zamierzone już wyciszenie ostrzeżeń i nie poprawia dostępności. Znaczniki, atrybuty i obsługa zdarzeń są bez zmian.

| Komenda | Kod wyjścia | Wynik |
|---------|-------------|-------|
| `npm run build` | 0 | OK, bez ostrzeżeń a11y |
| `npm run test` | 0 | OK, 12 plików i 104 testy przeszły |
| `npm run check` | 0 | OK, 0 błędów i 0 ostrzeżeń (407 plików), także z `--fail-on-warnings` |

Pełny zestaw sześciu kontroli (komenda "Full suite command" z `01-VALIDATION.md`) zakończył się kodem 0 w 5,92 s po wcześniejszej kompilacji Rust. W nim `cargo test --all-features` przeszło z 72 testami.

## Rozstrzygnięcie użytkownika

Data: 2026-12-24

- Wybór: insert-phase

Odpowiedź użytkownika po przedstawieniu trzech opcji: "Dodaj fazę 1.1". Uzasadnienia nie podał.

Rozstrzygnięcie obejmuje wszystkie pozycje z sekcji "Zastane błędy większe" (5 podatności Rust, 15 ostrzeżeń `cargo audit`, 9 podatności npm): idą do osobnej fazy 1.1. Faza 1 jest kontynuowana. W planie 01-01 nie zmieniono żadnej zależności ani pliku lock.
