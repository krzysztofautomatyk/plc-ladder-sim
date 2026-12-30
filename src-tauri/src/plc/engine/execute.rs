//! One scan of the program: the interpreter of the bytecode.

use super::*;

/// The level that an edge contact saw in the scan before; `now` takes its place. A contact that
/// got another address in RUN begins like a new one: what it saw there says nothing here.
fn level_before(edges: &mut EdgeStates, element_id: &str, at: BitRef, now: bool) -> bool {
    edges
        .insert(element_id.to_owned(), (at, now))
        .is_some_and(|(address, level)| address == at && level)
}

impl PlcEngine {
    /// One pass over the program. `elapsed_ms` is the time the timers count.
    pub(super) fn execute_scan(
        &self,
        elapsed_ms: u32,
        timers: &mut HashMap<u16, TimerState>,
        counters: &mut HashMap<u16, CounterState>,
        edges: &mut EdgeStates,
    ) -> Result<ScanTickEvent, ScanError> {
        let start = Instant::now();
        let program = self.program.read();
        let Some(prog) = program.as_ref() else {
            // No program: idle scan still advances counter
            let us = start.elapsed().as_micros() as u64;
            self.memory.increment_scan(us);
            return Ok(ScanTickEvent {
                scan_count: self.memory.scan_count(),
                last_scan_us: us,
                cycle_ms: self.memory.cycle_ms(),
                run_state: self.memory.run_state(),
                active_elements: Vec::new(),
                active_rungs: Vec::new(),
                fault_code: 0,
                fault_message: String::new(),
            });
        };

        self.claim_block_states(prog, timers, counters)?;

        let mut power = true; // each rung starts with left power rail TRUE
        let mut or_accum = false;
        // Stack of (incoming_power, outer_or_accum) for parallel groups. Every branch
        // starts from the power that reached the group, never from the left rail, so
        // a block in a branch is idle when the group is; nesting restores the pair.
        let mut or_stack: Vec<(bool, bool)> = Vec::new();
        let mut active_elements: HashSet<String> = HashSet::new();
        let mut active_rungs: HashSet<String> = HashSet::new();
        let input_image = ScanInputImage::capture(&self.memory);
        let inv_debug: HashMap<usize, String> = prog
            .debug_map
            .iter()
            .map(|(k, v)| (*v, k.clone()))
            .collect();

        for (i, instr) in prog.instructions.iter().enumerate() {
            match instr {
                Instruction::Nop => {
                    if let Some(id) = inv_debug.get(&i) {
                        if power {
                            active_elements.insert(id.clone());
                        }
                    }
                }
                Instruction::OrBegin => {
                    or_stack.push((power, or_accum));
                    or_accum = false;
                }
                Instruction::OrAlt => {
                    or_accum |= power;
                    // Without an OrBegin (corrupt bytecode) stay de-energised.
                    power = or_stack.last().is_some_and(|&(incoming, _)| incoming);
                }
                Instruction::OrEnd => {
                    // Not AND-ed with the incoming power: the branches already carry
                    // it, and a TOF, RTO or counter Q must reach past the group just
                    // as it does in series.
                    power |= or_accum;
                    or_accum = or_stack.pop().is_some_and(|(_, outer)| outer);
                }
                Instruction::LoadNo { area, index, bit } => {
                    let v = self.read_bit(*area, *index, *bit, &input_image)?;
                    power = power && v;
                    if let Some(id) = inv_debug.get(&i) {
                        if power {
                            active_elements.insert(id.clone());
                        }
                    }
                }
                Instruction::LoadNc { area, index, bit } => {
                    let v = self.read_bit(*area, *index, *bit, &input_image)?;
                    power = power && !v;
                    if let Some(id) = inv_debug.get(&i) {
                        if power {
                            active_elements.insert(id.clone());
                        }
                    }
                }
                Instruction::LoadRising {
                    area,
                    index,
                    bit,
                    element_id,
                } => {
                    let now = self.read_bit(*area, *index, *bit, &input_image)?;
                    let prev = level_before(edges, element_id, (*area, *index, *bit), now);
                    let edge = !prev && now; // 0 → 1
                    power = power && edge;
                    if power {
                        active_elements.insert(element_id.clone());
                    }
                }
                Instruction::LoadFalling {
                    area,
                    index,
                    bit,
                    element_id,
                } => {
                    let now = self.read_bit(*area, *index, *bit, &input_image)?;
                    let prev = level_before(edges, element_id, (*area, *index, *bit), now);
                    let edge = prev && !now; // 1 → 0
                    power = power && edge;
                    if power {
                        active_elements.insert(element_id.clone());
                    }
                }
                Instruction::StoreCoil { area, index, bit } => {
                    self.write_bit(*area, *index, *bit, power)?;
                    if let Some(id) = inv_debug.get(&i) {
                        if power {
                            active_elements.insert(id.clone());
                        }
                    }
                }
                Instruction::StoreCoilNegated { area, index, bit } => {
                    self.write_bit(*area, *index, *bit, !power)?;
                    if let Some(id) = inv_debug.get(&i) {
                        if power {
                            active_elements.insert(id.clone());
                        }
                    }
                }
                Instruction::StoreSet { area, index, bit } => {
                    // SET (latch): force 1 while powered; hold previous value when power drops
                    if power {
                        self.write_bit(*area, *index, *bit, true)?;
                    }
                    // Highlight whenever the bit is latched OR power is present this scan
                    let latched = self.read_bit_live(*area, *index, *bit)?;
                    if let Some(id) = inv_debug.get(&i) {
                        if power || latched {
                            active_elements.insert(id.clone());
                        }
                    }
                    // Power rail continues with current power (does not follow latched bit)
                }
                Instruction::StoreReset { area, index, bit } => {
                    // RESET (unlatch): force 0 while powered
                    if power {
                        self.write_bit(*area, *index, *bit, false)?;
                        if let Some(id) = inv_debug.get(&i) {
                            active_elements.insert(id.clone());
                        }
                    }
                }
                Instruction::Ton {
                    preset_ms,
                    timer_index,
                    done,
                    element_id,
                } => {
                    let st = timers.entry(*timer_index).or_default();
                    if power {
                        // The time before the edge does not count: ET starts at 0.
                        if st.prev_in {
                            st.et_ms = st.et_ms.saturating_add(elapsed_ms);
                        }
                        if st.et_ms >= *preset_ms {
                            st.et_ms = *preset_ms;
                            st.q = true;
                        }
                    } else {
                        st.et_ms = 0;
                        st.q = false;
                    }
                    st.prev_in = power;
                    self.write_timer_regs(*timer_index, st)?;
                    if let Some((a, idx, bit)) = done {
                        self.write_bit(*a, *idx, *bit, st.q)?;
                    }
                    power = st.q;
                    if power {
                        active_elements.insert(element_id.clone());
                    }
                }
                Instruction::Tof {
                    preset_ms,
                    timer_index,
                    done,
                    element_id,
                } => {
                    let st = timers.entry(*timer_index).or_default();
                    if power {
                        st.et_ms = 0;
                        st.q = true;
                    } else if st.q {
                        if !st.prev_in {
                            st.et_ms = st.et_ms.saturating_add(elapsed_ms);
                        }
                        if st.et_ms >= *preset_ms {
                            st.et_ms = *preset_ms;
                            st.q = false;
                        } else {
                            st.q = true;
                        }
                    }
                    st.prev_in = power;
                    self.write_timer_regs(*timer_index, st)?;
                    if let Some((a, idx, bit)) = done {
                        self.write_bit(*a, *idx, *bit, st.q)?;
                    }
                    power = st.q;
                    if power {
                        active_elements.insert(element_id.clone());
                    }
                }
                Instruction::Rto {
                    preset_ms,
                    timer_index,
                    done,
                    reset,
                    element_id,
                } => {
                    let st = timers.entry(*timer_index).or_default();
                    let rst = if let Some((a, idx, bit)) = reset {
                        self.read_bit(*a, *idx, *bit, &input_image)?
                    } else {
                        false
                    };
                    if rst {
                        st.et_ms = 0;
                        st.q = false;
                    } else if power {
                        // retentive: accumulate only while IN; hold ET when IN false
                        if st.prev_in {
                            st.et_ms = st.et_ms.saturating_add(elapsed_ms);
                        }
                        if st.et_ms >= *preset_ms {
                            st.et_ms = *preset_ms;
                            st.q = true;
                        }
                    }
                    st.prev_in = power;
                    self.write_timer_regs(*timer_index, st)?;
                    if let Some((a, idx, bit)) = done {
                        self.write_bit(*a, *idx, *bit, st.q)?;
                    }
                    power = st.q;
                    if power {
                        active_elements.insert(element_id.clone());
                    }
                }
                Instruction::Ctu {
                    preset,
                    counter_index,
                    done,
                    reset,
                    element_id,
                } => {
                    let st = counters.entry(*counter_index).or_default();
                    let reset_active = if let Some((a, idx, bit)) = reset {
                        self.read_bit(*a, *idx, *bit, &input_image)?
                    } else {
                        false
                    };
                    if reset_active {
                        st.cv = 0;
                    } else if power && !st.prev_cu {
                        st.cv = counted(st.cv, 1, *preset);
                    }
                    // Always from CV, so a preset that is changed in RUN counts at once.
                    st.q = st.cv >= i32::from(*preset);
                    st.prev_cu = power;
                    self.write_counter_regs(*counter_index, st)?;
                    if let Some((a, idx, bit)) = done {
                        self.write_bit(*a, *idx, *bit, st.q)?;
                    }
                    power = st.q;
                    if power {
                        active_elements.insert(element_id.clone());
                    }
                }
                Instruction::Ctd {
                    preset,
                    counter_index,
                    done,
                    load,
                    element_id,
                } => {
                    let st = counters.entry(*counter_index).or_default();
                    let load_active = if let Some((a, idx, bit)) = load {
                        self.read_bit(*a, *idx, *bit, &input_image)?
                    } else {
                        false
                    };
                    if load_active {
                        st.cv = i32::from(*preset);
                    } else if power && !st.prev_cu {
                        st.cv = counted(st.cv, -1, *preset);
                    }
                    st.q = st.cv <= 0;
                    st.prev_cu = power;
                    self.write_counter_regs(*counter_index, st)?;
                    if let Some((a, idx, bit)) = done {
                        self.write_bit(*a, *idx, *bit, st.q)?;
                    }
                    power = st.q;
                    if power {
                        active_elements.insert(element_id.clone());
                    }
                }
                Instruction::Math {
                    op,
                    a,
                    b,
                    dest,
                    element_id,
                } => {
                    if power {
                        let va = self.read_word(a.0, a.1, &input_image)?;
                        let vb = self.read_word(b.0, b.1, &input_image)?;
                        let (va, vb) = (Value::Word(va), Value::Word(vb));
                        let result = match calculate(*op, NumType::Word, va, vb)? {
                            Value::Word(result) => result,
                            _ => return Err(ScanError::ArithmeticOverflow),
                        };
                        self.write_word(dest.0, dest.1, result)?;
                        active_elements.insert(element_id.clone());
                    }
                }
                Instruction::Move {
                    source,
                    dest,
                    element_id,
                } => {
                    if power {
                        let v = self.read_word(source.0, source.1, &input_image)?;
                        self.write_word(dest.0, dest.1, v)?;
                        active_elements.insert(element_id.clone());
                    }
                }
                Instruction::Compare {
                    op,
                    a,
                    b,
                    element_id,
                } => {
                    let va = self.read_word(a.0, a.1, &input_image)?;
                    let vb = self.read_word(b.0, b.1, &input_image)?;
                    let ok = match op {
                        CmpOp::Eq => va == vb,
                        CmpOp::Ne => va != vb,
                        CmpOp::Gt => va > vb,
                        CmpOp::Ge => va >= vb,
                        CmpOp::Lt => va < vb,
                        CmpOp::Le => va <= vb,
                    };
                    power = power && ok;
                    if power {
                        active_elements.insert(element_id.clone());
                    }
                }
                Instruction::Tp {
                    preset_ms,
                    timer_index,
                    done,
                    element_id,
                } => {
                    let st = timers.entry(*timer_index).or_default();
                    st.pulse(power, *preset_ms, elapsed_ms);
                    self.write_timer_regs(*timer_index, st)?;
                    if let Some((a, idx, bit)) = done {
                        self.write_bit(*a, *idx, *bit, st.q)?;
                    }
                    power = st.q;
                    if power {
                        active_elements.insert(element_id.clone());
                    }
                }
                Instruction::Ctud {
                    preset,
                    counter_index,
                    down,
                    reset,
                    load,
                    done,
                    zero,
                    element_id,
                } => {
                    let input = |bit: &Option<BitOperand>| match bit {
                        Some((a, idx, bit)) => self.read_bit(*a, *idx, *bit, &input_image),
                        None => Ok(false),
                    };
                    let (down, reset, load) = (input(down)?, input(reset)?, input(load)?);
                    let st = counters.entry(*counter_index).or_default();
                    st.up_and_down(*preset, power, down, reset, load);
                    self.write_counter_regs(*counter_index, st)?;
                    if let Some((a, idx, bit)) = done {
                        self.write_bit(*a, *idx, *bit, st.q)?;
                    }
                    if let Some((a, idx, bit)) = zero {
                        self.write_bit(*a, *idx, *bit, st.cv <= 0)?;
                    }
                    power = st.q;
                    if power {
                        active_elements.insert(element_id.clone());
                    }
                }
                Instruction::MathTyped {
                    op,
                    data_type,
                    a,
                    b,
                    dest,
                    element_id,
                } => {
                    if power {
                        let a = self.read_value(*data_type, *a, &input_image)?;
                        let b = self.read_value(*data_type, *b, &input_image)?;
                        self.write_value(*data_type, *dest, calculate(*op, *data_type, a, b)?)?;
                        active_elements.insert(element_id.clone());
                    }
                }
                Instruction::CompareTyped {
                    op,
                    data_type,
                    a,
                    b,
                    element_id,
                } => {
                    let a = self.read_value(*data_type, *a, &input_image)?;
                    let b = self.read_value(*data_type, *b, &input_image)?;
                    power = power && holds(*op, a, b);
                    if power {
                        active_elements.insert(element_id.clone());
                    }
                }
                Instruction::Convert {
                    from,
                    to,
                    source,
                    dest,
                    element_id,
                } => {
                    if power {
                        let v = self.read_value(*from, *source, &input_image)?;
                        // MOVE copies the bits, whatever number they are.
                        let v = if from == to { v } else { convert(*to, v)? };
                        self.write_value(*to, *dest, v)?;
                        active_elements.insert(element_id.clone());
                    }
                }
                Instruction::EdgePower { op, element_id } => {
                    // It has no address, only the place in the network.
                    let at = (MemArea::Constant, 0, None);
                    power = op.passes(level_before(edges, element_id, at, power), power);
                    if power {
                        active_elements.insert(element_id.clone());
                    }
                }
                Instruction::Bistable {
                    op,
                    target: (area, index, bit),
                    other: (o_area, o_index, o_bit),
                    element_id,
                } => {
                    let other = self.read_bit(*o_area, *o_index, *o_bit, &input_image)?;
                    if let Some(next) = op.next(power, other) {
                        self.write_bit(*area, *index, *bit, next)?;
                    }
                    power = self.read_bit_live(*area, *index, *bit)?;
                    if power {
                        active_elements.insert(element_id.clone());
                    }
                }
                Instruction::Function {
                    op,
                    data_type,
                    a,
                    b,
                    c,
                    d,
                    dest,
                    element_id,
                } => {
                    if power {
                        let inputs = (*a, [*b, *c], *d);
                        self.function(*op, *data_type, inputs, *dest, &input_image)?;
                        active_elements.insert(element_id.clone());
                    }
                }
                Instruction::EndRung { rung_id } => {
                    if power {
                        active_rungs.insert(rung_id.clone());
                    }
                    power = true;
                    or_accum = false;
                    or_stack.clear();
                }
            }
        }

        let us = start.elapsed().as_micros() as u64;
        self.memory.increment_scan(us);
        *self.last_active.write() = active_elements.clone();

        Ok(ScanTickEvent {
            scan_count: self.memory.scan_count(),
            last_scan_us: us,
            cycle_ms: self.memory.cycle_ms(),
            run_state: self.memory.run_state(),
            active_elements: active_elements.into_iter().collect(),
            active_rungs: active_rungs.into_iter().collect(),
            fault_code: 0,
            fault_message: String::new(),
        })
    }

