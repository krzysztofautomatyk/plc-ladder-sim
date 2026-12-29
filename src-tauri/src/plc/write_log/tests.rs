//! Tests of `write_log`.

use super::*;
use crate::plc::compiler::MemArea;

fn secs(start: Instant, seconds: u64) -> Instant {
    start + Duration::from_secs(seconds)
}

/// The event gets an entry of its own and no count is due.
fn first() -> Noted {
    Noted {
        counts: Vec::new(),
        first: true,
    }
}

/// The event is only counted.
fn counted() -> Noted {
    Noted::default()
}

fn written(tally: &mut Tally, now: Instant) -> Noted {
    tally.note(Kind::Written, 1, now)
}

#[test]
fn first_is_reported_and_the_rest_are_counted() {
    let mut tally = Tally::new(REPORT_PERIOD);
    let start = Instant::now();

    assert_eq!(written(&mut tally, start), first());
    for second in 1..=3 {
        assert_eq!(written(&mut tally, secs(start, second)), counted());
    }
}

#[test]
fn count_comes_once_a_minute_and_only_when_something_was_added() {
    let mut tally = Tally::new(REPORT_PERIOD);
    let start = Instant::now();
    for second in 0..=3 {
        written(&mut tally, secs(start, second));
    }

    assert_eq!(tally.tick(secs(start, 59)), []);
    assert_eq!(tally.tick(secs(start, 60)), [(Kind::Written, 3)]);
    assert_eq!(tally.tick(secs(start, 61)), []);

    written(&mut tally, secs(start, 70));
    written(&mut tally, secs(start, 80));
    assert_eq!(tally.tick(secs(start, 119)), []);
    assert_eq!(tally.tick(secs(start, 120)), [(Kind::Written, 2)]);

    // A write that finds the count due hands it over and is counted in the
    // next one.
    written(&mut tally, secs(start, 130));
    assert_eq!(
        written(&mut tally, secs(start, 185)),
        Noted {
            counts: vec![(Kind::Written, 1)],
            first: false,
        }
    );
    assert_eq!(tally.tick(secs(start, 245)), [(Kind::Written, 1)]);
}

#[test]
fn a_quiet_minute_ends_the_series() {
    let mut tally = Tally::new(REPORT_PERIOD);
    let start = Instant::now();

    assert_eq!(written(&mut tally, start), first());
    assert_eq!(written(&mut tally, secs(start, 60)), first());

    assert_eq!(written(&mut tally, secs(start, 61)), counted());
    assert_eq!(tally.tick(secs(start, 120)), [(Kind::Written, 1)]);
    // The minute right after a count.
    assert_eq!(tally.tick(secs(start, 180)), []);
    assert_eq!(written(&mut tally, secs(start, 181)), first());
}

#[test]
fn flush_gives_the_count_and_ends_the_series() {
    let mut tally = Tally::new(REPORT_PERIOD);
    let start = Instant::now();
    for second in 0..3 {
        written(&mut tally, secs(start, second));
    }

    assert_eq!(tally.flush(), [(Kind::Written, 2)]);
    assert_eq!(tally.flush(), []);
    assert_eq!(written(&mut tally, secs(start, 3)), first());
    assert_eq!(tally.flush(), []);
    assert_eq!(written(&mut tally, secs(start, 4)), first());
}

#[test]
fn continuous_writer_gets_at_most_one_entry_per_minute() {
    const WRITES: u64 = 60_000;
    let mut tally = Tally::new(REPORT_PERIOD);
    let start = Instant::now();
    let mut firsts = 0;
    let mut counts = Vec::new();

    // Every 10 ms for 10 minutes, with the clock of the server each second.
    for i in 0..WRITES {
        let now = start + Duration::from_millis(10 * i);
        if i % 100 == 0 {
            counts.extend(tally.tick(now).into_iter().map(|(_, n)| (now, n)));
        }
        let noted = written(&mut tally, now);
        firsts += u64::from(noted.first);
        counts.extend(noted.counts.into_iter().map(|(_, n)| (now, n)));
    }
    let left: u64 = tally.flush().into_iter().map(|(_, n)| n).sum();

    assert_eq!(firsts, 1);
    assert_eq!(counts.len(), 9);
    for pair in counts.windows(2) {
        assert!(pair[1].0 - pair[0].0 >= REPORT_PERIOD);
    }
    let reported: u64 = counts.iter().map(|(_, n)| n).sum();
    assert_eq!(firsts + reported + left, WRITES);
}

