---
status: complete
date: 2026-12-29
---

# Osiem wad z oceny technicznej

| Wada | Naprawa | Test |
| --- | --- | --- |
| prędkość S7 | od 0,01 w górę, 0 bez zmian (`s7/sim.rs`) | `s7/tests/window.rs` |
| słowo bez tagu | `UInt`, a `Int` tylko obok liczby `Int`, z ostrzeżeniem (`tia/export/operands.rs`) | `tia/tests/round_trip.rs` |
| STL `+ L#` | cały akumulator (`s7/stl/`) | `s7/tests/languages.rs` |
| długie SCL | najwyżej 1000 operatorów w instrukcji (`s7/scl/parser.rs`) | `s7/tests/languages.rs` |
| liczniki | zakres INT, przy `PV` ponad 32767 zakres UINT (`plc/engine/blocks.rs`) | `plc/engine/tests/block_steps.rs`, `memoryRead.test.ts` |
| dwie aplikacje | blokada pliku przed pierwszym oknem (`one_instance.rs`) | w tym samym pliku |
| nowsza wersja projektu | odmowa otwarcia (`watchTables.ts`) | `watchTables.test.ts` |
| licencje | teksty bibliotek wewnątrz crate'ów (`scripts/licenses.mjs`) | `scripts/licenses.test.ts` |

Program, który liczył na zatrzymanie CTD albo CTUD na zerze, zachowa się teraz inaczej: jak w S7.
Nie sprawdzono na Windows ani w TIA Portal.
