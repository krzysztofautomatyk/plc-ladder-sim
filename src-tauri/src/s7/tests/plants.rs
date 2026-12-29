//! Drives, carriers and the start of a line.

use super::*;

#[test]
fn a_drive_goes_through_its_states() {
    use crate::s7::plant::{Plan, Plant};
    let mut cpu = Made::new().db("D", "sto Bool := TRUE").main("").cpu();
    let plan: Plan = serde_json::from_value(json!({"drives": [{"name": "M1", "input": 100, "output": 100, "reference": 1500.0,
        "highest": 1500.0, "up": 1.0, "down": 1.0, "quick": 0.2, "metresPerTurn": 0.04, "released": "\"D\".sto",
        "actuals": ["status", "speed", "", "fault"]}],
        "pulses": [{"to": "%I0.0", "drive": "M1", "every": 0.2}]}))
    .unwrap();
    let mut plant = Plant::new(plan, &cpu.program);
    assert_eq!(plant.problems, vec![]);
    let mut go = |cpu: &mut Cpu, word: &str, scans: usize| {
        set(cpu, "%QW100", word);
        for _ in 0..scans {
            plant.step(cpu);
            cpu.now += cpu.cycle;
        }
        let m = plant.picture(cpu).drives.remove(0).unwrap();
        (
            format!("{:?}", m.state),
            m.speed.round() as i64,
            m.status & 0b100_1111,
        )
    };
    set(&mut cpu, "%QW102", "16#2000");
    // ON at once after power up does nothing: it has to go away first.
    assert_eq!(
        go(&mut cpu, "16#047F", 3),
        ("Inhibited".into(), 0, 0b100_0000)
    );
    assert_eq!(
        go(&mut cpu, "16#047E", 1),
        ("ReadyToSwitchOn".into(), 0, 0b000_0001)
    );
    assert_eq!(
        go(&mut cpu, "16#047F", 2),
        ("Running".into(), 15, 0b000_0111)
    );
    assert_eq!(
        go(&mut cpu, "16#047F", 49).1,
        750,
        "half a second to half the speed"
    );
    assert_eq!(get(&cpu, "%IW102"), "16#2000");
    // OFF1 brakes along the ramp, and ON is taken again at standstill.
    assert_eq!(
        go(&mut cpu, "16#047E", 25),
        ("Stopping".into(), 375, 0b000_0011)
    );
    assert_eq!(go(&mut cpu, "16#047E", 30).0, "ReadyToSwitchOn");
    go(&mut cpu, "16#047F", 60);
    // OFF3 brakes quickly and inhibits a new start.
    assert_eq!(go(&mut cpu, "16#047B", 12).0, "Inhibited");
    go(&mut cpu, "16#047E", 1);
    assert_eq!(go(&mut cpu, "16#047F", 60).0, "Running");
    // Safe torque off: at once, and it does not start again by itself.
    set(&mut cpu, "\"D\".sto", "0");
    assert_eq!(go(&mut cpu, "16#047F", 1).0, "Inhibited");
    set(&mut cpu, "\"D\".sto", "1");
    assert_eq!(go(&mut cpu, "16#047F", 5).0, "Inhibited");
}

