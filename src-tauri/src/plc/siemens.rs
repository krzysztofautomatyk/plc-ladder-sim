//! Addresses as Siemens writes them, over the same process image.
//!
//! | Siemens | here |
//! |---|---|
//! | `%I0.3`, `%Q1.0`, `%M10.5` | bit `byte * 8 + bit` of I, Q or M |
//! | `%IW64` | input register 32 |
//! | `%MW10` | internal register 5 |
//! | `%QW64` | internal register `QW_BASE + 32` |
//! | `%DB1.DBW4`, `%DB1.DBX4.0` | data register 2, or a bit of it |
//! | `IEC_Timer_0_DB.Q`, `.ET` | done bit and elapsed time of timer 0 |
//! | `IEC_Counter_0_DB.QU`, `.CV` | done bit and count of counter 0 |
//!
//! The image keeps bits and words apart, but on a real S7 `%M10.0` is a part of
//! `%MW10`. `tia::export` refuses a program that relies on such an overlap.
//! `src/features/ladder/lib/siemensAddress.ts` is the counterpart in the window.

use super::compiler::{Address, MemArea};
use super::memory::{COUNTER_HR_BASE, TIMER_HR_BASE};

/// First internal register that stands for the output words `%QW`.
pub const QW_BASE: u16 = 2048;
/// Data registers of the user, `%DB1.DBW0` to `%DB1.DBW4094`.
const DATA_WORDS: u32 = 2048;
/// Bytes that the bits of I, Q and M take.
const BIT_BYTES: u32 = 512;
const BANK: u16 = 512;

fn address(area: MemArea, index: u32, bit: Option<u8>) -> Option<Address> {
    let index = u16::try_from(index).ok()?;
    Some(Address {
        area,
        index,
        bit,
        high: None,
    })
}

/// Digits only: `parse` alone would take `+5`.
fn number(text: &str) -> Option<u32> {
    let digits = (1..=5).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_digit());
    digits.then(|| text.parse().ok()).flatten()
}

/// Index of a word from its byte. An odd byte would share memory with two words.
fn word(byte: &str, limit: u32) -> Option<u32> {
    let byte = number(byte)?;
    (byte % 2 == 0 && byte / 2 < limit).then_some(byte / 2)
}

/// `4` or `4.X3`: the byte of a word and a bit of it.
fn sliced(text: &str) -> Option<(&str, Option<u8>)> {
    let Some((byte, slice)) = text.split_once('.') else {
        return Some((text, None));
    };
    let slice = slice.strip_prefix('%').unwrap_or(slice);
    let bit = number(slice.strip_prefix('X')?).filter(|b| *b < 16)?;
    Some((byte, u8::try_from(bit).ok()))
}

/// Text in the notation of Siemens; the `%` and the quotes may be left out.
pub fn parse_siemens(text: &str) -> Option<Address> {
    let text = text.trim().to_ascii_uppercase().replace('"', "");
    let text = text.strip_prefix('%').unwrap_or(&text);
    if let Some(rest) = text.strip_prefix("DB1.DB") {
        if let Some(rest) = rest.strip_prefix('W') {
            let (byte, bit) = sliced(rest)?;
            return address(MemArea::Holding, word(byte, DATA_WORDS)?, bit);
        }
        // The first byte of a word is its high one.
        let (byte, bit) = rest.strip_prefix('X')?.split_once('.')?;
        let (byte, bit) = (number(byte)?, number(bit).filter(|b| *b < 8)?);
        let bit = bit + if byte % 2 == 0 { 8 } else { 0 };
        let index = Some(byte / 2).filter(|i| *i < DATA_WORDS)?;
        return address(MemArea::Holding, index, u8::try_from(bit).ok());
    }
    for (prefix, base, fields) in [
        ("IEC_TIMER_", TIMER_HR_BASE, [("Q", 1), ("Q", 1), ("ET", 0)]),
        (
            "IEC_COUNTER_",
            COUNTER_HR_BASE,
            [("QU", 1), ("QD", 1), ("CV", 0)],
        ),
    ] {
        let Some(rest) = text.strip_prefix(prefix) else {
            continue;
        };
        let (instance, field) = rest.split_once("_DB.")?;
        let instance = number(instance).filter(|n| *n < u32::from(BANK / 2))?;
        let offset = fields.iter().find(|(name, _)| *name == field)?.1;
        return address(
            MemArea::Holding,
            u32::from(base) + 2 * instance + offset,
            None,
        );
    }
    for (prefix, area, limit, base) in [
        ("IW", MemArea::InputReg, 1024, 0),
        ("QW", MemArea::MemoryWord, 2048, u32::from(QW_BASE)),
        ("MW", MemArea::MemoryWord, u32::from(QW_BASE), 0),
    ] {
        if let Some(rest) = text.strip_prefix(prefix) {
            let (byte, bit) = sliced(rest)?;
            return address(area, base + word(byte, limit)?, bit);
        }
    }
    for (prefix, area) in [
        ("I", MemArea::Discrete),
        ("Q", MemArea::Coil),
        ("M", MemArea::MemoryBit),
    ] {
        if let Some(rest) = text.strip_prefix(prefix) {
            let (byte, bit) = rest.split_once('.')?;
            let byte = number(byte).filter(|b| *b < BIT_BYTES)?;
            let bit = number(bit).filter(|b| *b < 8)?;
            return address(area, byte * 8 + bit, None);
        }
    }
    None
}

