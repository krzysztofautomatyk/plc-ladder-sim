//! Sizes of the areas and where timers and counters show their values.

/// Default process-image sizes (IEC-style addressable ranges).
pub const COIL_COUNT: usize = 4096;

pub const DISCRETE_INPUT_COUNT: usize = 4096;

pub const HOLDING_REGISTER_COUNT: usize = 4096;

pub const INPUT_REGISTER_COUNT: usize = 1024;

/// Internal marker bits (M) — not on Modbus identity fallback; explicit map only.
pub const MEMORY_BIT_COUNT: usize = 4096;

/// Internal memory registers (MR) — not on Modbus identity fallback; explicit map only.
pub const MEMORY_WORD_COUNT: usize = 4096;

/// Compact snapshot sizes used by live UI events and `get_memory_snapshot(compact)`.
/// Must cover demo R40–R42, water-tank R100–R127, watch panel, and default I/Q alloc.
pub const COMPACT_BIT_COUNT: usize = 256;

/// Holding words in UI snapshots (R0…R255) — MOVE/math/cmp live values need this range.
pub const COMPACT_WORD_COUNT: usize = 256;

/// Input registers in compact snapshots (diagnostics IR0–5 + headroom).
pub const COMPACT_INPUT_REG_COUNT: usize = 32;

/// Holding base for timer ET/Q pairs: `HR[TIMER_HR_BASE + 2*n] = ET`, `+1 = Q`.
/// Placed above the default user R allocation (data16=1024) so T does not stomp R0…
pub const TIMER_HR_BASE: u16 = 2048;

/// Holding base for counter CV/Q pairs: `HR[COUNTER_HR_BASE + 2*n] = CV`, `+1 = Q`.
/// Disjoint from the timer bank (max T/C index 255 → 512 words each).
pub const COUNTER_HR_BASE: u16 = 3072;

/// Registers of the timers and counters, with the gap between them.
pub const BLOCK_BANK: std::ops::Range<u16> = TIMER_HR_BASE..COUNTER_HR_BASE + 512;

/// Max timer/counter instance indices (matches memconfig TIMER_MAX / COUNTER_MAX).
pub const TIMER_INSTANCE_COUNT: usize = 256;

pub const COUNTER_INSTANCE_COUNT: usize = 256;
