//! Random programs never make the scan panic.

use super::*;

const KIND_COUNT: usize = 24;

const KIND_NAMES: [&str; KIND_COUNT] = [
    "ContactNo",
    "ContactNc",
    "ContactRising",
    "ContactFalling",
    "Coil",
    "CoilNegated",
    "CoilSet",
    "CoilReset",
    "Ton",
    "Tof",
    "Rto",
    "Ctu",
    "Ctd",
    "Math",
    "Move",
    "Compare",
    "Wire",
    "Convert",
    "Tp",
    "Ctud",
    "Edge",
    "Bistable",
    "Function",
    "ParallelGroup",
];

/// Dense index of the element kind. No `_` arm on purpose: a new variant
/// must not compile until the fuzz test knows about it.
fn kind_index(element: &LadderElement) -> usize {
    match element {
        LadderElement::ContactNo { .. } => 0,
        LadderElement::ContactNc { .. } => 1,
        LadderElement::ContactRising { .. } => 2,
        LadderElement::ContactFalling { .. } => 3,
        LadderElement::Coil { .. } => 4,
        LadderElement::CoilNegated { .. } => 5,
        LadderElement::CoilSet { .. } => 6,
        LadderElement::CoilReset { .. } => 7,
        LadderElement::Ton { .. } => 8,
        LadderElement::Tof { .. } => 9,
        LadderElement::Rto { .. } => 10,
        LadderElement::Ctu { .. } => 11,
        LadderElement::Ctd { .. } => 12,
        LadderElement::Math { .. } => 13,
        LadderElement::Move { .. } => 14,
        LadderElement::Compare { .. } => 15,
        LadderElement::Wire { .. } => 16,
        LadderElement::Convert { .. } => 17,
        LadderElement::Tp { .. } => 18,
        LadderElement::Ctud { .. } => 19,
        LadderElement::Edge { .. } => 20,
        LadderElement::Bistable { .. } => 21,
        LadderElement::Function { .. } => 22,
        LadderElement::ParallelGroup { .. } => 23,
    }
}

/// Random program generator. The fields below `state` describe the program
/// generated last.
#[derive(Default)]
struct Fuzz {
    pub(super) state: u64,
    /// The program may use addresses and indices at and past the bounds.
    edge: bool,
    /// Kind of every element, by element ID.
    kinds: HashMap<String, usize>,
    /// A parallel group sits inside another one.
    nested_group: bool,
    /// Instance numbers taken by timers and by counters.
    pub(super) timers: HashSet<u16>,
    pub(super) counters: HashSet<u16>,
}

/// `number`, or the next one that no element of the program has taken.
/// Wraps, because edge programs draw `u16::MAX`.
fn free_number(used: &mut HashSet<u16>, mut number: u16) -> u16 {
    while !used.insert(number) {
        number = number.wrapping_add(1);
    }
    number
}
impl Fuzz {
    pub(super) fn pick(&mut self, n: u64) -> u64 {
        pick(&mut self.state, n)
    }

    /// Indices stay in 0..8 so that elements affect each other. Only edge
    /// programs reach a bound, and rarely: the first range error ends the
    /// scan, so the elements after it would not run.
    pub(super) fn index(&mut self, count: u16) -> u16 {
        if self.edge && self.pick(8) == 0 {
            match self.pick(3) {
                0 => count - 1,
                1 => count,
                _ => u16::MAX,
            }
        } else {
            self.pick(8) as u16
        }
    }

    pub(super) fn timer_index(&mut self) -> u16 {
        let number = self.index(TIMER_INSTANCE_COUNT as u16);
        free_number(&mut self.timers, number)
    }

    pub(super) fn counter_index(&mut self) -> u16 {
        let number = self.index(COUNTER_INSTANCE_COUNT as u16);
        free_number(&mut self.counters, number)
    }

    pub(super) fn address(&mut self) -> Address {
        let (area, count, _) = AREAS[self.pick(AREAS.len() as u64) as usize];
        let index = self.index(count);
        // Absent, or 0..=20: the engine clamps anything above 15.
        let bit = if self.pick(2) == 0 {
            Some(self.pick(21) as u8)
        } else {
            None
        };
        Address {
            area,
            index,
            bit,
            high: None,
        }
    }

