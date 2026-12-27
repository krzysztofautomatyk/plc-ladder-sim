---
phase: quick-261227-eng
plan: 01
status: complete
completed: 2026-12-27
requirements: [QUICK-261227-eng]
---

# Programowanie przez MCP

## Próba z Claude Code (Sonnet) w próbnej kopii aplikacji
- Przepompownia z dwiema pompami: 26 sieci, 34 tagi, 26 wierszy mapy, własny test 34 kroków, ok. 3 min. Zbudowana przed poprawkami z przeglądu, nie została wgrana.
- Mieszalnik: propozycja P1 odrzucona z uwagą, Claude odczytał uwagę i złożył P2 (24 sieci). P2 wgrana, uruchomiona, sprawdzone START, MAX i STOP na żywo, odczyt HR0..HR3 i HR10 surowym klientem Modbus, odmowa adresu spoza mapy i zapisu. Projekt cofnięty.

## Przegląd
Osobny agent: 14 uwag, wszystkie poprawione. Najważniejsze: propozycja podmieniana pod kursorem, ukryte przepuszczanie adresów, przyciski aktywne w trakcie wgrywania, stare wartości w pamięci, nieograniczona praca przy mapie, mylące nazwy tagów.

## Uwagi
- Gałąź `claude/sharp-darwin-4a9ebf` (cykl skanu na Windows) zmienia ten sam plik silnika; `OfflineRun` podaje czas skanu wprost i pasuje do niej, ale po połączeniu trzeba powtórzyć testy.
- Plan i wykonanie w głównej sesji, bez `gsd-quick` (nie jest dostępne).

## Benchmark po zmianach

`node scripts/mcp-bench.mjs`: wszystkie kontrole PASS, wynik w `bench.json`. Pomiar obejmuje odczyt tagów, nie narzędzia do programowania.
