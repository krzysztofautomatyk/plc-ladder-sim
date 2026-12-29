//! A program run through the steps of a client.

use super::*;

// ---------------------------------------------------------------------------
// The test run
// ---------------------------------------------------------------------------

pub(crate) fn read(memory: &PlcMemory, a: &Address) -> Option<u16> {
    let bit = |on: bool| u16::from(on);
    match a.area {
        MemArea::Coil => memory.get_coil(a.index).map(bit).ok(),
        MemArea::Discrete => memory.get_discrete(a.index).map(bit).ok(),
        MemArea::MemoryBit => memory.get_memory_bit(a.index).map(bit).ok(),
        MemArea::Holding => memory.get_holding(a.index).ok(),
        MemArea::InputReg => memory.get_input_reg(a.index).ok(),
        MemArea::MemoryWord => memory.get_memory_word(a.index).ok(),
        MemArea::Constant => None,
    }
}

/// Runs the checked program through the scenario. It blocks for as long as the
/// computation takes, `TEST_TIME` at most.
pub fn run_scenario(checked: &Checked, scenario: &Scenario) -> Result<Value, Finding> {
    let wrong = |at: String, message: String| Finding { at, message };
    let program = checked
        .compiled
        .clone()
        .ok_or_else(|| wrong("program".into(), "there is no program to run".into()))?;
    let cycle = scenario.cycle_ms.unwrap_or(20);
    if !(5..=100).contains(&cycle) {
        return Err(wrong("cycleMs".into(), "must be 5 to 100".into()));
    }
    if scenario.steps.is_empty() || scenario.steps.len() > MAX_STEPS {
        return Err(wrong("steps".into(), format!("1 to {MAX_STEPS} steps")));
    }
    if scenario.watch.len() > MAX_WATCH {
        return Err(wrong(
            "watch".into(),
            format!("at most {MAX_WATCH} addresses"),
        ));
    }
    let scans: u64 = scenario
        .steps
        .iter()
        .map(|s| u64::from(s.run_ms.div_ceil(cycle).max(1)))
        .sum();
    if scans > u64::from(MAX_SCANS) {
        let text =
            format!("{scans} scans are too many (at most {MAX_SCANS}); use a longer cycleMs");
        return Err(wrong("steps".into(), text));
    }
    let look_up = |at: String, texts: Vec<&String>| -> Result<Vec<(String, Address)>, Finding> {
        texts
            .into_iter()
            .map(|text| match value_address(checked, text) {
                Ok(a) if read(&PlcMemory::new(), &a).is_some() => Ok((text.clone(), a)),
                Ok(a) => Err(format!("{} does not exist", format_address(&a))),
                Err(message) => Err(message),
            })
            .collect::<Result<_, _>>()
            .map_err(|message| wrong(at, message))
    };
    let watch = look_up("watch".into(), scenario.watch.iter().collect())?;
    let mut steps = Vec::new();
    for (i, step) in scenario.steps.iter().enumerate() {
        let mut sides = Vec::new();
        for (side, values) in [("set", &step.set), ("expect", &step.expect)] {
            let at = format!("steps[{i}].{side}");
            if values.len() > MAX_VALUES {
                return Err(wrong(at, format!("at most {MAX_VALUES} values")));
            }
            let mut found = Vec::new();
            for (text, a) in look_up(at.clone(), values.keys().collect())? {
                let value = values.get(&text).unwrap_or(&Value::Null);
                let word = to_word(a.area, value).map_err(|m| {
                    wrong(at.clone(), format!("{}: {m}", clean_text(&text, MAX_NAME)))
                })?;
                found.push((text, a, word));
            }
            sides.push(found);
        }
        steps.push((sides.remove(0), sides.remove(0), step.run_ms));
    }

    let mut run = OfflineRun::new(program);
    for seed in &checked.seeds {
        run.put(seed.area, seed.index, seed.value);
    }
    let started = Instant::now();
    let bits: Vec<&(String, Address)> = watch
        .iter()
        .filter(|(_, a)| {
            is_bit_area(a.area) || {
                let name = format_address(a);
                name.starts_with(['T', 'C']) && !name.contains('V')
            }
        })
        .collect();
    let mut last: Vec<Option<u16>> = bits.iter().map(|(_, a)| read(run.memory(), a)).collect();
    let (mut now, mut passed) = (0u64, true);
    let (mut results, mut changes) = (Vec::new(), Vec::new());
    for (i, (set, expect, run_ms)) in steps.iter().enumerate() {
        for (_, a, value) in set {
            run.put(a.area, a.index, *value);
        }
        for _ in 0..run_ms.div_ceil(cycle).max(1) {
            if started.elapsed() > TEST_TIME {
                return Err(wrong(
                    format!("steps[{i}]"),
                    "the test took too long".into(),
                ));
            }
            now += u64::from(cycle);
            if let Err(e) = run.scan(cycle) {
                let reason = match e {
                    ScanError::ArithmeticOverflow => {
                        "a result does not fit the number type of its box; a plain word cannot be below 0 or above 65535".to_string()
                    }
                    other => other.to_string(),
                };
                return Ok(json!({
                    "passed": false,
                    "fault": {"step": i, "atMs": now, "reason": reason},
                    "steps": results,
                    "changes": changes,
                }));
            }
            for ((name, a), last) in bits.iter().zip(&mut last) {
                let value = read(run.memory(), a);
                if value != *last {
                    *last = value;
                    if changes.len() < MAX_CHANGES {
                        changes.push(json!({"atMs": now, "name": name, "value": value}));
                    }
                }
            }
        }
        let failed: Vec<Value> = expect
            .iter()
            .filter_map(|(name, a, wanted)| {
                let seen = read(run.memory(), a);
                (seen != Some(*wanted))
                    .then(|| json!({"name": name, "expected": wanted, "actual": seen}))
            })
            .collect();
        passed &= failed.is_empty();
        let watched: serde_json::Map<String, Value> = watch
            .iter()
            .map(|(name, a)| (name.clone(), json!(read(run.memory(), a))))
            .collect();
        results.push(json!({
            "step": i, "atMs": now, "passed": failed.is_empty(), "failed": failed, "watch": watched,
        }));
    }
    Ok(json!({"passed": passed, "fault": null, "steps": results, "changes": changes}))
}
