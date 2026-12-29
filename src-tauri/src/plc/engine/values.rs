//! Numbers of the boxes that have a type: INT, DINT and REAL beside the plain word.
//!
//! What a number type cannot hold stops the program with a fault, as it does for
//! words. A REAL that is not a number (`NaN`) or infinite counts as such a value,
//! so it never gets into the memory from here.

use super::*;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Value {
    Word(u16),
    Int(i16),
    DInt(i32),
    Real(f32),
}

impl Value {
    fn from_bits(data_type: NumType, bits: u32) -> Self {
        match data_type {
            NumType::Word => Self::Word(bits as u16),
            NumType::Int => Self::Int(bits as u16 as i16),
            NumType::DInt => Self::DInt(bits as i32),
            NumType::Real => Self::Real(f32::from_bits(bits)),
        }
    }

    fn bits(self) -> u32 {
        match self {
            Self::Word(v) => u32::from(v),
            Self::Int(v) => u32::from(v as u16),
            Self::DInt(v) => v as u32,
            Self::Real(v) => v.to_bits(),
        }
    }

    /// Every value of the four types is exact as `f64`.
    fn number(self) -> f64 {
        match self {
            Self::Word(v) => f64::from(v),
            Self::Int(v) => f64::from(v),
            Self::DInt(v) => f64::from(v),
            Self::Real(v) => f64::from(v),
        }
    }
}

/// `a op b`. Both have the type of the box; whole numbers fit `i64` with room for
/// every result, so there is one place that says what does not fit.
pub(super) fn calculate(
    op: MathOp,
    data_type: NumType,
    a: Value,
    b: Value,
) -> Result<Value, ScanError> {
    let (x, y) = (a.number(), b.number());
    if op == MathOp::Div && y == 0.0 {
        return Err(ScanError::DivideByZero);
    }
    if data_type == NumType::Real {
        let (x, y) = (x as f32, y as f32);
        let result = match op {
            MathOp::Add => x + y,
            MathOp::Sub => x - y,
            MathOp::Mul => x * y,
            MathOp::Div => x / y,
        };
        return fitting(NumType::Real, f64::from(result));
    }
    let (x, y) = (x as i64, y as i64);
    let result = match op {
        MathOp::Add => x.checked_add(y),
        MathOp::Sub => x.checked_sub(y),
        MathOp::Mul => x.checked_mul(y),
        MathOp::Div => x.checked_div(y),
    };
    let result = result.ok_or(ScanError::ArithmeticOverflow)?;
    whole(data_type, result)
}

fn whole(data_type: NumType, n: i64) -> Result<Value, ScanError> {
    match data_type {
        NumType::Word => u16::try_from(n).map(Value::Word).ok(),
        NumType::Int => i16::try_from(n).map(Value::Int).ok(),
        NumType::DInt => i32::try_from(n).map(Value::DInt).ok(),
        NumType::Real => Some(Value::Real(n as f32)),
    }
    .ok_or(ScanError::ArithmeticOverflow)
}

/// A number as one of the type: rounded to the nearest whole one, a half to the
/// even one, as ROUND and CONV do in a PLC of Siemens.
fn fitting(data_type: NumType, n: f64) -> Result<Value, ScanError> {
    if !n.is_finite() {
        return Err(ScanError::ArithmeticOverflow);
    }
    if data_type == NumType::Real {
        return Ok(Value::Real(n as f32));
    }
    // A number outside `i64` ends at its limit, which no type here has.
    whole(data_type, n.round_ties_even() as i64)
}

pub(super) fn convert(to: NumType, v: Value) -> Result<Value, ScanError> {
    fitting(to, v.number())
}

/// A `NaN` that came from outside is unlike everything, itself included.
pub(super) fn holds(op: CmpOp, a: Value, b: Value) -> bool {
    let (a, b) = (a.number(), b.number());
    match op {
        CmpOp::Eq => a == b,
        CmpOp::Ne => a != b,
        CmpOp::Gt => a > b,
        CmpOp::Ge => a >= b,
        CmpOp::Lt => a < b,
        CmpOp::Le => a <= b,
    }
}

impl PlcEngine {
    pub(super) fn read_value(
        &self,
        data_type: NumType,
        from: ValueRef,
        input_image: &ScanInputImage,
    ) -> Result<Value, ScanError> {
        let bits = match from {
            ValueRef::Constant(bits) => bits,
            ValueRef::At(area, index) => {
                let first = u32::from(self.read_word(area, index, input_image)?);
                match data_type.is_double() {
                    false => first,
                    true => {
                        let second = self.read_word(area, next(index)?, input_image)?;
                        first << 16 | u32::from(second)
                    }
                }
            }
        };
        Ok(Value::from_bits(data_type, bits))
    }

    pub(super) fn write_value(
        &self,
        data_type: NumType,
        (area, index): (MemArea, u16),
        value: Value,
    ) -> Result<(), ScanError> {
        let bits = value.bits();
        let low = (bits & 0xFFFF) as u16;
        if !data_type.is_double() {
            return self.write_word(area, index, low);
        }
        next(index)?;
        self.memory
            .set_two_words(area, index, [(bits >> 16) as u16, low])
            .map_err(|e| ScanError::Memory(e.to_string()))
    }
}

/// The register with the lower half.
fn next(index: u16) -> Result<u16, ScanError> {
    index
        .checked_add(1)
        .ok_or_else(|| ScanError::Memory("a 32-bit number needs two registers".into()))
}
