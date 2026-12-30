//! Values, their literals, and how they lie in memory.

use super::types::Elem;
use jiff::civil::{Date, DateTime, Time};
use jiff::{tz::TimeZone, SignedDuration, Timestamp};
use std::sync::Arc;

/// Thin, so that a value has 16 bytes.
pub type Text = Arc<String>;

/// A place in memory together with the type of what is there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash, PartialOrd, Ord)]
pub struct Ptr {
    pub area: u32,
    pub bit: u32,
    pub ty: u32,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub enum V {
    /// Nothing has been worked out yet.
    #[default]
    None,
    B(bool),
    /// All whole numbers, bit patterns, characters and times.
    I(i64),
    F(f64),
    S(Text),
    P(Ptr),
}

impl V {
    pub fn bool(&self) -> bool {
        match self {
            V::B(b) => *b,
            V::I(i) => *i != 0,
            V::F(f) => *f != 0.0,
            _ => false,
        }
    }

    pub fn int(&self) -> i64 {
        match self {
            V::B(b) => i64::from(*b),
            V::I(i) => *i,
            V::F(f) => *f as i64,
            _ => 0,
        }
    }

    pub fn float(&self) -> f64 {
        match self {
            V::F(f) => *f,
            V::I(i) => *i as f64,
            V::B(b) => f64::from(u8::from(*b)),
            _ => 0.0,
        }
    }

    pub fn text(&self) -> Text {
        match self {
            V::S(s) => Arc::clone(s),
            _ => Text::default(),
        }
    }

    pub fn ptr(&self) -> Option<Ptr> {
        match self {
            V::P(p) => Some(*p),
            _ => None,
        }
    }
}

/// A whole number as so many bits keep it.
pub fn wrap(value: i64, elem: Elem) -> i64 {
    match (elem.bits(), elem.signed()) {
        (1, _) => i64::from(value != 0),
        (8, true) => i64::from(value as i8),
        (8, false) => i64::from(value as u8),
        (16, true) => i64::from(value as i16),
        (16, false) => i64::from(value as u16),
        (32, true) => i64::from(value as i32),
        (32, false) => i64::from(value as u32),
        _ => value,
    }
}

pub const NS: i64 = 1_000_000_000;
pub const DAY_MS: i64 = 86_400_000;

/// The calendar of the controller begins here.
const EPOCH: Date = Date::constant(1990, 1, 1);

pub fn date(year: i32, month: u32, day: u32) -> Option<Date> {
    let (month, day) = (i8::try_from(month).ok()?, i8::try_from(day).ok()?);
    Date::new(i16::try_from(year).ok()?, month, day).ok()
}

pub fn time(hour: u32, minute: u32, second: u32, ns: u32) -> Option<Time> {
    let small = |n: u32| i8::try_from(n).ok();
    let ns = i32::try_from(ns).ok()?;
    Time::new(small(hour)?, small(minute)?, small(second)?, ns).ok()
}

pub fn moment(ns: i64) -> DateTime {
    let at = Timestamp::from_nanosecond(ns.into()).unwrap_or_default();
    at.to_zoned_datetime(TimeZone::UTC).datetime()
}

pub fn nanos(at: DateTime) -> i64 {
    let at = at.to_zoned_datetime(TimeZone::UTC).map(|at| at.timestamp());
    at.map_or(0, |at| {
        i64::try_from(at.as_nanosecond()).unwrap_or_default()
    })
}

fn bcd(n: u32) -> u8 {
    (((n / 10 % 10) << 4) | (n % 10)) as u8
}

fn from_bcd(b: u8) -> u32 {
    u32::from(b >> 4) * 10 + u32::from(b & 15)
}

pub fn dt_bytes(ns: i64) -> [u8; 8] {
    let at = moment(ns);
    let ms = at.subsec_nanosecond() as u32 / 1_000_000;
    [
        bcd(at.year().rem_euclid(100) as u32),
        bcd(at.month() as u32),
        bcd(at.day() as u32),
        bcd(at.hour() as u32),
        bcd(at.minute() as u32),
        bcd(at.second() as u32),
        bcd(ms / 10),
        bcd(ms % 10 * 10 + at.weekday().to_sunday_zero_offset() as u32 + 1),
    ]
}

pub fn dt_value(b: [u8; 8]) -> i64 {
    let year = from_bcd(b[0]) as i32;
    let year = if year >= 90 { 1900 + year } else { 2000 + year };
    let day = date(year, from_bcd(b[1]), from_bcd(b[2])).unwrap_or(EPOCH);
    let ms = from_bcd(b[6]) * 10 + u32::from(b[7] >> 4);
    let [h, m, s] = [b[3], b[4], b[5]].map(from_bcd);
    let time = time(h, m, s, ms.saturating_mul(1_000_000));
    nanos(day.to_datetime(time.unwrap_or_default()))
}

/// `S5TIME`: three digits and a base of 10 ms to 10 s.
pub fn s5_word(ms: i64) -> u16 {
    let ms = ms.clamp(0, 9_990_000);
    let (base, step) = if ms <= 9_990 {
        (0, 10)
    } else if ms <= 99_900 {
        (1, 100)
    } else if ms <= 999_000 {
        (2, 1_000)
    } else {
        (3, 10_000)
    };
    let n = (ms / step) as u16;
    (base << 12) | ((n / 100) << 8) | ((n / 10 % 10) << 4) | (n % 10)
}

pub fn s5_ms(word: u16) -> i64 {
    let n = i64::from(word >> 8 & 15) * 100 + i64::from(word >> 4 & 15) * 10 + i64::from(word & 15);
    n * 10i64.pow(1 + u32::from(word >> 12 & 3))
}

/// What a literal is without the place that it is written to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    /// A whole number, which takes the type of what it meets.
    Int,
    Real,
    El(Elem),
    Text,
}

