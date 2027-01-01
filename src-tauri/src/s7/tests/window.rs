//! Names, typed values and the thread.

use super::*;

#[test]
fn names_lead_to_places_and_back() {
    let cpu = Made::new()
        .udt("U", "a Bool; t TON_TIME")
        .db("D", "x Array[1..2, 0..1] of \"U\"; my-name Int")
        .main("")
        .cpu();
    for name in ["\"D\".x[2, 1].t", "\"D\".x[1, 0].t", "\"D\".\"my-name\""] {
        let at = find::locate(&cpu.program, name).unwrap();
        assert_eq!(find::name_of(&cpu.program, at), name);
    }
    assert!(find::locate(&cpu.program, "\"D\".x[3, 0].t").is_none());
    assert!(find::locate(&cpu.program, "\"Nobody\".x").is_none());
}

#[test]
fn typed_values_must_have_room() {
    use crate::s7::types::Elem;
    use crate::s7::value::show;
    let typed = |text: &str, e| find::typed(text, e).map(|v| show(&v, Some(e)));
    assert_eq!(typed("40000", Elem::Int), None);
    assert_eq!(typed("16#FFFF", Elem::Int).as_deref(), Some("-1"));
    assert_eq!(typed("1,5", Elem::Real).as_deref(), Some("1.5"));
    assert_eq!(typed("5s", Elem::Time).as_deref(), Some("T#5s"));
    assert_eq!(typed("true", Elem::Bool).as_deref(), Some("TRUE"));
    assert_eq!(typed("2", Elem::Bool), None);
}

/// The window asks four times a second, and still sees what a single scan has done.
#[test]
fn a_curve_keeps_the_pulse_of_one_scan() {
    use crate::s7::sim::{Action, Simulator};
    let made = Made::new()
        .db("D", "n DInt; pulse Bool; text String")
        .main("\"D\".n += 1; \"D\".pulse := \"D\".n = 30;");
    let mirror: Mirror = serde_json::from_value(
        json!({"format": 1, "cpus": [{"name": "PLC", "items": made.items}]}),
    )
    .unwrap();
    let sim = Simulator::new();
    assert!(sim.curves(&[]).is_err());
    sim.load(&mirror, "id", 0).unwrap();
    sim.settings(10, 0.0).unwrap();
    let names = ["pulse", "n", "text", "none"].map(|n| format!("\"D\".{n}"));
    sim.curves(&names).unwrap();
    for _ in 0..60 {
        sim.control(Action::Step).unwrap();
    }
    let curves = sim.curves(&names).unwrap();
    // 25 scans make a point; the first one ends a scan earlier.
    let pulse = curves[0].clone().unwrap();
    assert_eq!(pulse, [(0.0, 0.0, 0.0), (0.0, 1.0, 0.0), (0.0, 0.0, 0.0)]);
    assert_eq!(curves[1].as_ref().unwrap()[0], (1.0, 24.0, 24.0));
    assert!(curves[2].is_none() && curves[3].is_none());
    // A longer cycle leaves out steps, and the value holds over them.
    sim.settings(1000, 0.0).unwrap();
    sim.control(Action::Step).unwrap();
    assert_eq!(sim.curves(&names).unwrap()[0].as_ref().unwrap().len(), 7);
    sim.control(Action::Cold).unwrap();
    assert_eq!(sim.curves(&names[..1]).unwrap(), [Some(vec![])]);
}

/// A pulse of one scan starts the recording, with what was before it.
#[test]
fn a_recording_catches_the_moment() {
    use crate::s7::sim::{Action, Simulator};
    let made = Made::new()
        .db("D", "n DInt; pulse Bool; text String")
        .main("\"D\".n += 1; \"D\".pulse := \"D\".n = 30;");
    let mirror: Mirror = serde_json::from_value(
        json!({"format": 1, "cpus": [{"name": "PLC", "items": made.items}]}),
    )
    .unwrap();
    let sim = Simulator::new();
    sim.load(&mirror, "id", 0).unwrap();
    sim.settings(10, 0.0).unwrap();
    let order = |value| Some(serde_json::from_value(value).unwrap());
    let steps = |n| (0..n).for_each(|_| drop(sim.control(Action::Step).unwrap()));
    let phase = || serde_json::to_value(sim.recording().unwrap().unwrap().phase).unwrap();
    let wanted = json!({"names": ["\"D\".n"], "every": 4, "before": 2, "after": 3,
        "trigger": {"name": "\"D\".pulse", "rising": true, "level": 1.0}});
    assert!(sim.recording().unwrap().is_none());
    sim.record(order(wanted.clone())).unwrap();
    steps(29);
    assert_eq!(phase(), "waiting");
    assert!(sim.recording().unwrap().unwrap().samples.is_empty());
    steps(20);
    let done = sim.recording().unwrap().unwrap();
    assert_eq!(phase(), "done");
    let values: Vec<_> = done.samples.iter().map(|(_, v)| v[0].unwrap()).collect();
    assert_eq!(values, [24.0, 28.0, 30.0, 34.0, 38.0]);
    assert_eq!(done.trigger_ms, Some(done.samples[2].0));

    // Falling, without anything before it.
    let mut falling = wanted.clone();
    falling["trigger"]["name"] = json!("\"D\".n");
    falling["trigger"]["rising"] = json!(false);
    sim.record(order(falling)).unwrap();
    steps(50);
    assert_eq!(phase(), "waiting");
    // The variables begin anew, so what was recorded does not go on.
    sim.control(Action::Cold).unwrap();
    assert_eq!(phase(), "broken");

    let mut bad = wanted.clone();
    bad["names"] = json!(["\"D\".text"]);
    assert!(sim
        .record(order(bad))
        .unwrap_err()
        .starts_with("S7_NO_NUMBER"));
    let mut bad = wanted.clone();
    bad["names"] = json!(["\"D\".none"]);
    assert!(sim
        .record(order(bad))
        .unwrap_err()
        .starts_with("S7_NO_VARIABLE"));
    let mut bad = wanted;
    bad["after"] = json!(usize::MAX);
    assert!(sim
        .record(order(bad))
        .unwrap_err()
        .starts_with("S7_TOO_MANY"));
}

