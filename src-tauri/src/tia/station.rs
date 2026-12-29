//! The sewage pumping station that a new project for Siemens can start from.
//!
//! It is written here as text and kept as `programs/przepompownia_siemens.json`, which
//! the window loads. After a change write the file anew:
//!
//! `cargo test --lib write_station -- --ignored`

use super::export::{export, Target};
use super::model::{Project, StartValue, Unit, UnitKind};
use crate::plc::compiler::{compile, Address, LadderProgram, MemArea, Rung};
use crate::plc::engine::OfflineRun;
use crate::plc::notation::{parse, parse_address};
use crate::plc::symbols::{DataType, PlcSymbol};
use std::collections::{BTreeMap, HashMap};

const FILE: &str = include_str!("../../../programs/przepompownia_siemens.json");

/// Name, address, first value and comment.
const TAGS: [(&str, &str, u16, &str); 40] = [
    (
        "Tryb_auto",
        "%I0.0",
        1,
        "Przełącznik: 1 = automatyka, 0 = ręcznie",
    ),
    ("Reset", "%I0.1", 0, "Przycisk kasowania awarii"),
    (
        "P1_termik_OK",
        "%I0.2",
        1,
        "Zabezpieczenie silnika pompy 1, 1 = sprawne",
    ),
    (
        "P2_termik_OK",
        "%I0.3",
        1,
        "Zabezpieczenie silnika pompy 2, 1 = sprawne",
    ),
    (
        "Plywak_max",
        "%I0.4",
        0,
        "Pływak poziomu maksymalnego, 1 = zalewa",
    ),
    (
        "Suchobieg_OK",
        "%I0.5",
        1,
        "Czujnik suchobiegu, 1 = pompy zalane",
    ),
    ("P1_stycznik", "%I0.6", 0, "Potwierdzenie stycznika pompy 1"),
    ("P2_stycznik", "%I0.7", 0, "Potwierdzenie stycznika pompy 2"),
    ("P1_recznie", "%I1.0", 0, "Praca ręczna pompy 1"),
    ("P2_recznie", "%I1.1", 0, "Praca ręczna pompy 2"),
    ("Pompa_1", "%Q0.0", 0, "Stycznik pompy 1"),
    ("Pompa_2", "%Q0.1", 0, "Stycznik pompy 2"),
    (
        "Lampa_praca",
        "%Q0.2",
        0,
        "Pracuje przynajmniej jedna pompa",
    ),
    (
        "Lampa_awaria",
        "%Q0.3",
        0,
        "Awaria zbiorcza, miga do skasowania",
    ),
    (
        "Poziom_wejscie",
        "%IW64",
        0,
        "Sonda poziomu 4-20 mA, 0-27648",
    ),
    (
        "Zadanie_pompowania",
        "%M0.0",
        0,
        "Zbiornik ma być opróżniany",
    ),
    ("Druga_pompa", "%M0.1", 0, "Jedna pompa nie nadąża"),
    (
        "Druga_zgoda",
        "%M0.2",
        0,
        "Druga pompa po opóźnieniu rozruchu",
    ),
    (
        "Kolej_P2",
        "%M0.3",
        0,
        "0 = zaczyna pompa 1, 1 = zaczyna pompa 2",
    ),
    ("Zmiana_kolei", "%M0.4", 0, "Pomocniczy: przełącz kolej"),
    ("P1_pracuje", "%M1.0", 0, "Pompa 1 rzeczywiście pracuje"),
    ("P2_pracuje", "%M1.1", 0, "Pompa 2 rzeczywiście pracuje"),
    ("P1_awaria", "%M1.2", 0, "Awaria pompy 1, kasuje Reset"),
    ("P2_awaria", "%M1.3", 0, "Awaria pompy 2, kasuje Reset"),
    ("Alarm_poziom", "%M1.4", 0, "Poziom alarmowy, kasuje Reset"),
    ("Takt_symulacji", "%M2.0", 0, "Impuls co 0,5 s"),
    ("Miganie", "%M2.1", 0, "Impuls lampy awarii"),
    ("Awaria", "%M2.2", 0, "Jest dowolna awaria"),
    (
        "Symulacja",
        "%DB1.DBW0",
        1,
        "1 = zbiornik liczony w programie, 0 = prawdziwa sonda",
    ),
    ("Poziom_cm", "%DB1.DBW2", 120, "Poziom ścieków w cm"),
    (
        "Prog_start",
        "%DB1.DBW4",
        200,
        "Poziom załączenia pierwszej pompy, cm",
    ),
    ("Prog_stop", "%DB1.DBW6", 60, "Poziom wyłączenia pomp, cm"),
    (
        "Prog_druga",
        "%DB1.DBW8",
        280,
        "Poziom załączenia drugiej pompy, cm",
    ),
    ("Prog_alarm", "%DB1.DBW10", 340, "Poziom alarmowy, cm"),
    ("Doplyw", "%DB1.DBW12", 3, "Symulacja: dopływ w cm na takt"),
    (
        "Wydajnosc",
        "%DB1.DBW14",
        8,
        "Symulacja: wydajność pompy w cm na takt",
    ),
    ("Zbiornik_max", "%DB1.DBW16", 400, "Wysokość zbiornika, cm"),
    (
        "Liczba_startow_P1",
        "%DB1.DBW18",
        0,
        "Liczba załączeń pompy 1",
    ),
    (
        "Liczba_startow_P2",
        "%DB1.DBW20",
        0,
        "Liczba załączeń pompy 2",
    ),
    ("Kasuj_liczniki", "%M2.3", 0, "Zeruje liczniki załączeń"),
];

