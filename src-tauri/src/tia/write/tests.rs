//! Every block of the editors goes out and comes back the same.

use super::*;
use serde_json::{json, Value};

const EDITED: &str = include_str!("../../../../src/features/step7/model/edited.blocks.json");

fn edited(name: &str) -> Body {
    let all: Value = serde_json::from_str(EDITED).unwrap();
    serde_json::from_value(all[name].clone()).unwrap()
}

fn item(class: &str, language: &str, body: Body) -> Item {
    Item {
        kind: "block".into(),
        name: "Block".into(),
        class: class.into(),
        number: 7,
        language: language.into(),
        body: Some(body),
        ..Item::default()
    }
}

fn around(items: &[Item]) -> Around<'_> {
    Around {
        version: 19,
        culture: "en-GB",
        items,
        samples: Box::leak(Box::default()),
    }
}

/// The first `LIMIT` of a block takes its version from another block of the CPU, but only from
/// one for the same type.
#[test]
fn an_instruction_takes_its_version_from_another_block() {
    let file = |kind: &str| {
        format!(
            r#"<Document><StructuredText><Access Scope="Call"><Instruction Name="LIMIT" Version="1.1"><TemplateValue Name="value_type" Type="Type">{kind}</TemplateValue><Token Text="(" /></Instruction></Access><Access Scope="Call"><Instruction Name="INT_TO_REAL" Version="1.2" /></Access></StructuredText><Member Name="t" Datatype="TON_TIME" Version="1.4" /><Part Name="CALCULATE" Version="3.1" UId="21" /></Document>"#
        )
    };
    let written = |code: &str, files: &[String]| {
        let samples = Samples::of(files.iter().map(String::as_str));
        let body = json!({"networks": [{"language": "SCL", "text": code}], "sections": [{"name": "Temp", "members": [
            {"name": "a", "type": "Int"}, {"name": "r", "type": "Real"}]}]});
        let made = item("FC", "SCL", serde_json::from_value(body).unwrap());
        let around = Around {
            samples: &samples,
            ..around(&[])
        };
        block(&made, None, &around)
    };
    let limit = "#a := LIMIT(MN := 1, IN := #a, MX := 3);";
    let text = written(limit, &[file("Real"), "broken <".into(), file("Int")]).unwrap();
    assert!(text.contains("Name=\"LIMIT\"") && text.contains("Version=\"1.1\""));
    assert!(text.contains(">Int</TemplateValue>") && !text.contains(">Real<"));
    for (code, files) in [
        (limit, vec![]),
        (limit, vec![file("Real")]),
        // The type of an expression is not known.
        (
            "#a := LIMIT(MN := 1, IN := #a + 1, MX := 3);",
            vec![file("Int")],
        ),
        ("#a := LIMIT(MN := 1, IN := 2, MX := 3);", vec![file("Int")]),
    ] {
        let wrong = written(code, &files).unwrap_err();
        assert!(wrong[0].contains("LIMIT"), "{code}: {wrong:?}");
    }
    // The name says the types.
    let text = written("#r := INT_TO_REAL(#a);", &[file("Int")]).unwrap();
    assert!(text.contains("Version=\"1.2\""));
}

/// For a look with the schemas of Siemens, which are not in the repository.
fn keep(name: &str, text: &str) {
    if let Ok(folder) = std::env::var("PLC_WRITTEN") {
        std::fs::write(
            std::path::Path::new(&folder).join(format!("{name}.xml")),
            text,
        )
        .unwrap();
    }
}

