//! The way there and back, without TIA Portal.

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

#[test]
fn a_program_comes_back_as_it_went() {
    let project = everything();
    let back = round_trip(&project);
    assert_eq!(back.kept, 0, "{:#?}", back.findings.0);
    assert_eq!(
        compare(&project, &back.project)["different"],
        serde_json::json!([])
    );
    assert_eq!(back.project.tags.len(), 4);
    assert_eq!(back.project.seeds, project.seeds);
    let main = &back.project.programs[0];
    assert_eq!((main.id.as_str(), main.calls.len()), ("main", 2));
    assert_eq!(
        back.project.programs[1].program.rungs[0].comment,
        "Sieć 0\nopis"
    );
    // A second time nothing changes any more.
    let again = round_trip(&back.project);
    assert_eq!(
        networks(&again.project.programs[2]),
        networks(&back.project.programs[2])
    );
}

#[test]
fn what_the_editor_does_not_know_goes_back_unchanged() {
    let source = r#"<FlgNet xmlns="x"><Parts><Access Scope="LocalVariable" UId="21"><Symbol><Component Name="In1" /></Symbol></Access><Part Name="Contact" UId="22" /><Part Name="Coil" UId="23" /></Parts><Wires><Wire UId="24"><Powerrail /><NameCon UId="22" Name="in" /></Wire><Wire UId="25"><IdentCon UId="21" /><NameCon UId="22" Name="operand" /></Wire></Wires></FlgNet>"#;
    let block = format!(
        r#"<Document><SW.Blocks.FC ID="0"><AttributeList><Interface><Sections xmlns="i"><Section Name="Input"><Member Name="In1" Datatype="Bool" /></Section></Sections></Interface><Name>Obcy</Name><Number>7</Number><ProgrammingLanguage>LAD</ProgrammingLanguage></AttributeList><ObjectList><SW.Blocks.CompileUnit ID="1" CompositionName="CompileUnits"><AttributeList><NetworkSource>{source}</NetworkSource><ProgrammingLanguage>LAD</ProgrammingLanguage></AttributeList></SW.Blocks.CompileUnit></ObjectList></SW.Blocks.FC></Document>"#
    );
    let back = import("PLC_1", &[("Obcy".into(), block)], &Tree::default());
    assert_eq!((back.networks, back.kept), (0, 1));
    assert!(back
        .findings
        .0
        .iter()
        .any(|f| f.at == "Obcy, network 1" && f.message.contains("In1")));
    let package = export(&back.project, &Target::default());
    assert!(!package.findings.failed(), "{:?}", package.findings.0);
    let xml = &package
        .blocks
        .iter()
        .find(|b| b.name == "Obcy")
        .unwrap()
        .xml;
    assert!(xml.contains(source), "{xml}");
    assert!(xml.contains(r#"<Member Name="In1" Datatype="Bool" />"#));
    assert!(xml.contains("<Number>7</Number>"));
}

#[test]
fn calls_keep_their_place() {
    let mut project = everything();
    let main = &mut project.programs[0];
    main.program
        .metadata
        .insert("callat:p1".into(), "main_r0".into());
    let back = round_trip(&project);
    let main = &back.project.programs[0];
    let motor = &back.project.programs[1].id;
    let anchor = main.program.metadata.get(&format!("callat:{motor}"));
    assert_eq!(anchor, Some(&main.program.rungs[0].id));
    assert_eq!(
        main.program
            .metadata
            .keys()
            .filter(|k| k.starts_with("callat:"))
            .count(),
        1
    );
}

#[test]
fn what_tia_portal_would_not_take_is_an_error() {
    for (logic, part) in [
        ("%MW20 -> %Q0.0", "whole word"),
        ("%I0.0 -> %I0.1", "cannot write"),
        ("%MW20 > 40000 -> %Q0.0", "32767"),
        ("IEC_Timer_5_DB.Q -> %Q0.0", "no timer"),
        (
            "%I0.0 & TON(T0, 1s) -> MOVE(IEC_Timer_0_DB.ET, %MW2)",
            "Time",
        ),
        ("%I0.0 & CTU(C0, 40000) -> %Q0.0", "32767"),
    ] {
        let mut project = everything();
        project.programs = vec![unit("main", "Main", &[], &[logic])];
        project.tags.clear();
        let found = export(&project, &Target::default()).findings;
        let hit = found
            .0
            .iter()
            .any(|f| f.level == Level::Error && f.message.contains(part));
        assert!(hit, "{logic}: {:?}", found.0);
    }
}

#[test]
fn a_bit_inside_a_used_word_is_a_warning() {
    let mut project = everything();
    project.programs = vec![unit("main", "Main", &[], &["%M20.0 -> MOVE(1, %MW20)"])];
    let found = export(&project, &Target::default()).findings;
    assert!(!found.failed());
    assert!(found
        .0
        .iter()
        .any(|f| f.message.contains("%M20.0 is a part of %MW20")));
}

#[test]
fn members_of_a_data_block_become_tags_with_a_dot() {
    let block = r#"<Document><SW.Blocks.GlobalDB ID="0"><AttributeList><Interface><Sections xmlns="i"><Section Name="Static"><Member Name="Run" Datatype="Bool" /><Member Name="Set" Datatype="Struct"><Member Name="Speed" Datatype="Int"><StartValue>-5</StartValue></Member></Member><Member Name="Temp" Datatype="Real" /></Section></Sections></Interface><MemoryLayout>Optimized</MemoryLayout><Name>Motor1</Name><Number>4</Number></AttributeList></SW.Blocks.GlobalDB></Document>"#;
    let back = import(
        "PLC_1",
        &[("Motor1".into(), block.into())],
        &Tree::default(),
    );
    let names: Vec<&str> = back.project.tags.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["Motor1.Run", "Motor1.Set.Speed"]);
    assert_eq!(back.project.seeds[0].value, (-5i16) as u16);
    // `Temp` cannot be shown, but it is still there after the way back.
    let package = export(&back.project, &Target::default());
    let xml = &package
        .blocks
        .iter()
        .find(|b| b.name == "Motor1")
        .unwrap()
        .xml;
    assert!(xml.contains(r#"Name="Temp" Datatype="Real""#), "{xml}");

    // Edited here: one member new, one changed, one deleted. `Temp` still stays.
    let mut project = back.project;
    project
        .tags
        .push(tag("Motor1.New", "%M300.0", DataType::Bool));
    project.tags.retain(|t| t.name != "Motor1.Run");
    let speed = project.tags.iter_mut().find(|t| t.name.ends_with("Speed"));
    let speed = speed.unwrap();
    speed.data_type = DataType::UInt;
    speed.siemens = Some(SiemensTag {
        retain: true,
        writable: false,
        setpoint: true,
        ..SiemensTag::default()
    });
    project.seeds[0].value = 1500;
    let package = export(&project, &Target::default());
    assert!(!package.findings.failed(), "{:?}", package.findings.0);
    let xml = &package
        .blocks
        .iter()
        .find(|b| b.name == "Motor1")
        .unwrap()
        .xml;
    assert!(xml.contains(r#"Name="Temp" Datatype="Real""#), "{xml}");
    assert!(
        !xml.contains(r#"Name="Run""#) && xml.contains(r#"Name="New""#),
        "{xml}"
    );
    let again = import("PLC_1", &[("Motor1".into(), xml.clone())], &Tree::default()).project;
    let of = |project: &Project| {
        let tag = project
            .tags
            .iter()
            .find(|t| t.name.ends_with("Speed"))
            .unwrap();
        (tag.data_type, tag.siemens.clone())
    };
    assert_eq!(of(&again), of(&project));
    assert!(again.seeds.iter().any(|s| s.value == 1500));
    // Without the block of TIA Portal it is built from the tags, structures as well.
    project.programs[0].program.metadata.clear();
    let package = export(&project, &Target::default());
    let xml = &package
        .blocks
        .iter()
        .find(|b| b.name == "Motor1")
        .unwrap()
        .xml;
    let nested = r#"<Member Name="Set" Datatype="Struct" Remanence="Retain"><Member Name="Speed""#;
    assert!(xml.contains(nested), "{xml}");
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

#[test]
fn numbers_folders_and_access_go_there_and_back() {
    let project = with_tree();
    let package = export(&project, &Target::default());
    assert!(!package.findings.failed(), "{:?}", package.findings.0);
    let block = |name: &str| package.blocks.iter().find(|b| b.name == name).unwrap();
    assert_eq!(block("Motor").group, "Pompy/Silniki");
    assert_eq!(block("Receptura").group, "Pompy");
    for (name, number) in [
        ("Motor", 10),
        ("Receptura", 20),
        ("Pusty_blok", 21),
        ("IEC_Timer_0_DB", 30),
        ("Data_block_1", 1),
    ] {
        let number = format!("<Number>{number}</Number>");
        assert!(block(name).xml.contains(&number), "{name}");
    }
    let out = |name: &str| package.tags.iter().find(|t| t.name == name).unwrap();
    assert!(!out("Start").visible && out("Start").accessible);
    assert_eq!(out("Silnik").table, "Napędy");
    // A block without optimized access is retentive as a whole.
    let words = &block("Data_block_1").xml;
    assert_eq!(
        words.matches("Retain").count(),
        words.matches("<Member ").count()
    );

    let files: Vec<(String, String)> = package
        .blocks
        .iter()
        .map(|b| (b.name.clone(), b.xml.clone()))
        .collect();
    let tree = Tree {
        groups: vec!["Pompy".into(), "Pompy/Silniki".into(), "Pusta".into()],
        blocks: package
            .blocks
            .iter()
            .map(|b| (b.name.clone(), b.group.clone()))
            .collect(),
        default_table: String::new(),
    };
    let back = import("PLC_1", &files, &tree).project;
    let main = &back.programs[0].program.metadata;
    for (key, value) in [
        ("tia:groups", "Pompy\nPompy/Silniki\nPusta"),
        ("tia:dbnumber:Receptura", "20"),
        ("tia:dbnumber:Pusty_blok", "21"),
        ("tia:dbnumber:IEC_Timer_0_DB", "30"),
        ("tia:dbgroup:Receptura", "Pompy"),
    ] {
        assert_eq!(main.get(key).map(String::as_str), Some(value), "{key}");
    }
    let motor = back.programs.iter().find(|u| u.name == "Motor").unwrap();
    assert_eq!(motor.program.metadata["tia:group"], "Pompy/Silniki");
    assert_eq!(motor.program.metadata["tia:number"], "10");
    let member = back
        .tags
        .iter()
        .find(|t| t.name == "Receptura.Czas")
        .unwrap();
    assert!(member.siemens.as_ref().unwrap().setpoint);
    assert_eq!(member.address_display, "Receptura.Czas");
    let limit = back.tags.iter().find(|t| t.name == "Limit").unwrap();
    let limit = limit.siemens.as_ref().unwrap();
    assert!(limit.retain && !limit.writable && limit.accessible);
}

#[test]
fn automatic_tags_have_names_of_their_own() {
    let a = Address {
        area: MemArea::MemoryBit,
        index: 85,
        bit: None,
    };
    assert_eq!(super::export::automatic_name(&a), "Tag_M10_5");
}

// ---------------------------------------------------------------------------
// Both ways
// ---------------------------------------------------------------------------

fn state_of(rows: &[super::sync::Row], key: &str) -> super::sync::State {
    let found = rows.iter().find(|r| r.key == key);
    found.unwrap_or_else(|| panic!("{key}: {rows:#?}")).state
}

#[test]
fn a_program_that_only_went_there_and_back_has_no_differences() {
    use super::sync::{differences, State};
    let project = everything();
    let back = round_trip(&project);
    let rows = differences(&project, &back.project);
    let other: Vec<_> = rows.iter().filter(|r| r.state != State::Same).collect();
    assert!(other.is_empty(), "{other:#?}");
}

#[test]
fn each_difference_is_named_and_the_choice_counts() {
    use super::sync::{differences, merge, Side, State};
    let mut here = everything();
    let mut tia = round_trip(&here).project;
    // Here: a new block and another network. There: another network, a moved tag, a new
    // block with a timer whose number is taken here, and another start value.
    here.programs.push(unit(
        "p3",
        "Nowy_tu",
        &[],
        &["%I0.0 & TON(T7, 1s) -> %Q3.0"],
    ));
    here.programs[0].calls.push("p3".into());
    here.programs[1].program.rungs[0].comment = "Zmiana tutaj".into();
    let dane = tia.programs.iter_mut().find(|u| u.name == "Dane").unwrap();
    dane.program.rungs.pop();
    let mut there = unit("x", "Nowy_tia", &[], &["%I0.0 & TON(T7, 9s) -> %Q3.1"]);
    there
        .program
        .metadata
        .insert("tia:number".into(), "9".into());
    tia.programs.push(there);
    let main = tia
        .programs
        .iter_mut()
        .find(|u| u.kind == UnitKind::Main)
        .unwrap();
    main.program
        .metadata
        .insert("tia:timer:7".into(), "Moj_timer".into());
    let start = tia.tags.iter_mut().find(|t| t.name == "Start").unwrap();
    start.index = 80;
    tia.seeds[0].value = 9;

    let rows = differences(&here, &tia);
    for (key, state) in [
        ("unit:", State::Changed),
        ("unit:motor", State::Changed),
        ("unit:dane", State::Changed),
        ("unit:nowy_tu", State::OnlyHere),
        ("unit:nowy_tia", State::OnlyTia),
        ("tag:start", State::Changed),
        ("tag:limit", State::Changed),
        ("tag:silnik", State::Same),
    ] {
        assert_eq!(state_of(&rows, key), state, "{key}");
    }

    let mut choices: BTreeMap<String, Side> = BTreeMap::new();
    assert!(merge(&here, &tia, &choices, "s")
        .unwrap_err()
        .contains("choose"));
    for (key, side) in [
        ("unit:", Side::Here),
        ("unit:motor", Side::Here),
        ("unit:dane", Side::Tia),
        ("tag:start", Side::Tia),
        ("tag:limit", Side::Tia),
    ] {
        choices.insert(key.into(), side);
    }
    let both = merge(&here, &tia, &choices, "s").unwrap();
    let named = |name: &str| both.programs.iter().find(|u| u.name == name).unwrap();
    assert_eq!(named("Motor").program.rungs[0].comment, "Zmiana tutaj");
    assert_eq!(named("Dane").program.rungs.len(), 5);
    assert_eq!(named("Dane").id, "p2", "an open editor keeps its program");
    // The tag moved, and with it every use of it, also in a block from here.
    let start = both.tags.iter().find(|t| t.name == "Start").unwrap();
    assert_eq!(
        (start.index, start.address_display.as_str()),
        (80, "%I10.0")
    );
    assert!(networks(named("Motor"))[0].contains("%I10.0"));
    assert_eq!(
        both.seeds,
        [StartValue {
            area: MemArea::Holding,
            index: 1,
            value: 9
        }]
    );
    // Two timers with the number 7 and different names stay two timers.
    let timers = [networks(named("Nowy_tu")), networks(named("Nowy_tia"))];
    assert!(timers[0][0].contains("TON(T7,"), "{timers:?}");
    assert!(!timers[1][0].contains("TON(T7,"), "{timers:?}");
    let ids: Vec<&String> = both
        .programs
        .iter()
        .flat_map(|u| u.program.rungs.iter().map(|r| &r.id))
        .collect();
    let unique: std::collections::BTreeSet<_> = ids.iter().collect();
    assert_eq!(unique.len(), ids.len());

    // It can be sent, and then the two sides are equal but for the calls of `Main`.
    let sent = round_trip(&both);
    assert_eq!(sent.kept, 0, "{:?}", sent.findings.0);
    let left: Vec<_> = differences(&both, &sent.project)
        .into_iter()
        .filter(|r| r.state != State::Same)
        .collect();
    assert!(left.is_empty(), "{left:#?}");
}

#[test]
fn new_timers_of_both_sides_do_not_share_a_name() {
    use super::sync::merge;
    let mut here = everything();
    let mut tia = round_trip(&here).project;
    let blink = ["%I2.0 & TON(T9, 4s) -> %Q2.0", "IEC_Timer_9_DB.Q -> %Q2.2"];
    here.programs.push(unit("n1", "Tu", &[], &blink));
    tia.programs
        .push(unit("n2", "Tam", &[], &["%I2.1 & TON(T9, 7s) -> %Q2.1"]));
    let both = merge(&here, &tia, &BTreeMap::new(), "s").unwrap();
    let text = |name: &str| networks(both.programs.iter().find(|u| u.name == name).unwrap());
    assert!(text("Tam")[0].contains("TON(T9,"), "{:?}", text("Tam"));
    assert!(text("Tu")[0].contains("TON(T3,"), "{:?}", text("Tu"));
    assert!(
        text("Tu")[1].starts_with("IEC_Timer_3_DB.Q"),
        "{:?}",
        text("Tu")
    );
    assert!(!export(&both, &Target::default()).findings.failed());
}

#[test]
fn members_of_a_data_block_keep_their_place_here() {
    use super::sync::{differences, merge, State};
    let block = |members: &str| {
        format!(
            r#"<Document><SW.Blocks.GlobalDB ID="0"><AttributeList><Interface><Sections xmlns="i"><Section Name="Static">{members}</Section></Sections></Interface><MemoryLayout>Optimized</MemoryLayout><Name>Motor1</Name><Number>4</Number></AttributeList></SW.Blocks.GlobalDB></Document>"#
        )
    };
    let member = |name: &str, kind: &str| format!(r#"<Member Name="{name}" Datatype="{kind}" />"#);
    let old = block(&(member("Run", "Bool") + &member("Speed", "Int")));
    let here = import("PLC_1", &[("Motor1".into(), old)], &Tree::default()).project;
    // In TIA Portal a member came in front, so all the others would move.
    let new = member("Ready", "Bool")
        + &member("Run", "Bool")
        + &member("Nowa", "Int")
        + &member("Speed", "Int");
    let tia = import("PLC_1", &[("Motor1".into(), block(&new))], &Tree::default()).project;
    let rows = differences(&here, &tia);
    assert_eq!(state_of(&rows, "tag:motor1.run"), State::Same);
    assert_eq!(state_of(&rows, "tag:motor1.speed"), State::Same);
    assert_eq!(state_of(&rows, "tag:motor1.ready"), State::OnlyTia);
    let both = merge(&here, &tia, &BTreeMap::new(), "s").unwrap();
    let index =
        |project: &Project, name: &str| project.tags.iter().find(|t| t.name == name).unwrap().index;
    assert_eq!(index(&both, "Motor1.Run"), index(&here, "Motor1.Run"));
    assert_ne!(index(&both, "Motor1.Ready"), index(&both, "Motor1.Run"));
    // The block goes back as TIA Portal has it now, with the new members.
    let package = export(&both, &Target::default());
    assert!(!package.findings.failed(), "{:?}", package.findings.0);
    assert!(package
        .blocks
        .iter()
        .any(|b| b.name == "Motor1" && b.xml.contains("Nowa")));
}

#[test]
fn blocks_that_are_equal_are_left_alone() {
    let project = everything();
    let back = round_trip(&project);
    let package = export(&project, &Target::default());
    let same = super::sync::already_there(&project, &package, &back);
    for block in package
        .blocks
        .iter()
        .filter(|b| b.kind != super::export::BlockKind::Instance)
    {
        assert!(same.contains(&block.name.to_lowercase()), "{}", block.name);
    }
    // The same with folders, numbers, unusual access and a block without members.
    let tree = with_tree();
    let back = round_trip(&tree);
    let package = export(&tree, &Target::default());
    let same = super::sync::already_there(&tree, &package, &back);
    for name in ["receptura", "pusty_blok", "data_block_1", "motor"] {
        assert!(same.contains(name), "{name}");
    }

    let mut changed = project.clone();
    changed.programs[1].program.rungs.remove(0);
    changed.seeds[0].value = 8;
    let package = export(&changed, &Target::default());
    let same = super::sync::already_there(&changed, &package, &back);
    assert!(!same.contains("motor") && !same.contains("data_block_1"));
    assert!(same.contains("dane"));
}

/// Against the TIA Portal of this computer, in a new project of its own:
///
/// `TIA_LAB=<empty folder> cargo test --lib tia_lab -- --ignored --nocapture`
#[test]
#[ignore = "needs TIA Portal with Openness; takes minutes"]
fn tia_lab_new_project() {
    use super::service::{NewTiaProject, TiaService};
    let folder = std::env::var("TIA_LAB").expect("TIA_LAB");
    let service = TiaService::new();
    service.open(std::path::Path::new(&folder).join("app"));
    let new = NewTiaProject {
        version: 19,
        folder: folder.clone(),
        name: std::env::var("TIA_NAME").unwrap_or_else(|_| "Lab".into()),
        cpu: "PLC_1".into(),
        order: std::env::var("TIA_ORDER").unwrap_or_else(|_| "6ES7 511-1AK02-0AB0/V2.9".into()),
    };
    let project = match std::env::var("TIA_STATION") {
        Ok(kind) if kind == "tree" => with_tree(),
        Ok(kind) if kind == "types" => with_types(),
        Ok(_) => super::station::station(),
        Err(_) => everything(),
    };
    let result = service.create(&project, &new, &|stage| println!("  {stage}"));
    let result = result.unwrap_or_else(|e| panic!("{e:?}"));
    println!("{}", serde_json::to_string_pretty(&result).unwrap());
    assert_eq!(result["errors"], 0);
}

/// The files of the test project, to look at or to import by hand.
#[test]
#[ignore = "writes files to TIA_LAB"]
fn tia_files() {
    let folder = std::path::PathBuf::from(std::env::var("TIA_LAB").expect("TIA_LAB"));
    let package = export(&everything(), &Target::default());
    for (i, block) in package.blocks.iter().enumerate() {
        std::fs::write(
            folder.join(format!("b{i:02}_{}.xml", block.name)),
            &block.xml,
        )
        .unwrap();
    }
    let line = |t: &super::export::TagOut| format!("{}|{}|{}\n", t.name, t.r#type, t.address);
    let tags: String = package.tags.iter().map(line).collect();
    std::fs::write(folder.join("a.tags"), tags).unwrap();
}

/// The whole way through a running TIA Portal whose project is in `TIA_LAB`.
#[test]
#[ignore = "needs a running TIA Portal with a project in TIA_LAB"]
fn tia_lab_transfer() {
    use super::service::{Action, CpuRef, Session, TiaService};
    let folder = std::env::var("TIA_LAB").expect("TIA_LAB");
    let service = TiaService::new();
    service.open(std::path::Path::new(&folder).join("app"));
    let stage = |text: &str| println!("  {text}");
    let status = service.status().unwrap();
    println!("{status}");
    let sessions: Vec<Session> = serde_json::from_value(status["sessions"].clone()).unwrap();
    let ours = |s: &&Session| s.project.replace('\\', "/").starts_with(&folder);
    let session = sessions.iter().find(ours).expect("no project in TIA_LAB");
    let found = service
        .inspect(session.process_id, session.version, &stage)
        .unwrap();
    println!("{found}");
    let target = CpuRef {
        process_id: session.process_id,
        version: session.version,
        cpu: "PLC_1".into(),
    };
    let project = everything();
    let preview = service.preview(&project, &target, &stage).unwrap();
    println!("{:#?}", preview.findings);
    assert!(preview.ready);
    // A plan that the user has not seen is refused.
    assert_eq!(
        service
            .apply(&project, &target, "x", false, true, &stage)
            .unwrap_err()
            .code,
        "STALE_PLAN"
    );
    let result = service
        .apply(&project, &target, &preview.hash, false, true, &stage)
        .unwrap();
    println!("{}", serde_json::to_string_pretty(&result).unwrap());
    assert_eq!(result["errors"], 0);
    assert_eq!(result["verified"]["different"], serde_json::json!([]));
    // Tags and instances that are there already stay as they are.
    let again = service.preview(&project, &target, &stage).unwrap();
    let kept = |kind: &str| {
        again
            .steps
            .iter()
            .filter(|s| s.kind == kind)
            .all(|s| s.action == Action::Keep)
    };
    assert!(kept("tag") && kept("IDB"));

    let back = service.pull(&target, false, &stage).unwrap();
    println!(
        "{:#?} networks {} kept {}",
        back.findings.0, back.networks, back.kept
    );
    let foreign = std::env::var("TIA_KEPT").map_or(0, |n| n.parse().unwrap());
    assert_eq!(back.kept, foreign);
    // What came from TIA Portal can go there again and is still the same.
    let preview = service.preview(&back.project, &target, &stage).unwrap();
    assert!(preview.ready, "{:#?}", preview.findings);
    let result = service
        .apply(&back.project, &target, &preview.hash, false, true, &stage)
        .unwrap();
    assert_eq!(result["errors"], 0, "{result:#}");
    assert_eq!(result["verified"]["different"], serde_json::json!([]));
}

/// Both ways with a running TIA Portal whose project is in `TIA_LAB`: each side changes
/// something, and in the end both have everything.
#[test]
#[ignore = "needs a running TIA Portal with a project in TIA_LAB"]
fn tia_lab_sync() {
    use super::service::{Action, CpuRef, Session, TiaService};
    use super::station::station;
    use super::sync::{Side, State};
    let folder = std::env::var("TIA_LAB").expect("TIA_LAB");
    let service = TiaService::new();
    service.open(std::path::Path::new(&folder).join("app"));
    let stage = |text: &str| println!("  {text}");
    let status = service.status().unwrap();
    let sessions: Vec<Session> = serde_json::from_value(status["sessions"].clone()).unwrap();
    let ours = |s: &&Session| s.project.replace('\\', "/").starts_with(&folder);
    let session = sessions.iter().find(ours).expect("no project in TIA_LAB");
    let target = CpuRef {
        process_id: session.process_id,
        version: session.version,
        cpu: "PLC_1".into(),
    };
    let send = |project: &Project| {
        let preview = service.preview(project, &target, &stage).unwrap();
        assert!(preview.ready, "{:#?}", preview.findings);
        let result = service
            .apply(project, &target, &preview.hash, false, true, &stage)
            .unwrap();
        assert_eq!(result["errors"], 0, "{result:#}");
        assert_eq!(result["verified"]["different"], serde_json::json!([]));
        preview
    };
    let different = |project: &Project| -> Vec<(String, State)> {
        let found = service
            .differences(project, &target, false, &stage)
            .unwrap();
        let rows = found.rows.into_iter().filter(|r| r.state != State::Same);
        rows.map(|r| (r.key, r.state)).collect()
    };

    let here = station();
    send(&here);
    assert_eq!(different(&here), []);
    // The same program again: every block stays as it is.
    let again = service.preview(&here, &target, &stage).unwrap();
    let busy: Vec<_> = again
        .steps
        .iter()
        .filter(|s| s.action != Action::Keep)
        .collect();
    assert!(busy.is_empty(), "{busy:#?}");

    // Somebody works in TIA Portal,
    let mut there = here.clone();
    there.programs[4].program.rungs[0].comment = "Zmiana w TIA".into();
    there.programs.push(unit(
        "n1",
        "Nowy_w_TIA",
        &[],
        &["%I2.0 & TON(T9, 4s) -> %Q2.0"],
    ));
    there.programs[0].calls.push("n1".into());
    there
        .seeds
        .iter_mut()
        .find(|s| s.value == 200)
        .unwrap()
        .value = 210;
    send(&there);
    // and somebody else here.
    let mut here = here;
    here.programs[3].program.rungs[0].comment = "Zmiana w aplikacji".into();
    here.programs.push(unit(
        "n2",
        "Nowy_w_aplikacji",
        &[],
        &["%I2.1 & TON(T9, 7s) -> %Q2.1"],
    ));
    here.programs[0].calls.push("n2".into());
    println!("{:#?}", different(&here));

    let found = service.differences(&here, &target, false, &stage).unwrap();
    let choices = found.rows.iter().filter(|r| r.state == State::Changed);
    let choices: BTreeMap<String, Side> = choices
        .map(|r| {
            let here = r.key.starts_with("unit:sterowanie") || r.key == "unit:";
            (r.key.clone(), if here { Side::Here } else { Side::Tia })
        })
        .collect();
    let mut both = service
        .merge(&here, &target, &found.tia, &choices, &stage)
        .unwrap();
    // `Main` came from here, so the new block of the other side needs its call.
    let new = both
        .programs
        .iter()
        .find(|u| u.name == "Nowy_w_TIA")
        .unwrap();
    let id = new.id.clone();
    both.programs[0].calls.push(id);
    send(&both);
    assert_eq!(different(&both), []);
    let start = both.tags.iter().find(|t| t.name == "Prog_start").unwrap();
    let seed = both
        .seeds
        .iter()
        .find(|s| s.index == start.index && s.area == start.area);
    assert_eq!(seed.unwrap().value, 210);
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

#[test]
fn declared_types_go_there_and_back() {
    use super::model::vars_of;
    use super::sync::{differences, merge, Side, State};
    let project = with_types();
    let back = round_trip(&project);
    assert_eq!(vars_of(&back.project), vars_of(&project));
    let notes = |p: &Project, key: &str| p.programs[0].program.metadata.get(key).cloned();
    for key in ["tia:order:Receptura", "tia:order:Data_block_1"] {
        assert_eq!(notes(&back.project, key), notes(&project, key));
    }
    let other = |p: &Project| {
        let rows = differences(&project, p).into_iter();
        // `round_trip` leaves out the access of the tags.
        rows.filter(|r| r.state != State::Same && r.name != "Start")
            .map(|r| (r.name, r.key))
            .collect::<Vec<_>>()
    };
    assert_eq!(other(&back.project), []);
    let package = export(&project, &Target::default());
    let same = super::sync::already_there(&project, &package, &back);
    assert!(same.contains("receptura") && same.contains("data_block_1"));

    // Once more through the kept XML: one gone, one with another type and value.
    let mut changed = back.project.clone();
    let main = &mut changed.programs[0].program.metadata;
    main.remove("tia:var:Receptura.V0");
    let real = r#"{"type":"LReal","start":"7.5"}"#;
    main.insert("tia:var:Receptura.V26".into(), real.into());
    let again = round_trip(&changed).project;
    let vars = vars_of(&again);
    assert!(!vars.contains_key("Receptura.V0"));
    assert_eq!(vars["Receptura.V26"].r#type, "LReal");
    assert_eq!(vars["Receptura.V26"].start, "7.5");
    assert_eq!(vars["Receptura.V27"], vars_of(&project)["Receptura.V27"]);

    // Both sides keep what they have, and a conflict asks.
    let rows = differences(&project, &again);
    let row = |name: &str| rows.iter().find(|r| r.name == name).unwrap();
    assert_eq!(row("Receptura.V0").state, State::OnlyHere);
    assert_eq!(row("Receptura.V26").state, State::Changed);
    assert!(merge(&project, &again, &Default::default(), "1").is_err());
    let choose = |side| rows.iter().map(|r| (r.key.clone(), side)).collect();
    for (side, kind) in [(Side::Here, "Array[0..9] of Real"), (Side::Tia, "LReal")] {
        let merged = vars_of(&merge(&project, &again, &choose(side), "1").unwrap());
        assert_eq!(merged["Receptura.V26"].r#type, kind);
        assert!(merged.contains_key("Receptura.V0"));
    }
}

/// The value of an array element that only TIA Portal has.
fn with_element(xml: &str) -> String {
    let member = r#"Name="V26" Datatype="Array[0..9] of Real""#;
    let (before, rest) = xml.split_once(member).unwrap();
    let element = r#"<Subelement Path="5"><StartValue>7.5</StartValue></Subelement></Member>"#;
    format!("{before}{member}{}", rest.replacen("</Member>", element, 1))
}

#[test]
fn values_of_array_elements_survive_a_transfer() {
    let project = with_types();
    let mut tia = round_trip(&project);
    let there = tia.data_blocks.get_mut("receptura").unwrap();
    *there = with_element(there);
    let mut package = export(&project, &Target::default());
    super::sync::keep_values(&mut package, &tia);
    let of = |p: &super::export::Package, name: &str| {
        let block = p.blocks.iter().find(|b| b.name == name).unwrap();
        block.xml.clone()
    };
    let new = of(&package, "Receptura");
    assert_eq!(new.matches("<Subelement").count(), 1, "{new}");
    assert!(new.starts_with("<?xml") && new.contains("Pompa"));
    let plain = export(&project, &Target::default());
    assert_eq!(of(&package, "Data_block_1"), of(&plain, "Data_block_1"));
}

/// A tag of the simulator whose type becomes a declared one in TIA Portal, and back.
#[test]
fn a_member_can_change_between_calculated_and_declared() {
    use super::model::vars_of;
    use super::sync::{differences, merge, Side, State};
    let here = with_types();
    let mut there = here.clone();
    there.tags.retain(|t| t.name != "Receptura.Czas");
    let main = &mut there.programs[0].program.metadata;
    main.insert("tia:var:Receptura.Czas".into(), r#"{"type":"Time"}"#.into());
    let there = round_trip(&there).project;
    let has = |p: &Project| {
        let tag = p.tags.iter().filter(|t| t.name == "Receptura.Czas").count();
        (tag, vars_of(p).contains_key("Receptura.Czas"))
    };
    for (a, b) in [(&here, &there), (&there, &here)] {
        let rows = differences(a, b);
        let row = rows.iter().find(|r| r.name == "Receptura.Czas").unwrap();
        assert_eq!(row.state, State::Changed);
        for (side, from) in [(Side::Here, a), (Side::Tia, b)] {
            let choices = rows.iter().map(|r| (r.key.clone(), side)).collect();
            let merged = merge(a, b, &choices, "1").unwrap();
            assert_eq!(has(&merged), has(from));
        }
    }
}

/// What `tia_lab_new_project` has made with `TIA_STATION=tree`, once it is open.
#[test]
#[ignore = "needs a running TIA Portal with the project in TIA_LAB"]
fn tia_lab_tree() {
    use super::service::{CpuRef, Session, TiaService};
    use super::sync::State;
    let folder = std::env::var("TIA_LAB").expect("TIA_LAB");
    let service = TiaService::new();
    service.open(std::path::Path::new(&folder).join("app"));
    let status = service.status().unwrap();
    let sessions: Vec<Session> = serde_json::from_value(status["sessions"].clone()).unwrap();
    let ours = |s: &&Session| s.project.replace('\\', "/").starts_with(&folder);
    let session = sessions.iter().find(ours).expect("no project in TIA_LAB");
    let target = CpuRef {
        process_id: session.process_id,
        version: session.version,
        cpu: "PLC_1".into(),
    };
    let stage = |text: &str| println!("  {text}");
    let project = with_types();
    let mut preview = service.preview(&project, &target, &stage).unwrap();
    if preview
        .steps
        .iter()
        .any(|s| s.name == "Receptura" && s.action == super::service::Action::Create)
    {
        let result = service
            .apply(&project, &target, &preview.hash, false, true, &stage)
            .unwrap();
        println!("{result:#}");
        assert_eq!(result["errors"], 0);
        preview = service.preview(&project, &target, &stage).unwrap();
    }
    println!(
        "{:#?}",
        preview
            .steps
            .iter()
            .filter(|s| s.action != super::service::Action::Keep)
            .collect::<Vec<_>>()
    );
    let found = service
        .differences(&project, &target, false, &stage)
        .unwrap();
    let other: Vec<_> = found
        .rows
        .iter()
        .filter(|r| r.state != State::Same)
        .collect();
    assert!(other.is_empty(), "{other:#?}");
    let back = service.pull(&target, false, &stage).unwrap().project;
    let main = &back.programs[0].program.metadata;
    let notes: Vec<_> = main
        .iter()
        .filter(|(k, _)| !k.starts_with("tia:db:"))
        .collect();
    println!("{notes:#?}");
    // An element gets a value there, and a later transfer from here leaves it alone.
    let mut other = back.clone();
    let source = "tia:db:Receptura";
    let raw = main.get(source).unwrap();
    std::fs::write(std::path::Path::new(&folder).join("receptura.xml"), raw).unwrap();
    let notes = &mut other.programs[0].program.metadata;
    notes.insert(source.into(), with_element(raw));
    notes.insert("tia:var:Receptura.Inna".into(), r#"{"type":"Real"}"#.into());
    let mut more = project.clone();
    let notes = &mut more.programs[0].program.metadata;
    notes.insert("tia:var:Receptura.Nowa".into(), r#"{"type":"Real"}"#.into());
    for next in [&other, &more] {
        let preview = service.preview(next, &target, &stage).unwrap();
        let result = service
            .apply(next, &target, &preview.hash, false, true, &stage)
            .unwrap();
        assert_eq!(result["errors"], 0, "{result:#}");
        let now = service.pull(&target, false, &stage).unwrap().project;
        let raw = &now.programs[0].program.metadata[source];
        assert_eq!(raw.matches("7.5").count(), 1, "{raw}");
    }
    let motor = back.programs.iter().find(|u| u.name == "Motor").unwrap();
    println!(
        "{:?} {:?}",
        motor.program.metadata.get("tia:group"),
        motor.program.metadata.get("tia:number")
    );
}

/// Turns an answer of the worker in `TIA_MIRROR` (`data.json` and the folder `xml`)
/// into `mirror.json`, and tells what the parser did not know.
#[test]
#[ignore = "needs the files of a project in TIA_MIRROR"]
fn tia_lab_mirror() {
    let folder = std::path::PathBuf::from(std::env::var("TIA_MIRROR").expect("TIA_MIRROR"));
    let answer = std::fs::read_to_string(folder.join("data.json")).unwrap();
    let answer: serde_json::Value = serde_json::from_str(&answer).unwrap();
    let read =
        |f: &str| std::fs::read_to_string(folder.join("xml").join(f)).map_err(|e| e.to_string());
    let mirror = super::mirror::build(&answer, None, &read, &|_| {});
    let text = serde_json::to_string(&mirror).unwrap();
    std::fs::write(folder.join("mirror.json"), &text).unwrap();
    let (mut nets, mut empty) = (0, 0);
    for item in mirror.cpus.iter().flat_map(|c| &c.items) {
        if !item.error.is_empty() {
            println!("ERROR {} {}: {:.90}", item.kind, item.name, item.error);
        }
        for net in item.body.iter().flat_map(|b| &b.networks) {
            nets += 1;
            empty += usize::from(net.graph.is_none() && net.text.is_none());
        }
    }
    println!("{} bytes, {nets} networks, {empty} empty", text.len());
}

/// A whole project file in `TIA_FILE`, through the service, as the window does it.
#[test]
#[ignore = "opens the project of TIA_FILE in TIA Portal; takes many minutes"]
fn tia_lab_whole_project() {
    use super::service::{Origin, Scope, TiaService};
    let folder = std::path::PathBuf::from(std::env::var("TIA_MIRROR").expect("TIA_MIRROR"));
    let service = TiaService::new();
    service.open(folder.join("app"));
    let origin = Origin {
        process_id: 0,
        version: 0,
        path: std::env::var("TIA_FILE").expect("TIA_FILE"),
    };
    let has = |key: &str| std::env::var("TIA_SCOPE").is_ok_and(|s| s.contains(key));
    let scope = Scope {
        compile: true,
        hardware: has("hardware"),
        drives: has("drives"),
        panels: has("panels"),
        before: std::env::var("TIA_BEFORE").unwrap_or_default(),
    };
    let found = service
        .mirror(&origin, &scope, &|s| println!("  {s}"))
        .unwrap();
    let mut kinds = std::collections::BTreeMap::new();
    for item in found.mirror.cpus.iter().flat_map(|c| &c.items) {
        let refused = !item.error.is_empty();
        *kinds.entry((item.kind.clone(), refused)).or_insert(0) += 1;
        if refused {
            println!("REFUSED {} {}: {}", item.class, item.name, item.error);
        }
    }
    println!("RESULT {} {kinds:?}", found.id);
}

/// Drawings and GSD files for the imports in `TIA_DATA`, a data folder of the application.
#[test]
#[ignore = "needs an import in TIA_DATA and an installed TIA Portal"]
fn tia_lab_pictures() {
    let folder = std::path::PathBuf::from(std::env::var("TIA_DATA").expect("TIA_DATA"));
    let service = super::service::TiaService::new();
    service.open(folder.clone());
    let models = std::env::var("TIA_MODELS").expect("TIA_MODELS");
    let models: Vec<String> = models.split(';').map(String::from).collect();
    for entry in std::fs::read_dir(folder.join("tia-mirror"))
        .unwrap()
        .flatten()
    {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(id) = name.strip_suffix(".json.gz") else {
            continue;
        };
        for gsd in service.gsd_facts(id).unwrap() {
            println!("GSD {gsd:?}");
        }
        let start = std::time::Instant::now();
        let found = service.pictures(id, &models).unwrap();
        println!("{} ms", start.elapsed().as_millis());
        for model in &models {
            let picture = found.get(model);
            let size = picture.map(|p| (p.width, p.height, p.shapes.len(), p.pixels.len()));
            println!("PICTURE {model}: {size:?}");
        }
        let start = std::time::Instant::now();
        let calls = service.mirror_calls(id).unwrap();
        println!(
            "CALLS {} in {} ms",
            calls.len(),
            start.elapsed().as_millis()
        );
        let start = std::time::Instant::now();
        let uses = service
            .mirror_uses(id, &std::env::var("TIA_OPERAND").unwrap(), None)
            .unwrap();
        println!("USES {} in {} ms", uses.len(), start.elapsed().as_millis());
        let out = serde_json::json!({"calls": calls, "pictures": found, "index": service.mirror_index(id).unwrap(), "gsd": service.gsd_facts(id).unwrap()});
        std::fs::write(std::env::var("TIA_OUT").unwrap(), out.to_string()).unwrap();
    }
}

// TEMP-DUMP
#[test]
#[ignore = "temp"]
fn tia_lab_dump() {
    let v = |k: &str| std::env::var(k).unwrap();
    let service = super::service::TiaService::new();
    service.open(v("TIA_DATA").into());
    let out = std::path::PathBuf::from(v("TIA_OUT"));
    let id = v("TIA_ID");
    let put = |name: &str, value: serde_json::Value| {
        std::fs::write(out.join(name), serde_json::to_vec(&value).unwrap()).unwrap();
    };
    let t = std::time::Instant::now();
    let index = service.mirror_index(&id).unwrap();
    println!("load {:?}", t.elapsed());
    for item in index.items() {
        put(
            &format!("item{}.json", item.id),
            serde_json::json!(service.mirror_item(&id, item.id).unwrap()),
        );
    }
    put("index.json", serde_json::json!(index));
    put(
        "tags.json",
        serde_json::json!(service.plc_tags(&id).unwrap()),
    );
    put(
        "calls.json",
        serde_json::json!(service.mirror_calls(&id).unwrap()),
    );
    let t = std::time::Instant::now();
    let problems = service.problems(&id).unwrap();
    println!("problems {:?}", t.elapsed());
    let mut kinds = std::collections::BTreeMap::new();
    for p in &problems {
        *kinds.entry(p.kind).or_insert(0) += 1;
    }
    println!("{kinds:?}");
    put("problems.json", serde_json::json!(problems));
    for (n, w) in ["pump", "I12.3", "safety door", "motor"].iter().enumerate() {
        let t = std::time::Instant::now();
        let hits = service.search(&id, w, "en-GB").unwrap();
        println!("search {w} {} {:?}", hits.len(), t.elapsed());
        put(&format!("search{n}.json"), serde_json::json!(hits));
    }
    let operand = v("TIA_OPERAND");
    let t = std::time::Instant::now();
    let hits = service.on_panels(&id, &operand).unwrap();
    println!("panels {} {:?}", hits.len(), t.elapsed());
    put("panels.json", serde_json::json!(hits));
}