fn number(text: &str) -> Option<i64> {
    let text = text.replace('_', "");
    let (minus, digits) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text.strip_prefix('+').unwrap_or(&text)),
    };
    let value = match digits.split_once('#') {
        Some((base, digits)) => {
            let base: u32 = base.parse().ok().filter(|b| [2, 8, 16].contains(b))?;
            u64::from_str_radix(digits, base).ok()? as i64
        }
        None => match digits.parse::<i64>() {
            Ok(n) => n,
            Err(_) => digits.parse::<u64>().ok()? as i64,
        },
    };
    Some(if minus { value.wrapping_neg() } else { value })
}

/// `1h2m3s4ms5us6ns` in nanoseconds.
fn duration(text: &str) -> Option<i64> {
    let text = text.replace('_', "").to_lowercase();
    let (minus, mut rest) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text.as_str()),
    };
    let mut total = 0f64;
    while !rest.is_empty() {
        let digits = rest.find(|c: char| !c.is_ascii_digit() && c != '.')?;
        let (n, tail) = rest.split_at(digits);
        let unit = tail
            .find(|c: char| c.is_ascii_digit())
            .unwrap_or(tail.len());
        let (unit, tail) = tail.split_at(unit);
        let ns = match unit {
            "d" => 86_400e9,
            "h" => 3_600e9,
            "m" => 60e9,
            "s" => 1e9,
            "ms" => 1e6,
            "us" => 1e3,
            "ns" => 1.0,
            _ => return None,
        };
        total += n.parse::<f64>().ok()? * ns;
        rest = tail;
    }
    let total = total.round() as i64;
    Some(if minus { -total } else { total })
}

fn time_of_day(text: &str) -> Option<i64> {
    let mut parts = text.split(':');
    let hours: i64 = parts.next()?.parse().ok()?;
    let minutes: i64 = parts.next()?.parse().ok()?;
    let seconds: f64 = parts.next().unwrap_or("0").parse().ok()?;
    let ok =
        (0..24).contains(&hours) && (0..60).contains(&minutes) && (0.0..60.0).contains(&seconds);
    ok.then(|| (hours * 3600 + minutes * 60) * NS + (seconds * 1e9).round() as i64)
}

fn day(text: &str) -> Option<Date> {
    let mut parts = text.splitn(3, '-');
    let year: i32 = parts.next()?.parse().ok()?;
    let year = if year < 100 {
        if year >= 90 {
            1900 + year
        } else {
            2000 + year
        }
    } else {
        year
    };
    date(
        year,
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
    )
}