type Networks = &'static [(&'static str, &'static str)];

const BLOCKS: [(&str, &str, Networks); 4] = [
    (
        "Symulacja_zbiornika",
        "Zbiornik na niby: pozwala sprawdzić program bez obiektu. Na obiekcie ustaw Symulacja = 0.",
        &[
            ("Takt co 0,5 s", "Symulacja == 1 & !Takt_symulacji & TON(T0, 500ms) -> Takt_symulacji"),
            ("Dopływ ścieków", "Takt_symulacji & Poziom_cm < Zbiornik_max -> ADD(Poziom_cm, Doplyw, Poziom_cm)"),
            ("Pompa 1 obniża poziom", "Takt_symulacji & Pompa_1 & Poziom_cm >= Wydajnosc -> SUB(Poziom_cm, Wydajnosc, Poziom_cm)"),
            ("Pompa 2 obniża poziom", "Takt_symulacji & Pompa_2 & Poziom_cm >= Wydajnosc -> SUB(Poziom_cm, Wydajnosc, Poziom_cm)"),
        ],
    ),
    (
        "Pomiary",
        "Skalowanie sondy i potwierdzenia pracy pomp.",
        &[
            ("Sonda 0-27648 na 0-400 cm", "Symulacja == 0 & Poziom_wejscie >= 0 -> DIV(Poziom_wejscie, 69, Poziom_cm)"),
            ("Pompa 1 pracuje", "(Symulacja == 1 & Pompa_1 | Symulacja == 0 & P1_stycznik) -> P1_pracuje"),
            ("Pompa 2 pracuje", "(Symulacja == 1 & Pompa_2 | Symulacja == 0 & P2_stycznik) -> P2_pracuje"),
        ],
    ),
    (
        "Sterowanie_pomp",
        "Pompowanie między poziomami, praca naprzemienna i pomoc drugiej pompy.",
        &[
            ("Poziom wysoki: zacznij pompować", "Tryb_auto & Poziom_cm >= Prog_start -> SET(Zadanie_pompowania)"),
            ("Poziom niski albo tryb ręczny: przestań", "(Poziom_cm <= Prog_stop | !Tryb_auto) -> RESET(Zadanie_pompowania)"),
            ("Jedna pompa nie nadąża", "Zadanie_pompowania & Poziom_cm >= Prog_druga -> SET(Druga_pompa)"),
            ("Koniec pompowania zwalnia drugą pompę", "!Zadanie_pompowania -> RESET(Druga_pompa)"),
            ("Druga pompa rusza 2 s później", "Druga_pompa & TON(T1, 2s) -> Druga_zgoda"),
            ("Po każdym cyklu zmiana kolejności: na pompę 2", "N(Zadanie_pompowania) & !Kolej_P2 -> SET(Zmiana_kolei)"),
            ("Po każdym cyklu zmiana kolejności: na pompę 1", "N(Zadanie_pompowania) & Kolej_P2 -> RESET(Kolej_P2)"),
            ("Zapamiętaj nową kolejność", "Zmiana_kolei -> SET(Kolej_P2), RESET(Zmiana_kolei)"),
            ("Pompa 1", "(Zadanie_pompowania & !Kolej_P2 | Zadanie_pompowania & P2_awaria | Druga_zgoda | !Tryb_auto & P1_recznie) & P1_termik_OK & !P1_awaria & Suchobieg_OK -> Pompa_1"),
            ("Pompa 2", "(Zadanie_pompowania & Kolej_P2 | Zadanie_pompowania & P1_awaria | Druga_zgoda | !Tryb_auto & P2_recznie) & P2_termik_OK & !P2_awaria & Suchobieg_OK -> Pompa_2"),
        ],
    ),
    (
        "Alarmy",
        "Awarie pomp i poziomu zostają do skasowania przyciskiem Reset.",
        &[
            ("Zadziałał termik pompy 1", "!P1_termik_OK -> SET(P1_awaria)"),
            ("Zadziałał termik pompy 2", "!P2_termik_OK -> SET(P2_awaria)"),
            ("Brak potwierdzenia pompy 1 przez 3 s", "Pompa_1 & !P1_pracuje & TON(T2, 3s) -> SET(P1_awaria)"),
            ("Brak potwierdzenia pompy 2 przez 3 s", "Pompa_2 & !P2_pracuje & TON(T3, 3s) -> SET(P2_awaria)"),
            ("Poziom alarmowy przez 2 s", "(Poziom_cm >= Prog_alarm | Plywak_max) & TON(T4, 2s) -> SET(Alarm_poziom)"),
            ("Kasowanie awarii pompy 1", "P(Reset) & P1_termik_OK -> RESET(P1_awaria)"),
            ("Kasowanie awarii pompy 2", "P(Reset) & P2_termik_OK -> RESET(P2_awaria)"),
            ("Kasowanie alarmu poziomu", "P(Reset) & Poziom_cm < Prog_alarm & !Plywak_max -> RESET(Alarm_poziom)"),
            ("Awaria zbiorcza", "(P1_awaria | P2_awaria | Alarm_poziom) -> Awaria"),
            ("Miganie co 0,5 s: przerwa", "Awaria & !IEC_Timer_6_DB.Q & TON(T5, 500ms) -> Miganie"),
            ("Miganie co 0,5 s: światło", "Miganie & TON(T6, 500ms)"),
            ("Lampa awarii", "Miganie -> Lampa_awaria"),
            ("Lampa pracy", "(P1_pracuje | P2_pracuje) -> Lampa_praca"),
            ("Licznik załączeń pompy 1", "P(Pompa_1) & CTU(C0, 32000, reset=Kasuj_liczniki)"),
            ("Licznik załączeń pompy 2", "P(Pompa_2) & CTU(C1, 32000, reset=Kasuj_liczniki)"),
            ("Liczniki dla wizualizacji", "TRUE -> MOVE(IEC_Counter_0_DB.CV, Liczba_startow_P1), MOVE(IEC_Counter_1_DB.CV, Liczba_startow_P2)"),
        ],
    ),
];

