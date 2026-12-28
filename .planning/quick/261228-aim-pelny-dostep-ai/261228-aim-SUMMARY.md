---
status: complete
---
# Pełny dostęp AI przez MCP i eksport programu dla AI

Zadanie zlecone bezpośrednio przez użytkownika (2026-12-28).

## Zmiany

- **MCP:** 7 narzędzi odczytu i testu dla `engineer`, 8 narzędzi zmieniających tylko dla `operator`
  (`industrial_mcp/tools.rs`, `desk.rs`, `operate.rs`). Istniejący klienci nie dostali nowych praw do zmian.
- **Test na kopii:** `s7/trial.rs`, osobny CPU i czas wirtualny.
- **Wartości startowe:** `tia/starts.rs`; zmiana to nowy import, okno przejmuje go w `src/features/mcp/follow.ts`.
- **Eksport dla AI:** `tia/document.rs`, `tia/readable.rs`, `src/features/export/`.

## Ograniczenia

- Wartości zmiennych własnych bloku (`#nazwa`) nie są dostępne przez MCP.
- Wartość startowa w tablicy wewnątrz tablicy jest odrzucana z komunikatem.
- Duży projekt nie mieści się w jednej rozmowie z AI: zostaje eksport pojedynczego bloku.
