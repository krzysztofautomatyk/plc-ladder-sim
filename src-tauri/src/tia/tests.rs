//! The way there and back, without TIA Portal.

mod both_sides;
mod declared;
mod lab;
mod round_trip;

use super::export::{export, Target};
use super::import::{import, Tree};
use super::model::*;
use super::service::{compare, networks};
use crate::plc::compiler::{Address, LadderProgram, MemArea, Rung};
use crate::plc::notation::{parse, parse_address};
use crate::plc::symbols::{DataType, PlcSymbol, SiemensTag};
use std::collections::BTreeMap;

fn tag(name: &str, address: &str, data_type: DataType) -> PlcSymbol {
    let a = parse_address(address).unwrap();
    PlcSymbol {
        id: name.into(),
        name: name.into(),
        area: a.area,
        index: a.index,
        data_type,
        comment: format!("Opis <{name}> & \"więcej\""),
        address_display: address.into(),
        siemens: None,
    }
}

fn unit(id: &str, name: &str, calls: &[&str], logic: &[&str]) -> Unit {
    let rungs = logic.iter().enumerate().map(|(i, text)| {
        let net =
            parse(text, &format!("{id}{i}"), &|_| None).unwrap_or_else(|e| panic!("{text}: {e:?}"));
        Rung {
            id: format!("{id}_r{i}"),
            comment: format!("Sieć {i}\nopis"),
            elements: net.elements,
            or_branches: net.or_branches,
            enabled: true,
        }
    });
    Unit {
        id: id.into(),
        name: name.into(),
        kind: if id == "main" {
            UnitKind::Main
        } else {
            UnitKind::Program
        },
        description: String::new(),
        calls: calls.iter().map(|c| c.to_string()).collect(),
        program: LadderProgram {
            name: name.into(),
            version: "1.0.0".into(),
            description: String::new(),
            rungs: rungs.collect(),
            metadata: BTreeMap::new(),
        },
    }
}

/// Everything that the editor knows, once.
pub fn everything() -> Project {
    Project {
        id: String::new(),
        name: "Test".into(),
        programs: vec![
            unit("main", "Main", &["p1", "p2"], &["!%M100.0 -> %M100.1"]),
            unit(
                "p1",
                "Motor",
                &[],
                &[
                    "(%I0.0 | %Q0.0) & !%I0.1 -> %Q0.0",
                    "P(%I0.2) -> SET(%M0.0)",
                    "N(%I0.2) & %I0.3 -> RESET(%M0.0), !%Q0.1",
                    "%I0.0 & TON(T0, 2500ms, done=%M0.1) -> %Q0.2",
                    "%I0.0 & TOF(T1, 1s) -> %Q0.3",
                    "%I0.0 & RTO(T2, 10s, reset=%I0.4) -> %Q0.4",
                    "(%M0.0 & %M0.1 | !%M0.2 | %DB1.DBW2 > 7) & (%I1.0 | %I1.1) -> %Q0.5",
                ],
            ),
            unit(
                "p2",
                "Dane",
                &[],
                &[
                    "P(%I0.5) & CTU(C0, 5, reset=%I0.6) -> %Q0.6",
                    "%I0.7 & CTD(C1, 3, load=%I0.6) -> %Q0.7",
                    "TRUE -> MOVE(%IW64, %MW20), ADD(%MW20, 5, %MW22), SUB(%MW22, 1, %MW24)",
                    "%MW20 >= %MW22 & IEC_Counter_0_DB.CV < 3 -> MOVE(100, %DB1.DBW4), %Q1.0",
                    "IEC_Timer_0_DB.ET > 1500 & IEC_Timer_0_DB.Q -> MUL(%MW20, %MW22, %QW64)",
                    "%MW20.X3 & %DB1.DBX4.0 -> DIV(%MW20, 2, %DB1.DBW6)",
                ],
            ),
        ],
        tags: vec![
            tag("Start", "%I0.0", DataType::Bool),
            tag("Silnik", "%Q0.0", DataType::Bool),
            tag("Poziom", "%IW64", DataType::Int),
            tag("Limit", "%DB1.DBW2", DataType::Int),
        ],
        seeds: vec![StartValue {
            area: MemArea::Holding,
            index: 1,
            value: 7,
        }],
    }
}

