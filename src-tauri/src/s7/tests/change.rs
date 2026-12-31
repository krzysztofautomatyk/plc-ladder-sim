//! A changed program for a CPU that runs.

use super::*;
use crate::s7::sim::{Action, Simulator, State};

fn program(mirror: &Mirror) -> Arc<crate::s7::ir::Program> {
    Arc::new(build(mirror, &mirror.cpus[0]))
}

/// The CPU goes on with the program of `made`.
fn onto(cpu: &Cpu, made: Made) -> (Cpu, crate::s7::exec::Carried) {
    cpu.carried(program(&made.mirror()))
}

fn running(made: Made) -> Arc<Simulator> {
    let sim = Simulator::new();
    sim.load(&made.mirror(), "old", 0).unwrap();
    steps(&sim, 3);
    sim
}

fn steps(sim: &Arc<Simulator>, n: usize) {
    for _ in 0..n {
        sim.control(Action::Step).unwrap();
    }
}

fn value(sim: &Simulator, name: &str) -> String {
    let read = sim.read(&[name.to_string()]).unwrap().remove(0);
    read.map(|r| r.value).unwrap_or_else(|| "none".into())
}

const FACE: &[(&str, &str)] = &[
    ("Input", "go Bool"),
    ("Static", "t TON_TIME; n Int; list Array[1..3] of Int"),
];
const BODY: &str =
    "#t(IN := #go, PT := T#1s); #n += 1; #list[2] := #n; \"D\".done := #t.Q; \"D\".e := #t.ET;";

fn timed(extra: &str, main: &str) -> Made {
    Made::new()
        .db(
            "D",
            &format!("{extra}done Bool; e Time; sum DInt; text String[20]"),
        )
        .scl("FB", "Work", &[FACE[0], FACE[1]], BODY)
        .instance("I", "Work")
        .main(main)
}
const MAIN: &str = "\"I\"(go := TRUE); \"D\".sum += 1; %MW10 := %MW10 + 1;";

/// The best proof of all: nobody can tell that anything has happened.
#[test]
fn the_same_program_goes_on_as_if_nothing_was() {
    let mut one = timed("", MAIN).cpu();
    scans(&mut one, 37);
    set(&mut one, "\"D\".text", "'kept'");
    let (mut two, carried) = onto(&one, timed("", MAIN));
    assert_eq!(carried, Default::default());
    assert_eq!(one.mem.differs(&two.mem), None);
    for _ in 0..100 {
        scans(&mut one, 1);
        scans(&mut two, 1);
        assert_eq!(one.mem.differs(&two.mem), None);
    }
    assert_eq!((one.now, one.scans), (two.now, two.scans));
    assert_eq!(get(&two, "\"D\".done"), "TRUE");
}

#[test]
fn values_follow_their_names_to_other_places() {
    let mut cpu = timed("", MAIN).cpu();
    scans(&mut cpu, 50);
    set(&mut cpu, "\"D\".text", "'kept'");
    // Another block in front, a member in front, and one with another type.
    let made = Made::new()
        .db("Before", "x Int := 7")
        .db(
            "D",
            "first Bool; new Int := 5; done Bool; e Time; sum Int; text String[20]",
        )
        .scl(
            "FB",
            "Work",
            &[
                FACE[0],
                (
                    "Static",
                    "more DInt := 9; t TON_TIME; n Int; list Array[1..3] of Int",
                ),
            ],
            BODY,
        )
        .instance("I", "Work")
        .main("\"I\"(go := TRUE);");
    let (mut cpu, carried) = onto(&cpu, made);
    let now = [
        "\"D\".new",
        "\"D\".text",
        "\"I\".n",
        "\"I\".list[2]",
        "\"I\".more",
        "\"D\".sum",
        "\"Before\".x",
        "%MW10",
    ]
    .map(|n| get(&cpu, n));
    assert_eq!(now, ["5", "'kept'", "50", "50", "9", "0", "7", "16#0032"]);
    assert_eq!(
        carried.fresh,
        [
            "\"Before\"",
            "\"D\".first",
            "\"D\".new",
            "\"D\".sum",
            "\"I\".more"
        ]
    );
    assert_eq!(carried.changed, ["D", "I"]);
    // The timer runs on: half of its second is over.
    scans(&mut cpu, 49);
    assert_eq!(get(&cpu, "\"D\".done"), "FALSE");
    scans(&mut cpu, 3);
    assert_eq!(get(&cpu, "\"D\".done"), "TRUE");
}

