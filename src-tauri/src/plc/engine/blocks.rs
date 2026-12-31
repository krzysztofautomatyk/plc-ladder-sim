//! Timers and counters: their state and one step of each.

use super::*;

/// Internal timer instance state (ET in ms, previous IN, Q).
#[derive(Debug, Clone, Default)]
pub(super) struct TimerState {
    /// Element id of the block this state belongs to.
    pub(super) owner: String,
    pub(super) et_ms: u32,
    pub(super) prev_in: bool,
    pub(super) q: bool,
}

/// Counter state: CV + edge detect on CU/CD.
#[derive(Debug, Clone, Default)]
pub(super) struct CounterState {
    /// Element id of the block this state belongs to.
    pub(super) owner: String,
    /// Below zero as well, see [`counted`]. Its register has the same 16 bits.
    pub(super) cv: i32,
    pub(super) prev_cu: bool,
    /// Only CTUD has a second clock.
    pub(super) prev_cd: bool,
    pub(super) q: bool,
}

impl TimerState {
    /// TP. An edge starts the pulse, another one during it does nothing; ET stays
    /// at the preset until IN is gone.
    pub(super) fn pulse(&mut self, input: bool, preset_ms: u32, elapsed_ms: u32) {
        if self.q {
            self.et_ms = self.et_ms.saturating_add(elapsed_ms);
            if self.et_ms >= preset_ms {
                self.et_ms = preset_ms;
                self.q = false;
            }
        } else if input && !self.prev_in && self.et_ms == 0 {
            // As with TON, the time before the edge does not count.
            self.q = preset_ms > 0;
        }
        if !self.q && !input {
            self.et_ms = 0;
        }
        self.prev_in = input;
    }
}

/// One step of a counter. It stops at the ends of its type as in S7: an INT, or a
/// number without a sign where the preset does not fit an INT.
pub(super) fn counted(cv: i32, step: i32, preset: u16) -> i32 {
    let (least, most) = match i16::try_from(preset) {
        Ok(_) => (i16::MIN.into(), i16::MAX.into()),
        Err(_) => (0, u16::MAX.into()),
    };
    cv.saturating_add(step).clamp(least, most)
}

impl CounterState {
    /// CTUD. Reset goes before load, and load before counting; edges of both
    /// clocks in one scan cancel out.
    pub(super) fn up_and_down(
        &mut self,
        preset: u16,
        up: bool,
        down: bool,
        reset: bool,
        load: bool,
    ) {
        let (rise_up, rise_down) = (up && !self.prev_cu, down && !self.prev_cd);
        if reset {
            self.cv = 0;
        } else if load {
            self.cv = preset.into();
        } else if rise_up && !rise_down {
            self.cv = counted(self.cv, 1, preset);
        } else if rise_down && !rise_up {
            self.cv = counted(self.cv, -1, preset);
        }
        self.q = self.cv >= i32::from(preset);
        self.prev_cu = up;
        self.prev_cd = down;
    }
}

/// What the blocks and edge contacts of a run remember from scan to scan.
#[derive(Debug, Clone, Default)]
pub(super) struct BlockStates {
    pub(super) timers: HashMap<u16, TimerState>,
    pub(super) counters: HashMap<u16, CounterState>,
    pub(super) edges: EdgeStates,
}

pub(super) type BitOperand = (MemArea, u16, Option<u8>);

/// Number, element id and done address of a timer instruction.
pub(super) fn timer_block(instr: &Instruction) -> Option<(u16, &str, Option<BitOperand>)> {
    match instr {
        Instruction::Ton {
            timer_index: index,
            element_id,
            done,
            ..
        }
        | Instruction::Tof {
            timer_index: index,
            element_id,
            done,
            ..
        }
        | Instruction::Tp {
            timer_index: index,
            element_id,
            done,
            ..
        }
        | Instruction::Rto {
            timer_index: index,
            element_id,
            done,
            ..
        } => Some((*index, element_id, *done)),
        _ => None,
    }
}

/// Number, element id and done address of a counter instruction.
pub(super) fn counter_block(instr: &Instruction) -> Option<(u16, &str, Option<BitOperand>)> {
    match instr {
        Instruction::Ctu {
            counter_index: index,
            element_id,
            done,
            ..
        }
        | Instruction::Ctud {
            counter_index: index,
            element_id,
            done,
            ..
        }
        | Instruction::Ctd {
            counter_index: index,
            element_id,
            done,
            ..
        } => Some((*index, element_id, *done)),
        _ => None,
    }
}
