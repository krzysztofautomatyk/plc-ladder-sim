//! The program that the simulator starts with.

use super::*;

/// Demo: classic (I0 OR Q0) AND NOT I1 → Q0, plus TON/CTU/compare/move.
pub fn demo_program() -> LadderProgram {
    LadderProgram {
        name: "Demo_Start_Stop".into(),
        version: "2.0.0".into(),
        description: "OR seal-in, TON, CTU, compare, MOVE demo".into(),
        rungs: vec![
            Rung {
                id: "rung_0".into(),
                comment: "(I0 OR Q0) AND NOT I1 → Q0  [OR branches]".into(),
                enabled: true,
                or_branches: vec![
                    vec![LadderElement::ContactNo {
                        id: "c_i0".into(),
                        address: Address::discrete(0),
                    }],
                    vec![LadderElement::ContactNo {
                        id: "c_q0_seal".into(),
                        address: Address::coil(0),
                    }],
                ],
                elements: vec![
                    LadderElement::ContactNc {
                        id: "c_i1_stop".into(),
                        address: Address::discrete(1),
                    },
                    LadderElement::Coil {
                        id: "coil_q0".into(),
                        address: Address::coil(0),
                    },
                ],
            },
            Rung {
                id: "rung_1".into(),
                comment: "TON 2000ms when Q0 → Q1".into(),
                enabled: true,
                or_branches: vec![],
                elements: vec![
                    LadderElement::ContactNo {
                        id: "c_q0_ton".into(),
                        address: Address::coil(0),
                    },
                    LadderElement::Ton {
                        id: "ton_0".into(),
                        preset_ms: 2000,
                        timer_index: 0,
                        done_address: Some(Address::coil(1)),
                    },
                ],
            },
            Rung {
                id: "rung_2".into(),
                comment: "CTU on I2, preset 5 → Q2; reset I3".into(),
                enabled: true,
                or_branches: vec![],
                elements: vec![
                    LadderElement::ContactNo {
                        id: "c_i2".into(),
                        address: Address::discrete(2),
                    },
                    LadderElement::Ctu {
                        id: "ctu_0".into(),
                        preset: 5,
                        counter_index: 10,
                        done_address: Some(Address::coil(2)),
                        reset_address: Some(Address::discrete(3)),
                    },
                ],
            },
            Rung {
                id: "rung_3".into(),
                // R40+ user data (T/C status lives at R2048+ / R3072+)
                comment: "If R40 >= R41 then MOVE R40→R42 and Q3".into(),
                enabled: true,
                or_branches: vec![],
                elements: vec![
                    LadderElement::Compare {
                        id: "cmp_ge".into(),
                        op: CmpOp::Ge,
                        a: Address::holding(40),
                        b: Address::holding(41),
                        data_type: NumType::Word,
                    },
                    LadderElement::Move {
                        id: "mov_0".into(),
                        source: Address::holding(40),
                        dest: Address::holding(42),
                        data_type: NumType::Word,
                    },
                    LadderElement::Coil {
                        id: "coil_q3".into(),
                        address: Address::coil(3),
                    },
                ],
            },
        ],
        metadata: {
            let mut m = BTreeMap::new();
            m.insert("author".into(), "system".into());
            m.insert("standard".into(), "IEC 61131-3 LAD subset".into());
            m.insert("features".into(), "or,rto,ctd,move,compare".into());
            m
        },
    }
}
