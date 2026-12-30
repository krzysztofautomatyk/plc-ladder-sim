//! Random programs never panic and survive the export.

use super::*;

// --- Deterministic property/fuzz sweep ---------------------------------
// The compiler must NEVER panic on any well-typed AST and every successful
// compile must produce a 64-hex hash and survive a bytecode round-trip.

fn lcg(state: &mut u64) -> u64 {
    *state = state
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    *state
}

fn rand_addr(r: &mut u64) -> Address {
    let area = match lcg(r) % 6 {
        0 => MemArea::Coil,
        1 => MemArea::Discrete,
        2 => MemArea::Holding,
        3 => MemArea::InputReg,
        4 => MemArea::MemoryBit,
        _ => MemArea::MemoryWord,
    };
    let index = (lcg(r) % 5000) as u16; // deliberately includes out-of-range
    let bit = if lcg(r).is_multiple_of(2) {
        Some((lcg(r) % 16) as u8)
    } else {
        None
    };
    Address {
        area,
        index,
        bit,
        high: None,
    }
}

/// An address that a program may write.
fn rand_target(r: &mut u64) -> Address {
    loop {
        let a = rand_addr(r);
        let input = matches!(a.area, MemArea::Discrete | MemArea::InputReg);
        let block = a.area == MemArea::Holding && crate::plc::memory::BLOCK_BANK.contains(&a.index);
        if !input && !block {
            return a;
        }
    }
}

/// Operand of MOVE, MATH or CMP, where a bit number is a compile error.
fn rand_word_addr(r: &mut u64) -> Address {
    Address {
        bit: None,
        ..rand_addr(r)
    }
}

fn maybe_addr(r: &mut u64) -> Option<Address> {
    if lcg(r).is_multiple_of(2) {
        Some(rand_addr(r))
    } else {
        None
    }
}

/// `number`, or the next one that no element of the program has taken.
fn free_number(used: &mut BTreeSet<u16>, mut number: u16) -> u16 {
    while !used.insert(number) {
        number = number.wrapping_add(1);
    }
    number
}

/// `timers` and `counters` hold the instance numbers of the program.
fn rand_element(
    r: &mut u64,
    timers: &mut BTreeSet<u16>,
    counters: &mut BTreeSet<u16>,
) -> LadderElement {
    let id = format!("e{}", lcg(r) % 100_000);
    match lcg(r) % 13 {
        0 => LadderElement::ContactNo {
            id,
            address: rand_addr(r),
        },
        1 => LadderElement::ContactNc {
            id,
            address: rand_addr(r),
        },
        2 => LadderElement::ContactRising {
            id,
            address: rand_addr(r),
        },
        3 => LadderElement::ContactFalling {
            id,
            address: rand_addr(r),
        },
        4 => LadderElement::Coil {
            id,
            address: rand_target(r),
        },
        5 => LadderElement::CoilSet {
            id,
            address: rand_target(r),
        },
        6 => LadderElement::Ton {
            id,
            preset_ms: (lcg(r) % 5000) as u32,
            timer_index: free_number(timers, (lcg(r) % 60) as u16),
            done_address: lcg(r).is_multiple_of(2).then(|| rand_target(r)),
        },
        7 => LadderElement::Ctu {
            id,
            preset: (lcg(r) % 100) as u16,
            counter_index: free_number(counters, (lcg(r) % 60) as u16),
            done_address: lcg(r).is_multiple_of(2).then(|| rand_target(r)),
            reset_address: maybe_addr(r),
        },
        8 => LadderElement::Math {
            id,
            op: match lcg(r) % 4 {
                0 => MathOp::Add,
                1 => MathOp::Sub,
                2 => MathOp::Mul,
                _ => MathOp::Div,
            },
            a: rand_word_addr(r),
            b: rand_word_addr(r),
            dest: Address {
                bit: None,
                ..rand_target(r)
            },
            data_type: NumType::Word,
        },
        9 => LadderElement::Move {
            id,
            source: rand_word_addr(r),
            dest: Address {
                bit: None,
                ..rand_target(r)
            },
            data_type: NumType::Word,
        },
        10 => LadderElement::Compare {
            id,
            op: CmpOp::Ge,
            a: rand_word_addr(r),
            b: rand_word_addr(r),
            data_type: NumType::Word,
        },
        11 => LadderElement::Wire { id },
        _ => LadderElement::CoilReset {
            id,
            address: rand_target(r),
        },
    }
}

#[test]
fn fuzz_random_programs_never_panic_and_roundtrip() {
    let mut r: u64 = 0x9E3779B97F4A7C15;
    let mut all = Sha256::new();
    for i in 0..500 {
        let n = 1 + (lcg(&mut r) % 6) as usize;
        let (mut timers, mut counters) = (BTreeSet::new(), BTreeSet::new());
        let elements: Vec<LadderElement> = (0..n)
            .map(|_| rand_element(&mut r, &mut timers, &mut counters))
            .collect();
        // The generator builds only valid programs, so a rejected one is
        // a bug and must not be skipped. Rejections have their own tests.
        let c =
            compile(single_rung(elements)).unwrap_or_else(|e| panic!("program {i} rejected: {e}"));
        assert_eq!(c.hash.len(), 64);
        let bytes = export_bytecode(&c).unwrap();
        let c2 = import_bytecode(&bytes).unwrap();
        assert_eq!(c.instructions, c2.instructions);
        all.update(&bytes);
        // A file that is cut off anywhere is refused, and nothing else happens.
        let cut = i * 37 % bytes.len();
        assert!(import_bytecode(&bytes[..cut]).is_err());
    }
    // Written down when `bincode` 1.3.3 still made these bytes: files of users and the hashes of
    // their programs depend on them.
    let known = "2e64cb5fa6b6a471f792e72e69291896a0a0573f042f952d5d6cfb3572da36ef";
    assert_eq!(hex::encode(all.finalize()), known);
    let demo = compile(demo_program()).unwrap();
    let known = "bfba235db3ff1b49d5a31a66187a3aed95720d13a71e1e9675aab08c9dbc9ac0";
    assert_eq!(demo.hash, known);
}

#[test]
fn a_length_in_a_file_is_not_believed() {
    // A name of 2^63 letters.
    assert!(import_bytecode(&(1u64 << 63).to_le_bytes()).is_err());
    let list = [&u64::MAX.to_le_bytes()[..], &[1, 2, 3]].concat();
    assert!(binary::read::<Vec<u64>>(&list).is_err());
    assert!(binary::read::<bool>(&[2]).is_err());
}