fn round_trip(project: &Project) -> super::import::Imported {
    let package = export(project, &Target::default());
    assert!(!package.findings.failed(), "{:#?}", package.findings.0);
    let mut files: Vec<(String, String)> = package
        .blocks
        .into_iter()
        .map(|b| (b.name, b.xml))
        .collect();
    let tags: String = package.tags.iter().map(|t| format!(
        "<SW.Tags.PlcTag><AttributeList><DataTypeName>{}</DataTypeName><LogicalAddress>{}</LogicalAddress><Name>{}</Name></AttributeList></SW.Tags.PlcTag>",
        t.r#type, t.address, t.name)).collect();
    files.push(("tags".into(), format!(
        "<Document><SW.Tags.PlcTagTable><AttributeList><Name>T</Name></AttributeList><ObjectList>{tags}</ObjectList></SW.Tags.PlcTagTable></Document>")));
    import("PLC_1", &files, &Tree::default())
}

/// `everything` with folders, numbers and unusual access.
fn with_tree() -> Project {
    let mut project = everything();
    let more = |f: fn(&mut SiemensTag)| {
        let mut tag = SiemensTag::default();
        f(&mut tag);
        Some(tag)
    };
    project.tags[0].siemens = more(|t| t.visible = false);
    project.tags[1].siemens = more(|t| t.table = "Napędy".into());
    project.tags[3].siemens = more(|t| {
        t.retain = true;
        t.writable = false;
    });
    project.tags.push(PlcSymbol {
        siemens: more(|t| t.setpoint = true),
        ..tag("Receptura.Czas", "%DB1.DBW2048", DataType::Int)
    });
    let put = |unit: &mut Unit, key: &str, value: &str| {
        unit.program.metadata.insert(key.into(), value.into());
    };
    put(&mut project.programs[1], "tia:number", "10");
    put(&mut project.programs[1], "tia:group", "Pompy/Silniki");
    let main = &mut project.programs[0];
    put(main, "tia:groups", "Pompy\nPompy/Silniki\nPusta");
    put(main, "tia:dbnumber:Receptura", "20");
    put(main, "tia:dbnumber:Pusty_blok", "21");
    put(main, "tia:dbnumber:IEC_Timer_0_DB", "30");
    put(main, "tia:dbgroup:Receptura", "Pompy");
    project
}

/// Type and start value of the members that are only declared.
const DECLARED: [(&str, &str); 33] = [
    ("Byte", "16#FF"),
    ("DWord", "16#1234_ABCD"),
    ("LWord", "16#1"),
    ("SInt", "-5"),
    ("USInt", "200"),
    ("DInt", "-100000"),
    ("UDInt", "4000000000"),
    ("LInt", "-5000000000"),
    ("ULInt", "5000000000"),
    ("Real", "1.5"),
    ("LReal", "2.25"),
    ("S5Time", "S5T#5s"),
    ("Time", "T#1m30s"),
    ("LTime", "LT#5ms"),
    ("Char", "'A'"),
    ("WChar", "WCHAR#'A'"),
    ("String", "'Pompa'"),
    ("String[20]", "'Pompa'"),
    ("WString", "WSTRING#'Pompa'"),
    ("WString[20]", "WSTRING#'Pompa'"),
    ("Date", "D#2026-12-28"),
    ("Time_Of_Day", "TOD#12:30:00"),
    ("LTime_Of_Day", "LTOD#12:30:00"),
    ("Date_And_Time", "DT#2026-12-28-12:30:00"),
    ("LDT", "LDT#2026-12-28-12:30:00"),
    ("DTL", "DTL#2026-12-28-12:30:00"),
    ("Array[0..9] of Real", ""),
    ("Array[1..3, 0..1] of Bool", ""),
    ("Array[0..4] of String[10]", ""),
    ("IEC_TIMER", ""),
    ("IEC_COUNTER", ""),
    ("TON_TIME", ""),
    ("CTU_INT", ""),
];

/// A block with every type, and Real and Time behind the registers of `Data_block_1`.
fn with_types() -> Project {
    let mut project = with_tree();
    let skip = std::env::var("TIA_SKIP").unwrap_or_default();
    let mut order = vec!["Czas".to_string()];
    let main = &mut project.programs[0].program.metadata;
    let mut put = |name: String, kind: &str, start: &str, siemens| {
        let var = super::model::Var {
            r#type: kind.into(),
            start: start.into(),
            comment: format!("Typ {kind}"),
            siemens,
        };
        let text = serde_json::to_string(&var).unwrap();
        main.insert(format!("tia:var:{name}"), text);
    };
    for (i, (kind, start)) in DECLARED.iter().enumerate() {
        if skip.split(';').any(|s| s == *kind) {
            continue;
        }
        order.push(format!("V{i}"));
        // One counter with Retain, which is the usual one there, and one without.
        let retain = (*kind == "IEC_COUNTER").then(|| SiemensTag {
            retain: true,
            ..SiemensTag::default()
        });
        put(format!("Receptura.V{i}"), kind, start, retain);
    }
    let retain = SiemensTag {
        retain: true,
        ..SiemensTag::default()
    };
    put(
        "Receptura.Grupa.Temp".into(),
        "Real",
        "20.5",
        Some(retain.clone()),
    );
    order.push("Grupa.Temp".into());
    put(
        "Data_block_1.Srednia".into(),
        "Real",
        "3.5",
        Some(retain.clone()),
    );
    put("Data_block_1.Praca".into(), "Bool", "", Some(retain));
    main.insert("tia:order:Data_block_1".into(), "Srednia\nPraca".into());
    main.insert("tia:order:Receptura".into(), order.join("\n"));
    project
}

/// The value of an array element that only TIA Portal has.
fn with_element(xml: &str) -> String {
    let member = r#"Name="V26" Datatype="Array[0..9] of Real""#;
    let (before, rest) = xml.split_once(member).unwrap();
    let element = r#"<Subelement Path="5"><StartValue>7.5</StartValue></Subelement></Member>"#;
    format!("{before}{member}{}", rest.replacen("</Member>", element, 1))
}
