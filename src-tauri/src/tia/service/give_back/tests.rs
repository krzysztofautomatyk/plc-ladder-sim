//! Tests of the way back, with a TIA Portal made of files.

use super::*;
use crate::tia::mirror::{Body, Member, Net};

fn net(title: &str, operand: &str) -> String {
    let source = match operand {
        "" => String::new(),
        name => format!(
            r#"<FlgNet xmlns="http://www.siemens.com/automation/Openness/SW/NetworkSource/FlgNet/v5"><Parts><Access Scope="GlobalVariable" UId="21"><Symbol><Component Name="{name}" /></Symbol></Access><Part Name="Coil" UId="22" /></Parts><Wires><Wire UId="23"><Powerrail /><NameCon UId="22" Name="in" /></Wire><Wire UId="24"><IdentCon UId="21" /><NameCon UId="22" Name="operand" /></Wire></Wires></FlgNet>"#
        ),
    };
    format!(
        r#"<SW.Blocks.CompileUnit ID="1" CompositionName="CompileUnits"><AttributeList><NetworkSource>{source}</NetworkSource><ProgrammingLanguage>LAD</ProgrammingLanguage></AttributeList><ObjectList><MultilingualText ID="2" CompositionName="Title"><ObjectList><MultilingualTextItem ID="3" CompositionName="Items"><AttributeList><Culture>en-GB</Culture><Text>{title}</Text></AttributeList></MultilingualTextItem></ObjectList></MultilingualText></ObjectList></SW.Blocks.CompileUnit>"#
    )
}

fn block(name: &str, title: &str, operand: &str) -> String {
    format!(
        r#"<Document><SW.Blocks.FC ID="0"><AttributeList><Interface><Sections xmlns="http://www.siemens.com/automation/Openness/SW/Interface/v5"><Section Name="Input" /></Sections></Interface><Name>{name}</Name><Number>1</Number><ProgrammingLanguage>LAD</ProgrammingLanguage></AttributeList><ObjectList>{}</ObjectList></SW.Blocks.FC></Document>"#,
        net(title, operand)
    )
}

/// Blocks by name with their stamps and files.
fn portal(blocks: &[(&str, &str, String)]) -> Live {
    let entries: Vec<Value> = blocks
        .iter()
        .enumerate()
        .map(|(i, (name, stamp, _))| {
            json!({"kind": "block", "name": name, "class": "FC", "number": i + 1, "stamp": stamp,
                "language": "LAD", "file": format!("{i}.xml")})
        })
        .collect();
    let answer = json!({"project": "Line", "culture": "en-GB", "cpus": [{"name": "PLC", "entries": entries}]});
    live_of(&answer, &|file| {
        let at: usize = file.trim_end_matches(".xml").parse().unwrap();
        Ok(blocks[at].2.clone())
    })
}

fn target() -> CpuRef {
    CpuRef {
        process_id: 1,
        version: 19,
        cpu: "PLC".into(),
    }
}

fn edit(mirror: &mut Mirror, id: Option<usize>, name: &str, work: impl Fn(&mut Body)) -> usize {
    let mut body = id
        .and_then(|id| mirror.item(id)?.body.clone())
        .unwrap_or_default();
    work(&mut body);
    let draft = Draft {
        id,
        name: name.into(),
        class: "FC".into(),
        language: "LAD".into(),
        body,
        ..Draft::default()
    };
    mirror.edit(draft).unwrap()
}

fn told(plan: &Draught) -> Vec<String> {
    let all = plan.preview.findings.iter();
    all.map(|f| format!("{:?} {} {}", f.level, f.at, f.message))
        .collect()
}

#[test]
fn a_changed_block_goes_there_and_is_no_longer_open() {
    let first = portal(&[
        ("Main", "1", block("Main", "One", "a")),
        ("Other", "1", block("Other", "", "b")),
    ]);
    let mut here = first.mirror.clone();
    let id = edit(&mut here, Some(1), "Main", |b| {
        b.networks[0].graph.as_mut().unwrap().parts[0]
            .reads
            .insert("operand".into(), "\"c\"".into());
    });
    let plan = draught(&here, &[id], &target(), &first).unwrap();
    assert!(plan.preview.ready, "{:?}", told(&plan));
    let step = &plan.preview.steps[0];
    assert_eq!(
        (step.action, step.detail.as_str()),
        (Action::Replace, "Network 1")
    );
    assert!(plan.blocks[0].xml.contains("Name=\"c\""));
    // The same question has the same answer, and a change in between has another.
    let again = draught(&here, &[id], &target(), &first).unwrap();
    assert_eq!(again.preview.hash, plan.preview.hash);
    let moved = portal(&[("Main", "2", block("Main", "Two", "a"))]);
    let late = draught(&here, &[id], &target(), &moved).unwrap();
    assert_ne!(late.preview.hash, plan.preview.hash);
    assert!(told(&late)[0].starts_with("Warning Main was changed in TIA Portal"));
    // TIA Portal has taken it.
    let after = portal(&[("Main", "3", plan.blocks[0].xml.clone())]);
    let result = settle(&mut here, &target(), &plan.blocks, &after);
    assert_eq!(result, json!({"equal": 1, "different": []}));
    let main = here.item(id).unwrap();
    assert_eq!((main.edited, main.stamp.as_str()), (false, "3"));
    assert!(main.original.is_none());
    // What it changes on the way is told.
    let mut other = first.mirror.clone();
    let result = settle(&mut other, &target(), &plan.blocks, &first);
    assert_eq!(result["different"], json!(["Main"]));
}