#[test]
fn carriers_queue_at_a_stop_and_move_on() {
    use crate::s7::plant::{Plan, Plant};
    let mut cpu = Made::new()
        .db("D", "open Bool; at Bool; valve Bool; left Bool")
        .main("")
        .cpu();
    let plan: Plan = serde_json::from_value(json!({"spacing": 1.0,
        "links": [{"to": "\"D\".valve", "when": "\"D\".open", "onMs": 30, "offMs": 0}],
        "drives": [{"name": "Chain", "input": 0, "output": 0, "metresPerTurn": 0.6, "up": 0.0, "actuals": ["status"]}],
        "tracks": [{"name": "A", "length": 5.0, "drive": "Chain", "stops": [{"at": 4.0, "open": "\"D\".valve"}],
            "sensors": [{"to": "\"D\".at", "from": 3.9, "until": 4.1}], "exits": [{"to": "B", "when": "\"D\".left"}, {"to": "C"}]},
            {"name": "B", "length": 2.0, "drive": "Chain"}, {"name": "C", "length": 2.0, "drive": "Chain"},
            {"name": "Bad", "length": 1.0, "drive": "Nobody"}],
        "carriers": [{"name": "1", "track": "A", "at": 2.0}, {"name": "2", "track": "A", "at": 0.5}]}))
    .unwrap();
    let mut plant = Plant::new(plan, &cpu.program);
    assert_eq!(plant.problems.len(), 1, "a track without its drive is told");
    let mut go = |cpu: &mut Cpu, scans: usize| {
        for _ in 0..scans {
            plant.step(cpu);
            cpu.now += cpu.cycle;
        }
        let all = plant.picture(cpu).carriers.into_iter();
        all.map(Option::unwrap).collect::<Vec<_>>()
    };
    set(&mut cpu, "%QW2", "16#4000");
    set(&mut cpu, "%QW0", "16#047E");
    go(&mut cpu, 2);
    set(&mut cpu, "%QW0", "16#047F");
    // 15 m/s: both reach the stop, one behind the other.
    assert_eq!(go(&mut cpu, 60), [(0, 4.0), (0, 3.0)]);
    assert_eq!(get(&cpu, "\"D\".at"), "TRUE");
    set(&mut cpu, "\"D\".open", "1");
    let after = go(&mut cpu, 60);
    assert_eq!(
        after,
        [(2, 2.0), (2, 1.0)],
        "through the second way, to the end"
    );
    assert_eq!(get(&cpu, "\"D\".at"), "FALSE");
}

#[test]
fn a_plan_tells_what_keeps_the_line_from_running() {
    use crate::s7::plant::{Fault, Missing, Plan, Plant, When};
    let mut cpu = signals().cpu();
    let when = |text: &str| When::read(&cpu.program, text).unwrap();
    let why = |cpu: &Cpu, w: &When| {
        let mut out = Vec::new();
        w.why(cpu, true, &mut out);
        let one = |m: Missing| format!("{}={} {}", m.name, m.value, m.wanted);
        out.into_iter().map(one).collect::<Vec<_>>()
    };
    let all = when("\"D\".stop AND NOT \"D\".left AND \"D\".speed > 5");
    assert_eq!(
        why(&cpu, &all),
        ["\"D\".stop=FALSE TRUE", "\"D\".speed=0 > 5 (5)"]
    );
    set(&mut cpu, "\"D\".left", "1");
    set(&mut cpu, "\"D\".stop", "1");
    set(&mut cpu, "\"D\".speed", "6");
    assert_eq!(why(&cpu, &all), ["\"D\".left=TRUE FALSE"]);
    assert!(When::read(&cpu.program, &"NOT ".repeat(3000)).is_err());
    assert!(When::read(&cpu.program, &format!("{}TRUE", "NOT ".repeat(1500))).is_err());

    let plan: Plan = serde_json::from_value(json!({
        "initial": [{"to": "\"D\".speed", "value": "fast"}, {"to": "\"D\".left", "value": "1"},
            {"to": "\"D\".left", "value": "0"}, {"to": "\"D\".stop", "value": "1", "origin": "moon"}],
        "links": [{"to": "\"D\".stop", "when": "TRUE"}],
        "controls": [{"to": "\"D\".start", "mode": "button"}, {"to": "\"D\".none", "mode": "lever"}],
        "ready": [{"label": "Runs", "when": "\"D\".gone"}]}))
    .unwrap();
    let kinds: Vec<Fault> = Plant::new(plan, &cpu.program)
        .problems
        .iter()
        .map(|p| p.kind)
        .collect();
    assert_eq!(
        kinds,
        [
            Fault::Missing,
            Fault::Missing,
            Fault::Value,
            Fault::Twice,
            Fault::Word,
            Fault::Driven,
            Fault::Word
        ]
    );
}

#[test]
fn what_the_program_does_not_have_moves_nothing_else() {
    use crate::s7::plant::{Plan, Plant};
    let cpu = signals().cpu();
    let track = |stops: Value| json!([{"name": "T", "length": 9.0, "speed": 1.0, "stops": stops}]);
    let plan: Plan = serde_json::from_value(json!({
        "drives": [{"name": "Bad", "released": "\"D\".none"}, {"name": "Good"}],
        "tracks": track(json!([{"at": 5.0, "open": "TRUE"}, {"at": 2.0, "open": "FALSE"}, {"at": 1.0, "open": "\"D\".none"}])),
        "carriers": [{"name": "Lost", "track": "none"}, {"name": "There", "track": "T", "at": 3.0}]}))
    .unwrap();
    let mut plant = Plant::new(plan, &cpu.program);
    let p = plant.picture(&cpu);
    assert!(p.drives[0].is_none() && p.drives[1].is_some());
    assert_eq!(p.carriers, [None, Some((0, 3.0))]);
    assert_eq!(p.stops, [[true, false, false]]);
    assert!(!plant.trip(0, true) && plant.trip(1, true));
    assert!(!plant.put(0, 0, 1.0) && plant.put(1, 0, 1.0));
}