#[test]
fn arrays_of_structures_and_other_bounds() {
    let made = |kind: &str, list: &str| {
        Made::new()
            .udt("U", kind)
            .db("D", &format!("x Array[0..1, 5..6] of \"U\"; {list}"))
            .main("")
    };
    let mut cpu = made("a Bool; b Int", "l Array[0..3] of Int").cpu();
    set(&mut cpu, "\"D\".x[1, 5].b", "12");
    set(&mut cpu, "\"D\".l[2]", "3");
    let (cpu, carried) = onto(&cpu, made("a Bool; c Int; b Int", "l Array[0..9] of Int"));
    assert_eq!(get(&cpu, "\"D\".x[1, 5].b"), "12");
    assert_eq!(get(&cpu, "\"D\".l[2]"), "0");
    assert_eq!(carried.fresh[0], "\"D\".x[0, 5].c");
    assert_eq!(carried.fresh[2], "\"D\".x[1, 5].c");
    assert_eq!(carried.fresh[4], "\"D\".l");
}

/// A block of the clock that comes in late does not catch up with the past, and the blocks of
/// the start do not run again.
#[test]
fn organization_blocks_keep_their_moment() {
    let ob = |name: &str, number: u32, facts: Value, text: &str| {
        json!({"kind": "block", "class": "OB", "language": "SCL", "name": name, "number": number,
            "body": {"facts": facts, "sections": [section("Temp", "t Int")], "networks": [{"language": "SCL", "text": text}]}})
    };
    let cyclic = |name: &str, number: u32, ms: u32, text: &str| {
        ob(
            name,
            number,
            json!({"SecondaryType": "CyclicInterrupt", "CyclicTime": (ms * 1000).to_string()}),
            text,
        )
    };
    let made = |late: bool| {
        let made = Made::new().db("D", "s Int; a Int; b Int").item(ob(
            "Start",
            100,
            json!({"SecondaryType": "Startup"}),
            "\"D\".s += 1;",
        ));
        // The new one stands in front of the old one.
        let made = match late {
            true => made.item(cyclic("B", 31, 100, "\"D\".b += 1;")),
            false => made,
        };
        made.item(cyclic("A", 30, 100, "\"D\".a += 1;"))
    };
    let mut cpu = made(false).cpu();
    scans(&mut cpu, 1005);
    let before: i64 = get(&cpu, "\"D\".a").parse().unwrap();
    assert!(before > 50, "{before}");
    let (mut cpu, _) = onto(&cpu, made(true));
    scans(&mut cpu, 100);
    let count = |name: &str| get(&cpu, name).parse::<i64>().unwrap();
    assert_eq!(count("\"D\".a") - before, 10);
    assert!((9..=10).contains(&count("\"D\".b")));
    assert_eq!(count("\"D\".s"), 1);
}

#[test]
fn what_is_wrong_is_not_taken_and_the_old_program_runs_on() {
    let old = || Made::new().db("D", "n DInt; i Int := 9; q Int; list Array[0..3] of Int");
    let sim = running(old().main("\"D\".n += 1;"));
    let try_it = |made: Made| sim.change(&made.mirror(), "new", 0).unwrap();
    // It does not know the block, it stops the CPU, it cannot be read.
    let nobody = try_it(old().main("\"D\".n += 100; \"Nobody\"();"));
    assert!(!nobody.refused[0].stops && nobody.refused[0].block == "Main");
    let index = try_it(old().main("\"D\".n += 100; \"D\".q := \"D\".list[\"D\".i];"));
    let why = &index.refused[0];
    assert_eq!(
        (why.kind.as_str(), why.block.as_str(), why.stops),
        ("index", "Main", true)
    );
    assert!(!try_it(old().main("\"D\".n := := 1;")).refused.is_empty());
    assert_eq!(
        (value(&sim, "\"D\".n"), sim.mirror()),
        ("3".into(), "old".into())
    );
    steps(&sim, 1);
    assert_eq!(value(&sim, "\"D\".n"), "4");
    assert_eq!(sim.status().events, vec![], "the trial leaves no trace");
    // And a good one.
    let good = try_it(old().main("\"D\".n += 100;"));
    assert_eq!(
        (good.refused.len(), good.status.scans, good.status.state),
        (0, 4, State::Pause)
    );
    steps(&sim, 1);
    assert_eq!(
        (value(&sim, "\"D\".n"), sim.mirror()),
        ("104".into(), "new".into())
    );
}