    /// An address that a program may write: no input. The registers of the blocks are out of
    /// reach of `index`.
    fn target(&mut self) -> Address {
        loop {
            let a = self.address();
            if !matches!(a.area, MemArea::Discrete | MemArea::InputReg) {
                return a;
            }
        }
    }

    fn optional_target(&mut self) -> Option<Address> {
        (self.pick(2) == 0).then(|| self.target())
    }

    /// Destination of a box with a type.
    fn number_target(&mut self, data_type: NumType) -> Address {
        loop {
            let a = self.number(data_type);
            if !matches!(a.area, MemArea::Discrete | MemArea::InputReg) {
                return a;
            }
        }
    }

    /// Operand of MOVE, MATH or CMP, where a bit number is a compile error.
    fn word_address(&mut self) -> Address {
        Address {
            bit: None,
            ..self.address()
        }
    }

    fn data_type(&mut self) -> NumType {
        NumType::ALL[self.pick(4) as usize]
    }

    /// Operand of a box with a type; one of 32 bits needs a register with another
    /// one behind it, which only the memory can refuse.
    fn number(&mut self, data_type: NumType) -> Address {
        let mut a = self.word_address();
        if data_type.is_double() {
            while a.index == u16::MAX
                || !matches!(
                    a.area,
                    MemArea::Holding | MemArea::InputReg | MemArea::MemoryWord
                )
            {
                a = self.word_address();
            }
        }
        a
    }

    fn operand(&mut self, data_type: NumType) -> Address {
        if self.pick(4) != 0 {
            return self.number(data_type);
        }
        let high = data_type.is_double().then(|| self.word());
        Address {
            area: MemArea::Constant,
            index: self.word(),
            bit: None,
            high,
        }
    }

    fn optional_address(&mut self) -> Option<Address> {
        if self.pick(2) == 0 {
            Some(self.address())
        } else {
            None
        }
    }

    pub(super) fn word(&mut self) -> u16 {
        match self.pick(4) {
            0 => 0,
            1 => 1,
            2 => u16::MAX,
            _ => self.pick(65_536) as u16,
        }
    }

    /// Mostly short, including 0, so that timers finish within a few scans.
    pub(super) fn preset_ms(&mut self) -> u32 {
        match self.pick(4) {
            0 => 0,
            1 => 20,
            2 => 60,
            _ => self.pick(5000) as u32,
        }
    }

    pub(super) fn preset(&mut self) -> u16 {
        match self.pick(4) {
            0 => 0,
            1 => 1,
            2 => 2,
            _ => self.pick(50) as u16,
        }
    }