fn day_and_time(text: &str) -> Option<i64> {
    // 1990-01-01-00:00:00
    let cut = text.match_indices('-').nth(2)?.0;
    let (d, t) = (text.get(..cut)?, text.get(cut + 1..)?);
    Some(nanos(day(d)?.to_datetime(Time::midnight())).saturating_add(time_of_day(t)?))
}

/// The characters between quotes, with `$` and what stands behind it.
fn unescape(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '$' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('L' | 'l' | 'N' | 'n') => out.push('\n'),
            Some('P' | 'p') => out.push('\u{c}'),
            Some('R' | 'r') => out.push('\r'),
            Some('T' | 't') => out.push('\t'),
            Some(a)
                if a.is_ascii_hexdigit() && chars.peek().is_some_and(char::is_ascii_hexdigit) =>
            {
                let b = chars.next().unwrap_or('0');
                let code = a.to_digit(16).unwrap_or(0) * 16 + b.to_digit(16).unwrap_or(0);
                out.push(char::from(code as u8));
            }
            Some(other) => out.push(other),
            None => {}
        }
    }
    out
}

/// Reads a literal as TIA Portal writes it.
pub fn literal(text: &str) -> Option<(V, Kind)> {
    let text = text.trim();
    if let Some(inner) = text.strip_prefix('\'').and_then(|t| t.strip_suffix('\'')) {
        return Some((V::S(unescape(inner).into()), Kind::Text));
    }
    match text.to_ascii_lowercase().as_str() {
        "true" => return Some((V::B(true), Kind::El(Elem::Bool))),
        "false" => return Some((V::B(false), Kind::El(Elem::Bool))),
        _ => {}
    }
    if let Some((prefix, rest)) = text.split_once('#').filter(|(p, _)| !p.is_empty()) {
        let prefix = prefix.to_ascii_lowercase();
        let ms = |ns: i64| ns / 1_000_000;
        let typed = |v: i64, e: Elem| Some((V::I(v), Kind::El(e)));
        match prefix.as_str() {
            "2" | "8" | "16" => return Some((V::I(number(text)?), Kind::Int)),
            "t" | "time" => return typed(ms(duration(rest)?), Elem::Time),
            "lt" | "ltime" => return typed(duration(rest)?, Elem::LTime),
            "s5t" | "s5time" => return typed(ms(duration(rest)?), Elem::S5Time),
            "tod" | "time_of_day" => return typed(ms(time_of_day(rest)?), Elem::Tod),
            "ltod" | "ltime_of_day" => return typed(time_of_day(rest)?, Elem::LTod),
            "d" | "date" => {
                let days = day(rest)?.duration_since(EPOCH).as_hours() / 24;
                return typed(days, Elem::Date);
            }
            "dt" | "date_and_time" => return typed(day_and_time(rest)?, Elem::Dt),
            "ldt" | "dtl" => return typed(day_and_time(rest)?, Elem::Ldt),
            "string" | "wstring" => return literal(rest),
            "char" | "wchar" if rest.starts_with('\'') => {
                let code = unescape(rest.trim_matches('\'')).chars().next()? as i64;
                return typed(
                    code,
                    if prefix == "char" {
                        Elem::Char
                    } else {
                        Elem::WChar
                    },
                );
            }
            "c" => {
                let n: i64 = rest.parse().ok()?;
                return typed(
                    ((n / 100 % 10) << 8) | ((n / 10 % 10) << 4) | (n % 10),
                    Elem::Word,
                );
            }
            _ => {}
        }
        let elem = match prefix.as_str() {
            "b" => Elem::Byte,
            "w" => Elem::Word,
            "dw" => Elem::DWord,
            "lw" => Elem::LWord,
            "l" => Elem::DInt,
            name => Elem::by_name(name)?,
        };
        return match elem {
            Elem::Bool => Some((
                V::B(matches!(
                    rest.to_ascii_lowercase().as_str(),
                    "1" | "true" | "2#1" | "16#1"
                )),
                Kind::El(elem),
            )),
            e if e.float() && !rest.contains('#') => {
                let f: f64 = rest.replace('_', "").parse().ok()?;
                // `REAL#0.1` has no more digits than its type.
                let f = if e == Elem::Real {
                    f64::from(f as f32)
                } else {
                    f
                };
                Some((V::F(f), Kind::El(e)))
            }
            e if e.float() => Some((
                V::F(f64::from(f32::from_bits(number(rest)? as u32))),
                Kind::El(e),
            )),
            e => typed(wrap(number(rest)?, e), e),
        };
    }
    if let Some(n) = number(text) {
        return Some((V::I(n), Kind::Int));
    }
    let real = text.replace('_', "");
    let looks = real
        .chars()
        .all(|c| c.is_ascii_digit() || "+-.eE".contains(c));
    Some((V::F(real.parse().ok().filter(|_| looks)?), Kind::Real))
}

