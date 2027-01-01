//! `programs/siec_pompowni.plcproj`: eight pumping stations that pump to one another. The contract
//! with the SCADA system says which register means what, so the tests read it from there.

mod faults;
mod retained;

use super::*;
use crate::plc::compiler::Rung;
use crate::plc::modbus_map::{ModbusMap, ModbusMapSnapshot, ModbusTable, ResolvedReg};
use serde_json::Value as Json;

const PROJECT: &str = include_str!("../../../../../programs/siec_pompowni.plcproj");
const CONTRACT: &str = include_str!("../../../../../scripts/pump_network/contract.json");

struct Station {
    id: String,
    base: u16,
    to: String,
    delay: usize,
    data: Json,
}

struct Network {
    run: OfflineRun,
    signals: HashMap<String, Json>,
    stations: Vec<Station>,
}

fn flattened(project: &Json) -> LadderProgram {
    fn add(units: &[Json], id: &Json, rungs: &mut Vec<Rung>) {
        let unit = units.iter().find(|u| &u["id"] == id).unwrap();
        let own: Vec<Rung> = serde_json::from_value(unit["program"]["rungs"].clone()).unwrap();
        rungs.extend(own);
        for callee in unit["calls"].as_array().unwrap() {
            add(units, callee, rungs);
        }
    }
    let mut rungs = Vec::new();
    add(
        project["programs"].as_array().unwrap(),
        &project["mainProgramId"],
        &mut rungs,
    );
    LadderProgram {
        rungs,
        ..LadderProgram::default()
    }
}

impl Network {
    fn new() -> Self {
        let project: Json = serde_json::from_str(PROJECT).unwrap();
        let contract: Json = serde_json::from_str(CONTRACT).unwrap();
        let run = OfflineRun::new(compile(flattened(&project)).unwrap());
        for seed in project["seeds"].as_array().unwrap() {
            let area = serde_json::from_value(seed["area"].clone()).unwrap();
            let number = |key: &str| seed[key].as_u64().unwrap() as u16;
            run.put(area, number("index"), number("value"));
        }
        let signals = contract["signals"].as_array().unwrap().iter();
        let stations = contract["stations"].as_array().unwrap().iter();
        Self {
            run,
            signals: signals
                .map(|s| (s["name"].as_str().unwrap().to_owned(), s.clone()))
                .collect(),
            stations: stations
                .map(|s| Station {
                    id: s["id"].as_str().unwrap().into(),
                    base: s["base"].as_u64().unwrap() as u16,
                    to: s["to"].as_str().unwrap().into(),
                    delay: s["delayS"].as_u64().unwrap() as usize,
                    data: s.clone(),
                })
                .collect(),
        }
    }

    fn register(&self, at: u16) -> u16 {
        self.run.memory().get_holding(at).unwrap()
    }

    /// A signal of the contract, in units of its register.
    fn get(&self, station: usize, name: &str) -> i64 {
        let signal = &self.signals[name];
        let at = self.stations[station].base + signal["offset"].as_u64().unwrap() as u16;
        let word = self.register(at);
        if let Some(bit) = signal["bit"].as_u64() {
            return i64::from(word >> bit & 1);
        }
        match signal["type"].as_str() {
            Some("uint32") => i64::from(word) << 16 | i64::from(self.register(at + 1)),
            _ => i64::from(word),
        }
    }

    fn on(&self, station: usize, name: &str) -> bool {
        self.get(station, name) != 0
    }

    fn set(&mut self, station: usize, name: &str, value: u16) {
        let signal = &self.signals[name];
        assert_eq!(signal["access"], "read_write", "{name}");
        let at = self.stations[station].base + signal["offset"].as_u64().unwrap() as u16;
        self.run.put(MemArea::Holding, at, value);
    }

    fn design(&self, station: usize, key: &str) -> i64 {
        self.stations[station].data[key].as_i64().unwrap()
    }

    /// Scans of 100 ms, as in the application.
    fn seconds(&mut self, seconds: u32) {
        for _ in 0..seconds * 10 {
            self.run.scan(100).unwrap();
        }
    }

