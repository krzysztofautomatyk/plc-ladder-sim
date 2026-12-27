---
phase: quick-261227-3vi
plan: 01
status: complete
completed: 2026-12-27
tags: [windows, build, testing]
requirements: [QUICK-261227-3vi]
key-files:
  modified:
    - src-tauri/build.rs
    - src-tauri/src/lib.rs
    - docs/SETUP.md
commits: 1
---

# Quick Task 261227-3vi: Testy Rust na Windows bez ręcznych kroków

## Co zrobione (`2417638`)

- `build.rs` dodaje na Windows MSVC `OUT_DIR` do ścieżek wyszukiwania linkera. `tauri-build` zapisuje tam `resource.lib` z manifestem aplikacji.
- `lib.rs` pod `cfg(test)` dołącza ten plik, więc trafia on tylko do programu z testami biblioteki. Aplikacja dostaje przy linkowaniu jedną ścieżkę wyszukiwania więcej, bez nowych danych wejściowych.
- Bez nowej zależności, bez `unsafe`, bez zmian poza Windows MSVC.

## Sprawdzone na Windows 11, rustc 1.96.0

| | przed (`8c8993f`) | po |
|---|---|---|
| `cargo test --all-features` | 0xc0000139 | 296/296 |
| Manifesty w exe z `npx tauri build --debug --no-bundle` | 1 | 1 |
| Zasoby exe (manifest, wersja, ikony), SHA-256 | — | identyczne |

- clippy `-D warnings` i fmt przechodzą.
- Aplikacja uruchomiona z osobnym identyfikatorem (`com.plc-ladder-sim.verify`): okno odpowiada, ładuje comctl32 6.0 z WinSxS, zamyka się normalnie. Dziennik audytu użytkownika bez zmian, katalogi próbne usunięte.

## Ograniczenia

- Rozwiązanie polega na nazwie `resource.lib`, którą nadaje `tauri-build`. Gdyby się zmieniła, linkowanie testów na Windows zgłosi brak pliku; aplikacja zbuduje się dalej.
- Przyszły plik w `src-tauri/tests/` będzie potrzebował manifestu osobno (dziś takich nie ma).

## Nie sprawdzone

- macOS, Linux i Rust 1.88: nie uruchamiane tutaj. Dodany kod jest tam wyłączony warunkami `target_os` i `target_env`.
- Build release i cel `windows-gnu`.

## Odstępstwa

- Bez subagentów planner i executor, jak w poprzednich zadaniach quick.