    /// Start every timer and counter that has no state of its own from zero: all
    /// of them in the first scan of a run, and in RUN those of a newly loaded
    /// program. Editing a block keeps its id, and so its state; a block that was
    /// removed or got another number loses it. Done before the first instruction,
    /// because a contact ahead of the block would still read the old done bit,
    /// in the T/C image or at the done address.
    fn claim_block_states(
        &self,
        program: &CompiledProgram,
        timers: &mut HashMap<u16, TimerState>,
        counters: &mut HashMap<u16, CounterState>,
    ) -> Result<(), ScanError> {
        let (mut timers_used, mut counters_used) = (0, 0);
        for instr in &program.instructions {
            if let Some((index, element_id, done)) = timer_block(instr) {
                timers_used += 1;
                if timers.get(&index).is_none_or(|st| st.owner != element_id) {
                    let st = TimerState {
                        owner: element_id.to_owned(),
                        ..Default::default()
                    };
                    self.write_timer_regs(index, &st)?;
                    self.clear_done(done)?;
                    timers.insert(index, st);
                }
            } else if let Some((index, element_id, done)) = counter_block(instr) {
                counters_used += 1;
                if counters.get(&index).is_none_or(|st| st.owner != element_id) {
                    let st = CounterState {
                        owner: element_id.to_owned(),
                        ..Default::default()
                    };
                    self.write_counter_regs(index, &st)?;
                    self.clear_done(done)?;
                    counters.insert(index, st);
                }
            }
        }
        // Every number in use has an entry now, so more entries means leftovers.
        if timers.len() > timers_used {
            let blocks = || program.instructions.iter().filter_map(timer_block);
            timers.retain(|number, _| blocks().any(|(index, ..)| index == *number));
        }
        if counters.len() > counters_used {
            let blocks = || program.instructions.iter().filter_map(counter_block);
            counters.retain(|number, _| blocks().any(|(index, ..)| index == *number));
        }
        Ok(())
    }

    fn clear_done(&self, done: Option<BitOperand>) -> Result<(), ScanError> {
        match done {
            Some((area, index, bit)) => self.write_bit(area, index, bit, false),
            None => Ok(()),
        }
    }

    fn write_timer_regs(&self, timer_index: u16, st: &TimerState) -> Result<(), ScanError> {
        // UI image + holding bank R2048+ (TV / T done bit for MOVE/contacts).
        self.memory
            .set_timer_image(timer_index, st.et_ms.min(u16::MAX as u32) as u16, st.q)
            .map_err(|e| ScanError::Memory(e.to_string()))
    }

    fn write_counter_regs(&self, counter_index: u16, st: &CounterState) -> Result<(), ScanError> {
        // UI image + holding bank R3072+ (CV / C done bit for MOVE/contacts).
        self.memory
            .set_counter_image(counter_index, st.cv as u16, st.q)
            .map_err(|e| ScanError::Memory(e.to_string()))
    }
}