#[test]
fn what_cannot_go_there_is_told_before() {
    let first = portal(&[("Main", "1", block("Main", "", "a"))]);
    let mut here = first.mirror.clone();
    let helper = edit(&mut here, None, "Helper", |b| {
        b.networks = vec![Net {
            language: "LAD".into(),
            ..Net::default()
        }]
    });
    let call = json!({"parts": [{"id": 21, "name": "Helper", "call": "FC", "open": []}], "wires": [[0, "", 21, "en"]]});
    let main = edit(&mut here, Some(1), "Main", |b| {
        b.networks[0].graph = serde_json::from_value(call.clone()).unwrap();
    });
    let alone = draught(&here, &[main], &target(), &first).unwrap();
    assert!(!alone.preview.ready);
    assert!(told(&alone)[0].contains("uses Helper"));
    // The called one goes first.
    let both = draught(&here, &[main, helper], &target(), &first).unwrap();
    let names: Vec<_> = both
        .preview
        .steps
        .iter()
        .map(|s| (s.name.as_str(), s.action))
        .collect();
    assert!(both.preview.ready, "{:?}", told(&both));
    assert_eq!(
        names,
        [("Helper", Action::Create), ("Main", Action::Replace)]
    );
    // The same name there, and a block that is gone.
    let taken = portal(&[("helper", "1", block("helper", "", "x"))]);
    let plan = draught(&here, &[main, helper], &target(), &taken).unwrap();
    let all = told(&plan).join("\n");
    assert!(
        all.contains("Error Main was deleted")
            && all.contains("Error Helper a block with this name"),
        "{all}"
    );
    let mut elsewhere = target();
    elsewhere.cpu = "Else".into();
    let refused = draught(&here, &[main], &elsewhere, &first).err().unwrap();
    assert_eq!(refused.code, "TARGET_AMBIGUOUS");
    // A member of a type that the file has no pattern for.
    let odd = edit(&mut here, Some(main), "Main", |b| {
        b.sections[0].members.push(Member {
            name: "s".into(),
            r#type: "G7_StepPlus".into(),
            ..Member::default()
        });
    });
    let plan = draught(&here, &[odd, helper], &target(), &first).unwrap();
    assert!(told(&plan)[0].contains("G7_StepPlus"));
}

#[test]
fn a_change_made_during_the_transfer_stays_open() {
    let first = portal(&[("Main", "1", block("Main", "One", "a"))]);
    let mut here = first.mirror.clone();
    let id = edit(&mut here, Some(1), "Main", |b| {
        b.networks[0].title = "Two".into()
    });
    let plan = draught(&here, &[id], &target(), &first).unwrap();
    let after = portal(&[("Main", "2", plan.blocks[0].xml.clone())]);
    edit(&mut here, Some(id), "Main", |b| {
        b.networks[0].title = "Three".into()
    });
    settle(&mut here, &target(), &plan.blocks, &after);
    let main = here.item(id).unwrap();
    let title = |b: Option<&Body>| b.unwrap().networks[0].title.clone();
    assert!(main.edited);
    assert!(
        title(main.body.as_ref()).contains("Three")
            && title(main.original.as_deref()).contains("Two")
    );
}

/// The blocks of the bundled packing line can be made new in TIA Portal and come back equal,
/// but for the two whose parts only TIA Portal can make.
#[test]
fn the_packing_line_goes_there_whole() {
    let line: Value =
        serde_json::from_str(include_str!("../../../s7/example/packing_line.json")).unwrap();
    let here: Mirror = serde_json::from_value(line["mirror"].clone()).unwrap();
    let cpu = &here.cpus[0];
    let mut wrong = Vec::new();
    let mut count = 0;
    for version in [17, 19, 20] {
        let around = Around {
            version,
            culture: "en-GB",
            items: &cpu.items,
            samples: &write::Samples::default(),
        };
        for item in cpu.items.iter().filter(|i| i.kind == "block") {
            count += 1;
            let written = write::block(item, None, &around);
            if let (Ok(xml), 19, Ok(to)) = (&written, version, std::env::var("PLC_WRITTEN")) {
                std::fs::write(format!("{to}/line_{}.xml", item.name), xml).unwrap();
            }
            if let Err(e) = written {
                let expected = match item.name.as_str() {
                    "Packer" => e.iter().any(|e| e.contains("a new block of GRAPH")),
                    "Statistics" => e.iter().all(|e| e.contains("INT_TO_REAL")),
                    _ => false,
                };
                if expected {
                    continue;
                }
                wrong.push(format!("V{version} {} {}: {e:?}", item.class, item.name));
            }
        }
    }
    assert!(count > 0 && wrong.is_empty(), "{}", wrong.join("\n"));
}
