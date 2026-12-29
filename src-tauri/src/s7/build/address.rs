//! Absolute addresses.

use super::*;

pub(super) fn paste(bytes: &mut [u8], bit: u32, from: &[u8]) {
    let at = (bit / 8) as usize;
    if from.len() == 1 && !bit.is_multiple_of(8) {
        return;
    }
    if let Some(to) = bytes.get_mut(at..at + from.len()) {
        to.copy_from_slice(from);
    }
}

/// Room for a variable behind those before; gives where it begins.
pub fn room(bits: &mut u32, info: &types::Info) -> u32 {
    let step = match (&info.ty, info.bits) {
        (Ty::El(_), n @ (1 | 8)) => n,
        _ => 16,
    };
    let at = bits.div_ceil(step) * step;
    *bits = at.saturating_add(info.bits);
    at
}

pub enum Address {
    Bits {
        area: u32,
        bit: u32,
        elem: Elem,
    },
    Db {
        number: Option<u32>,
        bit: u32,
        elem: Elem,
    },
    Local {
        bit: u32,
        elem: Elem,
    },
    Timer(u32),
    Counter(u32),
}

/// `%I0.1`, `MW20`, `%DB5.DBX0.1`, `T5`
pub fn address(text: &str) -> Option<Address> {
    let text = text
        .trim()
        .trim_start_matches('%')
        .trim_end_matches(":P")
        .to_ascii_uppercase();
    let cut = |t: &str| -> Option<(Elem, u32)> {
        let digits = t.find(|c: char| c.is_ascii_digit())?;
        let (kind, n) = t.split_at(digits);
        let elem = match kind {
            "" | "X" => Elem::Bool,
            "B" => Elem::Byte,
            "W" => Elem::Word,
            "D" => Elem::DWord,
            "L" => Elem::LWord,
            _ => return None,
        };
        let (byte, bit) = match n.split_once('.') {
            Some((byte, bit)) => (byte.parse::<u32>().ok()?, bit.parse::<u32>().ok()?),
            None => (n.parse().ok()?, 0),
        };
        (bit < 8 && byte < 1 << 24).then_some((elem, byte * 8 + bit))
    };
    if let Some(rest) = text.strip_prefix("DB") {
        let (number, rest) = match rest.split_once(".DB") {
            Some((n, rest)) => (Some(n.parse().ok()?), rest),
            None => (None, rest),
        };
        let (elem, bit) = cut(rest)?;
        return Some(Address::Db { number, bit, elem });
    }
    let (area, rest) = text.split_at_checked(1)?;
    let area = match area {
        "I" | "E" => INPUTS,
        "Q" | "A" => OUTPUTS,
        "M" => MARKERS,
        "L" => {
            let (elem, bit) = cut(rest)?;
            return Some(Address::Local { bit, elem });
        }
        "T" => return Some(Address::Timer(rest.parse().ok()?)),
        "C" | "Z" => return Some(Address::Counter(rest.parse().ok()?)),
        _ => return None,
    };
    let (elem, bit) = cut(rest)?;
    Some(Address::Bits { area, bit, elem })
}
