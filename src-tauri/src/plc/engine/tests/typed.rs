//! TP, CTUD and the boxes that work on INT, DINT and REAL.

use super::*;

/// The networks as text, loaded into an engine; one scan is 10 ms.
struct Rig {
    mem: Arc<PlcMemory>,
    eng: Arc<PlcEngine>,
    state: ScanState,
}

impl Rig {
    fn new(networks: &[&str]) -> Self {
        let rungs = networks.iter().enumerate().map(|(i, text)| {
            crate::plc::notation::parse(text, &format!("n{i}"), &|_| None)
                .unwrap_or_else(|e| panic!("{text}: {e:?}"))
                .elements
        });
        let mem = PlcMemory::new().into_arc();
        let eng = PlcEngine::new(Arc::clone(&mem));
        eng.load_program(compile(program_of(rungs.collect())).unwrap());
        Self {
            mem,
            eng,
            state: ScanState::default(),
        }
    }

    /// Sets I0 and I1.. and scans once.
    fn scan(&mut self, inputs: &[bool]) -> &mut Self {
        for (i, on) in inputs.iter().enumerate() {
            self.mem.set_discrete(i as u16, *on).unwrap();
        }
        self.state.scan(&self.eng, 10);
        self
    }

    fn fault(&mut self) -> ScanError {
        let st = &mut self.state;
        self.eng
            .execute_scan(10, &mut st.timers, &mut st.counters, &mut st.edges)
            .expect_err("a fault")
    }

    fn q(&self, index: u16) -> bool {
        self.mem.get_coil(index).unwrap()
    }

    fn word(&self, index: u16) -> u16 {
        self.mem.get_holding(index).unwrap()
    }

    fn bits(&self, index: u16) -> u32 {
        u32::from(self.word(index)) << 16 | u32::from(self.word(index + 1))
    }

    fn real(&self, index: u16) -> f32 {
        f32::from_bits(self.bits(index))
    }

    fn set_bits(&self, index: u16, bits: u32) {
        self.mem.set_holding(index, (bits >> 16) as u16).unwrap();
        self.mem.set_holding(index + 1, bits as u16).unwrap();
    }
}

#[test]
fn tp_gives_a_pulse_of_the_preset_however_long_the_input_is() {
    // Shorter than the pulse.
    let mut rig = Rig::new(&["I0 & TP(T0, 30ms) -> Q0"]);
    assert!(rig.scan(&[true]).q(0), "Q comes with the edge");
    let mut pulse = Vec::new();
    for _ in 0..4 {
        pulse.push(rig.scan(&[false]).q(0));
    }
    assert_eq!(pulse, [true, true, false, false]);
    assert_eq!(rig.word(TIMER_HR_BASE), 0, "ET is back at 0 without IN");

    // Longer: no second pulse until IN was off.
    let mut rig = Rig::new(&["I0 & TP(T0, 30ms) -> Q0"]);
    let long: Vec<bool> = (0..8).map(|_| rig.scan(&[true]).q(0)).collect();
    assert_eq!(long, [true, true, true, false, false, false, false, false]);
    assert_eq!(rig.word(TIMER_HR_BASE), 30, "ET stays at the preset");
    rig.scan(&[false]);
    assert!(rig.scan(&[true]).q(0), "the next edge pulses again");
}

#[test]
fn another_edge_during_the_pulse_does_not_make_it_longer() {
    let mut rig = Rig::new(&["I0 & TP(T0, 40ms) -> Q0"]);
    let inputs = [true, false, true, false, false, false];
    let pulse: Vec<bool> = inputs.iter().map(|on| rig.scan(&[*on]).q(0)).collect();
    assert_eq!(pulse, [true, true, true, true, false, false]);
}

#[test]
fn ctud_counts_both_ways_and_reset_goes_before_load() {
    let text = "I0 & CTUD(C0, 2, down=I1, reset=I2, load=I3, zero=Q1) -> Q0";
    let mut rig = Rig::new(&[text]);
    let (off, up, down) = (
        [false; 4],
        [true, false, false, false],
        [false, true, false, false],
    );
    rig.scan(&off);
    assert_eq!(
        (rig.word(COUNTER_HR_BASE), rig.q(0), rig.q(1)),
        (0, false, true)
    );
    rig.scan(&up).scan(&up).scan(&off).scan(&up);
    assert_eq!(
        (rig.word(COUNTER_HR_BASE), rig.q(0), rig.q(1)),
        (2, true, false)
    );
    rig.scan(&down).scan(&down);
    assert_eq!((rig.word(COUNTER_HR_BASE), rig.q(0)), (1, false));
    rig.scan(&off).scan(&down).scan(&off).scan(&down);
    let below_zero = -1_i16 as u16;
    assert_eq!(rig.word(COUNTER_HR_BASE), below_zero, "it goes on below 0");
    rig.scan(&off).scan(&[true, true, false, false]);
    assert_eq!(
        rig.word(COUNTER_HR_BASE),
        below_zero,
        "both edges cancel out"
    );
    rig.scan(&[false, false, false, true]);
    assert_eq!((rig.word(COUNTER_HR_BASE), rig.q(0)), (2, true), "load");
    rig.scan(&[false, false, true, true]);
    assert_eq!(
        (rig.word(COUNTER_HR_BASE), rig.q(1)),
        (0, true),
        "reset first"
    );
}

