//! Texts, days, and copies between places whose size only the pointers know.

use super::*;

impl Cpu {
    #[inline(never)]
    pub(super) fn texts(&mut self, f: F, a: &[V]) -> V {
        let text = |i: usize| -> Vec<char> {
            a.get(i)
                .map(|v| v.text().chars().collect())
                .unwrap_or_default()
        };
        let int = |i: usize| a.get(i).map_or(0, V::int);
        let x = text(0);
        let part = |from: usize, to: usize| -> String {
            let to = to.min(x.len());
            x.get(from.min(to)..to).unwrap_or_default().iter().collect()
        };
        let count = |n: i64| usize::try_from(n).unwrap_or(0);
        let ok = |good: bool, cpu: &mut Self| cpu.f.good &= good;
        let out = match f {
            F::Left => {
                ok(int(1) > 0 && count(int(1)) <= x.len(), self);
                part(0, count(int(1)))
            }
            F::Right => {
                ok(int(1) > 0 && count(int(1)) <= x.len(), self);
                part(x.len().saturating_sub(count(int(1))), x.len())
            }
            F::Mid | F::Delete => {
                let (n, p) = (count(int(1)), int(2));
                let good = p > 0 && count(p) <= x.len();
                ok(good && n > 0, self);
                let from = count(p - 1);
                // Without a place or with a negative length nothing is left.
                if f == F::Delete && (p <= 0 || int(1) < 0) {
                    return V::S(super::value::Text::default());
                }
                match (f, good) {
                    (F::Mid, true) => part(from, from + n),
                    (F::Mid, false) => String::new(),
                    (_, true) => part(0, from) + &part(from + n, x.len()),
                    (_, false) => part(0, x.len()),
                }
            }
            F::Insert => {
                let p = count(int(2));
                ok(int(2) >= 0 && p <= x.len(), self);
                if int(2) < 0 {
                    return V::S(super::value::Text::default());
                }
                part(0, p) + &text(1).iter().collect::<String>() + &part(p, x.len())
            }
            F::Replace => {
                let (n, from) = (count(int(2)), count(int(3) - 1));
                ok(int(3) > 0 && from < x.len(), self);
                if int(3) <= 0 || int(2) < 0 {
                    return V::S(super::value::Text::default());
                }
                part(0, from) + &text(1).iter().collect::<String>() + &part(from + n, x.len())
            }
            _ => {
                let y = text(1);
                let found = (!y.is_empty())
                    .then(|| x.windows(y.len()).position(|w| w == y))
                    .flatten();
                return V::I(found.map_or(0, |n| n as i64 + 1));
            }
        };
        V::S(out.into())
    }

    pub(super) fn read_dtl(&self, at: Ptr) -> Option<i64> {
        let part = |byte: u32, e: Elem| {
            Some(
                self.read(
                    Ptr {
                        bit: at.bit + byte * 8,
                        ..at
                    },
                    e,
                )?
                .int(),
            )
        };
        let day = value::date(
            part(0, Elem::UInt)? as i32,
            part(2, Elem::USInt)? as u32,
            part(3, Elem::USInt)? as u32,
        )?;
        let time = NaiveTime::from_hms_nano_opt(
            part(5, Elem::USInt)? as u32,
            part(6, Elem::USInt)? as u32,
            part(7, Elem::USInt)? as u32,
            part(8, Elem::UDInt)? as u32,
        )?;
        Some(nanos(day.and_time(time)))
    }

    pub(super) fn write_dtl(&mut self, at: Ptr, ns: i64) {
        use chrono::Datelike;
        let t = moment(ns);
        let parts = [
            (0, Elem::UInt, i64::from(t.year())),
            (2, Elem::USInt, i64::from(t.month())),
            (3, Elem::USInt, i64::from(t.day())),
            (
                4,
                Elem::USInt,
                i64::from(t.weekday().num_days_from_sunday() + 1),
            ),
            (5, Elem::USInt, i64::from(t.hour())),
            (6, Elem::USInt, i64::from(t.minute())),
            (7, Elem::USInt, i64::from(t.second())),
            (8, Elem::UDInt, i64::from(t.nanosecond())),
        ];
        for (byte, e, n) in parts {
            self.write(
                Ptr {
                    bit: at.bit + byte * 8,
                    ..at
                },
                e,
                &V::I(n),
            );
        }
    }

