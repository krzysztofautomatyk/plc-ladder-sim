//! Whole programs, their hash and their file.

use super::*;

#[test]
fn compile_demo() {
    let c = compile(demo_program()).unwrap();
    assert!(!c.instructions.is_empty());
    assert_eq!(c.hash.len(), 64);
    assert!(c
        .instructions
        .iter()
        .any(|i| matches!(i, Instruction::OrBegin)));
    assert!(c
        .instructions
        .iter()
        .any(|i| matches!(i, Instruction::Compare { .. })));
}

#[test]
fn bytecode_roundtrip() {
    let c = compile(demo_program()).unwrap();
    let bytes = export_bytecode(&c).unwrap();
    let c2 = import_bytecode(&bytes).unwrap();
    assert_eq!(c.hash, c2.hash);
    assert_eq!(c.instructions.len(), c2.instructions.len());
}

#[test]
fn or_empty_branch_errors() {
    let mut p = demo_program();
    p.rungs[0].or_branches.push(vec![]);
    assert!(compile(p).is_err());
}

#[test]
fn hash_is_deterministic_and_content_sensitive() {
    let h1 = compile(demo_program()).unwrap().hash;
    let h2 = compile(demo_program()).unwrap().hash;
    assert_eq!(h1, h2, "same source ⇒ identical hash");

    let mut changed = demo_program();
    changed.version = "9.9.9".into();
    let h3 = compile(changed).unwrap().hash;
    assert_ne!(h1, h3, "changed program ⇒ different hash");
}

#[test]
fn disabled_rungs_are_skipped() {
    let mut p = single_rung(vec![LadderElement::Coil {
        id: "q".into(),
        address: Address::coil(0),
    }]);
    p.rungs[0].enabled = false;
    let c = compile(p).unwrap();
    assert!(c.instructions.is_empty(), "disabled rung emits no bytecode");
}

#[test]
fn empty_rung_is_rejected() {
    let p = single_rung(vec![]);
    assert!(matches!(compile(p), Err(CompileError::EmptyRung(_))));
}

#[test]
fn malformed_json_is_rejected_gracefully() {
    for bad in [
        "",
        "{",
        "null",
        "{\"name\":\"x\"}",
        "{\"rungs\": \"not-an-array\"}",
        "[1,2,3]",
    ] {
        let parsed = serde_json::from_str::<LadderProgram>(bad);
        assert!(parsed.is_err(), "malformed input must not parse: {bad:?}");
    }
}

#[test]
fn parallel_group_compiles_to_or_block() {
    let prog = single_rung(vec![
        LadderElement::ContactNo {
            id: "a".into(),
            address: Address::discrete(0),
        },
        LadderElement::ParallelGroup {
            id: "pg".into(),
            branches: vec![
                vec![LadderElement::ContactNo {
                    id: "b".into(),
                    address: Address::discrete(1),
                }],
                vec![LadderElement::ContactNo {
                    id: "c".into(),
                    address: Address::discrete(2),
                }],
            ],
        },
        LadderElement::Coil {
            id: "q".into(),
            address: Address::coil(0),
        },
    ]);
    let c = compile(prog).unwrap();
    assert!(c
        .instructions
        .iter()
        .any(|i| matches!(i, Instruction::OrBegin)));
    assert!(c
        .instructions
        .iter()
        .any(|i| matches!(i, Instruction::OrAlt)));
    assert!(c
        .instructions
        .iter()
        .any(|i| matches!(i, Instruction::OrEnd)));
    // debug map records the group id for editor highlighting.
    assert!(c.debug_map.contains_key("pg"));
}

#[test]
fn empty_parallel_branch_errors() {
    let prog = single_rung(vec![
        LadderElement::ParallelGroup {
            id: "pg".into(),
            branches: vec![vec![]],
        },
        LadderElement::Coil {
            id: "q".into(),
            address: Address::coil(0),
        },
    ]);
    assert!(compile(prog).is_err());
}
