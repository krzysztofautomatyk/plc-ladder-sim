//! Types and times of TIA Portal in the simulator.

use super::*;

/// 3 for `IEC_Timer_3_DB`.
pub(super) fn standard_number(name: &str) -> Option<(bool, u16)> {
    let (timer, rest) = match name.strip_prefix("IEC_Timer_") {
        Some(rest) => (true, rest),
        None => (false, name.strip_prefix("IEC_Counter_")?),
    };
    let number = rest
        .strip_suffix("_DB")?
        .parse()
        .ok()
        .filter(|n| *n < 256)?;
    (instance_name(timer, number) == name).then_some((timer, number))
}

/// The text of a comment in the first language that has one.
pub(super) fn comment_of(object: &Node, composition: &str) -> String {
    let lists = object.all("ObjectList").flat_map(|l| &l.children);
    let texts = lists.filter(|n| n.attr("CompositionName") == Some(composition));
    texts
        .flat_map(|t| t.all("ObjectList"))
        .flat_map(|l| &l.children)
        .map(|item| item.property("Text"))
        .find(|text| !text.is_empty())
        .unwrap_or_default()
        .to_string()
}

pub fn data_type(name: &str) -> Option<DataType> {
    Some(match name.trim_matches('"').to_lowercase().as_str() {
        "bool" => DataType::Bool,
        "word" => DataType::Word,
        "int" => DataType::Int,
        "uint" => DataType::UInt,
        _ => return None,
    })
}

/// The types with two registers. A member of an ordinary data block has no such place here, so
/// `data_type` does not know them.
pub(super) fn double_type(name: &str) -> Option<(DataType, NumType)> {
    match name.trim_matches('"').to_lowercase().as_str() {
        "dint" => Some((DataType::DInt, NumType::DInt)),
        "real" => Some((DataType::Real, NumType::Real)),
        _ => None,
    }
}

/// A constant of 32 bits: `-100000`, `DINT#5`, `16#FF`, `1.5`, `1.0e20`.
pub(super) fn double_of(text: &str, kind: NumType) -> Option<Address> {
    let text = text.trim().to_lowercase().replace('_', "");
    let own = format!("{}#", kind.name().to_lowercase());
    let text = text.strip_prefix(&own).unwrap_or(&text);
    if let (Some(hex), NumType::DInt) = (text.strip_prefix("16#"), kind) {
        let bits = u32::from_str_radix(hex, 16).ok()?;
        return kind.parse_constant(&(bits as i32).to_string());
    }
    kind.parse_constant(text)
}

/// A whole number that fits the type, as the 16 bits that the simulator keeps.
pub(super) fn bits_of(text: &str, data_type: DataType) -> Option<u16> {
    let text = text.trim().to_lowercase().replace('_', "");
    let text = text
        .rsplit_once('#')
        .map_or((None, text.as_str()), |(kind, rest)| {
            (Some(kind.rsplit('#').next().unwrap_or(kind)), rest)
        });
    match (data_type, text) {
        (DataType::Bool, (_, "true" | "1")) => Some(1),
        (DataType::Bool, (_, "false" | "0")) => Some(0),
        (DataType::Bool, _) => None,
        (_, (Some("16"), hex)) => u16::from_str_radix(hex, 16).ok(),
        (_, (Some("2"), bits)) => u16::from_str_radix(bits, 2).ok(),
        (_, (Some("8" | "real" | "lreal"), _)) => None,
        (DataType::Int, (_, number)) => number.parse::<i16>().ok().map(|n| n as u16),
        (_, (_, number)) => number.parse().ok(),
    }
}

/// Milliseconds of `T#1m30s500ms`.
pub(super) fn milliseconds(text: &str) -> Option<u32> {
    let text = text.trim().to_lowercase().replace('_', "");
    let text = text
        .strip_prefix("t#")
        .or_else(|| text.strip_prefix("time#"))?;
    let (mut total, mut number) = (0u64, String::new());
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        if c.is_ascii_digit() {
            number.push(c);
            rest = rest.get(1..)?;
            continue;
        }
        let (unit, factor) = [
            ("ms", 1),
            ("d", 86_400_000),
            ("h", 3_600_000),
            ("m", 60_000),
            ("s", 1000),
        ]
        .into_iter()
        .find(|(unit, _)| rest.starts_with(unit))?;
        total = number
            .parse::<u64>()
            .ok()?
            .checked_mul(factor)?
            .checked_add(total)?;
        number.clear();
        rest = rest.get(unit.len()..)?;
    }
    let total = u32::try_from(total).ok()?;
    (number.is_empty() && total > 0).then_some(total)
}
