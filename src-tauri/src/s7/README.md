# The simulated CPU of Siemens

Runs the blocks of an imported TIA Portal project. What it does and does not do is in `docs/S7_SIMULATOR.md`.

| Step | Modules |
| --- | --- |
| Reading a language | `scl.rs`, `graph.rs` (LAD, FBD), `stl.rs`, `seq.rs` (GRAPH) |
| Meaning of names and instructions | `lower.rs`, `types.rs`, `value.rs`, `lib.rs` (instructions of STEP 7) |
| The common code | `ir.rs`; `build.rs` makes a whole program |
| Running | `exec.rs` (watched blocks; `exec/carry.rs`: the state goes over to a changed program), `lean.rs` and `fast.rs` (all others), `mem.rs` |
| The CPU of the window | `sim.rs` with `sim/` (`chart.rs`: curves that every scan goes on with, `change.rs`: a changed program in RUN, `recorder.rs`: single scans around a trigger), `commands.rs` with `commands/trial.rs` (test scenarios), `find.rs` (variables by name), `trial.rs` (a copy to try things on) |
| Around the CPU | `plant.rs`, `drive.rs`, `scene.rs` (what a project may contain), `signals.rs`, `effects.rs` |
| Bundled project | `example.rs` |

Rules:

- A scan always ends and never panics.
- `exec` and `fast` do the same thing twice. The tests run every cycle both ways and compare the memory: change both.
- Time comes from the cycle, not from the clock, so equal inputs give equal results.
- Behaviour comes from the manuals of Siemens. What is not documented is not guessed but listed as a note.
