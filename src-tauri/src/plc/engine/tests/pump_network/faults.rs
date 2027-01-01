//! Faults, commands and setpoints of a station, also those that make no sense.

use super::*;

#[test]
fn every_simulated_fault_raises_its_alarm_and_goes_away() {
    for i in 0..8 {
        let mut net = Network::new();
        net.set(i, "Setpoints.OwnInflow_lps", 0);
        net.seconds(8);
        let level = net.design(i, "startMm") + 20;
        net.fill(i, level);
        net.seconds(3);
        let lead = if net.on(i, "Pumps.P1.Running") { 1 } else { 2 };
        assert_eq!(lead, 1, "station {i}");

        // The other pump takes over from one that fails.
        net.set(i, "Commands.SimP1Fault", 1);
        net.seconds(2);
        assert_eq!(
            net.alarms(i),
            with_any(&["Alarms.P1Motor", "Pumps.P1.Fault"])
        );
        assert!(!net.on(i, "Pumps.P1.Running") && net.on(i, "Pumps.P2.Running"));
        assert!(net.on(i, "State.LeadP2") && net.on(i, "Outputs.Horn"));
        net.set(i, "Commands.Ack", 1);
        net.seconds(1);
        assert_eq!(net.get(i, "Commands.Ack"), 0);
        assert!(!net.on(i, "Outputs.Horn") && net.on(i, "Outputs.Light"));
        assert!(!net.on(i, "Alarms.Unacknowledged"));
        // It is kept until somebody resets it, and not while the fault is there.
        net.set(i, "Commands.Reset", 1);
        net.seconds(1);
        assert!(net.on(i, "Pumps.P1.Fault"));
        net.set(i, "Commands.SimP1Fault", 0);
        net.seconds(1);
        assert!(net.on(i, "Pumps.P1.Fault"));
        net.set(i, "Commands.Reset", 1);
        net.seconds(1);
        assert_eq!(net.get(i, "Commands.Reset"), 0);
        assert_eq!(net.alarms(i), Vec::<String>::new());

        // A clogged pump: less flow, too much current.
        let fine = net.get(i, "Pumps.P2.Flow_lps");
        net.set(i, "Commands.SimP2Clog", 1);
        net.seconds(5);
        assert_eq!(net.alarms(i), vec!["Pumps.P2.Blocked"]);
        assert_eq!(net.get(i, "Pumps.P2.Flow_lps"), fine * 45 / 100);
        assert!(net.get(i, "Pumps.P2.Current_A") > net.design(i, "currentNom") * 130 / 100);
        net.set(i, "Commands.SimP2Clog", 0);
        net.seconds(3);
        assert_eq!(net.alarms(i), Vec::<String>::new());

        net.set(i, "Commands.SimPowerLoss", 1);
        net.seconds(1);
        assert_eq!(net.alarms(i), with_any(&["Alarms.Power"]));
        assert!(!net.on(i, "Pumps.P2.Running") && !net.on(i, "State.PowerReady"));
        net.set(i, "Commands.SimPowerLoss", 0);
        net.seconds(4);
        assert!(!net.on(i, "Pumps.P2.Running"));
        net.seconds(3);
        assert!(net.on(i, "Pumps.P2.Running"));

        // Without the probe the level stays as it was last, and the floats take over.
        net.set(i, "Commands.SimProbeFault", 1);
        net.seconds(3);
        assert_eq!(net.alarms(i), with_any(&["Alarms.Probe"]));
        assert!(net.on(i, "State.Emergency") && !net.on(i, "State.ProbeOk"));
        net.set(i, "Commands.SimProbeFault", 0);
        net.seconds(7);
        assert_eq!(net.alarms(i), Vec::<String>::new());
        assert!(net.on(i, "State.ProbeOk") && !net.on(i, "State.Emergency"));
    }
}

#[test]
fn floats_replace_the_probe_from_the_upper_one_to_the_lower_one() {
    let mut net = Network::new();
    net.seconds(8);
    net.set(0, "Commands.SimProbeFault", 1);
    net.set(0, "Setpoints.OwnInflow_lps", 60);
    net.until(1200, "upper float", |n| n.on(0, "Floats.High"));
    net.seconds(8);
    assert!(net.on(0, "Pumps.P1.Running") && net.on(0, "Pumps.P2.Running"));
    net.until(1200, "lower float", |n| n.on(0, "State.DryRun"));
    net.seconds(1);
    assert!(!net.on(0, "Pumps.P1.Running") && !net.on(0, "Pumps.P2.Running"));
    // For the floats this is the ordinary stop.
    assert_eq!(net.alarms(0), with_any(&["Alarms.Probe"]));
}