    /// Copies between places whose size only the pointers know.
    #[inline(never)]
    pub(super) fn moves(&mut self, f: F, a: &[V], prog: &Program) -> Ran<V> {
        let ptr = |i: usize| a.get(i).and_then(V::ptr);
        let int = |i: usize| a.get(i).map_or(0, V::int);
        let bits = |p: Ptr| prog.types.info(p.ty).bits;
        // An element, and how many of them there are from the pointer on.
        let cells = |p: Ptr| match &prog.types.info(p.ty).ty {
            Ty::Array { dims, stride, of } => {
                let n: i64 = dims.iter().map(|(low, high)| high - low + 1).product();
                (*stride, n, dims.first().map_or(0, |d| d.0), *of)
            }
            _ => (bits(p), 1, 0, p.ty),
        };
        let bad = 0x80B4u16;
        let failed = |cpu: &mut Self, code: u16| {
            cpu.f.good = false;
            Ok(V::I(i64::from(code as i16)))
        };
        match f {
            F::BlockMove => {
                let (Some(from), Some(to)) = (ptr(0), ptr(1)) else {
                    return failed(self, 0x8092);
                };
                let done = self.copy(from, to, bits(from).min(bits(to)));
                if done.is_none() {
                    failed(self, 0x8092)
                } else {
                    Ok(V::I(0))
                }
            }
            F::BlockFill => {
                let (Some(from), Some(to)) = (ptr(0), ptr(1)) else {
                    return failed(self, 0x8092);
                };
                let (step, all) = (bits(from), bits(to));
                if step == 0 {
                    return failed(self, bad);
                }
                let mut at = 0;
                while at < all {
                    self.burn()?;
                    self.copy(
                        from,
                        Ptr {
                            bit: to.bit + at,
                            ..to
                        },
                        step.min(all - at),
                    );
                    at += step;
                }
                Ok(V::I(0))
            }
            F::CellsMove | F::CellsFill => {
                let (Some(from), Some(to)) = (ptr(0), ptr(2)) else {
                    return failed(self, bad);
                };
                let step = bits(from);
                let room = self
                    .mem
                    .get(to.area as usize)
                    .map_or(0, |m| m.len() as i64 * 8);
                let n = int(1).max(0);
                if step == 0 || n * i64::from(step) + i64::from(to.bit) > room {
                    return failed(self, bad);
                }
                if f == F::CellsMove {
                    self.copy(from, to, n as u32 * step);
                } else {
                    for i in 0..n as u32 {
                        self.burn()?;
                        self.copy(
                            from,
                            Ptr {
                                bit: to.bit + i * step,
                                ..to
                            },
                            step,
                        );
                    }
                }
                Ok(V::B(true))
            }
            F::VariantMove => {
                let (Some(from), Some(to)) = (ptr(0), ptr(4)) else {
                    return failed(self, bad);
                };
                let ((step, m, ..), (stride, n, ..)) = (cells(from), cells(to));
                let (count, i, j) = (int(1).max(0), int(2), int(3));
                if step == 0 || step != stride {
                    return failed(self, bad);
                }
                if i < 0 || j < 0 || i + count > m || j + count > n {
                    let code = match () {
                        _ if i < 0 || i >= m => 0x8382,
                        _ if i + count > m => 0x8383,
                        _ if j < 0 || j >= n => 0x8482,
                        _ => 0x8483,
                    };
                    return failed(self, code);
                }
                let at = |p: Ptr, i: i64| Ptr {
                    bit: p.bit + i as u32 * step,
                    ..p
                };
                self.copy(at(from, i), at(to, j), count as u32 * step);
                Ok(V::I(0))
            }
            F::Serialize | F::Deserialize => {
                let (Some(from), Some(to), Some(pos)) = (ptr(0), ptr(1), ptr(2)) else {
                    return failed(self, bad);
                };
                let Ty::El(e) = prog.types.info(pos.ty).ty else {
                    return failed(self, bad);
                };
                let at = self.read(pos, e).map_or(0, |v| v.int()).max(0) as u32;
                let (value, array) = if f == F::Serialize {
                    (from, to)
                } else {
                    (to, from)
                };
                let size = bits(value).div_ceil(8) * 8;
                if at.saturating_mul(8) >= bits(array) {
                    return failed(self, 0x8382);
                }
                if at.saturating_mul(8).saturating_add(size) > bits(array) {
                    return failed(self, 0x8253);
                }
                let inside = Ptr {
                    bit: array.bit + at * 8,
                    ..array
                };
                match f {
                    F::Serialize => self.copy(from, inside, bits(value)),
                    _ => self.copy(inside, to, bits(value)),
                };
                self.write(pos, e, &V::I(i64::from(at + size / 8)));
                Ok(V::I(0))
            }
            F::CharsToText => {
                let (Some(from), Some(to)) = (ptr(0), ptr(3)) else {
                    return failed(self, bad);
                };
                let (step, n, low, _) = cells(from);
                let first = (int(1) - low).max(0);
                let left = (n - first).max(0);
                let count = if int(2) == 0 { left } else { int(2).min(left) };
                let mut text = String::new();
                for i in 0..count {
                    self.burn()?;
                    let at = Ptr {
                        bit: from.bit + (first + i) as u32 * step,
                        ..from
                    };
                    let e = if step == 16 { Elem::WChar } else { Elem::Char };
                    let c = self.read(at, e).map_or(0, |v| v.int());
                    // Without a number it goes to the first zero.
                    if c == 0 && int(2) == 0 {
                        break;
                    }
                    text.push(char::from_u32(c as u32).unwrap_or('?'));
                }
                self.put_text(to, &text, prog);
                Ok(V::B(true))
            }
            F::TextToChars => {
                let (Some(from), Some(to)) = (ptr(0), ptr(2)) else {
                    return failed(self, bad);
                };
                let Ty::Text { max, wide } = prog.types.info(from.ty).ty else {
                    return failed(self, bad);
                };
                let area = self.mem.get(from.area as usize);
                let text = area
                    .and_then(|m| value::load_text(m, from.bit, max, wide))
                    .unwrap_or_default();
                let (step, n, low, _) = cells(to);
                let first = (int(1) - low).max(0);
                let mut count = 0;
                for (i, c) in text
                    .chars()
                    .enumerate()
                    .take_while(|(i, _)| first + (*i as i64) < n)
                {
                    let at = Ptr {
                        bit: to.bit + (first as u32 + i as u32) * step,
                        ..to
                    };
                    let e = if step == 16 { Elem::WChar } else { Elem::Char };
                    self.write(at, e, &V::I(c as i64));
                    count += 1;
                }
                Ok(V::I(count))
            }
            _ => Ok(V::None),
        }
    }

    pub(super) fn put_text(&mut self, to: Ptr, text: &str, prog: &Program) {
        if let Ty::Text { max, wide } = prog.types.info(to.ty).ty {
            if let Some(area) = self.mem.get_mut(to.area as usize) {
                self.f.good &= value::store_text(area, to.bit, max, wide, text).unwrap_or(false);
            }
        }
    }
}
