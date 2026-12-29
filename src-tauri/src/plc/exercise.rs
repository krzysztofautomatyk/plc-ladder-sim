//! Checks a program of a learner: it runs on a process image of its own, without a clock,
//! while a script moves the inputs and says what has to come out.
//!
//! The exercises are in `src/features/exercises/exercises.json`. The tests here run the
//! solution of every one of them, and see that a program with a network missing fails.

use super::compiler::{Address, CompiledProgram, MemArea, NumType};
use super::engine::OfflineRun;
use super::notation::parse_address;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Milliseconds of one scan.
const CYCLE_MS: u32 = 10;
const MAX_STEPS: usize = 200;
/// Ten minutes of the PLC; they pass in well under a second.
const MAX_MS: u32 = 600_000;

/// One move of the script. What else the file says about it is for the reader.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Step {
    /// Inputs and registers by address.
    pub set: BTreeMap<String, u16>,
    pub run_ms: u32,
    pub expect: Vec<Expected>,
    /// It has to be so in every scan of the step and not only at its end.
    pub always: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Expected {
    pub at: String,
    pub r#type: NumType,
    pub from: f64,
    pub to: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Verdict {
    pub passed: bool,
    /// The step that failed, or the number of steps.
    pub step: usize,
    pub at_ms: u32,
    /// The address with a wrong value, and that value.
    pub at: String,
    pub value: f64,
    /// Why the program stopped with a fault; empty without one.
    pub fault: String,
}

fn place(text: &str) -> Result<Address, String> {
    parse_address(text).ok_or_else(|| format!("BAD_EXERCISE: {text} is no address"))
}

fn word(run: &OfflineRun, a: &Address) -> Option<u16> {
    let memory = run.memory();
    let value = match a.area {
        MemArea::Coil => memory.get_coil(a.index).map(u16::from),
        MemArea::Discrete => memory.get_discrete(a.index).map(u16::from),
        MemArea::MemoryBit => memory.get_memory_bit(a.index).map(u16::from),
        MemArea::Holding => memory.get_holding(a.index),
        MemArea::InputReg => memory.get_input_reg(a.index),
        MemArea::MemoryWord => memory.get_memory_word(a.index),
        MemArea::Constant => return None,
    };
    value.ok()
}

/// `None` where the address is not in the memory.
fn number(run: &OfflineRun, a: &Address, data_type: NumType) -> Option<f64> {
    let first = word(run, a)?;
    let double = || {
        let mut next = a.clone();
        next.index = a.index.checked_add(1)?;
        Some(u32::from(first) << 16 | u32::from(word(run, &next)?))
    };
    Some(match data_type {
        NumType::Word => f64::from(first),
        NumType::Int => f64::from(first as i16),
        NumType::DInt => f64::from(double()? as i32),
        NumType::Real => f64::from(f32::from_bits(double()?)),
    })
}

/// Runs the program through the script and stops at the first thing that is wrong.
pub fn grade(program: CompiledProgram, steps: &[Step]) -> Result<Verdict, String> {
    let total = steps
        .iter()
        .try_fold(0u32, |sum, s| sum.checked_add(s.run_ms));
    if steps.is_empty() || steps.len() > MAX_STEPS || !total.is_some_and(|ms| ms <= MAX_MS) {
        return Err("BAD_EXERCISE: the script is empty or too long".into());
    }
    let mut run = OfflineRun::new(program);
    let mut now = 0;
    for (step, script) in steps.iter().enumerate() {
        for (text, value) in &script.set {
            let a = place(text)?;
            run.put(a.area, a.index, *value);
        }
        let wanted = script
            .expect
            .iter()
            .map(|e| Ok((e, place(&e.at)?)))
            .collect::<Result<Vec<_>, String>>()?;
        let scans = script.run_ms.div_ceil(CYCLE_MS).max(1);
        for scan in 1..=scans {
            now += CYCLE_MS;
            let wrong = |at: &str, value: f64, fault: String| Verdict {
                passed: false,
                step,
                at_ms: now,
                at: at.into(),
                value,
                fault,
            };
            if let Err(e) = run.scan(CYCLE_MS) {
                return Ok(wrong("", 0.0, e.to_string()));
            }
            if scan < scans && !script.always {
                continue;
            }
            for (expected, a) in &wanted {
                let value = number(&run, a, expected.r#type)
                    .ok_or_else(|| format!("BAD_EXERCISE: {} does not exist", expected.at))?;
                if !(expected.from..=expected.to).contains(&value) {
                    // JSON has no NaN.
                    let shown = if value.is_finite() { value } else { 0.0 };
                    return Ok(wrong(&expected.at, shown, String::new()));
                }
            }
        }
    }
    Ok(Verdict {
        passed: true,
        step: steps.len(),
        at_ms: now,
        at: String::new(),
        value: 0.0,
        fault: String::new(),
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests;
