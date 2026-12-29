//! Addresses as text, in both notations.

use super::*;

// ---------------------------------------------------------------------------
// Addresses
// ---------------------------------------------------------------------------

/// `I0`, `Q1`, `M2`, `R10`, `R1.5`, `MR3`, `IW4`, the done bits `T0` and `C1` and
/// the current values `TV0` and `CV1`.
///
/// With `%` it is the notation of Siemens, see `siemens`: `IW4` is input register 4,
/// but `%IW4` is the word at byte 4.
pub fn parse_address(text: &str) -> Option<Address> {
    match text.strip_prefix('%') {
        Some(bare) => parse_siemens(text).or_else(|| parse_own(bare)),
        // The names of the instance DBs are the same in both notations.
        None if text
            .get(..4)
            .is_some_and(|p| p.eq_ignore_ascii_case("IEC_")) =>
        {
            parse_siemens(text)
        }
        None => parse_own(text),
    }
}

fn parse_own(text: &str) -> Option<Address> {
    let digits = text.find(|c: char| c.is_ascii_digit())?;
    let (prefix, rest) = text.split_at(digits);
    let (index, bit) = match rest.split_once('.') {
        Some((index, bit)) => (index, Some(number(bit).filter(|b| *b <= 15)?)),
        None => (rest, None),
    };
    let index = u16::try_from(number(index)?).ok()?;
    let block = |base: u16, count: usize, done: u16| {
        let known = usize::from(index) < count && bit.is_none();
        known.then(|| Address::holding(base + 2 * index + done))
    };
    let area = match prefix.to_ascii_uppercase().as_str() {
        "I" => MemArea::Discrete,
        "Q" => MemArea::Coil,
        "M" => MemArea::MemoryBit,
        "R" => MemArea::Holding,
        "MR" => MemArea::MemoryWord,
        "IW" => MemArea::InputReg,
        "T" => return block(TIMER_HR_BASE, TIMER_INSTANCE_COUNT, 1),
        "TV" => return block(TIMER_HR_BASE, TIMER_INSTANCE_COUNT, 0),
        "C" => return block(COUNTER_HR_BASE, COUNTER_INSTANCE_COUNT, 1),
        "CV" => return block(COUNTER_HR_BASE, COUNTER_INSTANCE_COUNT, 0),
        _ => return None,
    };
    if bit.is_some() && is_bit_area(area) {
        return None;
    }
    Some(Address {
        area,
        index,
        bit: bit.and_then(|b| u8::try_from(b).ok()),
        high: None,
    })
}

/// Digits only: `parse` alone would take `+5`.
pub(super) fn number(text: &str) -> Option<u32> {
    if text.is_empty() || text.len() > 10 || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

pub fn is_bit_area(area: MemArea) -> bool {
    matches!(area, MemArea::Coil | MemArea::Discrete | MemArea::MemoryBit)
}

pub fn format_address(a: &Address) -> String {
    let prefix = match a.area {
        MemArea::Discrete => "I",
        MemArea::Coil => "Q",
        MemArea::MemoryBit => "M",
        MemArea::MemoryWord => "MR",
        MemArea::InputReg => "IW",
        MemArea::Constant => "",
        MemArea::Holding => {
            if a.bit.is_none() {
                for (base, count, value, done) in [
                    (TIMER_HR_BASE, TIMER_INSTANCE_COUNT, "TV", "T"),
                    (COUNTER_HR_BASE, COUNTER_INSTANCE_COUNT, "CV", "C"),
                ] {
                    if let Some(at) = a.index.checked_sub(base) {
                        if usize::from(at / 2) < count {
                            let name = if at % 2 == 0 { value } else { done };
                            return format!("{name}{}", at / 2);
                        }
                    }
                }
            }
            "R"
        }
    };
    match a.bit.filter(|_| !is_bit_area(a.area)) {
        Some(bit) => format!("{prefix}{}.{bit}", a.index),
        None => format!("{prefix}{}", a.index),
    }
}

/// Whether a tag can have this name: a word of the notation that is neither an
/// address nor one of its own words.
pub fn is_tag_name(name: &str) -> bool {
    // Latin letters with their accents only: a Cyrillic `M0` or an invisible letter
    // would look like something else to the person who reviews a program.
    let letter = |c: char| {
        c == '_'
            || c.is_ascii_alphabetic()
            || matches!(c, '\u{C0}'..='\u{17F}' if !matches!(c, '×' | '÷'))
    };
    let mut chars = name.chars();
    chars.next().is_some_and(letter)
        && chars.all(|c| letter(c) || c.is_ascii_digit())
        && parse_address(name).is_none()
        && !RESERVED.contains(&name.to_uppercase().as_str())
}
