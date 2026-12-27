# Phase 5: Zgodność

**Data:** 2026-12-27. Aplikacja: build debug z cechami `dev-mcp,industrial-mcp`, identyfikator `com.plc-ladder-sim.verify`, port 5035, program Water Tank w RUN. Konfiguracji globalnej klientów nie zmieniono; dane próbnej aplikacji i tokeny usunięto.

## Protokół

| Wersja | Zakres | Wynik | Dowód |
|---|---|---|---|
| 2026-07-28 | `server/discover`, `tools/list`, `tools/call`, odmowa, `ttlMs` 0, `cacheScope` private | PASS | `protocol_2026_07_28_without_handshake`; w działającej aplikacji surowe HTTP tylko dla `server/discover`, listy i odczytów |
| 2025-11-25 | `initialize`, `initialized`, `tools/list`, `tools/call`, odmowa | PASS | `protocol_2025_11_25_from_handshake_to_refusal`; w działającej aplikacji surowe HTTP tylko dla `initialize`, listy i odczytów |
| 2025-06-18 | ogłaszana | NOT RUN osobno | tylko lista wersji |
| nieznana wersja w nagłówku | odmowa 400 | PASS | `protocol_unknown_revision_is_refused_or_negotiated` |
| 2024-11-05 w `initialize` | serwer proponuje 2025-11-25 | PASS | jak wyżej |

## Klienci

Zadanie: `describe_tags`, odczyt `SIM_EN`, odczyt nieistniejącego tagu.

| Klient | Wersja | Wynik | Uwagi |
|---|---|---|---|
| Claude Code | 2.1.356 | PASS | `true`, `good`, `fresh`; `ACCESS_DENIED` |
| Codex CLI | 0.177.4 | PASS | `true`, `good`, `fresh`; `ACCESS_DENIED` |
| Gemini CLI | 0.51.0 | NOT RUN | klient wyłącza serwery w niezaufanym katalogu; zaufania nie nadawano |
| GitHub Copilot CLI | 1.0.77 | NOT RUN | serwery MCP innych firm blokuje polityka organizacji; nie obchodzono jej |
| Cursor | — | NOT RUN | brak klienta w wierszu poleceń |
| MCP Inspector | — | NOT RUN | niezainstalowany; nie pobierano |

Nie zapisywano, którą wersję protokołu wybrał każdy klient. Transport stdio nie istnieje w tym serwerze.