fn spell(ns: i64) -> String {
    if ns == 0 {
        return "0ms".into();
    }
    let mut out = String::from(if ns < 0 { "-" } else { "" });
    let mut rest = ns.unsigned_abs();
    for (unit, size) in [
        ("d", 86_400_000_000_000),
        ("h", 3_600_000_000_000),
        ("m", 60_000_000_000),
        ("s", 1_000_000_000),
        ("ms", 1_000_000),
        ("us", 1_000),
        ("ns", 1),
    ] {
        if rest >= size {
            if out.len() > 1 {
                out.push('_');
            }
            out.push_str(&format!("{}{unit}", rest / size));
            rest %= size;
        }
    }
    out
}

fn after(days: i64) -> Date {
    let time = SignedDuration::from_hours(days.unsigned_abs().min(1 << 20) as i64 * 24);
    EPOCH.saturating_add(time)
}

/// A value as a watch table shows it.
pub fn show(value: &V, elem: Option<Elem>) -> String {
    match (value, elem) {
        (V::None, _) => String::new(),
        (V::S(s), _) => format!("'{s}'"),
        (V::P(p), _) => format!("P#{}:{}.{}", p.area, p.bit / 8, p.bit % 8),
        (v, Some(Elem::Bool)) | (v @ V::B(_), _) => if v.bool() { "TRUE" } else { "FALSE" }.into(),
        (V::F(f), _) => real(*f, elem == Some(Elem::LReal)),
        (V::I(i), Some(e)) => match e {
            Elem::Byte => format!("16#{:02X}", *i as u8),
            Elem::Word => format!("16#{:04X}", *i as u16),
            Elem::DWord => format!("16#{:08X}", *i as u32),
            Elem::LWord => format!("16#{i:016X}"),
            Elem::ULInt => (*i as u64).to_string(),
            Elem::Char | Elem::WChar => match char::from_u32(*i as u32) {
                Some(c) if !c.is_control() => format!("'{c}'"),
                _ => format!("16#{i:02X}"),
            },
            Elem::Time => format!("T#{}", spell(i.saturating_mul(1_000_000))),
            Elem::S5Time => format!("S5T#{}", spell(i.saturating_mul(1_000_000))),
            Elem::LTime => format!("LT#{}", spell(*i)),
            Elem::Tod => format!(
                "TOD#{}",
                moment(i.saturating_mul(1_000_000)).strftime("%H:%M:%S%.3f")
            ),
            Elem::LTod => format!("LTOD#{}", moment(*i).strftime("%H:%M:%S%.9f")),
            Elem::Date => format!("D#{}", after(*i).strftime("%Y-%m-%d")),
            Elem::Dt => format!("DT#{}", moment(*i).strftime("%Y-%m-%d-%H:%M:%S%.3f")),
            Elem::Ldt => format!("LDT#{}", moment(*i).strftime("%Y-%m-%d-%H:%M:%S%.9f")),
            _ => i.to_string(),
        },
        (V::I(i), None) => i.to_string(),
    }
}

/// With a point, and no more digits than the type has.
fn real(f: f64, long: bool) -> String {
    let text = if long {
        format!("{f:?}")
    } else {
        format!("{:?}", f as f32)
    };
    match f.is_finite() {
        true => text,
        false => text.to_uppercase(),
    }
}