#[test]
fn a_stop_and_a_start_bring_the_plant_back_and_new_texts_do_not() {
    use crate::s7::plant::Plan;
    use crate::s7::sim::{Action, Simulator, State};
    let plan = |value: &str, label: &str| -> Plan {
        serde_json::from_value(
            json!({"initial": [{"to": "\"D\".stop", "value": value, "label": label}]}),
        )
        .unwrap()
    };
    let sim = Simulator::new();
    sim.load(&signals().mirror(), "x", 0).unwrap();
    assert_eq!(sim.plant(Some(plan("TRUE", "a"))).unwrap(), vec![]);
    let read = || {
        let all = sim.read(&["\"D\".stop".into()]).unwrap();
        all[0].as_ref().unwrap().value.clone()
    };
    sim.control(Action::Step).unwrap();
    sim.write("\"D\".stop", "FALSE").unwrap();
    // What the user has changed stays when only a text is new.
    sim.plant(Some(plan("TRUE", "b"))).unwrap();
    assert_eq!(read(), "FALSE");
    sim.control(Action::Stop).unwrap();
    sim.control(Action::Run).unwrap();
    assert_eq!(read(), "TRUE");
    sim.control(Action::Pause).unwrap();
    assert_eq!(sim.status().state, State::Pause);
    let said = sim
        .ask(&["\"D\".run".into(), "\"D\".none".into()], true)
        .unwrap();
    assert_eq!((said[0].holds, said[0].missing.len()), (false, 1));
    assert!(said[1].error.is_some());
}

#[test]
fn a_missing_signal_keeps_the_name_that_leads_to_it() {
    use crate::s7::plant::When;
    let cpu = Made::new()
        .db("D", "a Array[0..3] of Bool; b Bool; c Bool")
        .main("")
        .cpu();
    let missing = |text: &str| {
        let mut out = Vec::new();
        When::read(&cpu.program, text)
            .unwrap()
            .why(&cpu, true, &mut out);
        out.into_iter()
            .map(|m| (m.name, m.choice))
            .collect::<Vec<_>>()
    };
    assert_eq!(missing("\"D\".a[2]"), [("\"D\".a[2]".to_string(), false)]);
    // One side of an OR is enough; what has to be there in any case is no choice.
    let both = missing("(\"D\".b OR \"D\".c) AND \"D\".a[1]");
    let choices: Vec<bool> = both.iter().map(|m| m.1).collect();
    assert_eq!(choices, [true, true, false]);
}

/// A start button at 0 ms, and one that is held shorter than a scan takes.
#[test]
fn a_button_of_the_start_is_pressed_at_once_and_let_go() {
    use crate::s7::plant::{Plan, Plant};
    let mut cpu = Made::new().db("D", "a Bool; b Bool").main("").cpu();
    cpu.cycle = 100;
    let plan: Plan = serde_json::from_value(json!({"start": [
        {"to": "\"D\".a", "at": 0, "hold": 150}, {"to": "\"D\".b", "at": 100, "hold": 10}]}))
    .unwrap();
    let mut plant = Plant::new(plan, &cpu.program);
    let round = |cpu: &mut Cpu, plant: &mut Plant| {
        cpu.scan();
        plant.step(cpu);
        [get(cpu, "\"D\".a"), get(cpu, "\"D\".b")]
    };
    assert_eq!(round(&mut cpu, &mut plant), ["FALSE", "FALSE"]);
    // A second start presses them again.
    for _ in 0..2 {
        plant.launch(&cpu);
        assert_eq!(round(&mut cpu, &mut plant), ["TRUE", "TRUE"]);
        assert_eq!(round(&mut cpu, &mut plant), ["FALSE", "FALSE"]);
        assert_eq!(round(&mut cpu, &mut plant), ["FALSE", "FALSE"]);
    }
}
