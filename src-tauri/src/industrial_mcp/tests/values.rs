//! Quality and time of the values.

use super::*;
use crate::plc::compiler::NumType;

// ---------------------------------------------------------------------------
// Data
// ---------------------------------------------------------------------------

#[tokio::test]
async fn data_types_are_decoded_or_refused_never_guessed() {
    let lab = Lab::new().await;
    lab.scanned();
    lab.memory.set_holding(1, 0xFFFE).unwrap();
    lab.memory.set_memory_bit(1, true).unwrap();
    lab.symbols.replace(vec![
        tag("word", MemArea::Holding, 1, DataType::Word),
        tag("int", MemArea::Holding, 1, DataType::Int),
        tag("dint", MemArea::Holding, 1, DataType::DInt),
        tag("bit", MemArea::MemoryBit, 1, DataType::Bool),
        tag("bool_in_word", MemArea::Holding, 1, DataType::Bool),
        tag("word_in_bit", MemArea::Coil, 1, DataType::Word),
        tag("outside", MemArea::InputReg, 5000, DataType::Word),
    ]);
    let ids = [
        "word",
        "int",
        "dint",
        "bit",
        "bool_in_word",
        "word_in_bit",
        "outside",
    ];
    let values = lab.read(&ids).await;
    let seen: Vec<(&Value, &str, &str)> = values
        .iter()
        .map(|v| {
            let text = |name: &str| v[name].as_str().unwrap();
            (&v["value"], text("quality"), text("sourceStatus"))
        })
        .collect();
    let none = Value::Null;
    assert_eq!(
        seen,
        [
            (&json!(65534), "good", "RUN"),
            (&json!(-2), "good", "RUN"),
            (&none, "unknown", "TYPE_UNSUPPORTED"),
            (&json!(true), "good", "RUN"),
            (&none, "unknown", "TYPE_UNSUPPORTED"),
            (&none, "unknown", "TYPE_UNSUPPORTED"),
            (&none, "bad", "ADDRESS_OUT_OF_RANGE"),
        ]
    );
}

#[tokio::test]
async fn data_quality_and_freshness_follow_the_engine() {
    let lab = Lab::new().await;
    let look = |v: Value| {
        let text = |name: &str| v[name].as_str().unwrap().to_string();
        (text("quality"), text("freshness"), v["value"].clone())
    };
    let is = |q: &str, f: &str, v: Value| (q.to_string(), f.to_string(), v);

    // Never scanned.
    let value = lab.read(&["s_q0"]).await.remove(0);
    assert_eq!(value["acquisitionAgeMs"], Value::Null);
    assert_eq!(value["receivedAtUtc"], Value::Null);
    assert_eq!(value["freshnessBasis"], "unknown");
    assert_eq!(look(value), is("uncertain", "unknown", json!(false)));

    // In RUN, but the first scan has not ended yet.
    lab.memory.set_run_state(PlcRunState::Run);
    let value = lab.read(&["s_q0"]).await.remove(0);
    assert_eq!(look(value), is("uncertain", "unknown", json!(false)));

    lab.scanned();
    let value = lab.read(&["s_q0"]).await.remove(0);
    assert!(value["acquisitionAgeMs"].as_u64().unwrap() < 1000);
    assert_eq!(value["sequence"], "1");
    assert_eq!(value["sourceTimestampUtc"], Value::Null);
    assert_eq!(look(value), is("good", "fresh", json!(false)));

    // A limit of 0 is never met, and an old scan is stale.
    tokio::time::sleep(Duration::from_millis(30)).await;
    for limit in [0, 20] {
        let old = json!({"assetId": "plc-sim", "tagIds": ["s_q0"], "maxAgeMs": limit});
        let old = lab.call(VIEWER, "read_tag_values", old).await;
        assert_eq!(old.data()["values"][0]["freshness"], "stale");
    }

    lab.memory.set_run_state(PlcRunState::Stop);
    let value = lab.read(&["s_q0"]).await.remove(0);
    assert_eq!(value["sourceStatus"], "STOP");
    assert_eq!(look(value), is("uncertain", "fresh", json!(false)));

    lab.memory.raise_fault(3, "divide by zero");
    let value = lab.read(&["s_q0"]).await.remove(0);
    assert_eq!(value["sourceStatus"], "FAULT:3");
    assert_eq!(look(value).2, Value::Null);
}

fn program(rungs: Vec<LadderElement>) -> LadderProgram {
    let rung = |(i, element)| Rung {
        id: format!("r{i}"),
        comment: String::new(),
        elements: vec![element],
        or_branches: vec![],
        enabled: true,
    };
    LadderProgram {
        rungs: rungs.into_iter().enumerate().map(rung).collect(),
        ..LadderProgram::default()
    }
}

/// R0 := R0 + R1 and then a long row of copies of R0. Two values that differ
/// were read from the middle of a scan.
#[test]
fn data_of_one_read_come_from_one_scan() {
    let memory = PlcMemory::new().into_arc();
    memory.set_cycle_ms(5);
    memory.set_holding(1, 1).unwrap();
    let mut rungs = vec![LadderElement::Math {
        id: "add".into(),
        op: MathOp::Add,
        a: Address::holding(0),
        b: Address::holding(1),
        dest: Address::holding(0),
        data_type: NumType::Word,
    }];
    rungs.extend((2..500).map(|i| LadderElement::Move {
        id: format!("copy{i}"),
        source: Address::holding(0),
        dest: Address::holding(i),
        data_type: NumType::Word,
    }));
    let engine = PlcEngine::new(Arc::clone(&memory));
    engine.load_program(compile(program(rungs)).unwrap());
    engine.start(Quiet).unwrap();
    wait_until(|| memory.scan_count() > 2);

    let points = [
        (MemArea::Holding, 0),
        (MemArea::Holding, 2),
        (MemArea::Holding, 499),
    ];
    let (mut whole, mut refused) = (0u32, 0u32);
    let first = memory.scan_count();
    let end = Instant::now() + Duration::from_secs(2);
    while Instant::now() < end {
        let Some(read) = memory.read_points(&points) else {
            refused += 1;
            continue;
        };
        whole += 1;
        let values: Vec<PointValue> = read.values.into_iter().map(Result::unwrap).collect();
        assert!(values.iter().all(|v| *v == values[0]), "{values:?}");
    }
    let scans = memory.scan_count() - first;
    engine.stop();
    assert!(
        whole >= 1000 && refused > 0 && scans > 50,
        "{whole} {refused} {scans}"
    );
}