#[test]
fn all_that_the_editors_make_is_written() {
    for (name, language) in [
        ("Boxes", "LAD"),
        ("Drawn", "LAD"),
        ("Scl", "SCL"),
        ("Stl", "STL"),
    ] {
        let mut item = item("FB", language, edited(name));
        // The versions of these are not known: they are refused with a word about it, and only
        // these.
        let unknown = [
            "Asin",
            "Acos",
            "Atan",
            "Frac",
            "Expt",
            "MoveBlockI",
            "MoveBlockU",
            "FillBlockI",
            "FillBlockU",
            "Mux",
        ];
        if name == "Boxes" {
            let refused = block(&item, None, &around(&[])).unwrap_err();
            assert_eq!(refused.len(), unknown.len(), "{refused:#?}");
            assert!(refused.iter().all(|r| r.contains("insert the first one")));
        }
        let networks = &mut item.body.as_mut().unwrap().networks;
        let known = |g: &Graph| !g.parts.iter().any(|p| unknown.contains(&p.name.as_str()));
        networks.retain(|n| n.graph.as_ref().is_none_or(known));
        let text = block(&item, None, &around(&[])).unwrap_or_else(|e| panic!("{name}: {e:#?}"));
        keep(name, &text);
        // On top of its own file nothing is written anew.
        let again = block(&item, Some(&text), &around(&[])).unwrap();
        assert_eq!(again, text, "{name}");
    }
}

fn unit(id: u32, language: &str, source: &str, title: &str) -> String {
    format!(
        r#"<SW.Blocks.CompileUnit ID="{id:X}" CompositionName="CompileUnits"><AttributeList><NetworkSource>{source}</NetworkSource><ProgrammingLanguage>{language}</ProgrammingLanguage></AttributeList><ObjectList><MultilingualText ID="{:X}" CompositionName="Title"><ObjectList><MultilingualTextItem ID="{:X}" CompositionName="Items"><AttributeList><Culture>en-GB</Culture><Text>{title}</Text></AttributeList></MultilingualTextItem></ObjectList></MultilingualText></ObjectList></SW.Blocks.CompileUnit>"#,
        id + 1,
        id + 2
    )
}

/// A block as TIA Portal hands it out, with things that the editor never shows.
fn exported(statics: &str, units: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?><Document><Engineering version="V19" /><DocumentInfo><Created>2026</Created></DocumentInfo><SW.Blocks.FB ID="0"><AttributeList><AutoNumber>false</AutoNumber><Interface><Sections xmlns="http://www.siemens.com/automation/Openness/SW/Interface/v5"><Section Name="Input"><Member Name="Go" Datatype="Bool" Accessibility="Public"><Comment><MultiLanguageText Lang="en-GB">Start</MultiLanguageText><MultiLanguageText Lang="pl-PL">Rusz</MultiLanguageText></Comment></Member></Section><Section Name="Output" /><Section Name="InOut" /><Section Name="Static">{statics}</Section><Section Name="Temp" /><Section Name="Constant" /></Sections></Interface><MemoryLayout>Optimized</MemoryLayout><Name>Block</Name><Namespace /><Number>7</Number><ProgrammingLanguage>LAD</ProgrammingLanguage><SetENOAutomatically>false</SetENOAutomatically></AttributeList><ObjectList>{units}</ObjectList></SW.Blocks.FB></Document>"#
    )
}

const FLG: &str = "http://www.siemens.com/automation/Openness/SW/NetworkSource/FlgNet/v5";

fn read(xml: &str) -> Body {
    mirror::body(xml, "en-GB").unwrap()
}

