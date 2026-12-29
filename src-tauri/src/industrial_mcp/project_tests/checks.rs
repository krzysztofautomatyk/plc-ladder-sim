//! What the check of a project finds.

use super::*;

// ---------------------------------------------------------------------------
// Check
// ---------------------------------------------------------------------------

#[test]
fn check_turns_a_project_into_what_the_application_loads() {
    let done = checked(motor());
    assert_eq!(text(&done.errors), "");
    assert_eq!(text(&done.warnings), "");
    let report = done.report();
    assert_eq!(
        report["networks"],
        json!(["(I0 | Q0) & I1 & !M0 -> Q0", "R10 > R11 -> M0"])
    );
    let row = |i: usize| {
        let row = &report["modbusTable"][i];
        let field = |name: &str| row[name].as_str().unwrap_or_default().to_string();
        (
            field("reference"),
            field("plc"),
            field("tag"),
            row["writable"] == true,
        )
    };
    let is = |a: &str, b: &str, c: &str, w| (a.to_string(), b.to_string(), c.to_string(), w);
    assert_eq!(row(0), is("40001", "Q0..Q15", "Motor", false));
    assert_eq!(row(1), is("40011", "R10", "Temp", false));
    assert_eq!(row(2), is("40012", "R11", "Temp_Max", false));
    assert_eq!(row(3), is("40021", "MR0", "", true));
    assert_eq!(done.tags.unwrap().len(), 6);
    assert_eq!(done.seeds.len(), 3);
    // The commands of the window take exactly this.
    let program = serde_json::to_string(&done.program).unwrap();
    let program: LadderProgram = serde_json::from_str(&program).unwrap();
    compile(program).unwrap();
    ModbusMap::new().set_all(done.map.unwrap()).unwrap();
}

#[test]
fn check_names_every_error_and_its_place() {
    let mut project = motor();
    project["program"]["networks"][0]["logic"] = json!("(Start_PB | Motr) -> Motor");
    project["program"]["networks"][1]["logic"] = json!("Temp > 80000 -> Hot");
    let found = text(&checked(project).errors);
    assert!(
        found.contains("networks[0]: character 13: `Motr` is neither"),
        "{found}"
    );
    assert!(
        found.contains("networks[1]: character 8: a constant is at most"),
        "{found}"
    );

    for (path, value, expected) in [
        ("/tags/0/name", json!("I0"), "tags[0]: a name has"),
        (
            "/tags/0/name",
            json!("Motor"),
            "tags[2]: the name Motor is used twice",
        ),
        (
            "/tags/0/address",
            json!("X1"),
            "tags[0]: expected an address",
        ),
        (
            "/tags/0/address",
            json!("I128"),
            "I128 is outside the allocated memory (I0 to I127)",
        ),
        (
            "/tags/0/type",
            json!("word"),
            "tags[0]: I, Q and M are bool",
        ),
        ("/program/name", json!(" "), "program.name"),
        ("/program/networks", json!([]), "networks: 1 to 200"),
        (
            "/program/networks/0/logic",
            json!("I0 & TON(T64, 1s) -> Q0"),
            "T64: only 64 are allocated",
        ),
        (
            "/program/networks/0/logic",
            json!("C70 -> Q0"),
            "C70: only 64 counters",
        ),
        (
            "/program/networks/0/logic",
            json!("I0 -> R1024.1"),
            "R1024.1 is outside",
        ),
        ("/initialValues/Temp", json!(70000), "0 to 65535"),
        ("/initialValues/Temp", json!(-1), "whole number"),
        ("/initialValues/Stop_PB", json!(2), "a bit takes 0 or 1"),
        ("/modbusMap/entries/0/address", json!(10), "overlapping"),
        ("/modbusMap/entries/1/count", json!(0), "count must be"),
        ("/modbusMap/entries/1/count", json!(1001), "count must be"),
        (
            "/modbusMap/entries/1/plc",
            json!("R3.1"),
            "give the whole word",
        ),
        (
            "/modbusMap/entries/1/plc",
            json!("R4095"),
            "behind the PLC memory",
        ),
        (
            "/modbusMap/entries/1/address",
            json!(65535),
            "behind Modbus address",
        ),
    ] {
        let mut project = motor();
        let (parent, field) = path.rsplit_once('/').unwrap();
        project.pointer_mut(parent).unwrap()[field] = value;
        let found = text(&checked(project).errors);
        assert!(found.contains(expected), "{path}: {found}");
    }
    let twice = program(&["I0 & TON(T0, 1s) -> Q0", "I1 & TOF(T0, 1s) -> Q1"]);
    assert!(text(&checked(twice).errors).contains("timer T0 used twice"));
    let read_only = json!({"modbusMap": {"entries": [
        {"plc": "I0", "address": 0, "writable": true}]}});
    assert!(text(&checked(read_only).errors).contains("can only read"));
    assert!(text(&checked(json!({})).errors).contains("give a program"));
}

