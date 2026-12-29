//! Declared types and members.

use super::*;

#[test]
fn declared_types_go_there_and_back() {
    use crate::tia::model::vars_of;
    use crate::tia::sync::{differences, merge, Side, State};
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
    let same = crate::tia::sync::already_there(&project, &package, &back);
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

#[test]
fn values_of_array_elements_survive_a_transfer() {
    let project = with_types();
    let mut tia = round_trip(&project);
    let there = tia.data_blocks.get_mut("receptura").unwrap();
    *there = with_element(there);
    let mut package = export(&project, &Target::default());
    crate::tia::sync::keep_values(&mut package, &tia);
    let of = |p: &crate::tia::export::Package, name: &str| {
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
    use crate::tia::model::vars_of;
    use crate::tia::sync::{differences, merge, Side, State};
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
