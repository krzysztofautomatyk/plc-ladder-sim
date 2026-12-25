---
phase: 02-zerowanie-q-przy-fault-i-stop
reviewed: 2026-12-25T03:45:00Z
depth: deep
files_reviewed: 17
files_reviewed_list:
  - src-tauri/src/plc/engine.rs
  - src-tauri/src/plc/compiler.rs
  - src-tauri/src/plc/memory.rs
  - src-tauri/src/plc/modbus.rs
  - src-tauri/src/close_guard.rs
  - src-tauri/src/lib.rs
  - src-tauri/src/commands.rs
  - src-tauri/src/dev_mcp.rs
  - src/app/App.svelte
  - src/app/closeGuard.ts
  - src/shared/lib/api.ts
  - src/shared/stores/plc.svelte.ts
  - src/features/modbus/modbusDraft.svelte.ts
  - src/features/symbols/SymbolTableView.svelte
  - src/features/memory/MemoryView.svelte
  - docs/ARCHITECTURE.md
  - docs/MODBUS.md
findings:
  critical: 0
  warning: 0
  info: 3
  total: 3
  necessity: 0
status: issues_found
---

# Faza 2: raport z przeglądu kodu

**Werdykt końcowy: GO** na `a05fc7b`. Po nim doszedł tylko test (`f3c13dc`), o który prosił recenzent.

Przegląd wykonali agenci, którzy nie pisali kodu, w trzech częściach. Liczby we frontmatter dotyczą tego, co nie zostało naprawione. Numery nadano tu od nowa, wspólnie dla trzech części.

| Część | Zakres | Werdykt | Wynik |
|-------|--------|---------|-------|
| A. Silnik i kompilator | `a9dc2fe..aad15e1`, `src-tauri/src` | GO | 1 ostrzeżenie, 2 info, wszystkie naprawione |
| B. Okno: ochrona niezapisanych edycji | do `ea8742e`, `src` | NO-GO | 1 krytyczne (obalone pomiarem), 1 ostrzeżenie (naprawione), 2 info |
| C. Zamykanie okna, MCP, poprawki po A i B | `ea8742e..1861344`, `b4e4659` | GO | 2 ostrzeżenia, 3 info |
| C. Ponownie | `1861344..a05fc7b` | GO | ostrzeżenia zamknięte, 1 info (naprawione) |

## Znaleziska

### Część A

- **WR-01, naprawione w `b4e4659`.** Nowy blok wstawiony w RUN dziedziczył ET, CV i Q usuniętego bloku o tym samym numerze.
- **IN-01, naprawione w `b4e4659`.** Komentarz przy `clear_coils` obiecywał spójność także klientom Modbus, a FC01 czyta Q bit po bicie.
- **IN-02, naprawione w `b4e4659`.** Żaden test nie wykrywał usunięcia kontroli `stop_flag` w `scan_step`.

### Część B

- **CR-01, obalone.** Zarzut: na macOS Export nie zapisuje pliku, a program jest uznany za zapisany. Pomiar w prawdziwym oknie Tauri (tryb dev i zbudowana aplikacja) pokazał, że plik powstaje i ma pełną treść. Klik był programowy, nie myszą.
- **WR-02, naprawione w `1861344`.** Export programu, który się nie kompiluje, oznaczał go jako zapisany, choć Import tego pliku nie przyjmie.
- **IN-03, przyjęte.** Zmiana wpisana w ciągu milisekund zapisu szkicu może zostać zastąpiona odpowiedzią backendu.
- **IN-04, naprawione.** Brakujący test treści liczonej przed `await` w `pushProgram`.

### Część C

- **WR-03, naprawione w `a05fc7b`.** Adres done w M lub R zachowywał wartość z poprzedniego uruchomienia i w pierwszym skanie mógł zatrzasnąć cewkę Set.
- **WR-04, naprawione w `a05fc7b`.** Stan usuniętego lub przenumerowanego bloku wracał razem z dawnym wyjściem.
- **IN-05, naprawione w `a05fc7b`.** Po wczytaniu programu zostawał wybór gałęzi, której już nie było.
- **IN-06, opisane jako ograniczenie.** Otwarte okno właściwości i wpisany, ale niezastosowany port Modbus nie liczą się jako niezapisane. Adres tagu naprawiono w `8642bab`.
- **IN-07, otwarte.** Podłączenia ochrony w `App.svelte` i `lib.rs` nie ma w testach automatycznych; działanie sprawdzono w prawdziwym oknie. To samo dotyczy `oninput` z `8642bab`.
- **IN-08, naprawione w `f3c13dc`.** Testy nie wykrywały dwóch błędnych wersji poprawki; nowy test wykrywa je dla timerów i liczników.

WR-01, WR-03 i WR-04 obejmują styk czytający stary bit T lub C, opisany w WR-07 przeglądu fazy 1. Z WR-07 zostaje to, że obraz numeru usuniętego z programu nie jest zerowany.

## Czego nie sprawdzono

Windows, Linux i CI (bez push), fizyczne skróty klawiszowe i mysz w oknie aplikacji.