fn is_bit(a: &Address) -> bool {
    matches!(
        a.area,
        MemArea::Discrete | MemArea::Coil | MemArea::MemoryBit
    )
}

fn build() -> Project {
    let names: HashMap<&str, Address> = TAGS
        .iter()
        .map(|(name, address, ..)| (*name, parse_address(address).unwrap()))
        .collect();
    let program = |name: &str, description: &str, rungs| LadderProgram {
        name: name.into(),
        version: "1.0.0".into(),
        description: description.into(),
        rungs,
        metadata: BTreeMap::new(),
    };
    let id = |i: usize| format!("station_fc{}", i + 1);
    let about = "Przepompownia ścieków z dwiema pompami. Wywołuje bloki po kolei w każdym cyklu.";
    let mut programs = vec![Unit {
        id: "main".into(),
        name: "Main".into(),
        kind: UnitKind::Main,
        description: about.into(),
        calls: (0..BLOCKS.len()).map(id).collect(),
        program: program("Main", about, Vec::new()),
    }];
    for (i, (name, description, networks)) in BLOCKS.iter().enumerate() {
        let rungs = networks.iter().enumerate().map(|(n, (comment, logic))| {
            let prefix = format!("station_{}_{}", i + 1, n + 1);
            let net = parse(logic, &prefix, &|name| names.get(name).cloned());
            let net = net.unwrap_or_else(|e| panic!("{logic}: {e:?}"));
            Rung {
                id: prefix,
                comment: comment.to_string(),
                elements: net.elements,
                or_branches: net.or_branches,
                enabled: true,
            }
        });
        programs.push(Unit {
            id: id(i),
            name: name.to_string(),
            kind: UnitKind::Program,
            description: description.to_string(),
            calls: Vec::new(),
            program: program(name, description, rungs.collect()),
        });
    }
    let tags = TAGS.iter().map(|(name, address, _, comment)| {
        let a = parse_address(address).unwrap();
        PlcSymbol {
            id: format!("station_{}", name.to_lowercase()),
            name: name.to_string(),
            area: a.area,
            index: a.index,
            data_type: if is_bit(&a) {
                DataType::Bool
            } else {
                DataType::Int
            },
            comment: comment.to_string(),
            address_display: address.to_string(),
            siemens: None,
        }
    });
    let seeds = TAGS
        .iter()
        .filter(|(_, _, value, _)| *value != 0)
        .map(|(_, address, value, _)| {
            let a = parse_address(address).unwrap();
            StartValue {
                area: a.area,
                index: a.index,
                value: *value,
            }
        });
    Project {
        id: String::new(),
        name: "Przepompownia_sciekow".into(),
        programs,
        tags: tags.collect(),
        seeds: seeds.collect(),
    }
}