#[test]
fn pumps_on_floats_stop_after_an_hour() {
    let mut net = Network::new();
    net.seconds(8);
    net.set(0, "Commands.SimProbeFault", 1);
    net.set(0, "Setpoints.OwnInflow_lps", 0);
    net.seconds(3);
    let high = net.design(0, "highMm");
    net.fill(0, high);
    net.seconds(2);
    assert!(net.on(0, "State.Demand"));
    // The same level again and again, as if the lower float hung.
    let mut seconds = 0;
    while !net.on(0, "Alarms.RunLimit") {
        net.fill(0, 1000);
        for _ in 0..20 {
            net.run.scan(500).unwrap();
        }
        seconds += 10;
        assert!(seconds < 3700);
    }
    assert!(seconds > 3500, "{seconds}");
    assert!(!net.on(0, "State.Demand") && !net.on(0, "Pumps.P1.Running"));
    net.set(0, "Commands.Reset", 1);
    net.seconds(1);
    assert!(!net.on(0, "Alarms.RunLimit"));
}

#[test]
fn rain_triples_the_inflow_and_too_much_of_it_runs_over() {
    let mut net = Network::new();
    net.seconds(5);
    let dry = net.get(0, "OwnInflow_lps");
    net.set(0, "Commands.SimRain", 1);
    net.seconds(2);
    assert!((net.get(0, "OwnInflow_lps") - 3 * dry).abs() <= 3);
    net.set(0, "Setpoints.OwnInflow_lps", 200);
    net.until(900, "both pumps", |n| {
        n.on(0, "State.Join") && n.on(0, "Pumps.P1.Running") && n.on(0, "Pumps.P2.Running")
    });
    net.until(900, "high level", |n| n.on(0, "Alarms.HighLevel"));
    net.until(900, "overflow", |n| n.get(0, "OverflowFlow_lps") > 0);
    net.seconds(1);
    assert!(net.on(0, "Alarms.Overflow"));
    net.seconds(300);
    assert!(net.get(0, "Level_cm") <= net.design(0, "heightMm"));
    assert!(net.get(0, "OverflowVolume_m3") > 0);
    net.set(0, "Commands.SimRain", 0);
    net.set(0, "Setpoints.OwnInflow_lps", 35);
    net.until(1200, "end of the alarms", |n| n.alarms(0).is_empty());
}

#[test]
fn a_call_without_a_pump_is_an_alarm_after_90_s() {
    let mut net = Network::new();
    net.seconds(8);
    net.set(1, "Commands.P1Withdraw", 1);
    net.set(1, "Commands.P2Withdraw", 1);
    let start = net.design(1, "startMm");
    net.fill(1, start);
    net.seconds(80);
    assert!(net.on(1, "Pumps.P1.Withdrawn") && net.on(1, "Pumps.P2.Withdrawn"));
    assert!(net.on(1, "State.Demand") && !net.on(1, "Alarms.NoPump"));
    net.seconds(15);
    assert!(net.on(1, "Alarms.NoPump"));
    net.set(1, "Commands.Mute", 1);
    net.seconds(1);
    assert!(!net.on(1, "Outputs.Horn") && net.on(1, "Alarms.Unacknowledged"));
    net.set(1, "Commands.P2Withdraw", 0);
    net.seconds(2);
    assert!(net.on(1, "Pumps.P2.Running") && !net.on(1, "Alarms.NoPump"));
}

#[test]
fn a_hand_starts_pumps_until_the_tank_is_dry() {
    let mut net = Network::new();
    net.seconds(8);
    // In automatic mode the command does nothing and does not wait.
    net.set(2, "Commands.P1On", 1);
    net.seconds(1);
    assert_eq!(net.get(2, "Commands.P1On"), 0);
    net.set(2, "Commands.Manual", 1);
    net.set(2, "Commands.P1On", 1);
    net.seconds(1);
    assert_eq!(net.get(2, "Mode"), 1);
    assert!(net.on(2, "Pumps.P1.Running") && !net.on(2, "State.Auto"));
    net.set(2, "Commands.P2On", 1);
    net.until(1200, "dry run", |n| n.on(2, "Alarms.DryRun"));
    net.seconds(1);
    assert!(!net.on(2, "Pumps.P1.Running") && !net.on(2, "Pumps.P2.Running"));
    assert_eq!(net.get(2, "Commands.P1On"), 0);
    net.set(2, "Commands.Manual", 0);
    net.seconds(1);
    assert!(net.on(2, "State.Auto"));
    net.until(600, "end of the dry run", |n| n.alarms(2).is_empty());
}

