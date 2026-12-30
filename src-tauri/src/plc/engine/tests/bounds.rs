//! An address outside the memory is an error, not a panic.

use super::*;

/// One scan of a fresh engine with a one-element rung, so that the element
/// is powered from the left rail.
fn scan_alone(element: LadderElement) -> Result<ScanTickEvent, ScanError> {
    let eng = PlcEngine::new(PlcMemory::new().into_arc());
    let program = single_rung_program("alone", vec![element]);
    eng.load_program(compile(program).unwrap());
    eng.execute_scan(
        20,
        &mut HashMap::new(),
        &mut HashMap::new(),
        &mut HashMap::new(),
    )
}

fn assert_memory_error(element: LadderElement, field: &str, area: &str, address: u16) {
    let what = format!("{field} in {area} at {address}");
    match scan_alone(element) {
        Err(e @ ScanError::Memory(_)) => {
            assert_eq!(e.code(), 1, "{what}");
            assert_eq!(
                e.to_string(),
                format!("memory error: address out of range in {area}: {address}"),
                "{what}"
            );
        }
        other => panic!("{what}: expected a memory error, got {other:?}"),
    }
}

#[test]
fn out_of_range_address_is_memory_error() {
    type AddressField = (&'static str, fn(Address) -> LadderElement);
    type IndexField = (&'static str, &'static str, u16, fn(u16) -> LadderElement);

    fn id() -> String {
        "x".into()
    }

    // Every place where a program names an address. The other addresses of
    // an element are valid.
    let fields: &[AddressField] = &[
        ("ContactNo.address", |address| LadderElement::ContactNo {
            id: id(),
            address,
        }),
        ("ContactNc.address", |address| LadderElement::ContactNc {
            id: id(),
            address,
        }),
        ("ContactRising.address", |address| {
            LadderElement::ContactRising { id: id(), address }
        }),
        ("ContactFalling.address", |address| {
            LadderElement::ContactFalling { id: id(), address }
        }),
        ("Coil.address", |address| LadderElement::Coil {
            id: id(),
            address,
        }),
        ("CoilNegated.address", |address| {
            LadderElement::CoilNegated { id: id(), address }
        }),
        ("CoilSet.address", |address| LadderElement::CoilSet {
            id: id(),
            address,
        }),
        ("CoilReset.address", |address| LadderElement::CoilReset {
            id: id(),
            address,
        }),
        ("Ton.done_address", |done| LadderElement::Ton {
            id: id(),
            preset_ms: 100,
            timer_index: 0,
            done_address: Some(done),
        }),
        ("Tof.done_address", |done| LadderElement::Tof {
            id: id(),
            preset_ms: 100,
            timer_index: 0,
            done_address: Some(done),
        }),
        ("Rto.done_address", |done| LadderElement::Rto {
            id: id(),
            preset_ms: 100,
            timer_index: 0,
            done_address: Some(done),
            reset_address: None,
        }),
        ("Ctu.done_address", |done| LadderElement::Ctu {
            id: id(),
            preset: 1,
            counter_index: 0,
            done_address: Some(done),
            reset_address: None,
        }),
        ("Ctd.done_address", |done| LadderElement::Ctd {
            id: id(),
            preset: 1,
            counter_index: 0,
            done_address: Some(done),
            load_address: None,
        }),
        ("Rto.reset_address", |reset| LadderElement::Rto {
            id: id(),
            preset_ms: 100,
            timer_index: 0,
            done_address: None,
            reset_address: Some(reset),
        }),
        ("Ctu.reset_address", |reset| LadderElement::Ctu {
            id: id(),
            preset: 1,
            counter_index: 0,
            done_address: None,
            reset_address: Some(reset),
        }),
        ("Ctd.load_address", |load| LadderElement::Ctd {
            id: id(),
            preset: 1,
            counter_index: 0,
            done_address: None,
            load_address: Some(load),
        }),
        ("Math.a", |a| LadderElement::Math {
            id: id(),
            op: MathOp::Add,
            a,
            b: Address::holding(1),
            dest: Address::holding(2),
            data_type: NumType::Word,
        }),
        ("Math.b", |b| LadderElement::Math {
            id: id(),
            op: MathOp::Add,
            a: Address::holding(0),
            b,
            dest: Address::holding(2),
            data_type: NumType::Word,
        }),
        ("Math.dest", |dest| LadderElement::Math {
            id: id(),
            op: MathOp::Add,
            a: Address::holding(0),
            b: Address::holding(1),
            dest,
            data_type: NumType::Word,
        }),
        ("Move.source", |source| LadderElement::Move {
            id: id(),
            source,
            dest: Address::holding(1),
            data_type: NumType::Word,
        }),
        ("Move.dest", |dest| LadderElement::Move {
            id: id(),
            source: Address::holding(0),
            dest,
            data_type: NumType::Word,
        }),
        ("Compare.a", |a| LadderElement::Compare {
            id: id(),
            op: CmpOp::Eq,
            a,
            b: Address::holding(1),
            data_type: NumType::Word,
        }),
        ("Compare.b", |b| LadderElement::Compare {
            id: id(),
            op: CmpOp::Eq,
            a: Address::holding(0),
            b,
            data_type: NumType::Word,
        }),
    ];
    assert_eq!(fields.len(), 23);

    for &(field, build) in fields {
        let writes = ["Coil", "done", "dest"].iter().any(|w| field.contains(w));
        for (area, count, name) in AREAS {
            // The compiler refuses to write an input.
            if writes && matches!(area, MemArea::Discrete | MemArea::InputReg) {
                continue;
            }
            let at = |index| Address {
                area,
                index,
                bit: None,
                high: None,
            };
            // The last valid address proves that nothing else is wrong.
            let result = scan_alone(build(at(count - 1)));
            assert!(
                result.is_ok(),
                "{field} in {name} at {}: {result:?}",
                count - 1
            );
            for index in [count, u16::MAX] {
                assert_memory_error(build(at(index)), field, name, index);
            }
        }
    }

    const TIMERS: u16 = TIMER_INSTANCE_COUNT as u16;
    const COUNTERS: u16 = COUNTER_INSTANCE_COUNT as u16;
    let indices: &[IndexField] = &[
        ("Ton.timer_index", "timer", TIMERS, |timer_index| {
            LadderElement::Ton {
                id: id(),
                preset_ms: 100,
                timer_index,
                done_address: None,
            }
        }),
        ("Tof.timer_index", "timer", TIMERS, |timer_index| {
            LadderElement::Tof {
                id: id(),
                preset_ms: 100,
                timer_index,
                done_address: None,
            }
        }),
        ("Rto.timer_index", "timer", TIMERS, |timer_index| {
            LadderElement::Rto {
                id: id(),
                preset_ms: 100,
                timer_index,
                done_address: None,
                reset_address: None,
            }
        }),
        ("Ctu.counter_index", "counter", COUNTERS, |counter_index| {
            LadderElement::Ctu {
                id: id(),
                preset: 1,
                counter_index,
                done_address: None,
                reset_address: None,
            }
        }),
        ("Ctd.counter_index", "counter", COUNTERS, |counter_index| {
            LadderElement::Ctd {
                id: id(),
                preset: 1,
                counter_index,
                done_address: None,
                load_address: None,
            }
        }),
    ];
    assert_eq!(indices.len(), 5);

    for &(field, area, count, build) in indices {
        let result = scan_alone(build(count - 1));
        assert!(
            result.is_ok(),
            "{field} in {area} at {}: {result:?}",
            count - 1
        );
        for index in [count, u16::MAX] {
            assert_memory_error(build(index), field, area, index);
        }
    }
}