#[test]
fn only_what_was_changed_is_written_anew() {
    let timer = format!(
        r#"<FlgNet xmlns="{FLG}"><Parts><Access Scope="LocalVariable" UId="21"><Symbol><Component Name="Go" /></Symbol></Access><Access Scope="TypedConstant" UId="22"><Constant><ConstantValue>T#5s</ConstantValue></Constant></Access><Part Name="Calc" Version="2.7" UId="23"><Equation>IN1+1</Equation><TemplateValue Name="Card" Type="Cardinality">1</TemplateValue></Part><Part Name="TON" Version="1.3" UId="24"><Instance Scope="LocalVariable" UId="25"><Component Name="t" /></Instance><TemplateValue Name="time_type" Type="Type">Time</TemplateValue></Part></Parts><Wires><Wire UId="30"><IdentCon UId="21" /><NameCon UId="24" Name="IN" /></Wire><Wire UId="31"><IdentCon UId="22" /><NameCon UId="24" Name="PT" /></Wire><Wire UId="32"><NameCon UId="24" Name="Q" /><OpenCon UId="26" /></Wire></Wires></FlgNet>"#
    );
    let untouched = format!(
        r#"<FlgNet xmlns="{FLG}"><Parts><Part Name="Secret" UId="21"><Invisible Name="x" /></Part></Parts><Wires><Wire UId="22"><Powerrail /><NameCon UId="21" Name="en" /></Wire></Wires></FlgNet>"#
    );
    let statics = r#"<Member Name="t" Datatype="TON_TIME" Version="1.3"><AttributeList><BooleanAttribute Name="SetPoint" SystemDefined="true">true</BooleanAttribute></AttributeList></Member>"#;
    let old = exported(
        statics,
        &format!(
            "{}{}",
            unit(1, "LAD", &timer, "Delay"),
            unit(4, "FBD", &untouched, "Other")
        ),
    );
    let mut body = read(&old);
    let part = body.networks[0].graph.as_mut().unwrap();
    part.parts[1].reads.insert("PT".into(), "T#7s".into());
    body.networks.swap(0, 1);
    body.networks[1].title = "Longer".into();
    body.sections[0].members[0].comment = "\u{1}en-GB\u{2}Begin\u{1}pl-PL\u{2}Rusz".into();
    body.sections[3].members.push(Member {
        name: "t2".into(),
        r#type: "TON_TIME".into(),
        ..Member::default()
    });
    let changed = item("FB", "LAD", body);
    let text = block(&changed, Some(&old), &around(&[])).unwrap();
    keep("patched", &text);
    for kept in [
        "<Created>2026</Created>",
        "<Invisible Name=\"x\" />",
        "<Equation>IN1+1</Equation>",
        "Version=\"2.7\"",
        "Accessibility=\"Public\"",
        ">Rusz<",
        "<ConstantValue>T#7s</ConstantValue>",
        "<Member Name=\"t2\" Datatype=\"TON_TIME\" Version=\"1.3\" />",
    ] {
        assert!(text.contains(kept), "{kept}\n{text}");
    }
    assert!(!text.contains("T#5s") && !text.contains(">Start<"));
    // Every object has a number of its own.
    let ids: Vec<&str> = text
        .split(" ID=\"")
        .skip(1)
        .filter_map(|t| t.split('"').next())
        .collect();
    let mut once = ids.clone();
    once.sort_unstable();
    once.dedup();
    assert_eq!(once.len(), ids.len(), "{ids:?}");
}

#[test]
fn what_is_not_known_for_sure_is_an_error_with_its_place() {
    let graph = |part: Value| -> Net {
        serde_json::from_value(json!({"language": "LAD", "graph": {"parts": [part], "wires": []}}))
            .unwrap()
    };
    let text = |language: &str, text: &str| Net {
        language: language.into(),
        text: Some(text.into()),
        ..Net::default()
    };
    for (net, told) in [
        (
            graph(json!({"id": 21, "name": "PID_Compact"})),
            "PID_Compact",
        ),
        (
            graph(json!({"id": 21, "name": "TON", "choices": [["time_type", "Time"]]})),
            "no instance",
        ),
        (
            graph(json!({"id": 21, "name": "Contact", "reads": {"operand": "#a + 1"}})),
            "operand",
        ),
        (text("STL", "      L     #a\n      XYZ"), "line 2"),
        (text("STL", "      JU"), "no target"),
        (
            text("SCL", "#a := LIMIT(MN := 1, IN := 2, MX := 3);"),
            "LIMIT",
        ),
        (text("SCL", "#a := (1;"), ""),
        (text("SCL", "a := 1;"), "not known"),
    ] {
        let body = Body {
            networks: vec![Net::default(), net],
            ..Body::default()
        };
        let result = block(&item("FC", "LAD", body), None, &around(&[]));
        if told.is_empty() {
            continue;
        }
        let wrong = result.unwrap_err();
        assert!(
            wrong[0].starts_with("network 2") && wrong[0].contains(told),
            "{wrong:?}"
        );
    }
    let mut safe = item("FB", "F_LAD", Body::default());
    assert!(block(&safe, None, &around(&[])).is_err());
    (safe.language, safe.protected) = ("LAD".into(), true);
    assert!(block(&safe, None, &around(&[])).is_err());
}

