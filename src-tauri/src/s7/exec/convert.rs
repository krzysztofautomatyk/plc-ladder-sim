//! Casts and copied bits.

use super::*;

pub fn cast(v: &V, from: Elem, to: Elem) -> V {
    use Elem::*;
    if from == to {
        return v.clone();
    }
    match (from, to) {
        // The lowest bit decides, and not whether there is any.
        (f, Bool) if !f.float() => V::B(v.int() & 1 == 1),
        (_, Bool) => V::B(v.bool()),
        (f, t) if f.float() && t.float() => V::F(if t == Real {
            f64::from(v.float() as f32)
        } else {
            v.float()
        }),
        // The bits stay as they are.
        (Real, t) if t.pattern() => V::I(wrap(i64::from((v.float() as f32).to_bits()), t)),
        (LReal, t) if t.pattern() => V::I(wrap(v.float().to_bits() as i64, t)),
        (f, Real) if f.pattern() => V::F(f64::from(f32::from_bits(v.int() as u32))),
        (f, LReal) if f.pattern() => V::F(f64::from_bits(v.int() as u64)),
        (f, _) if f.float() => V::I(wrap(v.float().round_ties_even() as i64, to)),
        (ULInt, t) if t.float() => V::F(v.int() as u64 as f64),
        (_, t) if t.float() => V::F(if t == Real {
            f64::from(v.int() as f32)
        } else {
            v.int() as f64
        }),
        (LTime, Time | S5Time) | (LTod, Tod) => V::I(wrap(v.int() / 1_000_000, to)),
        (Time | S5Time, LTime) | (Tod, LTod) => V::I(v.int().saturating_mul(1_000_000)),
        (Tod, LTime) => V::I(v.int().saturating_mul(1_000_000)),
        (LTod, Time) => V::I(v.int() / 1_000_000),
        (Dt, Ldt) | (Ldt, Dt) => v.clone(),
        (Dt | Ldt, Tod | LTod) => {
            let ns = v.int().rem_euclid(DAY_MS * 1_000_000);
            V::I(if to == Tod { ns / 1_000_000 } else { ns })
        }
        (Dt | Ldt, Date) => V::I((v.int().div_euclid(DAY_MS * 1_000_000) - 7305).max(0)),
        (Date, Dt | Ldt) => V::I((v.int() + 7305).saturating_mul(DAY_MS * 1_000_000)),
        // As the word in memory: with its base and three digits.
        (S5Time, t) if t.pattern() => V::I(i64::from(value::s5_word(v.int()))),
        (f, S5Time) if f.pattern() => V::I(value::s5_ms(v.int() as u16)),
        (LTod, Ldt) | (LTime, Ldt) => v.clone(),
        _ => V::I(wrap(v.int(), to)),
    }
}

/// Whether a number has room in a type.
pub(super) fn fits(x: f64, elem: Elem) -> bool {
    let bits = elem.bits() as i32;
    let (low, high) = match elem.signed() {
        true => (-(2f64.powi(bits - 1)), 2f64.powi(bits - 1)),
        false => (0.0, 2f64.powi(bits)),
    };
    let x = x.round_ties_even();
    x >= low && x < high
}

pub fn copy_bits(from: &[u8], at: u32, to: &mut [u8], goal: u32, bits: u32) -> Option<()> {
    if at.is_multiple_of(8) && goal.is_multiple_of(8) {
        let (a, b, n) = ((at / 8) as usize, (goal / 8) as usize, (bits / 8) as usize);
        to.get_mut(b..b.checked_add(n)?)?
            .copy_from_slice(from.get(a..a.checked_add(n)?)?);
        let done = n as u32 * 8;
        for i in done..bits {
            let v = value::load(from, at + i, Elem::Bool)?;
            value::store(to, goal + i, Elem::Bool, &v)?;
        }
        return Some(());
    }
    for i in 0..bits {
        let v = value::load(from, at + i, Elem::Bool)?;
        value::store(to, goal + i, Elem::Bool, &v)?;
    }
    Some(())
}