    fn until(&mut self, limit: u32, what: &str, done: impl Fn(&Self) -> bool) -> u32 {
        for second in 0..limit {
            if done(self) {
                return second;
            }
            self.seconds(1);
        }
        panic!("{what}: not within {limit} s");
    }

    /// Puts sewage into the tank of a station, up to this level.
    fn fill(&mut self, station: usize, level_mm: i64) {
        let metres = self.design(station, "diameterMm") as f64 / 1000.0;
        let tenths = std::f64::consts::PI * metres * metres / 4.0 * 10.0 * level_mm as f64;
        let volume = tenths.ceil() as u32 + 1;
        let base = self.stations[station].base;
        self.run
            .put(MemArea::MemoryWord, base, (volume >> 16) as u16);
        self.run.put(MemArea::MemoryWord, base + 1, volume as u16);
    }

    fn volume(&self, station: usize) -> i64 {
        let word = |at| i64::from(self.run.memory().get_memory_word(at).unwrap());
        let base = self.stations[station].base;
        word(base) << 16 | word(base + 1)
    }

    fn alarms(&self, station: usize) -> Vec<String> {
        let found = self.signals.keys().filter(|name| {
            (name.starts_with("Alarms.") || name.ends_with(".Fault") || name.ends_with(".Blocked"))
                && self.on(station, name)
        });
        let mut found: Vec<String> = found.cloned().collect();
        found.sort();
        found
    }
}

/// All alarms and the two that stand for any of them.
fn with_any(names: &[&str]) -> Vec<String> {
    let mut all: Vec<String> = names.iter().map(|&n| n.into()).collect();
    all.extend(["Alarms.Any".into(), "Alarms.Unacknowledged".into()]);
    all.sort();
    all
}

#[test]
fn clients_reach_the_registers_of_the_contract_and_write_only_what_it_allows() {
    let project: Json = serde_json::from_str(PROJECT).unwrap();
    let net = Network::new();
    let map = ModbusMap::new();
    let rules: ModbusMapSnapshot = serde_json::from_value(project["modbusMap"].clone()).unwrap();
    assert!(!rules.identity_fallback);
    map.set_all(rules).unwrap();
    for address in 0..2000u16 {
        let found = map.resolve_reg(ModbusTable::Holding, address);
        let (area, writable) = match address {
            0..=7 => (MemArea::InputReg, false),
            100..=899 => {
                let offset = u64::from(address % 100);
                let mut of = net.signals.values().filter(|s| s["offset"] == offset);
                (MemArea::Holding, of.any(|s| s["access"] == "read_write"))
            }
            _ => {
                assert!(found.is_none(), "{address}");
                continue;
            }
        };
        let wanted = ResolvedReg::Direct {
            area,
            index: address,
            write_protected: !writable,
        };
        assert_eq!(found, Some(wanted), "{address}");
    }
    for table in [ModbusTable::Coil, ModbusTable::Discrete] {
        assert!(map.resolve_bit(table, 10).is_none());
    }
    assert!(map.resolve_reg(ModbusTable::InputReg, 0).is_none());
}

#[test]
fn the_first_second_has_the_data_of_the_contract_and_no_alarm() {
    let mut net = Network::new();
    net.seconds(1);
    for i in 0..net.stations.len() {
        for (signal, key) in [
            ("Design.DiameterMm", "diameterMm"),
            ("Design.HeightMm", "heightMm"),
            ("Design.PumpFlowOne_lps", "pumpFlowOne"),
            ("Design.PumpFlowBoth_lps", "pumpFlowBoth"),
            ("Design.PowerNom_kW", "powerNom"),
            ("Setpoints.Stop_cm", "stopMm"),
            ("Setpoints.Start_cm", "startMm"),
            ("Setpoints.Join_cm", "joinMm"),
            ("Setpoints.High_cm", "highMm"),
            ("Setpoints.Overflow_cm", "overflowMm"),
            ("Setpoints.P1CurrentNom_A", "currentNom"),
            ("Setpoints.P2CurrentNom_A", "currentNom"),
            ("Setpoints.OwnInflow_lps", "ownInflow"),
        ] {
            assert_eq!(net.get(i, signal), net.design(i, key), "{signal} of {i}");
        }
        assert_eq!(net.alarms(i), Vec::<String>::new());
        assert!(net.get(i, "Level_cm") > net.design(i, "stopMm"));
    }
}

