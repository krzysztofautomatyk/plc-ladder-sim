//! Names of the addresses.

use super::*;

fn tag(id: &str, name: &str, area: MemArea, index: u16) -> PlcSymbol {
    PlcSymbol {
        id: id.into(),
        name: name.into(),
        area,
        index,
        data_type: DataType::Bool,
        comment: String::new(),
        address_display: String::new(),
        siemens: None,
    }
}

/// Tags as one value, so that two tables compare as a whole.
fn as_json(tags: &[PlcSymbol]) -> serde_json::Value {
    serde_json::to_value(tags).unwrap()
}

#[test]
fn set_symbols_is_recorded() {
    let app = app();
    let state = app.state::<AppState>();
    let mut table = state.symbols.list();
    table.retain(|t| t.id != "s_q1");
    for t in table.iter_mut().filter(|t| t.id == "s_q0") {
        t.name = "Pump".into();
    }
    table.push(tag("n1", "New_Tag", MemArea::Discrete, 0));

    let answer = set_symbols(app.state(), table.clone());

    assert!(answer.ok, "{:?}", answer.error);
    assert_eq!(as_json(&answer.data.unwrap().symbols), as_json(&table));
    assert_eq!(as_json(&state.symbols.list()), as_json(&table));
    let changes = operator(
        "SET_SYMBOLS",
        "count=12 added=1 [New_Tag I0] removed=1 [Delay_Done Q1] \
         changed=1 [Motor_Run Q0 -> Pump Q0]",
    );
    assert_eq!(entries(&state), std::slice::from_ref(&changes));

    assert!(set_symbols(app.state(), table).ok);
    let nothing = operator("SET_SYMBOLS", "count=12 no changes");
    assert_eq!(entries(&state), [changes, nothing]);
}

#[test]
fn upsert_symbol_is_recorded() {
    let app = app();
    let state = app.state::<AppState>();

    let answer = upsert_symbol(app.state(), tag("n1", "Lamp", MemArea::Coil, 7));

    assert!(answer.ok, "{:?}", answer.error);
    let saved: Vec<_> = state.symbols.list();
    assert!(saved.iter().any(|t| t.id == "n1" && t.name == "Lamp"));
    assert_eq!(entries(&state), [operator("UPSERT_SYMBOL", "Lamp Q7")]);
}

#[test]
fn remove_symbol_is_recorded() {
    let app = app();
    let state = app.state::<AppState>();

    let answer = remove_symbol(app.state(), "s_q0".into());

    assert!(answer.ok, "{:?}", answer.error);
    assert!(state.symbols.list().iter().all(|t| t.id != "s_q0"));
    assert_eq!(entries(&state), [operator("REMOVE_SYMBOL", "Motor_Run Q0")]);
}

#[test]
fn remove_symbol_refusal_changes_nothing() {
    assert_refused(
        |state| remove_symbol(state, "x".into()),
        "no tag with id \"x\"",
    );
}