fn register(area: MemArea, index: u16, value: u16) -> Write {
    let target = ResolvedReg::Direct {
        area,
        index,
        write_protected: false,
    };
    Write::Register(target, value)
}

/// An acknowledged request.
fn done(
    function: &'static str,
    address: u16,
    quantity: usize,
    written: Vec<Write>,
    dropped: Vec<Target>,
) -> WriteReport {
    WriteReport {
        function,
        span: Some((address, quantity)),
        outcome: Outcome::Done { written, dropped },
    }
}

/// The detail of an accepted request that wrote every value it carried.
fn detail(function: &'static str, address: u16, written: Vec<Write>) -> String {
    written_detail(&done(function, address, written.len(), written, Vec::new()))
}

#[test]
fn written_values_are_listed_with_plc_addresses() {
    let r = |index, value| register(MemArea::Holding, index, value);
    assert_eq!(
        detail("FC06", 104, vec![r(100, 888)]),
        "FC06 addr=104 R100=888"
    );
    let coil = ResolvedBit::Direct {
        area: MemArea::Coil,
        index: 2,
        write_protected: false,
    };
    assert_eq!(
        detail("FC05", 2, vec![Write::Bit(coil, true)]),
        "FC05 addr=2 Q2=true"
    );
    assert_eq!(
        detail("FC16", 104, vec![r(100, 1), r(101, 2), r(102, 3)]),
        "FC16 addr=104 qty=3 R100=1 R101=2 R102=3"
    );
    // Bit to register: the 16 bits behind one register.
    let packed = ResolvedReg::FromBits {
        area: MemArea::MemoryBit,
        start: 0,
        write_protected: false,
    };
    assert_eq!(
        detail("FC06", 100, vec![Write::Register(packed, 255)]),
        "FC06 addr=100 M0..M15=255"
    );
    // Register to bit: one bit of a register.
    let extracted = ResolvedBit::FromWord {
        area: MemArea::Holding,
        word_index: 10,
        bit: 3,
        write_protected: false,
    };
    assert_eq!(
        detail("FC05", 104, vec![Write::Bit(extracted, true)]),
        "FC05 addr=104 R10.3=true"
    );

    let first_eight = "R0=0 R1=1 R2=2 R3=3 R4=4 R5=5 R6=6 R7=7";
    assert_eq!(
        detail("FC16", 0, (0..8).map(|i| r(i, i)).collect()),
        format!("FC16 addr=0 qty=8 {first_eight}")
    );
    assert_eq!(
        detail("FC16", 0, (0..12).map(|i| r(i, i)).collect()),
        format!("FC16 addr=0 qty=12 {first_eight} +4 more")
    );
    // Silent drop left one value out.
    let partly = done("FC16", 104, 3, vec![r(100, 1), r(102, 3)], Vec::new());
    assert_eq!(
        written_detail(&partly),
        "FC16 addr=104 qty=3 written=2 R100=1 R102=3"
    );
}

const KINDS: [Kind; 6] = [
    Kind::Written,
    Kind::WriteDisabled,
    Kind::Protected,
    Kind::Unmapped,
    Kind::Unsupported,
    Kind::SilentDrop,
];