fn motor() -> Item {
    let body = json!({"sections": [
        {"name": "Input", "members": [{"name": "On", "type": "Bool"}, {"name": "Speed", "type": "Int"}]},
        {"name": "Output", "members": [{"name": "Run", "type": "Bool"}]},
        {"name": "Static", "members": [{"name": "n", "type": "Int", "start": "3"}]}]});
    Item {
        name: "Motor".into(),
        ..item("FB", "SCL", serde_json::from_value(body).unwrap())
    }
}

#[test]
fn calls_and_statements_of_text_come_back() {
    let sum = Item {
        name: "Sum up".into(),
        ..item(
            "FC",
            "SCL",
            serde_json::from_value(json!({"sections": [
            {"name": "Input", "members": [{"name": "a", "type": "Int"}]},
            {"name": "Return", "members": [{"name": "Ret_Val", "type": "Int"}]}]}))
            .unwrap(),
        )
    };
    let items = [motor(), sum];
    let stl = "      CALL  \"Motor\", #m\n         On    := #a\n         Speed := 5\n         Run   := \"D\".tab[#i].\"x y\"\nM_1:  A(\n      L     %DB5.DBW2 // first\n      L     DBW[#i]\n      ==I\n      )\n      OPN   %DB12\n      NOP   0\n      LAR1\n      LAR1  AR2\n      SSI   3\n      JUO   M_1\n// only a word\n\n      INVI\n      TAR2  #d\n      L     LW[AR1, P#2.4]";
    let scl = "// head\nREGION First part\n    #m(On := #a, (* it's why, (so) *) Speed := 2 + 3,\n       Run => \"D\".tab[#i, 1].\"x y\".%X3);\n    #r := \"Sum up\"(a := -#i) * 1.5e-3;\nEND_REGION\nFOR #i := 1 TO 10 BY 2 DO\n\t%MW20 := 16#FF;\n    IF #a <> TRUE AND NOT #b THEN EXIT; END_IF;\nEND_FOR;\nCASE #i OF\n    1..3, 5: #s := 'it$'s';\n    ELSE #t := T#1h_2m;\nEND_CASE;";
    let member = |name: &str, kind: &str| json!({"name": name, "type": kind});
    let sections = json!([{"name": "Static", "members": [member("m", "\"Motor\""), member("a", "Bool"),
        member("b", "Bool"), member("i", "Int"), member("d", "DWord"), member("r", "Real"),
        member("s", "String"), member("t", "Time")]}]);
    for (language, text) in [("STL", stl), ("SCL", scl)] {
        let body =
            json!({"sections": sections, "networks": [{"language": language, "text": text}]});
        let made = item("FB", language, serde_json::from_value(body).unwrap());
        let out =
            block(&made, None, &around(&items)).unwrap_or_else(|e| panic!("{language}: {e:#?}"));
        keep(&format!("text_{language}"), &out);
        // A line more keeps the others as they are.
        let mut more = made.clone();
        let net = &mut more.body.as_mut().unwrap().networks[0];
        net.text = Some(format!("{text}\n// more"));
        let again = block(&more, Some(&out), &around(&items)).unwrap();
        assert!(again.contains(" more</Text>"));
    }
}

