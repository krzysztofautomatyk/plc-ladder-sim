# Rules of LAD, without a window

Pure functions over the types in `../types/ladder.ts`. Nothing here reads the store, so every file has a test beside it.

| File | What it knows |
| --- | --- |
| `elements/<name>/` | one instruction: `definition.ts` (factory, labels, help), `glyph.svelte` (only the picture), `index.ts` |
| `elements/_shared/registry.ts` | the list of all instructions and their order in the palette |
| `address/` | writing, reading, finding, replacing and shifting addresses, in the notation of the simulator and of Siemens |
| `elementFields.ts`, `fieldTyping.ts` | what a person can type into an instruction, and what a field accepts |
| `numberTypes.ts` | INT, DINT, REAL and plain words; the counterpart of `src-tauri/src/plc/compiler/numbers.rs` |
| `instanceNumbers.ts` | numbers of timers and counters |
| `ladderEdit.ts`, `ladderPlace.ts`, `ladderMove.ts`, `move/` | changing a network; always a new array, never the old one |
| `ladderClipboard.ts`, `shiftedCopies.ts`, `templates.ts` | copies, copies on the next addresses, ready networks |
| `ladderLint.ts` | faults that the compiler would refuse, found while editing |
| `whyOff.ts` | why the power does not reach an element; mirrors the scan |
| `simulation.ts`, `memoryRead.ts` | values of a running program |

A coil stands only on the output rail. NO and NC are two instructions, not one with a flag.