#[test]
fn check_warns_about_mistakes_that_compile() {
    for (logic, expected) in [
        (
            &["I0 -> Q0", "I1 -> Q0"][..],
            "networks[1]: Q0 already has a coil in networks[0]",
        ),
        (&["R1 > R2 -> Q0"], "R2 is read, but nothing writes it"),
        (&["I0 -> DIV(R1, R2, R3)"], "dividing by it stops the PLC"),
        (&["T5 -> Q0"], "no block has the number T5"),
        (&["I0 -> I5"], "I5 is an input, and the program writes it"),
        (&["I0 -> MOVE(R1, R2048)"], "belongs to the controller"),
    ] {
        let done = checked(program(logic));
        let found = text(&done.warnings) + &text(&done.errors);
        assert!(found.contains(expected), "{logic:?}: {found}");
    }
    let mut fought = motor();
    fought["modbusMap"]["entries"][0] = json!({"plc": "Q0", "address": 0, "writable": true});
    let found = text(&checked(fought).warnings);
    assert!(found.contains("clients may write Q0"), "{found}");
    // A register that a client may write is not forgotten.
    let command = json!({"program": networks(&["M5 -> Q0"]),
        "modbusMap": {"entries": [{"plc": "M0", "count": 8, "address": 0, "writable": true}]}});
    assert_eq!(text(&checked(command).warnings), "");
}

/// A map that a client asks for costs the server a bounded amount of work, also
/// when each address grows into sixteen.
#[test]
fn check_bounds_a_huge_map() {
    for table in ["holding", "coil"] {
        let entries: Vec<Value> = (0..300)
            .map(|i| json!({"plc": "R0", "table": table, "address": i, "count": 1000}))
            .collect();
        let done = checked(json!({"modbusMap": {"entries": entries}}));
        let found = text(&done.errors);
        assert!(found.contains("at most 20000"), "{table}: {found}");
        assert!(done.map.is_none());
    }
}

#[test]
fn check_puts_the_worst_warning_first() {
    let mut logic: Vec<String> = (0..120).map(|i| format!("M{i} -> Q{i}")).collect();
    logic.push("I0 -> DIV(R1, R2, R3)".into());
    let logic: Vec<&str> = logic.iter().map(String::as_str).collect();
    let report = checked(program(&logic)).report();
    let warnings = report["warnings"].as_array().unwrap();
    assert!(warnings[0]["message"]
        .as_str()
        .unwrap()
        .contains("dividing"));
    assert_eq!(warnings[50]["message"], "and 72 more");
}

#[test]
fn check_keeps_a_network_that_is_switched_off() {
    let done = checked(json!({"program": {"name": "x", "networks": [
        {"logic": "I0 -> Q0"}, {"logic": "I1 -> Q0", "enabled": false}]}}));
    assert_eq!(text(&done.warnings), "");
    let rungs = done.program.unwrap().rungs;
    assert_eq!((rungs[0].enabled, rungs[1].enabled), (true, false));
}

/// The answers repeat names, so a name must not be long.
#[test]
fn check_refuses_an_address_with_endless_zeros() {
    let long = format!("R{}1", "0".repeat(5000));
    let done = checked(json!({"modbusMap": {"entries": [{"plc": long, "address": 0}]}}));
    let found = text(&done.errors);
    assert!(!found.is_empty() && found.len() < 300, "{found}");
}

#[test]
fn proposal_that_is_being_applied_is_not_replaced() {
    let memory = PlcMemory::new().into_arc();
    let shop = workshop(&memory, &SymbolTable::new());
    let first = shop.submit("claude", "one", "s", checked(motor()));
    shop.decide(&first, Decision::Claim, "").unwrap();
    let before = shop.revision();
    let second = shop.submit("claude", "two", "s", checked(motor()));
    assert!(shop.revision() > before);
    // Loading failed once, then it worked.
    shop.decide(&first, Decision::Release, "").unwrap();
    shop.decide(&first, Decision::Claim, "").unwrap();
    assert!(shop.decide(&first, Decision::Reject, "").is_err());
    let detail = shop.decide(&first, Decision::Applied, "").unwrap();
    assert_eq!(
        detail.unwrap(),
        "P1 client=claude networks=2 tags=6 modbus=3"
    );
    let left = shop.proposals();
    assert_eq!(left[0].id, second);
    assert_eq!(shop.waiting(), 1);
    // What is decided takes no room any more.
    assert!(left[1].program.is_none() && left[1].networks.is_empty());
}
