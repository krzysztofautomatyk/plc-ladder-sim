//! There and back, and files of other tools.

use super::*;
use crate::plc::compiler::{LadderProgram, MemArea, Rung};
use crate::plc::notation::{format_rung, parse};
use crate::plc::symbols::{DataType, PlcSymbol};
use crate::tia::model::{Project, StartValue, Unit, UnitKind};
use crate::tia::xml;
use std::collections::BTreeMap;

fn unit(id: &str, name: &str, kind: UnitKind, calls: &[&str], networks: &[&str]) -> Unit {
    let rungs = networks.iter().enumerate().map(|(i, text)| {
        let parsed = parse(text, &format!("{id}_{i}"), &|_| None).unwrap();
        Rung {
            id: format!("{id}_r{i}"),
            comment: format!("Network of {name} {i}"),
            enabled: true,
            or_branches: parsed.or_branches,
            elements: parsed.elements,
        }
    });
    Unit {
        id: id.into(),
        name: name.into(),
        kind,
        description: String::new(),
        calls: calls.iter().map(|c| c.to_string()).collect(),
        program: LadderProgram {
            name: name.into(),
            version: "1".into(),
            description: String::new(),
            rungs: rungs.collect(),
            metadata: BTreeMap::new(),
        },
    }
}

fn tag(name: &str, area: MemArea, index: u16, data_type: DataType) -> PlcSymbol {
    PlcSymbol {
        id: name.into(),
        name: name.into(),
        area,
        index,
        data_type,
        comment: "about it".into(),
        address_display: String::new(),
        siemens: None,
    }
}

const NETWORKS: [&str; 16] = [
    "(I0 | Q0) & !I1 -> Q0",
    "P(I2) & N(M7) -> SET(M3), RESET(M4), !Q5",
    "I0 & TON(T0, 2000ms, done=M9) & T1 -> Q1",
    "I0 & TOF(T1, 500ms) -> Q2",
    "I1 & RTO(T3, 1500ms, reset=I4) -> Q3",
    "I2 & CTU(C0, 5, reset=I3) -> Q4",
    "I2 & CTUD(C1, 5, down=I3, reset=I4, load=I5, done=M10, zero=M11) -> Q6",
    "GT.INT(R1, -5) & (I0 | LE.REAL(R2, 3.25)) & I6 -> Q7",
    "TRUE -> MOVE.DINT(-100000, R14), ADD.REAL(R2, 100, R4)",
    "I0 & P_TRIG() & SR(M1, reset=I1) -> Q8",
    "I0 & RS(M2, set=I1) & N_TRIG() -> Q9",
    "I0 -> CONV.INT.REAL(IW4, R10), SHL(R20, 3, R21), LIMIT.INT(-10, IW4, 10, R1)",
    "I0 & (I1 & I2 | I3) & I4 & (M5 | !M6) -> Q10, Q11",
    "TV0 >= R20 -> M12",
    "I0 -> SEL.INT(I1, R1, 7, R1), MUX.INT(R1, 1, 2, R1, else=3)",
    "R20.3 -> Q12",
];

fn project() -> Project {
    Project {
        name: "Demo & more".into(),
        programs: vec![
            unit("main", "Main", UnitKind::Main, &["b", "a"], &[]),
            unit("a", "Second", UnitKind::Program, &[], &["I7 -> Q13"]),
            unit("b", "First program", UnitKind::Program, &[], &NETWORKS),
        ],
        tags: vec![
            tag("Start.Knopf", MemArea::Discrete, 0, DataType::Bool),
            tag("Speed", MemArea::Holding, 1, DataType::Int),
            tag("Unused", MemArea::MemoryWord, 9, DataType::UInt),
        ],
        seeds: vec![
            StartValue {
                area: MemArea::Holding,
                index: 1,
                value: 0xFFFB,
            },
            StartValue {
                area: MemArea::Holding,
                index: 2,
                value: 0x3FC0,
            },
        ],
        ..Project::default()
    }
}

fn texts(unit: &Unit) -> Vec<String> {
    let rungs = unit.program.rungs.iter();
    rungs.map(|r| format_rung(r, &|_| None)).collect()
}

#[test]
fn a_project_goes_there_and_back() {
    let out = write(&project(), "2026-12-30T12:00:00");
    assert_eq!(out.networks, 17);
    let back = read(&out.xml).unwrap();
    assert_eq!(
        (back.networks, back.skipped),
        (17, 0),
        "{:#?}",
        back.findings
    );
    let names: Vec<&str> = back
        .project
        .programs
        .iter()
        .map(|u| u.name.as_str())
        .collect();
    assert_eq!(
        names,
        ["Main", "First_program", "Second"],
        "in the order of the calls"
    );
    assert_eq!(texts(&back.project.programs[1]), NETWORKS);
    assert_eq!(
        back.project.programs[1].program.rungs[3].comment,
        "Network of First program 3"
    );
    let mut seeds = back.project.seeds;
    seeds.sort_by_key(|s| s.index);
    assert_eq!(seeds, project().seeds);
    let found = |name: &str| back.project.tags.iter().find(|t| t.name == name).unwrap();
    assert_eq!(
        (found("Start_Knopf").area, found("Start_Knopf").index),
        (MemArea::Discrete, 0)
    );
    assert_eq!(
        (found("Speed").data_type, found("Speed").comment.as_str()),
        (DataType::Int, "about it")
    );
    assert_eq!(
        (found("Unused").area, found("Unused").index),
        (MemArea::MemoryWord, 9)
    );
}