#[tokio::test]
async fn data_is_unavailable_while_an_update_does_not_end() {
    let lab = Lab::new().await;
    let held = lab.memory.begin_update();
    let arguments = json!({"assetId": "plc-sim"});
    let started = Instant::now();
    let reply = lab.call(VIEWER, "get_data_health", arguments.clone()).await;
    assert_eq!(reply.error(), "SOURCE_UNAVAILABLE");
    assert!(started.elapsed() < Duration::from_secs(2));
    drop(held);
    lab.call(VIEWER, "get_data_health", arguments).await.data();
}

/// The fault breaks off a scan that has already moved R5 to R6. What it left must
/// not pass for good data, neither in FAULT nor once the engine runs again.
#[tokio::test]
async fn data_of_a_broken_scan_is_not_good_after_a_restart() {
    let lab = Lab::new().await;
    let memory = &lab.memory;
    memory.set_cycle_ms(5);
    memory.set_holding(1, 1).unwrap();
    lab.symbols
        .replace(vec![tag("moved", MemArea::Holding, 6, DataType::Word)]);
    let engine = PlcEngine::new(Arc::clone(memory));
    let rungs = vec![
        LadderElement::Move {
            id: "mov".into(),
            source: Address::holding(5),
            dest: Address::holding(6),
            data_type: NumType::Word,
        },
        LadderElement::Math {
            id: "div".into(),
            op: MathOp::Div,
            a: Address::holding(0),
            b: Address::holding(1),
            dest: Address::holding(2),
            data_type: NumType::Word,
        },
    ];
    engine.load_program(compile(program(rungs)).unwrap());
    engine.start(Quiet).unwrap();
    wait_until(|| {
        let read = memory.read_points(&[]);
        read.is_some_and(|r| r.scan_age.is_some())
    });
    assert_eq!(lab.read(&["moved"]).await[0]["quality"], "good");
    memory.set_holding(1, 0).unwrap();
    memory.set_holding(5, 77).unwrap();
    wait_until(|| memory.run_state() == PlcRunState::Fault);
    // A scan could start between the two writes above, so one more, broken after
    // the move for certain, runs before the image is looked at.
    engine.start(Quiet).unwrap();
    wait_until(|| memory.run_state() == PlcRunState::Fault);
    assert_eq!(memory.get_holding(6).unwrap(), 77);
    assert_eq!(lab.read(&["moved"]).await[0]["value"], Value::Null);

    // The program still faults, so no scan of a new run ever ends.
    for _ in 0..20 {
        engine.start(Quiet).unwrap();
        let value = lab.read(&["moved"]).await.remove(0);
        assert_ne!(value["quality"], "good", "{value}");
        assert_eq!(value["freshness"], "unknown", "{value}");
        wait_until(|| memory.run_state() == PlcRunState::Fault);
    }
}

/// STOP clears Q after the last scan, so that scan does not vouch for it.
#[tokio::test]
async fn data_after_stop_is_not_dated_by_the_last_scan() {
    let lab = Lab::new().await;
    let engine = PlcEngine::new(Arc::clone(&lab.memory));
    engine.start(Quiet).unwrap();
    wait_until(|| lab.memory.scan_count() > 2);
    engine.stop();
    let value = lab.read(&["s_q0"]).await.remove(0);
    assert_eq!(value["quality"], "uncertain");
    assert_eq!(value["freshness"], "unknown");
    assert_eq!(value["receivedAtUtc"], Value::Null);
}

/// Nothing is given out while Q is being cleared, by STOP or by a reset. The held
/// lock keeps the clearing from ending.
#[test]
fn data_is_not_read_in_the_middle_of_a_stop_or_a_reset() {
    let memory = PlcMemory::new().into_arc();
    let engine = PlcEngine::new(Arc::clone(&memory));
    engine.start(Quiet).unwrap();
    wait_until(|| memory.scan_count() > 2);
    let stop: Box<dyn FnOnce() + Send> = Box::new(move || engine.stop());
    let reset: Box<dyn FnOnce() + Send> = {
        let memory = Arc::clone(&memory);
        Box::new(move || memory.reset_process_image())
    };
    for clear in [stop, reset] {
        let held = memory.hold_coils();
        let clearing = std::thread::spawn(clear);
        // A scan of the running engine is refused for a moment only; what waits
        // for the lock is refused for as long as it waits.
        let end = Instant::now() + Duration::from_millis(300);
        let mut last_success = None;
        while Instant::now() < end {
            if memory.read_points(&[]).is_some() {
                last_success = Some(Instant::now());
            }
        }
        assert!(last_success.is_none_or(|at| end - at > Duration::from_millis(150)));
        drop(held);
        clearing.join().unwrap();
        assert!(memory.read_points(&[]).is_some());
    }
}
