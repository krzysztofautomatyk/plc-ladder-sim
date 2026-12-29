//! Differences and merging.

use super::*;

// ---------------------------------------------------------------------------
// Both ways
// ---------------------------------------------------------------------------

fn state_of(rows: &[crate::tia::sync::Row], key: &str) -> crate::tia::sync::State {
    let found = rows.iter().find(|r| r.key == key);
    found.unwrap_or_else(|| panic!("{key}: {rows:#?}")).state
}

#[test]
fn a_program_that_only_went_there_and_back_has_no_differences() {
    use crate::tia::sync::{differences, State};
    let project = everything();
    let back = round_trip(&project);
    let rows = differences(&project, &back.project);
    let other: Vec<_> = rows.iter().filter(|r| r.state != State::Same).collect();
    assert!(other.is_empty(), "{other:#?}");
}

#[test]
fn each_difference_is_named_and_the_choice_counts() {
    use crate::tia::sync::{differences, merge, Side, State};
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
    use crate::tia::sync::merge;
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
    use crate::tia::sync::{differences, merge, State};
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
    let same = crate::tia::sync::already_there(&project, &package, &back);
    for block in package
        .blocks
        .iter()
        .filter(|b| b.kind != crate::tia::export::BlockKind::Instance)
    {
        assert!(same.contains(&block.name.to_lowercase()), "{}", block.name);
    }
    // The same with folders, numbers, unusual access and a block without members.
    let tree = with_tree();
    let back = round_trip(&tree);
    let package = export(&tree, &Target::default());
    let same = crate::tia::sync::already_there(&tree, &package, &back);
    for name in ["receptura", "pusty_blok", "data_block_1", "motor"] {
        assert!(same.contains(name), "{name}");
    }

    let mut changed = project.clone();
    changed.programs[1].program.rungs.remove(0);
    changed.seeds[0].value = 8;
    let package = export(&changed, &Target::default());
    let same = crate::tia::sync::already_there(&changed, &package, &back);
    assert!(!same.contains("motor") && !same.contains("data_block_1"));
    assert!(same.contains("dane"));
}