#[test]
fn the_file_has_the_form_of_the_scheme() {
    let out = write(&project(), "2026-12-30T12:00:00");
    let root = xml::parse(&out.xml).unwrap();
    let names = |n: &xml::Node| {
        n.children
            .iter()
            .map(|c| c.name.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        names(&root),
        ["fileHeader", "contentHeader", "types", "instances"]
    );
    let pou = &root.child("types").unwrap().child("pous").unwrap().children[0];
    assert_eq!(names(pou), ["interface", "body"]);
    for part in [
        "<project xmlns=\"http://www.plcopen.org/xml/tc6_0201\">",
        "name=\"Start_Knopf\" address=\"%IX0.0\"",
        "typeName=\"RS\" instanceName=",
        "<expression>T#2000ms</expression>",
        "interval=\"T#20ms\"",
    ] {
        assert!(out.xml.contains(part), "{part}");
    }
    let said: Vec<&str> = out.findings.iter().map(|f| f.message.as_str()).collect();
    assert!(said.iter().any(|m| m.contains("TONR")) && said.iter().any(|m| m.contains("MUX")));
}

/// Two coils behind one timer, a variable without an address, a shortcut and a program in ST.
#[test]
fn a_file_of_another_tool() {
    let contact = |id: u32, from: &[u32], name: &str| {
        let lines: String = from
            .iter()
            .map(|f| format!("<connection refLocalId=\"{f}\"/>"))
            .collect();
        format!("<contact localId=\"{id}\"><position x=\"0\" y=\"0\"/><connectionPointIn>{lines}</connectionPointIn><connectionPointOut/><variable>{name}</variable></contact>")
    };
    let coil = |id: u32, from: &[u32], name: &str| {
        contact(id, from, name)
            .replace("contact ", "coil ")
            .replace("/contact>", "/coil>")
    };
    let timer = "<block localId=\"5\" typeName=\"TON\" instanceName=\"Delay\"><position x=\"0\" y=\"0\"/><inputVariables><variable formalParameter=\"IN\"><connectionPointIn><connection refLocalId=\"2\"/></connectionPointIn></variable><variable formalParameter=\"PT\"><connectionPointIn><connection refLocalId=\"4\"/></connectionPointIn></variable></inputVariables><inOutVariables/><outputVariables><variable formalParameter=\"Q\"><connectionPointOut/></variable></outputVariables></block><inVariable localId=\"4\"><position x=\"0\" y=\"0\"/><connectionPointOut/><expression>TIME#1.5s</expression></inVariable>";
    let body = [
        "<leftPowerRail localId=\"0\"><position x=\"0\" y=\"0\"/><connectionPointOut formalParameter=\"\"/></leftPowerRail>".to_string(),
        contact(2, &[0], "Go"),
        timer.into(),
        coil(6, &[5], "Lamp"),
        contact(7, &[5], "Extra"),
        coil(8, &[7], "Horn"),
        contact(9, &[0], "Go"),
        contact(10, &[0, 9], "Extra"),
        coil(11, &[10], "Lamp2"),
    ]
    .concat();
    let variable = |name: &str, more: &str, of: &str| {
        format!("<variable name=\"{name}\"{more}><type>{of}</type></variable>")
    };
    let locals = [
        variable("Go", " address=\"%IX1.2\"", "<BOOL/>"),
        variable("Lamp", " address=\"%QX0.0\"", "<BOOL/>"),
        variable("Lamp2", " address=\"%QX0.1\"", "<BOOL/>"),
        variable("Horn", "", "<BOOL/>"),
        variable("Extra", "", "<BOOL/>"),
        variable("Name", "", "<string/>"),
        variable("Delay", "", "<derived name=\"TON\"/>"),
    ]
    .concat();
    let file = format!("<project xmlns=\"{SPACE}\"><fileHeader/><contentHeader name=\"Other\"/><types><dataTypes/><pous><pou name=\"Prog\" pouType=\"program\"><interface><localVars>{locals}</localVars></interface><body><LD>{body}</LD></body></pou><pou name=\"Text\" pouType=\"program\"><body><ST/></body></pou></pous></types><instances><configurations/></instances></project>");
    let back = read(&file).unwrap();
    assert_eq!(
        texts(&back.project.programs[1]),
        ["I10 & TON(T0, 1500ms) -> Q0", "T0 & M1 -> M0"]
    );
    assert_eq!((back.networks, back.skipped), (2, 2));
    let said: Vec<String> = back
        .findings
        .iter()
        .map(|f| format!("{}: {}", f.at, f.message))
        .collect();
    for part in [
        "bridges the others",
        "Text: is written in ST",
        "Name has the type string",
    ] {
        assert!(said.iter().any(|s| s.contains(part)), "{part}: {said:#?}");
    }
}

#[test]
fn what_is_no_file_of_plcopen_is_refused() {
    for text in [
        "",
        "<a/>",
        "<project><types><pous/></types></project>",
        "nothing",
    ] {
        assert!(read(text).is_err(), "{text}");
    }
    // Lines in a circle end with a word, not with the stack.
    let ring = format!("<project xmlns=\"{SPACE}\"><types><pous><pou name=\"P\" pouType=\"program\"><interface><localVars><variable name=\"A\"><type><BOOL/></type></variable></localVars></interface><body><LD><contact localId=\"1\"><connectionPointIn><connection refLocalId=\"2\"/></connectionPointIn><variable>A</variable></contact><contact localId=\"2\"><connectionPointIn><connection refLocalId=\"1\"/></connectionPointIn><variable>A</variable></contact><coil localId=\"3\"><connectionPointIn><connection refLocalId=\"2\"/></connectionPointIn><variable>A</variable></coil></LD></body></pou></pous></types></project>");
    assert!(read(&ring).unwrap_err().contains("circle"));
}