pub fn format_siemens(a: &Address) -> String {
    let index = u32::from(a.index);
    let slice = a.bit.map_or(String::new(), |bit| format!(".X{bit}"));
    let bits = |prefix| format!("%{prefix}{}.{}", index / 8, index % 8);
    match a.area {
        MemArea::Discrete => bits("I"),
        MemArea::Coil => bits("Q"),
        MemArea::MemoryBit => bits("M"),
        MemArea::InputReg => format!("%IW{}{slice}", 2 * index),
        MemArea::MemoryWord if a.index >= QW_BASE => {
            format!("%QW{}{slice}", 2 * (index - u32::from(QW_BASE)))
        }
        MemArea::MemoryWord => format!("%MW{}{slice}", 2 * index),
        MemArea::Constant => index.to_string(),
        MemArea::Holding => match (a.bit, instance_of(a)) {
            (None, Some((true, n, done))) => {
                format!("IEC_Timer_{n}_DB.{}", if done { "Q" } else { "ET" })
            }
            (None, Some((false, n, done))) => {
                format!("IEC_Counter_{n}_DB.{}", if done { "QU" } else { "CV" })
            }
            (None, None) => format!("%DB1.DBW{}", 2 * index),
            (Some(bit), _) => format!("%DB1.DBX{}.{}", 2 * index + u32::from(bit < 8), bit % 8),
        },
    }
}

/// A 32-bit number whose upper word is this register, for example `%MD10`.
pub fn format_double(a: &Address) -> String {
    let index = u32::from(a.index);
    match a.area {
        MemArea::InputReg => format!("%ID{}", 2 * index),
        MemArea::MemoryWord if a.index >= QW_BASE => {
            format!("%QD{}", 2 * (index - u32::from(QW_BASE)))
        }
        MemArea::MemoryWord => format!("%MD{}", 2 * index),
        MemArea::Holding => format!("%DB1.DBD{}", 2 * index),
        _ => format_siemens(a),
    }
}

/// The register with the upper word of `%MD10`, `%ID4` or `%QD8`.
pub fn parse_double(text: &str) -> Option<Address> {
    let text = text.trim().to_ascii_uppercase();
    let (area, byte) = text.trim_start_matches('%').split_once('D')?;
    let upper = parse_siemens(&format!("%{area}W{byte}")).filter(|a| a.bit.is_none())?;
    let byte: u32 = byte.parse().ok()?;
    // The lower word has to be there as well.
    parse_siemens(&format!("%{area}W{}", byte + 2))?;
    ["I", "Q", "M"].contains(&area).then_some(upper)
}

/// The timer (`true`) or counter behind a register, its number, and whether the
/// register is the done bit.
pub fn instance_of(a: &Address) -> Option<(bool, u16, bool)> {
    let of = |base: u16| a.index.checked_sub(base).filter(|at| *at < BANK);
    if a.area != MemArea::Holding {
        return None;
    }
    let (timer, at) = match of(TIMER_HR_BASE) {
        Some(at) => (true, at),
        None => (false, of(COUNTER_HR_BASE)?),
    };
    Some((timer, at / 2, at % 2 == 1))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn every_area_is_read_back_as_written() {
        for (text, area, index, bit) in [
            ("%I0.0", MemArea::Discrete, 0, None),
            ("%I1.7", MemArea::Discrete, 15, None),
            ("%Q0.3", MemArea::Coil, 3, None),
            ("%M10.5", MemArea::MemoryBit, 85, None),
            ("%IW64", MemArea::InputReg, 32, None),
            ("%MW10", MemArea::MemoryWord, 5, None),
            ("%MW10.X3", MemArea::MemoryWord, 5, Some(3)),
            ("%QW64", MemArea::MemoryWord, 2080, None),
            ("%DB1.DBW4", MemArea::Holding, 2, None),
            ("%DB1.DBX4.0", MemArea::Holding, 2, Some(8)),
            ("%DB1.DBX5.0", MemArea::Holding, 2, Some(0)),
            ("IEC_Timer_3_DB.Q", MemArea::Holding, 2055, None),
            ("IEC_Timer_3_DB.ET", MemArea::Holding, 2054, None),
            ("IEC_Counter_0_DB.QU", MemArea::Holding, 3073, None),
            ("IEC_Counter_0_DB.CV", MemArea::Holding, 3072, None),
        ] {
            let a = parse_siemens(text).unwrap_or_else(|| panic!("{text}"));
            assert_eq!((a.area, a.index, a.bit), (area, index, bit), "{text}");
            assert_eq!(format_siemens(&a), text);
        }
    }

    #[test]
    fn a_double_word_is_named_by_its_upper_word() {
        for (text, area, index) in [
            ("%MD10", MemArea::MemoryWord, 5),
            ("%QD4", MemArea::MemoryWord, 2050),
            ("%ID64", MemArea::InputReg, 32),
        ] {
            let a = parse_double(text).unwrap_or_else(|| panic!("{text}"));
            assert_eq!((a.area, a.index), (area, index), "{text}");
            assert_eq!(format_double(&a), text);
        }
        for text in [
            "%MD11",
            "%MD4094",
            "%MW10",
            "%DB1.DBD4",
            "%MD10.X1",
            "%D4",
            "",
        ] {
            assert_eq!(parse_double(text), None, "{text}");
        }
    }

    #[test]
    fn what_no_s7_has_is_refused() {
        for text in [
            "I0",
            "%I0.8",
            "%M512.0",
            "%MW11",
            "%MW4096",
            "%MD10",
            "%DB2.DBW0",
            "%DB1.DBW1",
            "%DB1.DBX0.8",
            "%MW10.X16",
            "IEC_Timer_256_DB.Q",
            "IEC_Timer_0_DB.",
            "",
            "%",
            "%I+1.0",
        ] {
            assert_eq!(parse_siemens(text), None, "{text}");
        }
    }
}