#[test]
fn each_refusal_reason_has_its_own_series() {
    let mut tally = Tally::new(REPORT_PERIOD);
    let start = Instant::now();
    let mut firsts = Vec::new();
    let mut counts = Vec::new();

    // The six kinds in turn, one event each 10 ms for 10 minutes.
    for i in 0..60_000u64 {
        let now = start + Duration::from_millis(10 * i);
        if i % 100 == 0 {
            counts.extend(tally.tick(now).into_iter().map(|c| (now, c)));
        }
        let kind = KINDS[(i % 6) as usize];
        let noted = tally.note(kind, 1, now);
        if noted.first {
            firsts.push(kind);
        }
        counts.extend(noted.counts.into_iter().map(|c| (now, c)));
    }
    let left = tally.flush();

    assert_eq!(firsts, KINDS);
    for kind in KINDS {
        let of_kind: Vec<_> = counts.iter().filter(|(_, c)| c.0 == kind).collect();
        assert!((1..=10).contains(&of_kind.len()), "{kind:?}");
        for pair in of_kind.windows(2) {
            assert!(pair[1].0 - pair[0].0 >= REPORT_PERIOD, "{kind:?}");
        }
        let reported: u64 = of_kind.iter().map(|(_, c)| c.1).sum();
        let waiting: u64 = left.iter().filter(|c| c.0 == kind).map(|c| c.1).sum();
        assert_eq!(1 + reported + waiting, 10_000, "{kind:?}");
    }

    // A quiet minute ends only the series that had nothing to count.
    let mut tally = Tally::new(REPORT_PERIOD);
    tally.note(Kind::WriteDisabled, 1, start);
    tally.note(Kind::Protected, 1, start);
    tally.note(Kind::Protected, 1, secs(start, 1));
    assert_eq!(tally.tick(secs(start, 60)), [(Kind::Protected, 1)]);
    assert_eq!(tally.note(Kind::WriteDisabled, 1, secs(start, 61)), first());
    assert_eq!(tally.note(Kind::Protected, 1, secs(start, 61)), counted());
}

fn refused(function: &'static str, span: Option<(u16, usize)>, kind: Kind) -> WriteReport {
    WriteReport {
        function,
        span,
        outcome: Outcome::Refused(kind),
    }
}

#[test]
fn refusals_name_the_reason_and_the_request() {
    let entry = |function, span, kind| first_entry(&refused(function, span, kind), kind);
    let refusal = |detail: &str| ("MODBUS_WRITE_REFUSED", detail.to_string());

    assert_eq!(
        entry("FC06", Some((0, 1)), Kind::WriteDisabled),
        refusal("reason=write_disabled FC06 addr=0 qty=1")
    );
    assert_eq!(
        entry("FC05", Some((2, 1)), Kind::Protected),
        refusal("reason=protected FC05 addr=2 qty=1")
    );
    assert_eq!(
        entry("FC16", Some((104, 7)), Kind::Unmapped),
        refusal("reason=unmapped FC16 addr=104 qty=7")
    );
    assert_eq!(
        entry("FC22", Some((4, 1)), Kind::Unsupported),
        refusal("reason=unsupported FC22 addr=4 qty=1")
    );
    assert_eq!(
        entry("FC23", Some((14, 3)), Kind::Unsupported),
        refusal("reason=unsupported FC23 addr=14 qty=3")
    );
    assert_eq!(
        entry("FC21", None, Kind::Unsupported),
        refusal("reason=unsupported FC21")
    );

    let left_out = |index| {
        Target::Register(ResolvedReg::Direct {
            area: MemArea::Holding,
            index,
            write_protected: true,
        })
    };
    let dropped = done("FC16", 104, 4, Vec::new(), vec![left_out(103)]);
    assert_eq!(
        first_entry(&dropped, Kind::SilentDrop),
        refusal("reason=silent_drop FC16 addr=104 qty=4 values=1 R103")
    );
    let many = done("FC16", 0, 12, Vec::new(), (0..12).map(left_out).collect());
    assert_eq!(
        first_entry(&many, Kind::SilentDrop),
        refusal(
            "reason=silent_drop FC16 addr=0 qty=12 values=12 \
             R0 R1 R2 R3 R4 R5 R6 R7 +4 more"
        )
    );

    assert_eq!(
        count_entry(Kind::Written, 118),
        ("MODBUS_WRITE_COUNT", "requests=118".to_string())
    );
    let count = |detail: &str| ("MODBUS_WRITE_REFUSED_COUNT", detail.to_string());
    assert_eq!(
        count_entry(Kind::WriteDisabled, 240),
        count("reason=write_disabled requests=240")
    );
    assert_eq!(
        count_entry(Kind::SilentDrop, 3),
        count("reason=silent_drop values=3")
    );
}
