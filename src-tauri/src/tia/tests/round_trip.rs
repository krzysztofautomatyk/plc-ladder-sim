//! A program goes to TIA Portal and comes back.

use super::*;
use crate::plc::notation::format_rung;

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
        ("%MW20 > 40000 & GT.INT(%MW20, 1) -> %Q0.0", "32767"),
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
        high: None,
    };
    assert_eq!(crate::tia::export::automatic_name(&a), "Tag_M10_5");
}

#[test]
fn pulses_and_numbers_below_zero_go_there_and_back() {
    let mut project = everything();
    let logic = [
        "%I0.0 & TP(T5, 2s) -> %Q2.0",
        "TRUE -> SUB.INT(%MW20, -5, %MW22), MOVE.INT(-100, %MW24)",
        "LT.INT(%MW22, -1) -> %Q2.1",
    ];
    project.programs.push(unit("p3", "Znak", &[], &logic));
    project.programs[0].calls.push("p3".into());
    let back = round_trip(&project);
    assert_eq!(back.kept, 0, "{:#?}", back.findings.0);
    let same = compare(&project, &back.project);
    assert_eq!(same["different"], serde_json::json!([]));
    let znak = back
        .project
        .programs
        .iter()
        .find(|u| u.name == "Znak")
        .unwrap();
    let text = format_rung(&znak.program.rungs[1], &|_| None);
    assert!(text.contains("SUB.INT(") && text.contains("-5"), "{text}");
}

#[test]
fn counters_both_ways_and_numbers_of_32_bits_go_there_and_back() {
    let mut project = everything();
    let logic = [
        "%I0.0 & CTUD(C5, 2, down=%I0.1, reset=%I0.2, load=%I0.3, zero=%Q2.2) -> %Q2.0",
        "%I0.0 & CTUD(C6, 9, down=%I0.1) & IEC_Counter_5_DB.QU -> %Q2.1",
        "TRUE -> CONV.INT.REAL(%MW20, %MW40), CONV.REAL.DINT(%MW40, %MW42)",
        "TRUE -> ADD.REAL(%MW40, 1.5, %MW44), MOVE.REAL(-2, %MW46), MOVE.DINT(-100000, %MW42)",
        "GT.DINT(%MW42, 70000) & LT.REAL(%MW44, 1.5) -> %Q2.3",
        "TRUE -> MUL.DINT(%DB1.DBW20, 3, %DB1.DBW24), MOVE(7, %DB1.DBW28)",
        "TRUE -> MOVE.REAL(%DB1.DBW40, %DB1.DBW40)",
    ];
    project.programs.push(unit("p3", "Nowe", &[], &logic));
    project.programs[0].calls.push("p3".into());
    project.tags.push(tag("Masa", "%MW44", DataType::Real));
    project.tags.push(tag("Suma", "%DB1.DBW20", DataType::DInt));
    // -100000 and 1.5, the upper word first.
    for (index, value) in [(10, 0xFFFE), (11, 0x7960), (20, 0x3FC0)] {
        project.seeds.push(StartValue {
            area: MemArea::Holding,
            index,
            value,
        });
    }
    let package = export(&project, &Target::default());
    let all: String = package.blocks.iter().map(|b| b.xml.as_str()).collect();
    for part in [
        "<Part Name=\"CTUD\"",
        "Name=\"QD\"",
        "<TemplateValue Name=\"DestType\" Type=\"Type\">Real</TemplateValue>",
        "<ConstantValue>-2.0</ConstantValue>",
        "Name=\"Suma\" Datatype=\"DInt\"",
        "<StartValue>-100000</StartValue>",
        "Name=\"D40\" Datatype=\"Real\"",
        "<StartValue>1.5</StartValue>",
    ] {
        assert!(all.contains(part), "{part}");
    }
    let named = |name: &str| package.tags.iter().find(|t| t.name == name).unwrap();
    assert_eq!(
        (named("Masa").r#type, named("Masa").address.as_str()),
        ("Real", "%MD44")
    );
    assert_eq!(
        (named("Tag_MD42").r#type, named("Tag_MD42").address.as_str()),
        ("DInt", "%MD42")
    );

    let back = round_trip(&project);
    assert_eq!(back.kept, 0, "{:#?}", back.findings.0);
    let same = compare(&project, &back.project);
    assert_eq!(same["different"], serde_json::json!([]));
    let sorted = |p: &Project| {
        let mut all: Vec<_> = p.seeds.iter().map(|s| (s.index, s.value)).collect();
        all.sort_unstable();
        all
    };
    assert_eq!(sorted(&back.project), sorted(&project));
    for (name, kind, index) in [("Masa", DataType::Real, 22), ("Suma", DataType::DInt, 10)] {
        let tag = back.project.tags.iter().find(|t| t.name == name).unwrap();
        assert_eq!((tag.data_type, tag.index), (kind, index), "{name}");
    }
    // A second time nothing changes any more.
    let again = round_trip(&back.project);
    assert_eq!(
        compare(&back.project, &again.project)["different"],
        serde_json::json!([])
    );
}

/// Refused with a reason, not sent as something else.
#[test]
fn what_the_transfer_cannot_carry_stops_it() {
    for (text, part) in [
        ("%I0.0 & CTUD(C5, 40000, down=%I0.1) -> %Q2.0", "32767"),
        (
            "TRUE -> MOVE.REAL(1.5, %MW22), MOVE.DINT(1, %MW22)",
            "as DINT and as REAL",
        ),
        (
            "TRUE -> MOVE.REAL(1.5, %DB1.DBW20), MOVE(1, %DB1.DBW22)",
            "single words",
        ),
        ("TRUE -> ADD.DINT(IEC_Timer_0_DB.ET, 1, %MW22)", "DInt"),
        (
            "TRUE -> ADD.DINT(%IW64, 1, %MW22)",
            "Poziom has the type Int",
        ),
        (
            "TRUE -> ADD.REAL(Rezept.Masa, 1, %MW22)",
            "cannot have 32 bits yet",
        ),
        ("TRUE -> MOVE(%MW60, %MW22)", "used here as a word"),
        (
            "TRUE -> SHL(%MW20, 1, %MW22)",
            "SHL does not go to TIA Portal yet",
        ),
        ("%I0.0 & P_TRIG() -> %Q2.0", "P_TRIG does not go"),
        ("%I0.0 & SR(%M1.0, reset=%I0.1) -> %Q2.0", "SR does not go"),
        ("TRUE -> LIMIT.INT(0, %MW20, 5, %MW22)", "LIMIT does not go"),
    ] {
        let mut project = everything();
        project
            .tags
            .push(tag("Rezept.Masa", "%DB1.DBW2100", DataType::Real));
        project.tags.push(tag("Wynik", "%MW60", DataType::Real));
        let text = text.replace("Rezept.Masa", "%DB1.DBW2100");
        project.programs.push(unit("p3", "Nowe", &[], &[&text]));
        project.programs[0].calls.push("p3".into());
        let package = export(&project, &Target::default());
        assert!(package.findings.failed(), "{text}");
        let said = package.findings.0.iter().any(|f| f.message.contains(part));
        assert!(said, "{text}: {:?}", package.findings.0);
    }
}

/// The program of one network, sent and read as text.
fn sent(logic: &[&str], tags: Vec<PlcSymbol>) -> (String, crate::tia::export::Package) {
    let mut project = everything();
    project.programs = vec![unit("main", "Main", &[], logic)];
    project.tags = tags;
    let package = export(&project, &Target::default());
    assert!(!package.findings.failed(), "{:?}", package.findings.0);
    let code = package.blocks.iter().find(|b| b.name == "Main").unwrap();
    (code.xml.clone(), package)
}

fn source_types(xml: &str) -> Vec<&str> {
    let begin = "<TemplateValue Name=\"SrcType\" Type=\"Type\">";
    let parts = xml.split(begin).skip(1);
    parts.map(|t| t.split('<').next().unwrap()).collect()
}

fn type_of<'a>(package: &'a crate::tia::export::Package, name: &str) -> &'a str {
    package.tags.iter().find(|t| t.name == name).unwrap().r#type
}