    pub(super) fn element(&mut self, depth: u32, in_branch: bool) -> LadderElement {
        // Unique: `debug_map` and the edge memory are keyed by element ID.
        let id = format!("e{}", self.kinds.len());
        self.kinds.insert(id.clone(), 0);
        // Groups nest at most two deep. `ParallelGroup` is the last kind,
        // so at the bottom it is left out of the draw.
        let choices = if depth < 2 {
            KIND_COUNT
        } else {
            KIND_COUNT - 1
        };
        let data_type = self.data_type();
        // Kinds 4 to 7 are the coils, which stand only on the rail at the right.
        let mut kind = self.pick(choices as u64);
        while in_branch && (4..8).contains(&kind) {
            kind = self.pick(choices as u64);
        }
        let element = match kind {
            0 => LadderElement::ContactNo {
                id: id.clone(),
                address: self.address(),
            },
            1 => LadderElement::ContactNc {
                id: id.clone(),
                address: self.address(),
            },
            2 => LadderElement::ContactRising {
                id: id.clone(),
                address: self.address(),
            },
            3 => LadderElement::ContactFalling {
                id: id.clone(),
                address: self.address(),
            },
            4 => LadderElement::Coil {
                id: id.clone(),
                address: self.target(),
            },
            5 => LadderElement::CoilNegated {
                id: id.clone(),
                address: self.target(),
            },
            6 => LadderElement::CoilSet {
                id: id.clone(),
                address: self.target(),
            },
            7 => LadderElement::CoilReset {
                id: id.clone(),
                address: self.target(),
            },
            8 => LadderElement::Ton {
                id: id.clone(),
                preset_ms: self.preset_ms(),
                timer_index: self.timer_index(),
                done_address: self.optional_target(),
            },
            9 => LadderElement::Tof {
                id: id.clone(),
                preset_ms: self.preset_ms(),
                timer_index: self.timer_index(),
                done_address: self.optional_target(),
            },
            10 => LadderElement::Rto {
                id: id.clone(),
                preset_ms: self.preset_ms(),
                timer_index: self.timer_index(),
                done_address: self.optional_target(),
                reset_address: self.optional_address(),
            },
            11 => LadderElement::Ctu {
                id: id.clone(),
                preset: self.preset(),
                counter_index: self.counter_index(),
                done_address: self.optional_target(),
                reset_address: self.optional_address(),
            },
            12 => LadderElement::Ctd {
                id: id.clone(),
                preset: self.preset(),
                counter_index: self.counter_index(),
                done_address: self.optional_target(),
                load_address: self.optional_address(),
            },
            13 => LadderElement::Math {
                id: id.clone(),
                op: match data_type {
                    NumType::Real => MathOp::ALL[self.pick(4) as usize].1,
                    _ => MathOp::ALL[self.pick(14) as usize].1,
                },
                a: self.operand(data_type),
                b: self.operand(data_type),
                dest: self.number_target(data_type),
                data_type,
            },
            14 => LadderElement::Move {
                id: id.clone(),
                source: self.operand(data_type),
                dest: self.number_target(data_type),
                data_type,
            },
            15 => LadderElement::Compare {
                id: id.clone(),
                op: match self.pick(6) {
                    0 => CmpOp::Eq,
                    1 => CmpOp::Ne,
                    2 => CmpOp::Gt,
                    3 => CmpOp::Ge,
                    4 => CmpOp::Lt,
                    _ => CmpOp::Le,
                },
                a: self.operand(data_type),
                b: self.operand(data_type),
                data_type,
            },
            16 => LadderElement::Wire { id: id.clone() },
            17 => {
                let to = self.data_type();
                LadderElement::Convert {
                    id: id.clone(),
                    from: data_type,
                    to,
                    source: self.operand(data_type),
                    dest: self.number_target(to),
                }
            }
            18 => LadderElement::Tp {
                id: id.clone(),
                preset_ms: self.preset_ms(),
                timer_index: self.timer_index(),
                done_address: self.optional_target(),
            },
            19 => LadderElement::Ctud {
                id: id.clone(),
                preset: self.preset(),
                counter_index: self.counter_index(),
                down_address: self.optional_address(),
                reset_address: self.optional_address(),
                load_address: self.optional_address(),
                done_address: self.optional_target(),
                zero_address: self.optional_target(),
            },
            20 => LadderElement::Edge {
                id: id.clone(),
                op: [EdgeOp::P, EdgeOp::N][self.pick(2) as usize],
            },
            21 => LadderElement::Bistable {
                id: id.clone(),
                op: [BistableOp::Sr, BistableOp::Rs][self.pick(2) as usize],
                address: self.target(),
                other_address: self.address(),
            },
            22 => {
                let op = FnOp::ALL[self.pick(5) as usize].1;
                let [of_a, of_b, of_c, of_dest] = op.types(data_type);
                LadderElement::Function {
                    id: id.clone(),
                    op,
                    a: match op {
                        FnOp::Sel => self.address(),
                        _ => self.operand(of_a),
                    },
                    b: self.operand(of_b),
                    c: self.operand(of_c),
                    d: (self.pick(2) == 0).then(|| self.operand(data_type)),
                    dest: self.number_target(of_dest),
                    data_type,
                }
            }
            _ => {
                self.nested_group |= depth > 0;
                let count = 1 + self.pick(3);
                LadderElement::ParallelGroup {
                    id: id.clone(),
                    branches: (0..count)
                        .map(|_| self.series(3, depth + 1, true))
                        .collect(),
                }
            }
        };
        self.kinds.insert(id, kind_index(&element));
        element
    }