#[test]
fn forces_stay_or_the_program_is_not_taken() {
    let made = |members: &str| Made::new().db("D", members).main("\"D\".b := FALSE;");
    let sim = running(made("a Int; b Bool"));
    sim.force("\"D\".b", Some("1")).unwrap();
    let gone = sim.change(&made("a Int; b Int").mirror(), "x", 0).unwrap();
    assert!(gone
        .refused
        .iter()
        .any(|r| r.kind == "force" || r.kind == "type" || r.kind == "text"));
    let gone = sim.change(&Made::new().db("D", "a Int").main("").mirror(), "x", 0);
    let gone = gone.unwrap().refused;
    assert_eq!(
        (gone[0].kind.as_str(), gone[0].text.as_str()),
        ("force", "\"D\".b")
    );
    let moved = sim.change(
        &made("z Array[0..9] of Int; a Int; b Bool").mirror(),
        "x",
        0,
    );
    assert!(moved.unwrap().refused.is_empty());
    steps(&sim, 1);
    assert_eq!(value(&sim, "\"D\".b"), "TRUE");
}

/// A saved state and a curve know places in the memory of the program that made them.
#[test]
fn no_old_place_is_used_in_the_new_memory() {
    let made = |members: &str| Made::new().db("D", members).main("\"D\".n += 1;");
    let sim = running(made("n DInt; r Real"));
    let names = ["\"D\".n".to_string(), "\"D\".r".into()];
    sim.curves(&names).unwrap();
    steps(&sim, 1);
    sim.control(Action::Save).unwrap();
    let change = sim.change(
        &made("x Array[0..9] of Int; n DInt; r Int").mirror(),
        "x",
        0,
    );
    assert!(!change.unwrap().status.saved);
    assert!(sim.control(Action::Restore).is_err());
    steps(&sim, 1);
    let curves = sim.curves(&names).unwrap();
    assert_eq!(curves[0].as_ref().unwrap()[0].2, 5.0);
    assert_eq!(
        curves[1].as_ref().map(Vec::len),
        Some(0),
        "another type is another curve"
    );
}

#[test]
fn only_a_cpu_that_runs_can_be_changed() {
    let made = || Made::new().db("D", "n DInt").main("\"D\".n += 1;");
    let sim = Simulator::new();
    let no = |sim: &Simulator| sim.change(&made().mirror(), "x", 0).unwrap_err();
    assert!(no(&sim).starts_with("S7_NOT_LOADED"));
    sim.load(&made().mirror(), "old", 0).unwrap();
    assert!(no(&sim).starts_with("S7_NOT_RUNNING"));
    // With its thread, and without a stop.
    sim.settings(1, 0.0).unwrap();
    sim.control(Action::Run).unwrap();
    for _ in 0..5 {
        let change = sim.change(&made().mirror(), "x", 0).unwrap();
        assert_eq!((change.refused.len(), change.status.state), (0, State::Run));
    }
    let status = sim.control(Action::Pause).unwrap();
    assert_eq!(value(&sim, "\"D\".n"), status.scans.to_string());
}

#[test]
fn the_plant_stands_and_moves_as_it_did() {
    use crate::s7::plant::{Plan, Plant};
    let made = |extra: &str| {
        Made::new()
            .db("D", &format!("{extra}in Bool; go Bool := TRUE"))
            .main("")
    };
    let plan: Plan = serde_json::from_value(json!({
        "links": [{"to": "\"Gone\".x", "when": "TRUE"}, {"to": "\"D\".in", "when": "\"D\".go", "onMs": 200}],
        "tracks": [{"name": "T", "length": 10.0, "speed": 1.0}], "carriers": [{"name": "C", "track": "T", "at": 0.0}]}))
    .unwrap();
    let mut cpu = made("").cpu();
    let mut plant = Plant::new(plan, &cpu.program);
    let step = |cpu: &mut Cpu, plant: &mut Plant, n: usize| {
        for _ in 0..n {
            scans(cpu, 1);
            plant.step(cpu);
        }
    };
    step(&mut cpu, &mut plant, 15);
    let at = plant.picture(&cpu).carriers[0].unwrap().1;
    assert!(at > 0.1);
    let (mut cpu, _) = onto(&cpu, made("first Array[0..9] of Int; "));
    let mut plant = plant.carried(&cpu.program);
    assert_eq!(plant.picture(&cpu).carriers[0].unwrap().1, at);
    step(&mut cpu, &mut plant, 4);
    assert_eq!(get(&cpu, "\"D\".in"), "FALSE", "the delay goes on");
    step(&mut cpu, &mut plant, 3);
    assert_eq!(get(&cpu, "\"D\".in"), "TRUE");
}
