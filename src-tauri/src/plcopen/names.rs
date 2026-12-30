//! Names, types and addresses of variables.

use crate::plc::compiler::{Address, MemArea, NumType};
use crate::plc::memory::{COUNTER_HR_BASE, TIMER_HR_BASE};
use crate::plc::symbols::DataType;

/// `%IX0.3`, `%QX1.0` and `%IW2`; the other areas have none.
pub(super) fn iec_address(area: MemArea, index: u16) -> Option<String> {
    let bit = |letter| Some(format!("%{letter}X{}.{}", index / 8, index % 8));
    match area {
        MemArea::Discrete => bit("I"),
        MemArea::Coil => bit("Q"),
        MemArea::InputReg => Some(format!("%IW{index}")),
        _ => None,
    }
}

/// What an address of another tool is here. `None`: it gets a free marker or register.
pub(super) fn from_iec(text: &str) -> Option<Address> {
    let text = text.trim().trim_start_matches('%').to_ascii_uppercase();
    let area = text.get(..1)?;
    let rest = text.get(1..)?;
    if let Some(word) = rest.strip_prefix('W') {
        let index = word.parse().ok()?;
        return match area {
            "I" => Some(place(MemArea::InputReg, index)),
            "M" => Some(place(MemArea::MemoryWord, index)),
            _ => None,
        };
    }
    let bits = rest.strip_prefix('X').unwrap_or(rest);
    let index = match bits.split_once('.') {
        Some((byte, bit)) => {
            let (byte, bit): (u16, u16) = (byte.parse().ok()?, bit.parse().ok()?);
            byte.checked_mul(8)?.checked_add(bit).filter(|_| bit < 8)?
        }
        None => bits.parse().ok()?,
    };
    Some(place(
        match area {
            "I" => MemArea::Discrete,
            "Q" => MemArea::Coil,
            "M" => MemArea::MemoryBit,
            _ => return None,
        },
        index,
    ))
}

pub(super) fn place(area: MemArea, index: u16) -> Address {
    Address {
        area,
        index,
        bit: None,
        high: None,
    }
}

/// A timer or counter whose registers these are: its name and the output, `T0` and `Q`.
pub(super) fn instance_of(a: &Address) -> Option<(String, &'static str)> {
    if a.area != MemArea::Holding {
        return None;
    }
    let own = |base: u16, letter: char, value| {
        let offset = a.index.checked_sub(base).filter(|n| *n < 512)?;
        let pin = if offset % 2 == 1 { "Q" } else { value };
        Some((format!("{letter}{}", offset / 2), pin))
    };
    own(TIMER_HR_BASE, 'T', "ET").or_else(|| own(COUNTER_HR_BASE, 'C', "CV"))
}

/// An identifier of the standard: letters, digits and single `_`, not beginning with a digit.
pub(super) fn identifier(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        match c {
            c if c.is_ascii_alphanumeric() => out.push(c),
            _ if !out.ends_with('_') => out.push('_'),
            _ => {}
        }
    }
    let out = out.trim_end_matches('_');
    match out.chars().next() {
        None => "x".into(),
        Some(c) if c.is_ascii_digit() => format!("_{out}"),
        _ => out.into(),
    }
}

pub(super) fn type_of(data_type: DataType) -> &'static str {
    match data_type {
        DataType::Bool => "BOOL",
        DataType::Word => "WORD",
        DataType::Int => "INT",
        DataType::DInt => "DINT",
        DataType::UInt => "UINT",
        DataType::Real => "REAL",
    }
}

pub(super) fn data_type(name: &str) -> Option<DataType> {
    Some(match name.to_ascii_uppercase().as_str() {
        "BOOL" => DataType::Bool,
        "WORD" | "BYTE" => DataType::Word,
        "INT" | "SINT" => DataType::Int,
        "UINT" | "USINT" => DataType::UInt,
        "DINT" => DataType::DInt,
        "REAL" => DataType::Real,
        _ => return None,
    })
}

pub(super) fn number_type(data_type: DataType) -> NumType {
    match data_type {
        DataType::Int => NumType::Int,
        DataType::DInt => NumType::DInt,
        DataType::Real => NumType::Real,
        _ => NumType::Word,
    }
}

/// A constant as the standard writes it: a REAL has a point.
pub(super) fn constant(data_type: NumType, a: &Address) -> String {
    let text = data_type.constant_text(a);
    match data_type {
        NumType::Real if !text.contains(['.', 'e', 'E']) => format!("{text}.0"),
        _ => text,
    }
}

/// `T#1m30s`, `TIME#500ms` or `t#2.5s` in milliseconds.
pub(super) fn milliseconds(text: &str) -> Option<u32> {
    let text = text.trim().to_ascii_lowercase().replace('_', "");
    let mut rest = text
        .strip_prefix("time#")
        .or_else(|| text.strip_prefix("t#"))?;
    let mut total = 0.0;
    if rest.is_empty() {
        return None;
    }
    while !rest.is_empty() {
        let digits = rest.find(|c: char| !c.is_ascii_digit() && c != '.')?;
        let (number, tail) = rest.split_at(digits);
        let unit = tail
            .find(|c: char| !c.is_alphabetic())
            .unwrap_or(tail.len());
        let (unit, tail) = tail.split_at(unit);
        let factor = match unit {
            "ms" => 1.0,
            "s" => 1000.0,
            "m" => 60_000.0,
            "h" => 3_600_000.0,
            "d" => 86_400_000.0,
            _ => return None,
        };
        total += number.parse::<f64>().ok()? * factor;
        rest = tail;
    }
    (total <= f64::from(u32::MAX)).then_some(total.round() as u32)
}
