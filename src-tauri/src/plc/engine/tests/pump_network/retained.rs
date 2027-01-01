//! The network goes on after a restart with what the project keeps, and its pumps start safely.

use super::*;
use crate::retain::Plan;

const COUNTERS: [&str; 7] = [
    "Pumps.P1.Starts",
    "Pumps.P2.Starts",
    "Pumps.P1.RunSeconds",
    "Pumps.P2.RunSeconds",
    "PumpedVolume_m3",
    "InflowVolume_m3",
    "OverflowVolume_m3",
];

/// The controller after a loss of power: new timers and outputs, the project, then the kept values.
fn restarted(before: &Network) -> Network {
    let plan = Plan::of(PROJECT).unwrap().unwrap();
    let (_, text) = plan.image(before.run.memory()).unwrap();
    let after = Network::new();
    plan.put(&text, after.run.memory()).unwrap();
    after
}

/// Sewage in all tanks, in the pipes and already handed over by them, in tenths of a litre.
fn in_the_network(net: &Network) -> i64 {
    let word = |at| i64::from(net.run.memory().get_memory_word(at).unwrap());
    let pipes = (1u16..).zip(&net.stations).map(|(n, s)| {
        let last = s.delay as u16;
        (1..=last).map(|i| word(10 * n + i)).sum::<i64>()
    });
    let plant = (word(916) << 16 | word(917)) * 1000 + word(911);
    (0..8).map(|i| net.volume(i)).sum::<i64>() + pipes.sum::<i64>() + plant
}

#[test]
fn a_restart_loses_no_setpoint_no_counter_and_no_litre() {
    let mut net = Network::new();
    net.seconds(1);
    net.set(3, "Setpoints.Start_cm", 1111);
    net.set(4, "Setpoints.OwnInflow_lps", 77);
    net.set(6, "Commands.P2Withdraw", 1);
    net.seconds(900);
    let wet = net.until(900, "two pumps at once", |n| {
        (0..8).filter(|&i| n.get(i, "Outflow_lps") > 0).count() >= 2
    });
    assert!(wet < 900);
    let mut after = restarted(&net);
    assert_eq!(in_the_network(&after), in_the_network(&net));
    for i in 0..8 {
        for name in COUNTERS {
            assert_eq!(after.get(i, name), net.get(i, name), "{name} of {i}");
        }
    }
    assert_eq!(after.get(3, "Setpoints.Start_cm"), 1111);
    assert_eq!(after.get(4, "Setpoints.OwnInflow_lps"), 77);

    // No pump before the supply has been good for 5 s, then each start counts once.
    after.seconds(4);
    for i in 0..8 {
        assert!(!after.on(i, "Pumps.P1.Running") && !after.on(i, "Pumps.P2.Running"));
        let starts = |n: &Network| n.get(i, "Pumps.P1.Starts") + n.get(i, "Pumps.P2.Starts");
        assert_eq!(starts(&after), starts(&net));
    }
    after.seconds(4);
    for i in 0..8 {
        for p in ["P1", "P2"] {
            let (starts, running) = (format!("Pumps.{p}.Starts"), format!("Pumps.{p}.Running"));
            let more = after.get(i, &starts) - net.get(i, &starts);
            assert_eq!(more, after.get(i, &running), "{p} of {i}");
        }
        let demand = |n: &Network| n.on(i, "State.Demand");
        assert!(!demand(&net) || demand(&after), "the call of {i} goes on");
        assert_eq!(after.alarms(i), net.alarms(i));
    }
    after.seconds(300);
    assert_eq!(after.get(3, "Setpoints.Start_cm"), 1111);
    assert!(after.on(6, "Pumps.P2.Withdrawn"));
}

#[test]
fn a_hand_command_and_a_simulated_fault_end_with_the_restart_but_the_mode_and_a_fault_stay() {
    let mut net = Network::new();
    net.seconds(8);
    net.set(0, "Commands.Manual", 1);
    net.seconds(1);
    net.set(0, "Commands.P2On", 1);
    net.set(0, "Commands.SimP1Fault", 1);
    net.set(0, "Commands.SimRain", 1);
    net.set(0, "Commands.Mute", 1);
    net.seconds(3);
    assert!(net.on(0, "Pumps.P2.Running") && net.on(0, "Pumps.P1.Fault"));
    let mut after = restarted(&net);
    after.seconds(20);
    for name in ["P2On", "SimP1Fault", "SimRain", "Ack", "Reset"] {
        assert_eq!(after.get(0, &format!("Commands.{name}")), 0, "{name}");
    }
    assert!(!after.on(0, "State.Auto") && !after.on(0, "Pumps.P2.Running"));
    assert!(after.on(0, "Pumps.P1.Fault") && !after.on(0, "Outputs.Horn"));
    after.set(0, "Commands.Reset", 1);
    after.seconds(1);
    assert!(!after.on(0, "Pumps.P1.Fault"));
}
