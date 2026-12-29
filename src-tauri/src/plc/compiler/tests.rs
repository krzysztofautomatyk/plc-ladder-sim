//! Tests of `compiler`.

mod fuzz;
mod instances;
mod operands;
mod programs;

#[test]
fn water_tank_program_compiles() {
    let json = include_str!("../../../../programs/water_tank_dual_pump.json");
    let prog: LadderProgram = serde_json::from_str(json).expect("parse water tank json");
    assert!(prog.rungs.len() > 20);
    let compiled = compile(prog).expect("compile water tank LAD");
    assert!(
        compiled.instructions.len() > 40,
        "instr count {}",
        compiled.instructions.len()
    );
}
use super::*;
use std::collections::BTreeSet;

fn single_rung(elements: Vec<LadderElement>) -> LadderProgram {
    LadderProgram {
        name: "t".into(),
        version: "1".into(),
        description: String::new(),
        metadata: BTreeMap::new(),
        rungs: vec![Rung {
            id: "r0".into(),
            comment: String::new(),
            enabled: true,
            or_branches: vec![],
            elements,
        }],
    }
}

// --- Programs that would run differently from what the diagram shows ---

/// An enabled network with no OR branches.
fn network(id: &str, elements: Vec<LadderElement>) -> Rung {
    Rung {
        id: id.into(),
        comment: String::new(),
        enabled: true,
        or_branches: vec![],
        elements,
    }
}

fn networks(rungs: Vec<Rung>) -> LadderProgram {
    LadderProgram {
        rungs,
        ..LadderProgram::default()
    }
}

/// Full text of the compile error, as the message bar receives it.
fn compile_error(program: LadderProgram) -> String {
    match compile(program) {
        Ok(c) => panic!("program compiled: {:?}", c.instructions),
        Err(e) => e.to_string(),
    }
}

fn word(area: MemArea, index: u16) -> Address {
    Address {
        area,
        index,
        bit: None,
        high: None,
    }
}

fn bit_of(area: MemArea, index: u16, bit: u8) -> Address {
    Address {
        area,
        index,
        bit: Some(bit),
        high: None,
    }
}

fn move_to(id: &str, dest: Address) -> LadderElement {
    LadderElement::Move {
        id: id.into(),
        source: word(MemArea::Holding, 0),
        dest,
        data_type: NumType::Word,
    }
}

fn input(id: &str) -> LadderElement {
    LadderElement::ContactNo {
        id: id.into(),
        address: Address::discrete(0),
    }
}

fn timer(kind: &str, id: &str, timer_index: u16) -> LadderElement {
    let id = id.to_string();
    let preset_ms = 100;
    match kind {
        "ton" => LadderElement::Ton {
            id,
            preset_ms,
            timer_index,
            done_address: None,
        },
        "tof" => LadderElement::Tof {
            id,
            preset_ms,
            timer_index,
            done_address: None,
        },
        "rto" => LadderElement::Rto {
            id,
            preset_ms,
            timer_index,
            done_address: None,
            reset_address: None,
        },
        _ => panic!("not a timer: {kind}"),
    }
}

fn counter(kind: &str, id: &str, counter_index: u16) -> LadderElement {
    let id = id.to_string();
    let preset = 5;
    match kind {
        "ctu" => LadderElement::Ctu {
            id,
            preset,
            counter_index,
            done_address: None,
            reset_address: None,
        },
        "ctd" => LadderElement::Ctd {
            id,
            preset,
            counter_index,
            done_address: None,
            load_address: None,
        },
        _ => panic!("not a counter: {kind}"),
    }
}