/// Bytes of a block, a process image or the stack.
pub fn load(bytes: &[u8], bit: u32, elem: Elem) -> Option<V> {
    let at = (bit / 8) as usize;
    let take = |n: usize| bytes.get(at..at.checked_add(n)?);
    let raw = match elem.bits() {
        1 => return Some(V::B(bytes.get(at)? >> (bit % 8) & 1 == 1)),
        8 => u64::from(*bytes.get(at)?),
        16 => u64::from(u16::from_be_bytes(take(2)?.try_into().ok()?)),
        32 => u64::from(u32::from_be_bytes(take(4)?.try_into().ok()?)),
        _ => u64::from_be_bytes(take(8)?.try_into().ok()?),
    };
    Some(match elem {
        Elem::Real => V::F(f64::from(f32::from_bits(raw as u32))),
        Elem::LReal => V::F(f64::from_bits(raw)),
        Elem::S5Time => V::I(s5_ms(raw as u16)),
        Elem::Dt => V::I(dt_value(raw.to_be_bytes())),
        e => V::I(wrap(raw as i64, e)),
    })
}

pub fn store(bytes: &mut [u8], bit: u32, elem: Elem, value: &V) -> Option<()> {
    let at = (bit / 8) as usize;
    if elem == Elem::Bool {
        let byte = bytes.get_mut(at)?;
        let mask = 1u8 << (bit % 8);
        *byte = if value.bool() {
            *byte | mask
        } else {
            *byte & !mask
        };
        return Some(());
    }
    let raw = match elem {
        Elem::Real => u64::from((value.float() as f32).to_bits()),
        Elem::LReal => value.float().to_bits(),
        Elem::S5Time => u64::from(s5_word(value.int())),
        Elem::Dt => u64::from_be_bytes(dt_bytes(value.int())),
        _ => value.int() as u64,
    };
    let size = (elem.bits() / 8) as usize;
    let to = bytes.get_mut(at..at.checked_add(size)?)?;
    to.copy_from_slice(raw.to_be_bytes().get(8 - size..)?);
    Some(())
}

/// A character of `STRING` is one byte.
fn byte(c: char) -> u8 {
    u8::try_from(u32::from(c)).unwrap_or(b'?')
}

pub fn load_text(bytes: &[u8], bit: u32, max: u32, wide: bool) -> Option<Text> {
    let at = (bit / 8) as usize;
    if wide {
        let len = u32::from(u16::from_be_bytes(
            bytes.get(at + 2..at + 4)?.try_into().ok()?,
        ));
        let from = bytes.get(at + 4..)?.get(..(len.min(max) * 2) as usize)?;
        let units: Vec<u16> = from
            .chunks(2)
            .map(|c| c.iter().fold(0, |n, b| n << 8 | u16::from(*b)))
            .collect();
        return Some(String::from_utf16_lossy(&units).into());
    }
    let len = u32::from(*bytes.get(at + 1)?).min(max) as usize;
    let text: String = bytes
        .get(at + 2..at + 2 + len)?
        .iter()
        .map(|b| char::from(*b))
        .collect();
    Some(text.into())
}

/// Says whether the whole text had room.
pub fn store_text(bytes: &mut [u8], bit: u32, max: u32, wide: bool, text: &str) -> Option<bool> {
    let at = (bit / 8) as usize;
    if wide {
        let units: Vec<u16> = text.encode_utf16().take(max as usize).collect();
        bytes
            .get_mut(at..at + 2)?
            .copy_from_slice(&(max as u16).to_be_bytes());
        bytes
            .get_mut(at + 2..at + 4)?
            .copy_from_slice(&(units.len() as u16).to_be_bytes());
        for (to, unit) in bytes.get_mut(at + 4..)?.chunks_mut(2).zip(&units) {
            to.copy_from_slice(&unit.to_be_bytes());
        }
        return Some(text.encode_utf16().count() <= max as usize);
    }
    let chars: Vec<u8> = text.chars().take(max as usize).map(byte).collect();
    *bytes.get_mut(at)? = max.min(254) as u8;
    *bytes.get_mut(at + 1)? = chars.len() as u8;
    bytes
        .get_mut(at + 2..at + 2 + chars.len())?
        .copy_from_slice(&chars);
    Some(text.chars().count() <= max as usize)
}
