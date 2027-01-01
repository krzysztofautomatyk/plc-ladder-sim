//! Tests of `mirror`.

use super::*;
use serde_json::json;

fn block(language: &str, source: &str) -> String {
    format!(
        r#"<Document><SW.Blocks.FB ID="0"><AttributeList><HeaderAuthor>AB</HeaderAuthor><Interface><Sections xmlns="i"><Section Name="Input"><Member Name="Start" Datatype="Bool" Remanence="Retain"><Comment><MultiLanguageText Lang="sv-SE">Starta</MultiLanguageText><MultiLanguageText Lang="en-GB">Start it</MultiLanguageText></Comment></Member><Member Name="Dane" Datatype="&quot;Typ&quot;"><Sections><Section Name="None"><Member Name="A" Datatype="Array[0..1] of Int"><Subelement Path="1"><StartValue>7</StartValue></Subelement></Member></Section></Sections></Member></Section></Sections></Interface><Name>Napęd</Name></AttributeList><ObjectList><SW.Blocks.CompileUnit ID="1"><AttributeList><NetworkSource>{source}</NetworkSource><ProgrammingLanguage>{language}</ProgrammingLanguage></AttributeList><ObjectList><MultilingualText ID="2" CompositionName="Title"><ObjectList><MultilingualTextItem ID="3"><AttributeList><Culture>en-GB</Culture><Text>Drive</Text></AttributeList></MultilingualTextItem></ObjectList></MultilingualText></ObjectList></SW.Blocks.CompileUnit></ObjectList></SW.Blocks.FB></Document>"#
    )
}

#[test]
fn a_block_is_edited_taken_back_and_kept_over_a_refresh() {
    let answer = |same: bool| {
        json!({"project": "P", "cpus": [{"name": "PLC", "entries": [
            {"kind": "block", "name": "Main", "class": "OB", "number": 1, "stamp": "1", "same": same},
            {"kind": "block", "name": "Locked", "class": "FC", "number": 1, "protected": true}]}]})
    };
    let mut mirror = build(&answer(false), None, &|_| Err(String::new()), &|_| {});
    let titled = |t: &str| Body {
        title: t.into(),
        ..Body::default()
    };
    mirror.cpus[0].items[0].body = Some(titled("TIA"));
    let draft = |id, name: &str, title: &str| Draft {
        id,
        name: name.into(),
        class: "FC".into(),
        body: titled(title),
        ..Draft::default()
    };
    assert_eq!(mirror.edit(draft(Some(1), "Else", "one")), Ok(1));
    assert_eq!(mirror.edit(draft(Some(1), "Else", "two")), Ok(1));
    assert_eq!(mirror.edit(draft(None, "New", "mine")), Ok(3));
    assert!(mirror
        .edit(draft(None, "main", ""))
        .unwrap_err()
        .starts_with("NAME_TAKEN"));
    assert!(mirror
        .edit(draft(Some(2), "Locked", ""))
        .unwrap_err()
        .starts_with("READ_ONLY"));
    let main = mirror.item(1).unwrap();
    assert_eq!(
        (main.name.as_str(), main.edited),
        ("Main", true),
        "TIA Portal knows it by its name"
    );
    assert_eq!(mirror.item(3).unwrap().number, 2, "the next free number");

    let mut fresh = build(
        &answer(true),
        Some(&mirror),
        &|_| Err(String::new()),
        &|_| {},
    );
    let names: Vec<_> = fresh.cpus[0]
        .items
        .iter()
        .map(|i| (i.name.as_str(), i.edited))
        .collect();
    assert_eq!(names, [("Main", true), ("Locked", false), ("New", true)]);
    let title = |m: &Mirror| m.cpus[0].items[0].body.as_ref().unwrap().title.clone();
    assert_eq!(title(&fresh), "two");
    fresh.revert(1).unwrap();
    assert_eq!(
        (title(&fresh).as_str(), fresh.cpus[0].items[0].edited),
        ("TIA", false)
    );
    fresh.revert(3).unwrap();
    assert_eq!(fresh.cpus[0].items.len(), 2);
    assert!(fresh.revert(1).is_err(), "nothing is left to take back");
}

