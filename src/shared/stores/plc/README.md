# The store of the ladder simulator

`../plc.svelte.ts` exports one object, `plc`. Its class is built in layers. A layer extends the one above it in this
table and uses nothing below, so a method is looked for by its subject:

| Layer | Subject |
| --- | --- |
| `state.svelte.ts` | all reactive fields |
| `graph.svelte.ts` | programs of the project, the open one |
| `runtime.svelte.ts` | start, stop, scans, faults, loading a program |
| `audit.svelte.ts` | audit trail and banners |
| `values.svelte.ts` | written and forced values |
| `services.svelte.ts` | tags, Modbus, logs, size of the memory |
| `programs.svelte.ts` | adding and calling programs, selected network, labels |
| `rungs.svelte.ts` | networks and elements |
| `watch.svelte.ts` | Watch tables and their panel |
| `watchItems.svelte.ts` | rows and colours of the tables |
| `catalog.svelte.ts` | list of projects, saving |
| `loading.svelte.ts` | a whole project into the simulator, exports |
| `workspace.svelte.ts` | opening, creating, copying and closing projects |
| `store.svelte.ts` | the top: start and end |

`helpers.ts` has constants and small functions for all layers. New state goes into `state.svelte.ts`; a new subject gets
a layer of its own, and only if several features need it. Otherwise it is a store in the feature.
