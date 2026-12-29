---
status: complete
date: 2026-12-29
release: 1.14.0
---

# Etapy 1, 2, 3, 5 i 6 planu ulepszeń

- **UI:** jedno menu kontekstowe (`src/shared/components/ContextMenu.svelte`), wyrównane i mieszczące się w oknie; polski i angielski.
- **Dane:** zapisy przez `src-tauri/src/storage.rs` (stara albo nowa treść, kopia zapasowa).
- **Symulacja:** poprawione timery i liczniki, `docs/COMPATIBILITY.md`; TP, CTUD, CONV oraz INT, DINT i REAL.
- **Nauka:** przykład S7 „Linia pakowania” (`src-tauri/src/s7/example.rs`), 10 ćwiczeń z oceną (`src-tauri/src/plc/exercise.rs`).
- **Struktura:** żaden plik źródłowy ponad 600 wierszy, mapa w `docs/STRUCTURE.md`, `npm run structure` pilnuje długości,
  kierunku importów, mapy i ścieżek w dokumentacji.

Usunięte: `src/features/watch/WatchPanel.svelte` (nieużywany), `src-tauri/src/plc/water_tank_compile_test.rs` (sam komentarz).

Nie sprawdzono: porównania z PLCSIM, kompilacji podzielonego mostka TIA na Windows (treść po złożeniu jest bajt w bajt ta sama).
Ograniczenia: tabele Watch pokazują REAL jako słowa; CTUD, CONV, DINT i REAL nie przechodzą do TIA Portal; komunikaty z Rust są po angielsku.
