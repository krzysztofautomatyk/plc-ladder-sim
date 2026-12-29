//! The map of the water tank as documented.

use super::*;

// ─── Water Tank contract: the shipped map, through the request handler ───

const WATER_TANK_RW: [(u16, u16); 6] = [
    (104, 100),
    (105, 101),
    (106, 102),
    (108, 105),
    (109, 106),
    (110, 107),
];

#[test]
fn water_tank_fc06_reaches_only_the_six_rw_registers() {
    let (memory, map) = water_tank();
    let mut accepted = Vec::new();
    for addr in 0..=u16::MAX {
        match handle_request(&memory, &map, Request::WriteSingleRegister(addr, addr)) {
            Ok(_) => accepted.push(addr),
            Err(e) => assert_eq!(e, ExceptionCode::IllegalDataAddress, "HR{addr}"),
        }
    }
    assert_eq!(accepted, WATER_TANK_RW.map(|(addr, _)| addr));

    let image = memory.snapshot();
    for (index, value) in image.holding_registers.iter().enumerate() {
        let expected = WATER_TANK_RW
            .iter()
            .find(|(_, r)| usize::from(*r) == index)
            .map_or(0, |(addr, _)| *addr);
        assert_eq!(*value, expected, "R{index}");
    }
}

#[test]
fn water_tank_fc05_writes_no_coil() {
    let (memory, map) = water_tank();
    let seeded = |q: u16| q.is_multiple_of(2);
    for q in 0..16u16 {
        memory.set_coil(q, seeded(q)).unwrap();
    }
    for addr in 0..=u16::MAX {
        assert_eq!(
            handle_request(&memory, &map, Request::WriteSingleCoil(addr, !seeded(addr)))
                .unwrap_err(),
            ExceptionCode::IllegalDataAddress,
            "coil {addr}"
        );
    }
    for q in 0..16u16 {
        assert_eq!(memory.get_coil(q).unwrap(), seeded(q), "Q{q}");
    }
}

#[test]
fn water_tank_fc16_cannot_span_a_read_only_register() {
    let (memory, map) = water_tank();
    seed_holdings(&memory, &[(100, 500)]);
    assert_eq!(
        fc16(&memory, &map, 104, &[1, 2, 3, 4, 5, 6, 7]).unwrap_err(),
        ExceptionCode::IllegalDataAddress
    );
    assert_holdings(&memory, &[(100, 500)]);

    fc16(&memory, &map, 104, &[1, 2, 3]).unwrap();
    fc16(&memory, &map, 108, &[5, 6, 7]).unwrap();
    assert_holdings(
        &memory,
        &[(100, 1), (101, 2), (102, 3), (105, 5), (106, 6), (107, 7)],
    );
}

#[test]
fn water_tank_documented_reads_return_the_image() {
    let (memory, map) = water_tank();
    for bit in 0..16u16 {
        memory.set_discrete(bit, bit % 2 == 0).unwrap();
        memory.set_coil(bit, bit % 3 == 0).unwrap();
        memory.set_memory_bit(bit, bit < 4).unwrap();
        memory.set_memory_bit(16 + bit, bit >= 12).unwrap();
    }
    // HR104…121 in order.
    let process: [u16; 18] = [
        100, 101, 102, 103, 105, 106, 107, 112, 113, 114, 120, 121, 122, 123, 124, 125, 126, 127,
    ];
    for r in process {
        memory.set_holding(r, 1000 + r).unwrap();
    }
    for i in 0..8u16 {
        memory.set_input_reg(i, 200 + i).unwrap();
    }

    let mut holdings = vec![0x5555, 0x9249, 0x000F, 0xF000];
    holdings.extend(process.map(|r| 1000 + r));
    match handle_request(&memory, &map, Request::ReadHoldingRegisters(100, 22)).unwrap() {
        Response::ReadHoldingRegisters(regs) => assert_eq!(regs, holdings),
        other => panic!("unexpected {other:?}"),
    }
    match handle_request(&memory, &map, Request::ReadCoils(0, 16)).unwrap() {
        Response::ReadCoils(bits) => {
            assert_eq!(bits, (0..16).map(|b| b % 3 == 0).collect::<Vec<_>>())
        }
        other => panic!("unexpected {other:?}"),
    }
    match handle_request(&memory, &map, Request::ReadDiscreteInputs(0, 16)).unwrap() {
        Response::ReadDiscreteInputs(bits) => {
            assert_eq!(bits, (0..16).map(|b| b % 2 == 0).collect::<Vec<_>>())
        }
        other => panic!("unexpected {other:?}"),
    }
    match handle_request(&memory, &map, Request::ReadInputRegisters(0, 8)).unwrap() {
        Response::ReadInputRegisters(regs) => {
            assert_eq!(regs, (200..208).collect::<Vec<u16>>())
        }
        other => panic!("unexpected {other:?}"),
    }
}

#[test]
fn water_tank_reads_outside_the_map_are_rejected() {
    let (memory, map) = water_tank();
    for req in [
        Request::ReadHoldingRegisters(122, 1),
        Request::ReadHoldingRegisters(2048, 1),
        Request::ReadHoldingRegisters(100, 23),
        Request::ReadCoils(16, 1),
        Request::ReadDiscreteInputs(16, 1),
        Request::ReadInputRegisters(8, 1),
    ] {
        let summary = describe_request(&req);
        assert_eq!(
            handle_request(&memory, &map, req).unwrap_err(),
            ExceptionCode::IllegalDataAddress,
            "{summary}"
        );
    }
}