pub fn station() -> Project {
    serde_json::from_str(FILE).unwrap()
}

fn text(project: &Project) -> String {
    serde_json::to_string_pretty(project).unwrap() + "\n"
}

#[test]
#[ignore = "writes programs/przepompownia_siemens.json"]
fn write_station() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../programs/przepompownia_siemens.json"
    );
    std::fs::write(path, text(&build())).unwrap();
}

#[test]
fn the_file_is_what_is_written_here() {
    assert_eq!(
        FILE.replace("\r\n", "\n"),
        text(&build()),
        "run write_station"
    );
}

#[test]
fn tia_portal_takes_it_without_a_remark() {
    let found = export(&station(), &Target::default()).findings.0;
    assert!(found.is_empty(), "{found:#?}");
}

/// The station with a clock, and its values by the names of the tags.
struct Plant {
    run: OfflineRun,
    places: HashMap<String, Address>,
}

impl Plant {
    fn new() -> Self {
        let project = station();
        let rungs = project.programs[1..]
            .iter()
            .flat_map(|u| u.program.rungs.clone());
        let program = LadderProgram {
            rungs: rungs.collect(),
            ..LadderProgram::default()
        };
        let run = OfflineRun::new(compile(program).unwrap());
        for seed in &project.seeds {
            run.put(seed.area, seed.index, seed.value);
        }
        let place = |t: &PlcSymbol| Address {
            area: t.area,
            index: t.index,
            bit: None,
            high: None,
        };
        let places = project.tags.iter().map(|t| (t.name.clone(), place(t)));
        Self {
            run,
            places: places.collect(),
        }
    }

    fn set(&self, name: &str, value: u16) {
        let a = &self.places[name];
        self.run.put(a.area, a.index, value);
    }

    fn get(&self, name: &str) -> u16 {
        let (a, memory) = (&self.places[name], self.run.memory());
        match a.area {
            MemArea::Coil => memory.get_coil(a.index).unwrap().into(),
            MemArea::Discrete => memory.get_discrete(a.index).unwrap().into(),
            MemArea::MemoryBit => memory.get_memory_bit(a.index).unwrap().into(),
            _ => memory.get_holding(a.index).unwrap(),
        }
    }