/// 40000 is above 100 in the simulator, so it must be in the PLC too.
#[test]
fn a_word_without_a_tag_stays_without_a_sign() {
    let (xml, package) = sent(
        &[
            "%MW20 > 100 -> %Q0.0",
            "%MW20 > 40000 -> %Q0.1",
            "%I0.0 -> ADD(%MW20, %MW22, %MW24)",
        ],
        vec![],
    );
    assert_eq!(source_types(&xml), ["UInt", "UInt", "UInt"]);
    for name in ["Tag_MW20", "Tag_MW22", "Tag_MW24"] {
        assert_eq!(type_of(&package, name), "UInt", "{name}");
    }
    assert_eq!(package.findings.0, vec![]);
    // Also a register of the data block.
    let (xml, package) = sent(&["%DB1.DBW2 > 100 -> %Q0.0"], vec![]);
    assert_eq!(source_types(&xml), ["UInt"]);
    let data = package
        .blocks
        .iter()
        .find(|b| b.xml.contains("\"W2\""))
        .unwrap();
    assert!(
        data.xml.contains("Name=\"W2\" Datatype=\"UInt\""),
        "{}",
        data.xml
    );
}

/// An address has one type in the PLC: what a box of INT uses is an Int everywhere.
#[test]
fn a_word_that_has_to_be_an_int_is_a_warning() {
    let warned = |package: &crate::tia::export::Package| {
        let mut all = package.findings.0.iter();
        all.any(|f| f.level == Level::Warning && f.message.contains("32767"))
    };
    let (xml, package) = sent(
        &["%MW20 > %MW22 -> %Q0.0", "GT.INT(%MW22, -5) -> %Q0.1"],
        vec![],
    );
    assert_eq!(source_types(&xml), ["Int", "Int"]);
    assert_eq!(type_of(&package, "Tag_MW20"), "Int");
    assert!(warned(&package), "{:?}", package.findings.0);
    let level = || vec![tag("Level", "%MW20", DataType::Int)];
    assert!(warned(&sent(&["%MW20 > %MW22 -> %Q0.0"], level()).1));
    // The same bits are equal with and without a sign, and an Int of the user is meant so.
    for quiet in ["%MW20 == %MW22", "%MW20 > 100", "GT.INT(%MW20, 100)"] {
        let logic = format!("{quiet} -> %Q0.0");
        assert!(!warned(&sent(&[&logic], level()).1), "{quiet}");
    }
}
