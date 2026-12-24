---
phase: 01-punkt-odniesienia-i-awarie-silnika
plan: 03
subsystem: testing
tags: [rust, scan-engine, fuzz, clippy, panic-safety]

requires:
  - phase: 01-punkt-odniesienia-i-awarie-silnika
    provides: ScanEvents i testy FAULT z planu 01-02
provides:
  - Fuzz ścieżki skanu obejmujący 18 rodzajów elementów LAD, z asercją pokrycia
  - Testy adresów i indeksów spoza zakresu oraz zepsutego bytecode
  - Poziom deny dla unwrap_used, expect_used i indexing_slicing w engine.rs, memory.rs i compiler.rs
affects: [faza 2]

requirements-completed: [ERR-02]

key-files:
  created: []
  modified:
    - src-tauri/src/plc/engine.rs
    - src-tauri/src/plc/memory.rs
    - src-tauri/src/plc/compiler.rs

key-decisions:
  - "Linty na poziomie deny na module, z jednym wyjątkiem na mod tests; Cargo.toml i CI bez zmian"
---

# Phase 1 Plan 3: brak paniki w ścieżce skanu

**Fuzz obejmuje wszystkie rodzaje elementów LAD, a clippy odrzuca `unwrap`, `expect` i indeksowanie w kodzie ścieżki skanu.**

## Jak powstał ten zapis

Executor zacommitował trzy zadania i przerwał pracę na tygodniowym limicie API przed napisaniem SUMMARY. Ten plik napisał orkiestrator na podstawie diffu i własnych przebiegów. Obserwacje executora z przebiegu zadań (np. wyniki pośrednie) nie są znane.

## Commits

1. `6ec159b` test(01-03): fuzz all ladder element kinds and assert coverage
2. `515d992` test(01-03): cover out-of-range addresses and malformed bytecode
3. `0f165b3` chore(01-03): deny unwrap, expect and indexing in scan path modules

W kodzie produkcyjnym doszły tylko atrybuty lintów. Testy nie wykryły paniki, która wymagałaby zmiany ścieżki skanu.

## Próby kontrolne (tymczasowe zmiany, wszystkie cofnięte)

| Zmiana | Wynik |
|---|---|
| `unwrap()` w `engine.rs` | clippy: `unwrap_used` |
| `expect()` w `memory.rs` | clippy: `expect_used` |
| `v[0]` w `compiler.rs` | clippy: `indexing_slicing` |
| RTO wyłączone z generatora fuzza | FAILED: `Rto never ran in a program whose scans all succeeded` |

## Sześć kontroli z AGENTS.md

| Komenda | Kod wyjścia | Wynik |
|---|---|---|
| `npm run build` | 0 | OK |
| `npm run test` | 0 | 104 testy (przed zmianami 104) |
| `npm run check` | 0 | 0 błędów, 0 ostrzeżeń |
| `cargo fmt --all -- --check` | 0 | OK |
| `cargo clippy --all-targets --all-features -- -D warnings` | 0 | OK |
| `cargo test --all-features` | 0 | 86 testów (przed zmianami 72) |

Żaden test z `engine.rs` obecny w `64820c2` nie zniknął. `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, `.github/`, `package.json` i `package-lock.json` są identyczne jak w `64820c2`.

## Ograniczenia

- Fuzz jest próbą, a nie dowodem dla wszystkich programów.
- Linty nie wykrywają wszystkich źródeł paniki (np. dzielenia przez zero ani `panic!`).

## Self-Check: PASSED