    /// 1..=max elements in series.
    fn series(&mut self, max: u64, depth: u32, in_branch: bool) -> Vec<LadderElement> {
        let count = 1 + self.pick(max);
        (0..count).map(|_| self.element(depth, in_branch)).collect()
    }

    /// One rung with 0..=3 OR branches and 1..=6 series elements. About
    /// every fourth program is an edge program.
    pub(super) fn program(&mut self) -> LadderProgram {
        self.edge = self.pick(4) == 0;
        self.kinds.clear();
        self.nested_group = false;
        self.timers.clear();
        self.counters.clear();
        let or_count = self.pick(4);
        let or_branches = (0..or_count).map(|_| self.series(3, 0, true)).collect();
        let mut program = single_rung_program("fuzz", self.series(6, 0, false));
        program.rungs[0].or_branches = or_branches;
        program
    }
}

// Deterministic fuzz: the scan path must NEVER panic — for any well-typed
// program and any input state it returns Ok(tick) or a typed ScanError
// (out-of-range address, overflow, divide-by-zero → FAULT/STOP). The test
// also checks that it really executed everything it claims to cover.
#[test]
fn fuzz_scan_never_panics() {
    let mut fuzz = Fuzz {
        state: 0xD1B54A32D192ED03,
        ..Fuzz::default()
    };
    // Seen in a program whose scans all succeeded.
    let mut ran = [false; KIND_COUNT];
    let mut ran_nested_group = false;
    let mut ran_or_branches = false;
    // Highlighted by a successful scan.
    let mut powered = [false; KIND_COUNT];
    let mut error_codes = HashSet::new();

    for n in 0..1500 {
        let program = fuzz.program();
        let has_or_branches = !program.rungs[0].or_branches.is_empty();
        // The generator builds only non-empty rungs and branches, so a
        // rejected program is a bug and must not be skipped.
        let compiled = compile(program).unwrap_or_else(|e| panic!("program {n} rejected: {e}"));
        let mem = PlcMemory::new().into_arc();
        let eng = PlcEngine::new(Arc::clone(&mem));
        eng.load_program(compiled);

        for i in 0..8 {
            mem.set_holding(i, fuzz.word()).unwrap();
            mem.set_memory_word(i, fuzz.word()).unwrap();
        }
        let mut timers = HashMap::new();
        let mut counters = HashMap::new();
        let mut edges = HashMap::new();
        let mut all_ok = true;
        for _ in 0..6 {
            // New inputs before every scan drive edges, counters and timers.
            for i in 0..8 {
                mem.set_discrete(i, fuzz.pick(2) == 0).unwrap();
                mem.set_input_reg(i, fuzz.word()).unwrap();
            }
            match eng.execute_scan(20, &mut timers, &mut counters, &mut edges) {
                Ok(tick) => {
                    for id in &tick.active_elements {
                        powered[fuzz.kinds[id]] = true;
                    }
                }
                Err(e) => {
                    all_ok = false;
                    error_codes.insert(e.code());
                }
            }
        }
        if all_ok {
            for &kind in fuzz.kinds.values() {
                ran[kind] = true;
            }
            ran_nested_group |= fuzz.nested_group;
            ran_or_branches |= has_or_branches;
        }
    }

    for (kind, name) in KIND_NAMES.iter().enumerate() {
        assert!(
            ran[kind],
            "{name} never ran in a program whose scans all succeeded"
        );
        // These three touch memory only when powered.
        if ["Math", "Move", "CoilReset"].contains(name) {
            assert!(powered[kind], "{name} never executed with power");
        }
    }
    assert!(
        ran_nested_group,
        "no nested parallel group ran successfully"
    );
    assert!(ran_or_branches, "no or_branches ran successfully");
    for (code, name) in [
        (1, "Memory"),
        (2, "ArithmeticOverflow"),
        (3, "DivideByZero"),
    ] {
        assert!(
            error_codes.contains(&code),
            "ScanError::{name} never occurred"
        );
    }
}
