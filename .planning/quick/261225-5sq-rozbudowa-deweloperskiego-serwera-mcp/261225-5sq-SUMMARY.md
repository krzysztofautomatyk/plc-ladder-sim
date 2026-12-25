---
phase: quick-261225-5sq
plan: 01
status: complete
completed: 2026-12-25
tags: [mcp, tauri, dev-tooling, testing]
requirements: [QUICK-261225-5sq]
key-files:
  created: []
  modified:
    - src-tauri/src/dev_mcp.rs
    - src-tauri/src/close_guard.rs
    - docs/SETUP.md
commits: 1
---

# Quick Task 261225-5sq: Rozbudowa deweloperskiego serwera MCP

Zlecone przez użytkownika w trakcie pracy: „w aplikacji jest mcp takze rozbuduj je i korzystaj z niego”.

## Co zrobione (`ab5efab`)

| Narzędzie | Co daje |
|-----------|---------|
| `window` | `state`, `close`, `minimize`, `restore`, `focus`, `resize` głównego okna |
| `menu` | `list` natywnego menu; `quit` woła to samo, co własna pozycja Quit |
| `logs` | ostatnie linie logu aplikacji |
| `plc_state` | stan silnika, FAULT, hash, załączone Q i stan Modbus wprost z backendu |

`ui_eval` bez zmian. Zabezpieczenia z 261224-alu bez zmian: tylko kompilacja deweloperska z funkcją `dev-mcp`, token, 127.0.0.1, odmowa `Origin`. Bez nowych zależności, zmian uprawnień i CSP.

## Testy

- RED: 4 z 17 testów modułu nie przeszły, na asercjach.
- GREEN: `cargo test --all-features` 175/175; clippy czysty z `dev-mcp` i bez niej.
- Na żywo: posłużyły do sprawdzenia zamykania okna (tabela w `261225-2q7-SUMMARY.md`), FAULT przy prawdziwym oknie 1024x700 oraz stanu liczników po podmianie programu w RUN.

## Odstępstwa

- RED i GREEN są w jednym commicie.

## Ograniczenia

- `menu quit` nie naciska pozycji menu ani ⌘Q; wymagałoby to `unsafe`, którego projekt zabrania.
- Brak zrzutu ekranu: Tauri nie ma takiego API.
