---
status: complete
date: 2026-12-31
---
# Running S7 blocks look and react as in TIA Portal

- Asked for by the owner; judged by three experts (TIA Portal documentation, operation, drawing).
- `ladfbd/power.ts`: a contact shows its condition, a coil its current, a timer its output, a box ENO; grey is not executed.
- No TRUE/FALSE beside contacts and coils, no value under a constant, values in a frame above the operand.
- `sim7/click.ts`: a click turns a bit over, forces what the program writes, releases what is forced; a parameter means the variable of the caller.
- `Cpu::set_line` holds forces between networks and statements; blocks run the long way while something is forced.
- A constant in the LAD/FBD editor can be written decimal, hexadecimal or binary (`model/literal.ts`).
- A network of the editor stayed empty until it was clicked: `content-visibility: auto` left its drawing to WebKit. Replaced by `contain: content` in all five places (quicker as well); `look.test.ts` forbids it, the desktop test counts the drawn networks.
- Open: speed of a large program with a force was not measured.
