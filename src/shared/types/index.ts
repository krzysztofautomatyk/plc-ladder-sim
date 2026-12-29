/**
 * Types that cross the border to Rust, one file per area.
 *
 * They mirror the structs of the backend: a field that changes there changes
 * here too. The two largest areas have modules of their own that this one does
 * not hand on: `mirror.ts` (a read project of TIA Portal) and `s7.ts` with
 * `plant.ts` (the simulated CPU).
 */
export * from "./ladder";
export * from "./engine";
export * from "./project";
export * from "./watch";
export * from "./modbus";
export * from "./audit";
export * from "./mcp";
export * from "./tia";
export * from "./app";
