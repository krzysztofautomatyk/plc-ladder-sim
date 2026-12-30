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
