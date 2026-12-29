//! A client and the outputs after a stop or a fault.

use super::*;
use crate::plc::compiler::NumType;

// ─── Outputs across STOP and FAULT, with the real engine ───

/// Engine events that nobody listens to.
struct Silent;

impl ScanEvents for Silent {
    fn scan_tick(&self, _tick: &ScanTickEvent) {}
    fn memory(&self, _snapshot: &MemorySnapshot) {}
    fn fault(&self, _tick: &ScanTickEvent) {}
}

fn wait_until(ready: impl Fn() -> bool) {
    let end = Instant::now() + Duration::from_secs(5);
    while !ready() {
        assert!(Instant::now() < end, "condition not reached");
        std::thread::yield_now();
    }
}

/// Engine in RUN on `memory`: Q0 is always powered, and setting I0 divides
/// R0 by R1 = 0.
fn running_engine(memory: &Arc<PlcMemory>) -> Arc<PlcEngine> {
    let rung = |id: &str, elements| Rung {
        id: id.into(),
        comment: String::new(),
        enabled: true,
        or_branches: vec![],
        elements,
    };
    let program = LadderProgram {
        name: "outputs".into(),
        version: "1".into(),
        description: String::new(),
        metadata: Default::default(),
        rungs: vec![
            rung(
                "coil",
                vec![LadderElement::Coil {
                    id: "q0".into(),
                    address: Address::coil(0),
                }],
            ),
            rung(
                "division",
                vec![
                    LadderElement::ContactNo {
                        id: "gate".into(),
                        address: Address::discrete(0),
                    },
                    LadderElement::Math {
                        id: "div".into(),
                        op: MathOp::Div,
                        a: Address::holding(0),
                        b: Address::holding(1),
                        dest: Address::holding(2),
                        data_type: NumType::Word,
                    },
                ],
            ),
        ],
    };
    let engine = PlcEngine::new(Arc::clone(memory));
    engine.load_program(compile(program).unwrap());
    engine.start(Silent).unwrap();
    wait_until(|| memory.scan_count() > 0);
    engine
}

fn read_q0(memory: &PlcMemory, map: &ModbusMap) -> Vec<bool> {
    match handle_request(memory, map, Request::ReadCoils(0, 1)).unwrap() {
        Response::ReadCoils(bits) => bits,
        other => panic!("unexpected {other:?}"),
    }
}

fn force_q5(memory: &PlcMemory, map: &ModbusMap) -> Result<Response, ExceptionCode> {
    handle_request(memory, map, Request::WriteSingleCoil(5, true))
}

#[test]
fn outputs_read_zero_after_stop_and_fault() {
    let memory = PlcMemory::new().into_arc();
    let map = ModbusMap::new();
    let engine = running_engine(&memory);
    assert_eq!(read_q0(&memory, &map), vec![true]);

    engine.stop();
    assert_eq!(read_q0(&memory, &map), vec![false]);
    wait_until(|| !engine.is_running());

    engine.start(Silent).unwrap();
    wait_until(|| memory.get_coil(0).unwrap());
    assert_eq!(read_q0(&memory, &map), vec![true]);
    memory.set_discrete(0, true).unwrap();
    wait_until(|| memory.run_state() == PlcRunState::Fault);
    assert_eq!(read_q0(&memory, &map), vec![false]);
    wait_until(|| !engine.is_running());
}

#[test]
fn client_forces_output_after_stop_with_writable_map() {
    let memory = PlcMemory::new().into_arc();
    memory.set_allow_modbus_write(true);
    let map = ModbusMap::new();
    let engine = running_engine(&memory);
    engine.stop();

    force_q5(&memory, &map).unwrap();
    engine.stop();

    assert!(memory.get_coil(5).unwrap());
    wait_until(|| !engine.is_running());
    assert!(memory.get_coil(5).unwrap());
}

#[test]
fn client_cannot_force_output_after_stop_without_permission() {
    let disabled = (PlcMemory::new().into_arc(), ModbusMap::new());
    for ((memory, map), refusal) in [
        (disabled, ExceptionCode::ServerDeviceFailure),
        (water_tank(), ExceptionCode::IllegalDataAddress),
    ] {
        let engine = running_engine(&memory);
        engine.stop();

        assert_eq!(force_q5(&memory, &map).unwrap_err(), refusal);
        assert!(!memory.get_coil(5).unwrap());
        wait_until(|| !engine.is_running());
    }
}