/// 50 minutes: the stations work at their own pace, nothing is lost and nothing appears.
#[test]
fn stations_take_turns_and_every_litre_is_accounted_for() {
    let mut net = Network::new();
    let count = net.stations.len();
    net.seconds(1);
    let start: Vec<i64> = (0..count).map(|i| net.volume(i)).collect();
    let (mut inflow, mut outflow) = (vec![0; count], vec![0; count]);
    let mut history: Vec<Vec<i64>> = vec![Vec::new(); count];
    let mut led: Vec<Vec<bool>> = vec![Vec::new(); count];
    let mut first_start = vec![0; count];
    for second in 1..=3000 {
        let before: Vec<bool> = (0..count).map(|i| net.on(i, "State.Demand")).collect();
        net.seconds(1);
        for i in 0..count {
            let (own, network) = (net.get(i, "OwnInflow_lps"), net.get(i, "NetworkInflow_lps"));
            assert_eq!(net.get(i, "EffectiveInflow_lps"), own + network);
            let set = net.design(i, "ownInflow");
            assert!(
                (set * 74 / 100..=set * 126 / 100 + 1).contains(&own),
                "{own} of {set}"
            );
            assert_eq!(
                net.get(i, "Outflow_lps"),
                net.get(i, "Pumps.P1.Flow_lps") + net.get(i, "Pumps.P2.Flow_lps")
            );
            inflow[i] += own + network;
            outflow[i] += net.get(i, "Outflow_lps") + net.get(i, "OverflowFlow_lps");
            assert_eq!(
                net.volume(i),
                start[i] + inflow[i] - outflow[i],
                "station {i}"
            );
            history[i].push(net.get(i, "Outflow_lps"));
            if !before[i] && net.on(i, "State.Demand") {
                led[i].push(net.on(i, "State.LeadP2"));
                if first_start[i] == 0 {
                    first_start[i] = second;
                }
            }
        }
        // What a station pumps is there after the time of the pipe, neither earlier nor later.
        for i in 0..count {
            let sent = |s: &Station, k: usize| history[k].iter().rev().nth(s.delay).copied();
            let senders = net.stations.iter().enumerate();
            let sum: Option<i64> = senders
                .filter(|(_, s)| s.to == net.stations[i].id)
                .map(|(k, s)| sent(s, k))
                .sum();
            if let Some(sum) = sum {
                assert_eq!(net.get(i, "NetworkInflow_lps"), sum, "{i} at {second}");
            }
        }
    }
    for i in 0..count {
        assert!(led[i].len() >= 2, "{} starts of {i}", led[i].len());
        assert!(
            led[i].windows(2).all(|two| two[0] != two[1]),
            "{:?}",
            led[i]
        );
        let starts = net.get(i, "Pumps.P1.Starts") + net.get(i, "Pumps.P2.Starts");
        assert!(starts >= led[i].len() as i64);
        assert_eq!(net.alarms(i), Vec::<String>::new(), "station {i}");
        assert_eq!(net.get(i, "OverflowVolume_m3"), 0);
        // The counters have whole tenths of a cubic metre.
        assert!((net.get(i, "InflowVolume_m3") - inflow[i] / 1000).abs() <= 1);
        assert!((net.get(i, "PumpedVolume_m3") - outflow[i] / 1000).abs() <= 1);
        let heartbeat = net.get(i, "Heartbeat");
        assert!((2999..=3001).contains(&heartbeat), "{heartbeat}");
    }
    let mut firsts = first_start.clone();
    firsts.sort_unstable();
    firsts.dedup();
    assert!(firsts.len() >= 6, "they run in step: {first_start:?}");
}

#[test]
fn the_clock_is_right_whatever_the_cycle() {
    for cycle in [20, 73] {
        let mut net = Network::new();
        let mut ms = 0;
        while ms < 240_000 {
            net.run.scan(cycle).unwrap();
            ms += cycle;
        }
        let heartbeat = net.get(0, "Heartbeat");
        assert!(
            (239..=241).contains(&heartbeat),
            "{heartbeat} at {cycle} ms"
        );
    }
}
