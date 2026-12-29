# Simulation setup and visualization of an S7 project

You prepare two things for the project that is open in the window. Both are saved with it, and the user edits all of it by hand afterwards.

- **plant**: signals that must be there so that the line starts, start buttons, machines that answer the program, the signals the user operates, and a checklist why the line does not start.
- **hmi**: a simple 2D picture of the line, made of SVG symbols that react to conditions.

Read with `s7_get_scene` (part `overview`, then `entries` with `list`), write with `s7_save_scene`: pass the `revision` you have read as `base`. Send small steps of up to 100 entries; every answer gives the next revision. `put` replaces every entry with the same key and appends new ones; `remove` takes keys. `SCENE_CHANGED`: the user or another client was faster, read again. `problems` in the answer are saved anyway; correct them. A change of machines restarts the plant around the running CPU, a change of texts, controls or pictures does not.

Conditions are SCL: `"DB".run AND NOT "Tag"`, `"DB".speed > 100`. No function calls.

## Finding the signals

1. `s7_get_status`: notes name blocks without code. `s7_list_items`, hardware: what is there.
2. Find the goal, the run command of the first drive. Go backwards with `s7_find what=uses` (places with W) and `s7_read_item` until every branch ends at a signal that the program does not write.
3. Say where each one comes from (`origin`): `contact`, `plc` (another PLC), `hmi` (only a panel writes it), `safety` (output of a safety block without code), `device`, `parameter`. Feedback of a device is no constant: write a `links` entry or a drive.
4. Take the polarity from the network, not from the name. A closed contact at rest needs TRUE.
5. If the program writes the variable, do not put it into `initial`: it is overwritten in every scan. Go to its source.
6. Buttons go to `start` and `controls`. A rising edge needs a pulse, never a constant TRUE.
7. Write `ready` in the order of a search: supply, safety, release from outside, mode, no fault, start, running.
8. Save, then `s7_test_program` with `from: "start_values"`, a step with `launch: true` and a run longer than the longest `withinMs`. Only `lineRuns: true` in the answer says that the line runs; `passed` is about your `expect` alone, and `lineRuns: null` means not started, no conditions in `plant.ready`, or not enough time. `notReady` names the signals that are missing: `due: false` still has time, `choice: true` is one of several ways. Correct one cause and repeat. Never force the goal.
9. Counter-test: set an important release to FALSE; the line must stop. Remove entries that change nothing.
10. `assumed: true` for all that the code does not prove. Whatever replaces a safety block without code gets `origin: "safety"`, `assumed: true` and a `note` with the name of the block.
11. Tell the user the number of assumptions, every one about safety by name, and what was not tested. The simulation proves nothing about the safety function.

## plant

| List | Entry |
|---|---|
| `plant.initial` | `{to, value, label, group, origin, assumed, note}` value from the beginning, also after every restart |
| `plant.start` | `{to, at, hold, label}` buttons that `launch` presses, ms after the start |
| `plant.links` | `{to, when, start?, edge?: "rise"/"fall", onMs?, offMs?, label?, note?}` a signal follows a condition |
| `plant.drives` | `{name, input, output, controlWord, setpointWord, actuals: ["status","speed","current","torque","power","fault","alarm",""], reference, highest, lowest, up, down, metresPerTurn, released, power, safety: {input, output}}` SINAMICS G120; first bytes of its telegram |
| `plant.pulses` | `{to, drive, every}` a pulse every so many metres |
| `plant.tracks` | `{name, length, drive or speed, stops: [{at, open}], sensors: [{to, from, until, inverted}], exits: [{to, when}]}` metres |
| `plant.carriers` | `{name, track, at}` |
| `plant.controls` | `{to, label, group, mode: "switch"/"button"/"value", inverted, unit, note}` what the user operates; `inverted` is a button that opens |
| `plant.ready` | `{label, when, hint, group, withinMs}` 0: before the start; else so many ms after it |
| `plant.sets` | `{id, name, note, values: [{to, value, note, origin, assumed}]}` values that one button writes together |

