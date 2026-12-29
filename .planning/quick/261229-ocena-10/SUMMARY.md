---
status: complete
date: 2026-12-29
---

# Naprawy po ocenie ekspertów

| Obszar | Zmiana | Gdzie |
| --- | --- | --- |
| Modbus | całe żądanie między skanami, zakres i liczba rejestrów, 32 klientów, bezczynność 15 min | `plc/modbus/`, `plc/memory.rs`, `plc/frame_guard.rs` |
| Symulator S7 | timery przy odczycie, OB cykliczne z przesunięciem, S7-1200, uwaga o zawężaniu typu | `s7/` |
| Ćwiczenia | 27, STOP rozwierny, wejścia w stanie spoczynku | `src/features/exercises/` |
| Okno | start z ćwiczeniem, komunikaty, wąskie okno, powiększenie, grubość linii, czytnik, klawiatura, błąd widoku | `src/app/shell/`, `src/shared/stores/{messages,zoom}.svelte.ts` |
| Wsparcie | dziennik na dysku, awarie, pakiet ZIP, użycie `.bak`, podział dziennika audytu | `support.rs`, `storage.rs`, `audit.rs` |
| Administrator | `policy.json`: aktualizacje, MCP, GitHub | `policy.rs` |
| Wydania | sprawdzenia przed budowaniem, klucz tylko przy pakowaniu, SBOM, instalator offline, stały kompilator | `scripts/`, `rust-toolchain.toml` |
| Zależności | `rfd` 0.18, `keyring-core` ze sklepami systemów zamiast `keyring` | `src-tauri/Cargo.toml` |
| Dokumenty | podręcznik PL i EN, ograniczenia, wsparcie, wdrożenie, prywatność, zgłaszanie luk | `docs/`, `SECURITY.md` |

Sprawdzone: `npm run verify` na macOS, testy Rust na Linuksie, clippy dla Windows. Nieuruchomione: Windows, TIA Portal, PLCSIM, instalatory.
Kroki: [`docs/WINDOWS_HANDOFF.md`](../../../docs/WINDOWS_HANDOFF.md).