#[test]
fn an_interface_keeps_types_comments_and_elements() {
    let body = body(&block("FBD", ""), "en-GB").unwrap();
    assert_eq!(body.facts["HeaderAuthor"], "AB");
    let members = &body.sections[0].members;
    let comment = &members[0].comment;
    assert_eq!(in_language(comment, "en-GB"), "Start it");
    assert_eq!(in_language(comment, "sv-SE"), "Starta");
    let same = [("a", "x"), ("b", "x "), ("c", "")].into_iter();
    assert_eq!(chosen(same, "b"), "x");
    assert!(members[0].retain);
    assert_eq!(members[1].members[0].elements[0], ("1".into(), "7".into()));
    assert_eq!(body.networks[0].title, "Drive");
    // One that the text does not have takes the first.
    assert_eq!(in_language(&members[0].comment, "pl-PL"), "Start it");
}

#[test]
fn a_network_becomes_parts_wires_and_operands() {
    let source = r#"<FlgNet xmlns="f"><Parts><Access Scope="GlobalVariable" UId="21"><Symbol><Component Name="DB 1" /><Component Name="Tab" AccessModifier="Array"><Access Scope="LocalVariable"><Symbol><Component Name="i" /></Symbol></Access></Component><Component Name="9x" SliceAccessModifier="x3" /></Symbol></Access><Access Scope="LocalVariable" UId="22"><Symbol><Component Name="Q" /></Symbol></Access><Part Name="A" UId="30"><TemplateValue Name="Card" Type="Cardinality">2</TemplateValue><Negated Name="in2" /></Part><Call UId="31"><CallInfo Name="Silnik" BlockType="FB"><Instance Scope="GlobalVariable" UId="32"><Component Name="Silnik_DB" /></Instance><Parameter Name="On" Section="Input" Type="Bool" /><Parameter Name="Run" Section="Output" Type="Bool" /></CallInfo></Call></Parts><Wires><Wire UId="40"><IdentCon UId="21" /><NameCon UId="30" Name="in1" /></Wire><Wire UId="41"><Powerrail /><NameCon UId="31" Name="en" /></Wire><Wire UId="42"><NameCon UId="30" Name="out" /><NameCon UId="31" Name="On" /></Wire><Wire UId="43"><NameCon UId="31" Name="Run" /><IdentCon UId="22" /></Wire><Wire UId="44"><OpenCon UId="50" /><NameCon UId="30" Name="in2" /></Wire></Wires></FlgNet>"#;
    let body = body(&block("FBD", source), "en-GB").unwrap();
    let graph = body.networks[0].graph.as_ref().unwrap();
    let (gate, call) = (&graph.parts[0], &graph.parts[1]);
    assert_eq!((gate.card, gate.negated[0].as_str()), (Some(2), "in2"));
    assert_eq!(gate.reads["in1"], r#""DB 1".Tab[#i]."9x".%X3"#);
    assert_eq!(gate.open, ["in2"]);
    assert_eq!(call.instance, r#""Silnik_DB""#);
    assert_eq!(call.writes["Run"], ["#Q"]);
    assert_eq!(graph.wires[0], (0, "".into(), 31, "en".into()));
    assert_eq!(graph.wires[1], (30, "out".into(), 31, "On".into()));
}

/// Tags can be written as well, and go back; what is changed together is changed as a whole.
#[test]
fn a_table_of_tags_is_edited() {
    let mut mirror: Mirror = serde_json::from_value(json!({"format": 1, "cpus": [{"name": "PLC", "items": [
        {"id": 7, "kind": "tags", "name": "Tagi", "body": {"tags": [{"name": "A", "type": "Bool", "address": "%I0.0", "comment": ""}]}},
        {"id": 8, "kind": "watch", "name": "W"}]}]}))
    .unwrap();
    let draft = |id| Draft {
        id: Some(id),
        kind: "tags".into(),
        name: "Tagi".into(),
        body: serde_json::from_value(
            json!({"tags": [{"name": "B", "type": "Bool", "address": "%I0.1", "comment": ""}]}),
        )
        .unwrap(),
        ..Draft::default()
    };
    assert_eq!(mirror.edit(draft(7)), Ok(7));
    let name = |m: &Mirror| {
        m.item(7).unwrap().body.as_ref().unwrap().tags[0]
            .name
            .clone()
    };
    assert_eq!(name(&mirror), "B");
    assert!(mirror.edit(draft(8)).unwrap_err().starts_with("READ_ONLY"));
    mirror.revert(7).unwrap();
    assert_eq!(name(&mirror), "A");
}

#[test]
fn stl_has_the_mnemonics_of_the_editor() {
    let line = |token: &str, more: &str| {
        format!(r#"<StlStatement UId="1">{more}<StlToken Text="{token}" /></StlStatement>"#)
    };
    let local =
        r##"<Access Scope="LocalVariable"><Symbol><Component Name="x" /></Symbol></Access>"##;
    let source = format!(
        "<StatementList>{}{}{}{}{}{}{}</StatementList>",
        line("COMMENT", "<LineComment><Text> Uwaga</Text></LineComment>"),
        line(
            "L_DBNO",
            r#"<LabelDeclaration><Label Name="M1" /></LabelDeclaration>"#
        ),
        line("EQ_I", ""),
        line("A_BRACK", ""),
        line("Assign", local),
        line(
            "T",
            r#"<Access Scope="Address"><Indirect Width="Word" Area="Local" Register="AR1" BitOffset="20" /></Access>"#
        ),
        line(
            "L",
            r#"<Access Scope="Address"><Address Area="DB" Type="Word" BitOffset="16" BlockNumber="5" /></Access>"#
        ),
    );
    let body = body(&block("STL", &source), "en-GB").unwrap();
    let text = body.networks[0].text.clone().unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(
        lines,
        [
            "// Uwaga",
            "M1:    L DBNO",
            "       ==I",
            "       A(",
            "       =      #x",
            "       T      LW[AR1, P#2.4]",
            "       L      %DB5.DBW2",
        ]
    );
}

#[test]
fn scl_is_written_token_by_token() {
    let source = r#"<StructuredText><Token Text="IF" UId="1" /><Blank UId="2" /><Access Scope="LocalVariable" UId="3"><Symbol UId="4"><Component Name="a" UId="5"><Token Text="[" UId="6" /><Access Scope="LiteralConstant" UId="7"><Constant UId="8"><ConstantValue UId="9">1</ConstantValue></Constant></Access><Token Text="]" UId="10" /></Component><Token Text="." UId="11" /><Component Name="b c" UId="12" /></Symbol></Access><NewLine Num="2" UId="13" /><LineComment UId="14"><Text UId="15"> ok</Text></LineComment><NewLine UId="16" /><LineComment Inserted="true" UId="17"><Text UId="18">x</Text></LineComment><Access Scope="Call" UId="19"><CallInfo Name="Fn" BlockType="FC" UId="20"><Token Text="(" UId="21" /><Parameter Name="p" UId="22"><Blank UId="23" /><Token Text=":=" UId="24" /><Blank UId="25" /><Access Scope="GlobalVariable" UId="26"><Symbol UId="27"><Component Name="T" UId="28" /></Symbol></Access></Parameter><Token Text=")" UId="29" /></CallInfo></Access><Token Text=";" UId="30" /></StructuredText>"#;
    let body = body(&block("SCL", source), "en-GB").unwrap();
    assert_eq!(
        body.networks[0].text.as_deref(),
        Some("IF #a[1].\"b c\"\n\n// ok\n(*x*)\"Fn\"(p := \"T\");")
    );
}

#[test]
fn a_sequence_has_steps_transitions_and_links() {
    let source = r#"<Graph xmlns="g"><PreOperations /><Sequence><Steps><Step Number="1" Name="Czekaj" Init="true"><Actions><Action Event="S1" Qualifier="N"><Access Scope="LocalVariable"><Symbol><Component Name="M" /></Symbol></Access></Action></Actions><Supervisions /><Interlocks /></Step></Steps><Transitions><Transition Number="1" Name="Dalej" ProgrammingLanguage="LAD"><FlgNet><Parts><Part Name="TrCoil" UId="1" /></Parts><Wires /></FlgNet></Transition></Transitions><Branches /><Connections><Connection><NodeFrom><StepRef Number="1" /></NodeFrom><NodeTo><TransitionRef Number="1" /></NodeTo><LinkType>Direct</LinkType></Connection></Connections></Sequence><PostOperations /></Graph>"#;
    let body = body(&block("GRAPH", source), "en-GB").unwrap();
    let sequence = body.sequence.unwrap();
    assert!(sequence.steps[0].init);
    assert_eq!(sequence.steps[0].actions[0], ("S1 N".into(), "#M".into()));
    assert_eq!(sequence.transitions[0].language, "LAD");
    assert_eq!(sequence.links, [("S1".to_string(), "T1".to_string())]);
}

#[test]
fn a_refused_block_stays_in_the_list_with_its_reason() {
    let answer = json!({"project": "P", "culture": "en-GB", "devices": [], "cpus": [{"name": "PLC", "entries": [
        {"kind": "block", "name": "A", "class": "FB", "number": 3, "file": "00001.xml"},
        {"kind": "block", "name": "F", "class": "FB", "number": 4, "error": "not permitted"},
        {"kind": "block", "name": "B", "class": "FC", "number": 5, "file": "00002.xml"},
    ]}]});
    let read = |file: &str| match file {
        "00001.xml" => Ok(block("FBD", "")),
        _ => Ok("<broken".to_string()),
    };
    let mirror = build(&answer, None, &read, &|_| {});
    let items = &mirror.cpus[0].items;
    assert!(items[0].body.is_some() && items[0].error.is_empty());
    assert_eq!(items[1].error, "not permitted");
    assert!(items[2].body.is_none() && !items[2].error.is_empty());
    assert!(mirror.index().cpus[0]
        .items
        .iter()
        .all(|i| i.body.is_none()));
    assert_eq!(mirror.item(3).unwrap().name, "B");
    let text = serde_json::to_string(&mirror).unwrap();
    assert_eq!(serde_json::from_str::<Mirror>(&text).unwrap(), mirror);
}

#[test]
fn the_data_of_a_drive_stays_until_it_is_read_again() {
    let station = |drive: serde_json::Value| json!([{"name": "S", "items": [{"name": "CU", "position": 1, "type": "x", "drive": drive}]}]);
    let old = station(json!([1]));
    let mut new = json!([{"name": "S", "items": [{"name": "CU", "position": 1, "type": "x"}]}]);
    keep_drives(&old, &mut new);
    assert_eq!(new, old);
    let mut fresh = station(json!([2]));
    keep_drives(&old, &mut fresh);
    assert_eq!(fresh, station(json!([2])));
    // Another module in the slot has nothing from the old one.
    let mut other = json!([{"name": "S", "items": [{"name": "CU", "position": 1, "type": "y"}]}]);
    keep_drives(&old, &mut other);
    assert!(!other.to_string().contains("drive"));
}

#[test]
fn what_is_unchanged_comes_from_the_import_before() {
    let entry = |name: &str, more: serde_json::Value| {
        let mut entry =
            json!({"kind": "block", "name": name, "class": "FB", "number": 1, "stamp": "1"});
        entry
            .as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        entry
    };
    let answer = |entries: Vec<serde_json::Value>, hardware: bool| {
        json!({"project": "P", "culture": "en-GB", "hardware": hardware, "devices": [hardware],
            "cpus": [{"name": "PLC", "entries": entries}]})
    };
    let read = |file: &str| Ok(block(file.trim_end_matches(".xml"), ""));
    let file = |language: &str| json!({ "file": format!("{language}.xml") });
    let first = build(
        &answer(
            vec![
                entry("A", file("FBD")),
                entry("B", file("FBD")),
                entry("C", file("FBD")),
            ],
            true,
        ),
        None,
        &read,
        &|_| {},
    );
    let second = build(
        &answer(
            vec![
                entry("A", json!({"same": true})),
                entry("B", file("LAD")),
                entry("D", file("FBD")),
            ],
            false,
        ),
        Some(&first),
        &read,
        &|_| {},
    );
    let items = &second.cpus[0].items;
    assert_eq!(items[0].body, first.cpus[0].items[0].body);
    assert_eq!(second.devices, json!([true]));
    let found = changes(&first, &second);
    assert_eq!(found.added, ["D [FB1]"]);
    assert_eq!(found.changed, ["B [FB1]"]);
    assert_eq!(found.removed, ["C [FB1]"]);
}