fn graph_block() -> String {
    let net = |coil: &str| {
        format!(
            r#"<FlgNet xmlns="{FLG}"><Parts><Part Name="{coil}" UId="21" /></Parts><Wires><Wire UId="22"><OpenCon UId="23" /><NameCon UId="21" Name="in" /></Wire></Wires></FlgNet>"#
        )
    };
    let step = |n: u32, init: bool, actions: &str| {
        format!(
            r#"<Step Number="{n}" Init="{init}" Name="Step{n}" MaximumStepTime="T#9S" WarningTime="T#7S"><Actions><Title />{actions}</Actions><Supervisions><Supervision ProgrammingLanguage="LAD"><Title />{}</Supervision></Supervisions><Interlocks><Interlock ProgrammingLanguage="LAD"><Title />{}</Interlock></Interlocks></Step>"#,
            net("SvCoil"),
            net("IlCoil")
        )
    };
    let on = r#"<Action Event="S1" Qualifier="ON"><Access Scope="LocalVariable"><Symbol><Component Name="Step2" /></Symbol></Access></Action>"#;
    let way = |n: u32| {
        format!(
            r#"<Transition IsMissing="false" Name="Trans{n}" Number="{n}" ProgrammingLanguage="LAD">{}</Transition>"#,
            net("TrCoil")
        )
    };
    let link = |a: &str, b: &str, kind: &str| {
        format!("<Connection><NodeFrom>{a}</NodeFrom><NodeTo>{b}</NodeTo><LinkType>{kind}</LinkType></Connection>")
    };
    let (s, t) = (
        |n: u32| format!(r#"<StepRef Number="{n}" />"#),
        |n: u32| format!(r#"<TransitionRef Number="{n}" />"#),
    );
    let zero =
        |names: &[&str]| -> String { names.iter().map(|n| format!(r#"<{n} Id="0" />"#)).collect() };
    let settings = zero(&[
        "AlarmInterlockCategory",
        "AlarmSubcategory1Interlock",
        "AlarmSubcategory2Interlock",
        "AlarmCategorySupervision",
        "AlarmSubcategory1Supervision",
        "AlarmSubcategory2Supervision",
        "AlarmWarningCategory",
        "AlarmSubcategory1Warning",
        "AlarmSubcategory2Warning",
    ]);
    let source = format!(
        r#"<Graph xmlns="http://www.siemens.com/automation/Openness/SW/NetworkSource/Graph/v6"><PreOperations><Title /></PreOperations><Sequence><Title /><Comment /><Steps>{}{}</Steps><Transitions>{}{}</Transitions><Branches /><Connections>{}{}{}{}</Connections></Sequence><PostOperations><Title /></PostOperations><AlarmsSettings><AlarmSupervisionCategories />{settings}</AlarmsSettings></Graph>"#,
        step(1, true, on),
        step(2, false, ""),
        way(1),
        way(2),
        link(&s(1), &t(1), "Direct"),
        link(&t(1), &s(2), "Direct"),
        link(&s(2), &t(2), "Direct"),
        link(&t(2), &s(1), "Jump")
    );
    let statics = r#"<Member Name="Step1" Datatype="G7_StepPlus" Version="6.0" /><Member Name="Step2" Datatype="G7_StepPlus" Version="6.0" /><Member Name="Trans1" Datatype="G7_TransitionPlus" Version="6.0" /><Member Name="Trans2" Datatype="G7_TransitionPlus" Version="6.0" />"#;
    exported(statics, &unit(1, "GRAPH", &source, ""))
}

#[test]
fn a_sequence_gets_steps_actions_and_branches() {
    let old = graph_block();
    let mut body = read(&old);
    let q = body.sequence.as_mut().unwrap();
    let mut third = q.steps[1].clone();
    (third.number, third.name) = (3, "Step3".into());
    third.actions = vec![
        ("N".into(), "#Go".into()),
        ("S1 N".into(), "#n := #n + 1;".into()),
        ("-(C)- D".into(), "\"D\".a[#n].b, T#5s".into()),
        ("OFF".into(), "Step1".into()),
    ];
    q.steps.push(third);
    q.steps[0].name = "Wait".into();
    let mut way = q.transitions[1].clone();
    for (number, name) in [(3, "Trans3"), (4, "Trans4")] {
        (way.number, way.name) = (number, name.into());
        way.graph = serde_json::from_value(
            json!({"parts": [{"id": 30, "name": "TrCoil", "reads": {"in": "#Go"}}], "wires": []}),
        )
        .unwrap();
        q.transitions.push(way.clone());
    }
    // S1 goes on with T1 to S2 and S3 at the same time, or with T4 past them.
    q.links = [
        ("S1", "T1"),
        ("S1", "T4"),
        ("T1", "S2"),
        ("T1", "S3"),
        ("S2", "T2"),
        ("S3", "T2"),
        ("T2", "S1"),
        ("T4", "S1"),
    ]
    .map(|(a, b)| (a.to_string(), b.to_string()))
    .to_vec();
    q.transitions.retain(|t| t.number != 3);
    let places = &mut body
        .sections
        .iter_mut()
        .find(|s| s.name == "Static")
        .unwrap()
        .members;
    places[0].name = "Wait".into();
    for (name, kind) in [
        ("Step3", "G7_StepPlus"),
        ("Trans4", "G7_TransitionPlus"),
        ("n", "Int"),
    ] {
        places.push(Member {
            name: name.into(),
            r#type: kind.into(),
            ..Member::default()
        });
    }
    let made = item("FB", "GRAPH", body);
    let text = block(&made, Some(&old), &around(&[])).unwrap_or_else(|e| panic!("{e:#?}"));
    keep("graph", &text);
    for part in [
        "AltBegin",
        "SimBegin",
        "SimEnd",
        "MaximumStepTime=\"T#9S\"",
        "<Component Name=\"Step1\" />",
        "Interlock=\"true\" Qualifier=\"D\"",
        "AlarmWarningCategory",
    ] {
        assert!(text.contains(part), "{part}\n{text}");
    }
    assert!(!text.contains("AltEnd"), "both ways back are jumps");
    // What did not change goes back as it came.
    let same = item("FB", "GRAPH", read(&old));
    let again = block(&same, Some(&old), &around(&[])).unwrap();
    assert_eq!(xml::parse(&again).unwrap(), xml::parse(&old).unwrap());
    // Without a pattern of TIA Portal there is no new sequence.
    assert!(block(&item("FB", "GRAPH", edited("Seq")), None, &around(&[])).is_err());
}

#[test]
fn data_blocks_and_instances_are_made() {
    let items = [motor()];
    let global: Body = serde_json::from_value(json!({"sections": [{"name": "Static", "members": [
        {"name": "a", "type": "Int", "start": "5", "retain": true, "comment": "one"},
        {"name": "s", "type": "Struct", "members": [{"name": "x", "type": "Array[0..3] of Int", "elements": [["1", "7"]]}]},
        {"name": "hid", "type": "Bool", "no": "awv", "setpoint": true}]}]})).unwrap();
    let text = block(
        &item("GlobalDB", "DB", global.clone()),
        None,
        &around(&items),
    )
    .unwrap();
    keep("data", &text);
    let mut later = global;
    later.sections[0].members[0].start = "6".into();
    later.sections[0].members.remove(1);
    later.sections[0].members[1].no = String::new();
    let again = block(&item("GlobalDB", "DB", later), Some(&text), &around(&items)).unwrap();
    keep("data_later", &again);
    for (of, library) in [("Motor", false), ("TON_TIME", true), ("CTU_INT", true)] {
        let body = json!({"facts": {"InstanceOfName": of}, "sections": []});
        let made = item("DB", "DB", serde_json::from_value(body).unwrap());
        let text = block(&made, None, &around(&items)).unwrap();
        assert_eq!(text.contains("OfSystemLibElement"), library, "{text}");
    }
    let body = json!({"facts": {"InstanceOfName": "Nobody"}});
    let made = item("DB", "DB", serde_json::from_value(body).unwrap());
    assert!(block(&made, None, &around(&items)).is_err());
}
