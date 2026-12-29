//! Timers and counters of the system.

/// Instructions with an instance that the simulator really runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum System {
    Ton,
    Tof,
    Tp,
    Tonr,
    Ctu,
    Ctd,
    Ctud,
    Rise,
    Fall,
    Estop,
    Feedback,
    Door,
    TwoHand,
    TwoOfTwo,
    Confirm,
    Nothing,
}

/// What is asked of an old counter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Count {
    Set,
    Up,
    Down,
    Reset,
}
impl System {
    const ALL: [(&'static str, System); 17] = [
        ("TON", System::Ton),
        ("TOF", System::Tof),
        ("TP", System::Tp),
        ("TONR", System::Tonr),
        ("CTU", System::Ctu),
        ("CTD", System::Ctd),
        ("CTUD", System::Ctud),
        ("R_TRIG", System::Rise),
        ("F_TRIG", System::Fall),
        ("ESTOP1", System::Estop),
        ("FDBACK", System::Feedback),
        ("SFDOOR", System::Door),
        ("TWO_HAND", System::TwoHand),
        ("TWO_H_EN", System::TwoHand),
        ("ACK_OP", System::Confirm),
        ("EV1oo2DI", System::TwoOfTwo),
        ("ACK_GL", System::Nothing),
    ];

    pub fn by_name(name: &str) -> Option<System> {
        Self::ALL
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, s)| *s)
    }

    pub fn is_timer(self) -> bool {
        matches!(self, Self::Ton | Self::Tof | Self::Tp | Self::Tonr)
    }

    pub(super) fn by_number(n: i64) -> Option<System> {
        Self::ALL.iter().map(|(_, s)| *s).find(|s| *s as i64 == n)
    }
}
