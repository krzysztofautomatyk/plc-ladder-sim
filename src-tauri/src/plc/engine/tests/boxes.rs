//! MIN to ROR, boxes with three inputs, SR, RS, P_TRIG and N_TRIG, written in the notation.

use super::*;
use crate::plc::notation;

struct Bench {
    memory: Arc<PlcMemory>,
    engine: Arc<PlcEngine>,
    edges: EdgeStates,
}

fn bench(network: &str) -> Bench {
    let parsed =
        notation::parse(network, "e", &|_| None).unwrap_or_else(|e| panic!("{network}: {e:?}"));
    let mut program = single_rung_program("boxes", parsed.elements);
    program.rungs[0].or_branches = parsed.or_branches;
    let memory = PlcMemory::new().into_arc();
    let engine = PlcEngine::new(Arc::clone(&memory));
    engine.load_program(compile(program).unwrap_or_else(|e| panic!("{network}: {e}")));
    Bench {
        memory,
        engine,
        edges: HashMap::new(),
    }
}

impl Bench {
    fn scan(&mut self) -> Result<(), ScanError> {
        let (mut timers, mut counters) = (HashMap::new(), HashMap::new());
        self.engine
            .execute_scan(10, &mut timers, &mut counters, &mut self.edges)
            .map(drop)
    }
    fn double(&self, at: u16) -> u32 {
        let word = |i| u32::from(self.memory.get_holding(i).unwrap());
        word(at) << 16 | word(at + 1)
    }
}

/// One scan with nothing before the box; R0 is what it has written.
fn result(call: &str) -> Result<u16, ScanError> {
    let mut b = bench(&format!("TRUE -> {call}"));
    b.memory.set_holding(9, 0xF0F0).unwrap();
    b.scan()?;
    Ok(b.memory.get_holding(0).unwrap())
}

#[test]
fn boxes_with_two_numbers() {
    for (call, expected) in [
        ("MIN.INT(-5, 3, R0)", -5_i16 as u16),
        ("MAX.INT(-5, 3, R0)", 3),
        ("MIN(65531, 3, R0)", 3),
        ("MOD.INT(-7, 3, R0)", -1_i16 as u16),
        ("AND(R9, 255, R0)", 0x00F0),
        ("OR(R9, 15, R0)", 0xF0FF),
        ("XOR(R9, 65535, R0)", 0x0F0F),
        ("SHL(R9, 4, R0)", 0x0F00),
        ("SHR(R9, 4, R0)", 0x0F0F),
        // INT keeps its sign, a word has none.
        ("SHR.INT(-16, 2, R0)", -4_i16 as u16),
        ("SHR.INT(-16, 99, R0)", u16::MAX),
        ("SHL(R9, 16, R0)", 0),
        ("ROL(R9, 4, R0)", 0x0F0F),
        ("ROR(R9, 20, R0)", 0x0F0F),
        ("ROL(R9, 0, R0)", 0xF0F0),
        ("ROR(R9, 16, R0)", 0xF0F0),
    ] {
        assert_eq!(result(call).unwrap(), expected, "{call}");
    }
    let mut b = bench("TRUE -> ROL.DINT(-2147483647, 1, R0), MAX.REAL(1.5, -2, R2)");
    b.scan().unwrap();
    assert_eq!((b.double(0), f32::from_bits(b.double(2))), (3, 1.5));
}

#[test]
fn what_a_box_cannot_do_is_a_fault_or_does_not_compile() {
    assert!(matches!(
        result("MOD.INT(5, 0, R0)"),
        Err(ScanError::DivideByZero)
    ));
    assert!(matches!(
        result("SHL.INT(5, -1, R0)"),
        Err(ScanError::ArithmeticOverflow)
    ));
    assert!(matches!(
        result("SCALE_X.INT(0, 2.0, 30000, R0)"),
        Err(ScanError::ArithmeticOverflow)
    ));
    let parsed = notation::parse("TRUE -> SHL.REAL(R0, 1, R2)", "e", &|_| None).unwrap();
    let refused = compile(single_rung_program("real", parsed.elements)).unwrap_err();
    assert_eq!(
        refused.to_string(),
        "SHL has no REAL: network 0, element e_1; use WORD, INT or DINT"
    );
}

#[test]
fn boxes_with_three_inputs() {
    for (call, expected) in [
        ("LIMIT.INT(-10, -20, 10, R0)", -10_i16 as u16),
        ("LIMIT.INT(-10, 5, 10, R0)", 5),
        ("LIMIT.INT(-10, 50, 10, R0)", 10),
        // The limits are the wrong way round: the value goes through.
        ("LIMIT.INT(10, 50, -10, R0)", 50),
        ("SEL(I0, 7, 8, R0)", 7),
        ("SEL(R9.4, 7, 8, R0)", 8),
        ("MUX(0, 7, 8, R0)", 7),
        ("MUX(1, 7, 8, R0)", 8),
        ("MUX(2, 7, 8, R0, else=9)", 9),
        ("MUX(2, 7, 8, R0)", 0),
        ("SCALE_X.INT(0, 0.5, 101, R0)", 50),
        ("SCALE_X.INT(-100, 0.25, 100, R0)", -50_i16 as u16),
    ] {
        assert_eq!(result(call).unwrap(), expected, "{call}");
    }
    let mut b = bench("TRUE -> NORM_X.INT(0, 6912, 27648, R0), NORM_X.INT(5, 1, 5, R2)");
    b.memory.set_holding(2, 77).unwrap();
    b.scan().unwrap();
    assert_eq!(f32::from_bits(b.double(0)), 0.25);
    assert_eq!(
        b.memory.get_holding(2).unwrap(),
        77,
        "MIN = MAX writes nothing"
    );
}

#[test]
fn a_flip_flop_keeps_its_bit_and_the_named_input_wins() {
    for (network, both) in [
        ("I0 & SR(M1, reset=I1) -> Q0", false),
        ("I1 & RS(M1, set=I0) -> Q0", true),
    ] {
        let mut b = bench(network);
        let mut with = |set: bool, reset: bool| {
            b.memory.set_discrete(0, set).unwrap();
            b.memory.set_discrete(1, reset).unwrap();
            b.scan().unwrap();
            let now = b.memory.get_memory_bit(1).unwrap();
            assert_eq!(b.memory.get_coil(0).unwrap(), now, "Q follows the bit");
            now
        };
        assert_eq!(
            [with(false, false), with(true, false), with(false, false)],
            [false, true, true],
            "{network}"
        );
        assert!(!with(false, true), "{network}");
        assert_eq!(with(true, true), both, "{network}");
    }
}

#[test]
fn an_edge_of_the_power_lasts_one_scan() {
    for (network, expected) in [
        (
            "I0 & I1 & P_TRIG() -> Q0",
            [false, true, false, false, false],
        ),
        (
            "I0 & I1 & N_TRIG() -> Q0",
            [false, false, false, true, false],
        ),
    ] {
        let mut b = bench(network);
        b.memory.set_discrete(0, true).unwrap();
        let seen = [false, true, true, false, false].map(|on| {
            b.memory.set_discrete(1, on).unwrap();
            b.scan().unwrap();
            b.memory.get_coil(0).unwrap()
        });
        assert_eq!(seen, expected, "{network}");
    }
}
