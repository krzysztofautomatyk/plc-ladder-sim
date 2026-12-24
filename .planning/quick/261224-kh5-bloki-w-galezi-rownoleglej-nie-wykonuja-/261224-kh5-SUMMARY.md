---
status: complete
quick_id: 261224-kh5
slug: bloki-w-galezi-rownoleglej-nie-wykonuja-
finding: CR-02
date: 2026-12-24
commits:
  - a27be08
  - 741f343
---

# Quick 261224-kh5: bloki w gałęzi równoległej bez zasilania (CR-02)

## Wynik

Gałąź równoległa startuje z zasilaniem, które doszło do grupy, a nie z lewej szyny
(`src-tauri/src/plc/engine.rs`, `execute_scan`).

- `OrBegin` zostawia zasilanie wchodzące, `OrAlt` przywraca je ze stosu.
- `OrAlt` bez `OrBegin` (uszkodzony bytecode) daje `false`.
- `OrEnd` nie mnoży już przez zasilanie wchodzące.

## Zmiany zachowania

- TON, RTO, CTU, CTD, MOVE i MATH w gałęzi nie działają bez zasilania grupy. DIV przez
  zero w takiej gałęzi nie powoduje już FAULT.
- CTU i CTD w gałęzi liczą zbocza zasilania wchodzącego (wcześniej widziały stałą 1).
- `Q` z TOF, RTO, CTU i CTD w gałęzi przechodzi za grupę także po zaniku zasilania
  wchodzącego, tak jak w zwykłej serii.
- Styki w gałęzi bez zasilania nie są w `active_elements`, więc UI nie rysuje zielonej
  linii za grupą.
- Wiodący blok `or_branches` działa jak dotąd (jest zasilany z lewej szyny).
- Format bytecode i hash programu bez zmian; nowe zachowanie dotyczy też
  zaimportowanych plików.

## Weryfikacja

- 8 nowych testów w `engine.rs`; na starym silniku 7 nie przechodziło (test wiodącego
  `or_branches` przechodził przed i po).
- `npm run build`, `npm run test` (172), `npm run check -- --fail-on-warnings` (0/0),
  `cargo fmt --all -- --check`, `cargo clippy --all-targets --all-features -- -D warnings`,
  `cargo test --all-features` (131): zielone.
- Okna aplikacji nie uruchamiałem.

## Nie ruszone

`01-REVIEW-DISPOSITION.md` nadal pokazuje CR-02 jako `open`.