#[test]
fn the_thread_runs_and_stands_still_when_asked() {
    use crate::s7::sim::{Action, Simulator, State};
    let made = Made::new()
        .db("D", "n DInt; hold Bool")
        .main("\"D\".n += 1; \"D\".hold := FALSE;");
    let mirror: Mirror = serde_json::from_value(
        json!({"format": 1, "cpus": [{"name": "PLC", "items": made.items}]}),
    )
    .unwrap();
    let sim = Simulator::new();
    assert_eq!(sim.status().state, State::Empty);
    assert!(sim.control(Action::Run).is_err());
    assert_eq!(sim.load(&mirror, "id", 0).unwrap().state, State::Stop);
    sim.settings(5, 0.0).unwrap();
    sim.force("\"D\".hold", Some("1")).unwrap();
    sim.control(Action::Run).unwrap();
    let begin = Instant::now();
    while sim.status().scans < 20 && begin.elapsed().as_secs() < 20 {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let paused = sim.control(Action::Pause).unwrap();
    assert!(paused.scans >= 20);
    std::thread::sleep(std::time::Duration::from_millis(30));
    assert_eq!(sim.status().scans, paused.scans, "nothing moves in a pause");
    assert_eq!(sim.control(Action::Step).unwrap().scans, paused.scans + 1);
    let names = [
        "\"D\".hold".to_string(),
        "\"D\".n".into(),
        "\"D\".nothing".into(),
    ];
    let read = sim.read(&names).unwrap();
    assert_eq!(
        read[0].as_ref().map(|r| (r.value.as_str(), r.forced)),
        Some(("TRUE", true))
    );
    assert_eq!(
        read[1].as_ref().map(|r| r.value.clone()),
        Some((paused.scans + 1).to_string())
    );
    assert!(read[2].is_none());
    // The block on the screen: first asked for, then filled by a scan.
    let main = mirror.cpus[0].items[1].id;
    sim.live(Some(main), 0).unwrap();
    sim.control(Action::Step).unwrap();
    let (live, probes) = (sim.live(Some(main), 0).unwrap(), sim.probes(main).unwrap());
    assert_eq!((live.ways.len(), live.values.len()), (1, probes.len()));
    assert_eq!(live.values.last().unwrap().as_deref(), Some("FALSE"));
    sim.unload();
    assert_eq!(sim.status().state, State::Empty);
}

#[test]
fn no_speed_ends_the_thread_of_the_cpu() {
    use crate::s7::sim::{Action, Simulator, State};
    let made = Made::new().db("D", "n DInt").main("\"D\".n += 1;");
    let mirror: Mirror = serde_json::from_value(
        json!({"format": 1, "cpus": [{"name": "PLC", "items": made.items}]}),
    )
    .unwrap();
    let sim = Simulator::new();
    sim.load(&mirror, "id", 0).unwrap();
    for speed in [1e-300, f64::MIN_POSITIVE, 1e-9] {
        assert_eq!(sim.settings(1, speed).unwrap().speed, 0.01, "{speed}");
    }
    assert_eq!(sim.settings(1, 0.0).unwrap().speed, 0.0, "without a pause");
    assert_eq!(sim.settings(1, -1.0).unwrap().speed, 0.0);
    assert_eq!(sim.settings(1, f64::NAN).unwrap().speed, 1.0);
    // It scans on, so the thread lives after the first pause.
    sim.settings(1, 1e-300).unwrap();
    sim.control(Action::Run).unwrap();
    let begin = Instant::now();
    while sim.status().scans < 2 && begin.elapsed().as_secs() < 10 {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let status = sim.control(Action::Stop).unwrap();
    assert!(status.scans >= 2, "{}", status.scans);
    assert_eq!(status.state, State::Stop);
}

/// The values at the pins of one network of `Main`, as the window gets them.
fn pins(cpu: &mut Cpu, net: u32) -> Vec<(u32, String, String)> {
    let index = cpu.program.codes.iter().position(|c| c.name == "Main");
    let index = index.unwrap();
    cpu.watch.code = Some(index as u32);
    cpu.watch.ways.clear();
    assert!(cpu.scan(), "{:?}", cpu.events);
    let program = Arc::clone(&cpu.program);
    let seen = cpu.watch.ways.values().next().unwrap();
    let of = program.codes[index].probes.iter();
    of.filter(|(_, p)| p.net == net)
        .filter_map(|(reg, p)| {
            let v = match reg.checked_sub(crate::s7::ir::SHOWN) {
                Some(n) => seen.shown.get(n as usize),
                None => seen.regs.get(*reg as usize),
            };
            let v = v.filter(|v| **v != crate::s7::value::V::None)?;
            Some((
                p.part,
                p.pin.to_lowercase(),
                crate::s7::value::show(v, p.elem),
            ))
        })
        .collect()
}

#[test]
fn a_box_shows_its_result_without_current_and_without_a_wire() {
    let nets = json!([{"language": "LAD", "graph": {"parts": [
        part(1, "Contact", json!({"operand": "\"D\".on"}), json!({})),
        {"id": 2, "name": "Gt", "choices": [["SrcType", "Int"]], "reads": {"in1": "\"D\".n", "in2": "3"}},
        part(3, "Coil", json!({"operand": "\"D\".q"}), json!({})),
        {"id": 4, "name": "TON", "instance": "\"T\"", "reads": {"PT": "T#20ms"}},
    ], "wires": [[0, "", 1, "in"], [1, "out", 2, "pre"], [2, "out", 3, "in"], [0, "", 4, "IN"]]}}]);
    let mut cpu = Made::new()
        .db("D", "on Bool; n Int := 5; q Bool")
        .instance("T", "TON_TIME")
        .code("OB", "Main", &[], nets)
        .cpu();
    let value = |all: &[(u32, String, String)], id: u32, pin: &str| {
        let one = all.iter().find(|(p, n, _)| *p == id && n == pin);
        one.map(|(.., v)| v.clone())
    };
    let all = pins(&mut cpu, 1);
    assert_eq!(value(&all, 2, "result").as_deref(), Some("TRUE"), "{all:?}");
    assert_eq!(value(&all, 2, "out").as_deref(), Some("FALSE"));
    assert_eq!(value(&all, 4, "q").as_deref(), Some("FALSE"));
    set(&mut cpu, "\"D\".n", "1");
    scans(&mut cpu, 5);
    let all = pins(&mut cpu, 1);
    assert_eq!(value(&all, 2, "result").as_deref(), Some("FALSE"));
    assert_eq!(value(&all, 4, "q").as_deref(), Some("TRUE"));
}

#[test]
fn a_force_holds_within_the_cycle_whether_watched_or_not() {
    let net = |parts: Value, wires: Value| json!({"language": "LAD", "graph": {"parts": parts, "wires": wires}});
    let row = |from: &str, to: &str| {
        net(
            json!([
                part(1, "Contact", json!({"operand": from}), json!({})),
                part(2, "Coil", json!({"operand": to}), json!({}))
            ]),
            json!([[0, "", 1, "in"], [1, "out", 2, "in"]]),
        )
    };
    let nets = json!([row("\"D\".a", "\"D\".b"), row("\"D\".b", "\"D\".c"), {"language": "SCL", "text": "\"D\".n := 1;\n\"D\".m := \"D\".n;"}]);
    let mut cpu = Made::new()
        .db("D", "a Bool; b Bool; c Bool; n Int; m Int")
        .code("OB", "Main", &[], nets)
        .cpu();
    for (name, text) in [("\"D\".b", "1"), ("\"D\".n", "7")] {
        let at = find::locate(&cpu.program, name).unwrap();
        let crate::s7::types::Ty::El(elem) = cpu.program.types.info(at.ty).ty else {
            panic!()
        };
        let value = find::typed(text, elem).unwrap();
        let force = crate::s7::exec::Force { at, elem, value };
        cpu.forces.insert(name.into(), force);
    }
    for watched in [false, true] {
        cpu.watch.code = watched.then_some(0);
        scans(&mut cpu, 2);
        let all = ["b", "c", "n", "m"].map(|n| get(&cpu, &format!("\"D\".{n}")));
        assert_eq!(all, ["TRUE", "TRUE", "7", "7"], "watched: {watched}");
    }
    cpu.forces.clear();
    scans(&mut cpu, 1);
    assert_eq!(get(&cpu, "\"D\".c"), "FALSE");
}