/// Faults that the contract has no command for: inputs, switched in the window of the application.
#[test]
fn inputs_of_the_panel_raise_their_alarms() {
    let mut net = Network::new();
    net.seconds(8);
    let start = net.design(0, "startMm");
    net.fill(0, start + 30);
    net.seconds(2);
    let input = |net: &Network, n: u16, v: u16| net.run.put(MemArea::Discrete, 10 + n, v);
    input(&net, 1, 1);
    net.seconds(4);
    assert!(net.on(0, "Alarms.P1Contactor") && net.on(0, "Pumps.P2.Running"));
    input(&net, 1, 0);
    net.set(0, "Commands.Reset", 1);
    net.seconds(1);
    assert!(!net.on(0, "Alarms.P1Contactor"));
    input(&net, 3, 1);
    input(&net, 4, 1);
    net.seconds(1);
    assert!(net.on(0, "Warnings.P1Moisture") && net.on(0, "Warnings.P2Moisture"));
    input(&net, 0, 1);
    net.seconds(1);
    assert!(net.on(0, "Alarms.Phase") && !net.on(0, "Pumps.P2.Running"));
}

#[test]
fn a_setpoint_that_makes_no_sense_is_an_alarm_and_the_floats_take_over() {
    let wrong = [
        ("Setpoints.Stop_cm", 0),
        ("Setpoints.Stop_cm", 1200),
        ("Setpoints.Start_cm", 1500),
        ("Setpoints.Start_cm", 65535),
        ("Setpoints.Join_cm", 100),
        ("Setpoints.High_cm", 2400),
        ("Setpoints.Overflow_cm", 3000),
        ("Setpoints.Overflow_cm", 65535),
        ("Setpoints.P1CurrentNom_A", 0),
        ("Setpoints.P2CurrentNom_A", 65535),
        ("Setpoints.P1CurrentTol_A", 0),
        ("Setpoints.P2CurrentTol_A", 65535),
        ("Setpoints.OwnInflow_lps", 501),
        ("Setpoints.OwnInflow_lps", 65535),
    ];
    let mut net = Network::new();
    net.seconds(8);
    for (name, value) in wrong {
        let good = net.get(0, name) as u16;
        net.set(0, name, value);
        net.seconds(2);
        assert!(net.on(0, "Alarms.Setpoints"), "{name} = {value}");
        let thresholds = name.ends_with("_cm");
        assert_eq!(net.on(0, "State.Emergency"), thresholds, "{name}");
        net.set(0, name, good);
        net.seconds(1);
        assert!(!net.on(0, "Alarms.Setpoints"), "{name} = {good}");
    }
    net.set(0, "Setpoints.P1CurrentNom_A", 100);
    net.set(0, "Setpoints.P2CurrentNom_A", 100);
    net.fill(0, 1250);
    net.seconds(6);
    assert!(net.on(0, "Pumps.P1.Blocked") || net.on(0, "Pumps.P2.Blocked"));
}

/// Whatever a client writes, the scan goes on, and afterwards the station is as good as before.
#[test]
fn no_value_of_a_client_stops_the_controller() {
    let mut net = Network::new();
    let writable: Vec<String> = net
        .signals
        .values()
        .filter(|s| s["access"] == "read_write")
        .map(|s| s["name"].as_str().unwrap().into())
        .collect();
    assert_eq!(writable.len(), 25);
    let mut seed = 12345u32;
    let mut random = |below: u32| {
        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
        (seed >> 16) % below
    };
    for _ in 0..6_000 {
        let value = match random(4) {
            0 => random(3),
            1 => 65535 - random(3),
            2 => random(5000),
            _ => random(65536),
        };
        let (station, name) = (random(8) as usize, random(writable.len() as u32) as usize);
        net.set(station, &writable[name], value as u16);
        net.run.scan(20 + random(1000)).unwrap();
        assert!(net.get(station, "Level_cm") <= net.design(station, "heightMm"));
    }
    for i in 0..8 {
        for name in &writable {
            net.set(i, name, 0);
        }
    }
    // With every threshold at 0 the program takes those of the contract.
    net.seconds(2);
    for i in 0..8 {
        net.set(i, "Commands.Reset", 1);
        assert_eq!(net.get(i, "Setpoints.Start_cm"), net.design(i, "startMm"));
    }
    net.until(1800, "end of the alarms", |n| {
        (0..8).all(|i| n.alarms(i).is_empty())
    });
}