#[test]
fn int_works_below_zero_and_faults_past_its_limits() {
    let mut rig = Rig::new(&[
        "TRUE -> SUB.INT(3, 10, R0), MUL.INT(R0, -2, R1), DIV.INT(R0, 2, R2)",
        "LT.INT(R0, 0) -> Q0",
        "R0 < 100 -> Q1",
    ]);
    rig.scan(&[]);
    assert_eq!([rig.word(0) as i16, rig.word(1) as i16], [-7, 14]);
    assert_eq!(rig.word(2) as i16, -3, "a quotient is cut, as in a PLC");
    assert!(rig.q(0));
    assert!(!rig.q(1), "as a word -7 is 65529");

    for text in [
        "TRUE -> ADD.INT(32767, 1, R0)",
        "TRUE -> DIV.INT(-32768, -1, R0)",
        "TRUE -> MUL.DINT(2147483647, 2, R0)",
        "TRUE -> DIV.DINT(-2147483648, -1, R0)",
        "TRUE -> MUL.REAL(300000000000000000000000000000000000000, 10, R0)",
        "TRUE -> CONV.REAL.INT(32768, R0)",
        "TRUE -> CONV.INT.WORD(-1, R0)",
    ] {
        let mut rig = Rig::new(&[text]);
        assert!(
            matches!(rig.fault(), ScanError::ArithmeticOverflow),
            "{text}"
        );
        assert_eq!(rig.bits(0), 0, "{text}: nothing is written");
    }
    for text in [
        "TRUE -> DIV.INT(1, 0, R0)",
        "TRUE -> DIV.DINT(1, 0, R0)",
        "TRUE -> DIV.REAL(1, 0.0, R0)",
        "TRUE -> DIV.REAL(1, -0.0, R0)",
    ] {
        assert!(
            matches!(Rig::new(&[text]).fault(), ScanError::DivideByZero),
            "{text}"
        );
    }
}

#[test]
fn dint_and_real_take_two_registers_with_the_upper_word_first() {
    let mut rig = Rig::new(&[
        "TRUE -> MOVE.DINT(-100000, R10), ADD.DINT(R10, 1, R12)",
        "TRUE -> MOVE.REAL(1.5, R20), MUL.REAL(R20, -2, MR0), MOVE.REAL(MR0, R22)",
        "GE.REAL(R20, 1.5) & EQ.DINT(R12, -99999) -> Q0",
    ]);
    rig.scan(&[]);
    assert_eq!(rig.bits(12) as i32, -99_999);
    assert_eq!([rig.word(20), rig.word(21)], [0x3FC0, 0], "1.5 as IEEE 754");
    assert_eq!(rig.real(22), -3.0);
    assert!(rig.q(0));
}

#[test]
fn conversion_rounds_a_half_to_the_even_number() {
    for (from, to) in [
        ("0.5", 0),
        ("1.5", 2),
        ("2.5", 2),
        ("-1.5", -2),
        ("7.49", 7),
    ] {
        let mut rig = Rig::new(&[&format!("TRUE -> CONV.REAL.INT({from}, R0)")]);
        assert_eq!(rig.scan(&[]).word(0) as i16, to, "{from}");
    }
    // An analog input of 0..27648 as 0..100 %.
    let mut rig = Rig::new(&["TRUE -> CONV.INT.REAL(IW0, R0), DIV.REAL(R0, 276.48, R2)"]);
    rig.mem.set_input_reg(0, 13_824).unwrap();
    assert!((rig.scan(&[]).real(2) - 50.0).abs() < 1e-4);
}

#[test]
fn a_number_that_is_none_compares_with_nothing_and_faults_in_math() {
    let mut rig = Rig::new(&["EQ.REAL(R0, R0) -> Q0", "NE.REAL(R0, 1) -> Q1"]);
    rig.set_bits(0, f32::NAN.to_bits());
    rig.scan(&[]);
    assert_eq!([rig.q(0), rig.q(1)], [false, true]);
    let mut rig = Rig::new(&["TRUE -> ADD.REAL(R0, 1, R2)"]);
    rig.set_bits(0, f32::NAN.to_bits());
    assert!(matches!(rig.fault(), ScanError::ArithmeticOverflow));
}

/// Half of a number at the end of an area must not be written.
#[test]
fn a_number_past_the_end_of_an_area_faults_whole() {
    let last = HOLDING_REGISTER_COUNT as u16 - 1;
    let mut rig = Rig::new(&[&format!("TRUE -> MOVE.DINT(-1, R{last})")]);
    assert!(matches!(rig.fault(), ScanError::Memory(_)));
    assert_eq!(rig.word(last), 0);
}