A set is for a button "Set variables" on the drawing: an item with `action: {do: "apply", to: "<id of the set>"}`. At most 20 sets with 100 values each. One click writes all values or, if one of them is missing, forced or does not fit, none. They are written once and not held: what the program or a `links` entry writes comes back in the next scan, so set its source instead. No pulses and no start buttons in a set; they belong to `start` and `controls`. Say in `note` why each variable gets its value; `origin: "safety"` for all that stands in for safety. Your set is a proposal (`proposed`): the user approves it in the window before the button works, and an approved set cannot be changed or removed by you. Try the values with `s7_test_program` first.

`settings`: `plantName`, `spacing` (room of a carrier, metres), `hmiName`.

## hmi

A screen first, then its items (with `screen`). Coordinates are pixels of the screen, for example 1600 × 900. Keep it schematic: one overview of the whole line, one screen per area if it gets crowded.

- `hmi.screens`: `{id, name, width, height, back}`
- `hmi.items`: `{id, kind, x, y, w?, h?, turn?, name?, rules?, action?}` and by kind
  - `symbol`: `use` (id of a symbol), `with: {on: "\"DB\".run"}` for its parameters, `drive` (name in `plant.drives`), `label`
  - `text`: `text`, `size`, `color`, `align: "start"/"middle"/"end"`
  - `value`: `value` (a variable, or `@speed` with `drive`), `unit`, `decimals`, `size`, `color`
  - `track`: `track` (name in `plant.tracks`), `points: [[x,y],...]`, `width`. Its stops, sensors and carriers are drawn by themselves
  - `signals`: a group of signals, see the end of this guide
- `action`: `{do: "hold"/"toggle"/"set"/"screen"/"launch"/"apply", to, value}`; hold is a button, `value: "FALSE"` for one that opens
- `rules`: `[{layer, when, fill, stroke, opacity, hide, blink, turn, dx, dy, text}]` while `when` holds, the layer (id inside the SVG; empty: the whole item) looks different. Later rules win.
- `hmi.symbols`: `{id, name, w, h, svg, params: ["on"], rules}` your own symbol; `{on}` in a rule is what the item gives in `with`. A symbol with the id of a built-in one replaces it in this project. Plain SVG only: shapes, groups, text, gradients; give an `id` to every part that reacts. No script, style, image, use or links. Colours as `#rrggbb`.

With `drive`, rules may be `@run`, `@ready`, `@fault` or `@dead` alone. `motor`, `pump` and `belt` have these rules already: `{"id":"m1","kind":"symbol","use":"motor","drive":"M1","x":40,"y":80,"label":"M1"}`.

## All signals on the drawing

`part: "signals"` lists every input and output, one JSON per line: `name`, `second` (the other channel of the same device), `address`, `comment`, `shape` (`input`, `output`, `value`, `net`), `device`, `module`, `unit`, `onDrawing`, and

- `safety`: `config` means its module is a fail-safe one in the hardware; `name` means that only its name or comment says so. Never present `name` as proven.
- `what`: `estop`, `rope`, `enabling`, `curtain`, `bypass`, `gate`, `sto`, `power`, `status`.

`filter` narrows it: `{query, device, unit, safety: "any"/"config"/"name"/"none", shape, unplaced, spare}`.

1. Start with `map: true` in `s7_save_scene`. It makes the screen `sygnaly` from the pictures of the operator panels: signals stand at the device that the panel shows, all others in a list by cabinet and station. It guesses no place. What is on a screen already stays where it is, so it can be used again after an import.
2. Better places that you know from comments, tracks or the user: groups with `fill` in a change of `hmi.items`, for example `{"list": "hmi.items", "screen": "s1", "fill": [{"id": "g1", "x": 300, "y": 120, "label": "Conveyor 3", "from": {"unit": "03M1", "unplaced": true}}]}`. 1 to 64 signals for each group, 2000 on a screen; a mark takes 24 pixels.
3. Or an item of kind `signals`: `{id, x, y, label, columns, signals: [{to, second?, label?}]}`. A device with two channels is one entry.
4. `signalsWithoutPlace` in the answer has to reach 0, or tell the user which ones are left and why.

Every group you make is a proposal (`proposed`) until the user approves it in the window. Groups that the user has approved cannot be changed or removed, and `confirmed` of a signal belongs to the user alone. The drawing is a model: never call anything on it safe.
