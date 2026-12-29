//! Number types of MATH, MOVE, CMP and CONV, and constants of them.
//!
//! A 32-bit number takes two registers, the upper word in the first one, as in a
//! PLC of Siemens and as Modbus clients read it by default ("big-endian").

use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NumType {
    /// 0 to 65535: how these boxes have always worked, and what a program without
    /// a type means.
    #[default]
    Word,
    /// -32768 to 32767.
    Int,
    /// 32 bits with a sign.
    DInt,
    /// 32-bit floating point.
    Real,
}

impl NumType {
    pub const ALL: [NumType; 4] = [Self::Word, Self::Int, Self::DInt, Self::Real];

    pub fn is_word(&self) -> bool {
        *self == Self::Word
    }

    /// Whether a number of it takes two registers.
    pub fn is_double(self) -> bool {
        matches!(self, Self::DInt | Self::Real)
    }

    /// The name in the notation, as in `ADD.REAL`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Word => "WORD",
            Self::Int => "INT",
            Self::DInt => "DINT",
            Self::Real => "REAL",
        }
    }

    pub fn by_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|t| t.name().eq_ignore_ascii_case(name))
    }

    /// The 32 bits of a constant; one of 16 bits stands in the lower half. A
    /// constant without an upper word is the plain number, so that a program made
    /// before the type was chosen keeps its value.
    pub fn constant_bits(self, a: &Address) -> u32 {
        match (self, a.high) {
            (Self::Word | Self::Int, _) => u32::from(a.index),
            (_, Some(high)) => u32::from(high) << 16 | u32::from(a.index),
            (Self::DInt, None) => u32::from(a.index),
            (Self::Real, None) => f32::from(a.index).to_bits(),
        }
    }

    fn constant(self, bits: u32) -> Address {
        Address {
            area: MemArea::Constant,
            index: (bits & 0xFFFF) as u16,
            bit: None,
            high: self.is_double().then_some((bits >> 16) as u16),
        }
    }

    /// A number as a person writes it, if the type has it.
    pub fn parse_constant(self, text: &str) -> Option<Address> {
        let bits = match self {
            Self::Word => u32::from(text.parse::<u16>().ok()?),
            Self::Int => u32::from(text.parse::<i16>().ok()? as u16),
            Self::DInt => text.parse::<i32>().ok()? as u32,
            Self::Real => {
                let number = text.parse::<f32>().ok().filter(|n| n.is_finite())?;
                number.to_bits()
            }
        };
        Some(self.constant(bits))
    }

    pub fn constant_text(self, a: &Address) -> String {
        let bits = self.constant_bits(a);
        match self {
            Self::Word => a.index.to_string(),
            Self::Int => (a.index as i16).to_string(),
            Self::DInt => (bits as i32).to_string(),
            Self::Real => f32::from_bits(bits).to_string(),
        }
    }
}