    fn seconds(&mut self, seconds: u32) {
        for _ in 0..seconds * 50 {
            self.run.scan(20).unwrap();
        }
    }

    /// Runs until the value comes, and gives the seconds that it took.
    fn until(&mut self, name: &str, value: u16) -> u32 {
        for second in 0..600 {
            if self.get(name) == value {
                return second;
            }
            self.seconds(1);
        }
        panic!("{name} never becomes {value}");
    }
}

#[test]
fn it_pumps_between_the_levels_and_takes_turns() {
    let mut plant = Plant::new();
    let mut started = Vec::new();
    for _ in 0..4 {
        plant.until("Zadanie_pompowania", 1);
        assert!(plant.get("Poziom_cm") >= 195);
        plant.seconds(1);
        started.push((plant.get("Pompa_1"), plant.get("Pompa_2")));
        plant.until("Zadanie_pompowania", 0);
        assert!(plant.get("Poziom_cm") <= 65);
        plant.seconds(1);
        assert_eq!((plant.get("Pompa_1"), plant.get("Pompa_2")), (0, 0));
    }
    assert_eq!(started, [(1, 0), (0, 1), (1, 0), (0, 1)]);
    assert_eq!(
        (
            plant.get("Liczba_startow_P1"),
            plant.get("Liczba_startow_P2")
        ),
        (2, 2)
    );
    assert_eq!(plant.get("Awaria"), 0);
}

#[test]
fn the_second_pump_helps_in_a_storm() {
    let mut plant = Plant::new();
    plant.set("Doplyw", 12);
    plant.until("Druga_pompa", 1);
    assert_eq!(plant.get("Pompa_2"), 0, "not at once");
    plant.seconds(3);
    assert_eq!((plant.get("Pompa_1"), plant.get("Pompa_2")), (1, 1));
    plant.until("Zadanie_pompowania", 0);
}

#[test]
fn a_fault_moves_the_work_to_the_other_pump_until_it_is_reset() {
    let mut plant = Plant::new();
    plant.until("Pompa_1", 1);
    plant.set("P1_termik_OK", 0);
    plant.seconds(1);
    assert_eq!((plant.get("Pompa_1"), plant.get("Pompa_2")), (0, 1));
    assert_eq!(plant.get("P1_awaria"), 1);
    // The lamp blinks.
    let mut seen = [false; 2];
    for _ in 0..100 {
        plant.run.scan(20).unwrap();
        seen[usize::from(plant.get("Lampa_awaria"))] = true;
    }
    assert_eq!(seen, [true, true]);
    // The reset works only when the cause is gone.
    for (healthy, fault) in [(0, 1), (1, 0)] {
        plant.set("P1_termik_OK", healthy);
        plant.set("Reset", 1);
        plant.seconds(1);
        plant.set("Reset", 0);
        plant.seconds(1);
        assert_eq!(plant.get("P1_awaria"), fault);
    }
}

#[test]
fn dry_running_manual_work_and_the_high_level_are_guarded() {
    let mut plant = Plant::new();
    plant.set("Tryb_auto", 0);
    plant.set("P2_recznie", 1);
    plant.seconds(1);
    assert_eq!((plant.get("Pompa_1"), plant.get("Pompa_2")), (0, 1));
    plant.set("Suchobieg_OK", 0);
    plant.seconds(1);
    assert_eq!(plant.get("Pompa_2"), 0);
    // Nobody pumps, so the level rises to the alarm and stops at the top.
    plant.until("Alarm_poziom", 1);
    plant.seconds(60);
    assert!(plant.get("Poziom_cm") <= 402);
}

#[test]
fn a_real_probe_and_contactor_take_the_place_of_the_simulation() {
    let mut plant = Plant::new();
    plant.set("Symulacja", 0);
    let probe = plant.places["Poziom_wejscie"].index;
    plant.run.put(MemArea::InputReg, probe, 13_824);
    plant.seconds(1);
    assert_eq!(plant.get("Poziom_cm"), 200);
    assert_eq!(plant.get("Pompa_1"), 1);
    // The contactor does not answer.
    plant.seconds(4);
    assert_eq!((plant.get("P1_awaria"), plant.get("Pompa_2")), (1, 1));
}
