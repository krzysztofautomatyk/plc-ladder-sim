//! One number belongs to one timer or counter.

use super::*;

/// Programs with both elements, one for every place the pair can be in.
/// Each comes with the network numbers of the first and second element.
/// Network 1 is always disabled.
fn placements(a: LadderElement, b: LadderElement) -> Vec<(LadderProgram, usize, usize)> {
    let group = |id: &str, branches| LadderElement::ParallelGroup {
        id: id.into(),
        branches,
    };
    let program = |first: Vec<LadderElement>, last: Rung| {
        let mut off = network("off", vec![input("off")]);
        off.enabled = false;
        networks(vec![
            network("r0", first),
            off,
            network("r2", vec![input("plain")]),
            last,
        ])
    };

    let same_network = program(vec![input("x")], network("r3", vec![a.clone(), b.clone()]));
    let two_networks = program(vec![a.clone()], network("r3", vec![b.clone()]));
    let mut or_branch = network("r3", vec![input("y")]);
    or_branch.or_branches = vec![vec![input("z")], vec![b.clone()]];
    let nested_group = network(
        "r3",
        vec![group(
            "outer",
            vec![
                vec![input("u")],
                vec![group("inner", vec![vec![input("v")], vec![b]])],
            ],
        )],
    );

    vec![
        (same_network, 3, 3),
        (two_networks, 0, 3),
        (program(vec![a.clone()], or_branch), 0, 3),
        (program(vec![a], nested_group), 0, 3),
    ]
}

#[test]
fn duplicate_timer_instance_is_rejected() {
    for (first, second) in [("ton", "ton"), ("ton", "tof"), ("tof", "rto")] {
        let a = timer(first, "ton_a", 0);
        let b = timer(second, "ton_b", 0);
        for (program, first_network, network) in placements(a, b) {
            assert_eq!(
                compile_error(program),
                format!(
                    "timer T0 used twice: network {network}, element ton_b \
                     (first: network {first_network}, element ton_a)"
                ),
                "{first} then {second}"
            );
        }
    }
}

#[test]
fn duplicate_counter_instance_is_rejected() {
    for (first, second) in [("ctu", "ctu"), ("ctu", "ctd")] {
        let a = counter(first, "ctu_a", 10);
        let b = counter(second, "ctu_b", 10);
        for (program, first_network, network) in placements(a, b) {
            assert_eq!(
                compile_error(program),
                format!(
                    "counter C10 used twice: network {network}, element ctu_b \
                     (first: network {first_network}, element ctu_a)"
                ),
                "{first} then {second}"
            );
        }
    }
}

#[test]
fn same_instance_number_for_timer_and_counter_compiles() {
    let program = single_rung(vec![timer("ton", "t", 0), counter("ctu", "c", 0)]);
    assert!(compile(program).is_ok());
}

#[test]
fn instance_in_disabled_network_is_ignored() {
    // Disabled before and after the enabled timer: neither takes T0.
    let mut before = network("r0", vec![timer("ton", "before", 0)]);
    before.enabled = false;
    let mut after = network("r2", vec![timer("ton", "after", 0)]);
    after.enabled = false;
    let program = networks(vec![
        before,
        network("r1", vec![timer("ton", "on", 0)]),
        after,
    ]);
    assert!(compile(program).is_ok());
}

/// The compiler does not check the range: a number past the pool is still
/// reported by the scan.
#[test]
fn instance_numbers_at_the_limit() {
    let twice = single_rung(vec![timer("ton", "a", 255), timer("ton", "b", 255)]);
    assert_eq!(
        compile_error(twice),
        "timer T255 used twice: network 0, element b (first: network 0, element a)"
    );

    let past = compile(single_rung(vec![timer("ton", "a", 256)])).unwrap();
    assert!(past.instructions.iter().any(|i| matches!(
        i,
        Instruction::Ton {
            timer_index: 256,
            ..
        }
    )));
}
