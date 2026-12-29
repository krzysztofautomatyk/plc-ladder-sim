//! Instructions that work out a value.

use super::*;

impl Cpu {
    #[inline(never)]
    pub(super) fn fun(&mut self, f: F, elem: Elem, a: &[V], prog: &Program) -> Ran<V> {
        let v = |i: usize| a.get(i).cloned().unwrap_or_default();
        let int = |i: usize| a.get(i).map_or(0, V::int);
        let float = |i: usize| a.get(i).map_or(0.0, V::float);
        let text = |i: usize| a.get(i).map(V::text).unwrap_or_default();
        let ptr = |i: usize| a.get(i).and_then(V::ptr);
        let own = |f: f64| {
            V::F(if elem == Elem::Real {
                f64::from(f as f32)
            } else {
                f
            })
        };
        let bits = elem.bits();
        let mask = if bits >= 64 {
            u64::MAX
        } else {
            (1u64 << bits) - 1
        };
        Ok(match f {
            F::Abs if elem.float() => V::F(float(0).abs()),
            F::Abs => {
                let n = int(0).wrapping_abs();
                self.f.good &= wrap(n, elem) == n;
                V::I(wrap(n, elem))
            }
            F::Min | F::Max => {
                let mut best = v(0);
                for x in a.iter().skip(1) {
                    let less = self.binary(Op::Lt, elem, x, &best).bool();
                    if less == (f == F::Min) && *x != best {
                        best = x.clone();
                    }
                }
                best
            }
            F::Limit => {
                let (low, x, high) = (v(0), v(1), v(2));
                if self.binary(Op::Gt, elem, &low, &high).bool() {
                    self.f.good = false;
                    x
                } else if self.binary(Op::Lt, elem, &x, &low).bool() {
                    low
                } else if self.binary(Op::Gt, elem, &x, &high).bool() {
                    high
                } else {
                    x
                }
            }
            F::Sqr
            | F::Sqrt
            | F::Ln
            | F::Exp
            | F::Sin
            | F::Cos
            | F::Tan
            | F::Asin
            | F::Acos
            | F::Atan
            | F::Frac => {
                let x = float(0);
                let y = match f {
                    F::Sqr => x * x,
                    F::Sqrt => x.sqrt(),
                    F::Ln => x.ln(),
                    F::Exp => x.exp(),
                    F::Sin => x.sin(),
                    F::Cos => x.cos(),
                    F::Tan => x.tan(),
                    F::Asin => x.asin(),
                    F::Acos => x.acos(),
                    F::Atan => x.atan(),
                    _ => x.fract(),
                };
                self.f.good &= y.is_finite();
                own(y)
            }
            F::Shl | F::Shr | F::Rol | F::Ror => {
                let x = int(0) as u64 & mask;
                let n = int(1).clamp(0, 64) as u32;
                let turn = if bits > 0 {
                    int(1).max(0) as u32 % bits
                } else {
                    0
                };
                let out = match f {
                    F::Shl => x.checked_shl(n).unwrap_or(0),
                    F::Shr if elem.signed() => (int(0) >> n.min(63)) as u64,
                    F::Shr => x.checked_shr(n).unwrap_or(0),
                    _ if turn == 0 => x,
                    F::Rol => x << turn | x >> (bits - turn),
                    _ => x >> turn | x << (bits - turn),
                };
                V::I(wrap(out as i64, elem))
            }
            F::Swap => {
                let x = int(0) as u64;
                V::I(wrap((x.swap_bytes() >> (64 - bits.min(64))) as i64, elem))
            }
            F::Encode => {
                let x = int(0) as u64;
                self.f.good &= x != 0;
                V::I(if x == 0 {
                    0
                } else {
                    i64::from(x.trailing_zeros())
                })
            }
            F::Decode => V::I(wrap(1i64.wrapping_shl(int(0) as u32 % bits.max(1)), elem)),
            F::BitCount => V::I(i64::from((int(0) as u32).count_ones())),
            F::Round | F::Trunc | F::Ceil | F::Floor => {
                let x = float(0);
                let y = match f {
                    F::Round => x.round_ties_even(),
                    F::Trunc => x.trunc(),
                    F::Ceil => x.ceil(),
                    _ => x.floor(),
                };
                if elem.float() {
                    own(y)
                } else {
                    self.f.good &= fits(y, elem);
                    V::I(wrap(y as i64, elem))
                }
            }
            F::Norm | F::Scale => {
                let (low, x, high) = (float(0), float(1), float(2));
                let y = if f == F::Norm {
                    (x - low) / (high - low)
                } else {
                    x * (high - low) + low
                };
                self.f.good &= low < high && y.is_finite();
                if elem.float() {
                    own(y)
                } else {
                    self.f.good &= fits(y, elem);
                    V::I(wrap(y.round_ties_even() as i64, elem))
                }
            }
            F::Sel => v(if v(0).bool() { 2 } else { 1 }),
            F::Mux => {
                let otherwise = int(1) == 1;
                let count = a.len() as i64 - 2 - i64::from(otherwise);
                let k = int(0);
                if (0..count).contains(&k) {
                    v(k as usize + 2)
                } else {
                    self.f.good = false;
                    if otherwise {
                        v(a.len() - 1)
                    } else {
                        v(2)
                    }
                }
            }
            F::Len => V::I(text(0).chars().count() as i64),
            F::Concat => V::S(
                a.iter()
                    .map(|t| t.text().to_string())
                    .collect::<String>()
                    .into(),
            ),
            F::Left | F::Right | F::Mid | F::Delete | F::Insert | F::Replace | F::Find => {
                self.texts(f, a)
            }
            F::ToText | F::ToTextPlain => {
                let sign = f == F::ToText;
                V::S(match &v(0) {
                    V::F(x) => exponent(*x, elem == Elem::LReal).into(),
                    V::B(b) => String::from(if *b { "TRUE" } else { "FALSE" }).into(),
                    x if elem == Elem::ULInt => (x.int() as u64).to_string().into(),
                    x if elem.integer() => {
                        let n = x.int();
                        if sign && n >= 0 && elem.signed() {
                            format!("+{n}").into()
                        } else {
                            n.to_string().into()
                        }
                    }
                    x => {
                        let shown = value::show(x, Some(elem));
                        shown
                            .split_once('#')
                            .map_or(shown.as_str(), |(_, t)| t)
                            .to_string()
                            .into()
                    }
                })
            }
            F::FromText => {
                let raw = text(0);
                let raw = raw.trim();
                let typed = raw.contains('#').then(|| value::literal(raw)).flatten();
                if let Some((v, _)) = typed {
                    return Ok(v);
                }
                // It reads as far as there is a number; an exponent is none.
                let end = raw.char_indices().find(|(i, c)| {
                    !(c.is_ascii_digit()
                        || (*i == 0 && "+-".contains(*c))
                        || elem.float() && *c == '.')
                });
                let digits = raw
                    .get(..end.map_or(raw.len(), |(i, _)| i))
                    .unwrap_or_default();
                let number = digits.parse::<f64>().ok();
                self.f.good &= number.is_some() && end.is_none();
                match number {
                    Some(n) if elem.float() => own(n),
                    Some(n) => {
                        self.f.good &= fits(n, elem);
                        V::I(wrap(
                            digits.trim_start_matches('+').parse().unwrap_or(n as i64),
                            elem,
                        ))
                    }
                    None if elem.float() => V::F(0.0),
                    None => V::I(0),
                }
            }
            F::TextOfChar => V::S(
                char::from_u32(int(0) as u32)
                    .map(String::from)
                    .unwrap_or_default()
                    .into(),
            ),
            F::CharOfText => V::I(text(0).chars().next().map_or(0, |c| c as i64)),
            F::ReadDtl => ptr(0)
                .and_then(|at| self.read_dtl(at))
                .map_or(V::I(0), V::I),
            F::WriteDtl => {
                if let Some(at) = ptr(0) {
                    self.write_dtl(at, int(1));
                }
                V::B(true)
            }
            F::BlockMove
            | F::BlockFill
            | F::CellsMove
            | F::CellsFill
            | F::VariantMove
            | F::Serialize
            | F::Deserialize
            | F::CharsToText
            | F::TextToChars => self.moves(f, a, prog)?,
            F::Peek | F::Poke => {
                let area = match int(0) {
                    0x81 => Some(INPUTS),
                    0x82 => Some(OUTPUTS),
                    0x83 => Some(MARKERS),
                    0x84 => u32::try_from(int(1))
                        .ok()
                        .and_then(|n| prog.db_numbers.get(&n).copied()),
                    _ => None,
                };
                let bit = u32::try_from(int(2))
                    .ok()
                    .and_then(|b| b.checked_mul(8)?.checked_add(int(3) as u32 & 7));
                let at = area.zip(bit).map(|(area, bit)| Ptr { area, bit, ty: 0 });
                let done = match (at, f) {
                    (Some(at), F::Peek) => self.read(at, elem),
                    (Some(at), _) => self.write(at, elem, &v(4)).map(|()| V::B(true)),
                    _ => None,
                };
                match done {
                    Some(v) => v,
                    None => self.wrong(
                        "pointer",
                        format!("16#{:X} DB{} {}", int(0), int(1), int(2)),
                    )?,
                }
            }
            F::Clock => V::I(self.time()),
            F::LocalClock => V::I(self.time() + self.zone),
            F::SetClock => {
                self.clock =
                    int(0) - self.now * 1_000_000 - if int(1) == 1 { self.zone } else { 0 };
                V::I(0)
            }
            F::Ticks => V::I(self.now & 0x7FFF_FFFF),
            F::Runtime => {
                let Some(at) = ptr(0) else {
                    return Ok(V::F(0.0));
                };
                let before = self.read(at, Elem::LReal).map_or(0.0, |v| v.float());
                let now = self.now as f64 / 1000.0;
                self.write(at, Elem::LReal, &V::F(now));
                V::F(if before == 0.0 { 0.0 } else { now - before })
            }
            F::RuntimeInfo => {
                // Cycle times: the simulator has one that is always the same.
                if let Some(at) = ptr(1) {
                    if let Ty::El(e) = prog.types.info(at.ty).ty {
                        let ns = self.cycle * 1_000_000;
                        let n = if e == Elem::LTime { ns } else { self.cycle };
                        self.write(at, e, &V::I(n));
                    }
                }
                V::I(0)
            }
            F::CountOf => {
                let dims = ptr(0).and_then(|at| match &prog.types.info(at.ty).ty {
                    Ty::Array { dims, .. } => Some(dims.clone()),
                    _ => None,
                });
                let first = dims
                    .as_ref()
                    .and_then(|d| d.first())
                    .copied()
                    .unwrap_or((0, -1));
                V::I(match int(1) {
                    1 => first.0,
                    2 => first.1,
                    _ => dims.map_or(0, |d| d.iter().map(|(low, high)| high - low + 1).product()),
                })
            }
            F::Rise | F::Fall => {
                let Some(at) = ptr(0) else {
                    return Ok(V::B(false));
                };
                let (was, is) = (self.bit(at, 0), v(1).bool());
                self.set_bit(at, 0, is);
                V::B(if f == F::Rise { is && !was } else { was && !is })
            }
            F::System => {
                if let (Some(at), Some(kind)) = (ptr(0), System::by_number(int(1))) {
                    self.system(kind, at, prog);
                }
                V::B(true)
            }
            F::TimerPart => {
                if let Some(at) = ptr(0) {
                    self.refresh_timer(at, prog);
                }
                ptr(1).and_then(|at| self.read(at, elem)).unwrap_or(V::None)
            }
            F::S5 => {
                self.old_timer(int(0), int(1), v(2).bool(), int(3), v(4).bool());
                V::B(true)
            }
            F::S5Done => V::B(self.old_look(int(0)).1),
            F::S5Rest => V::I(self.old_look(int(0)).0),
            F::Counter => {
                self.old_counter(
                    int(0),
                    [v(1).bool(), v(2).bool(), v(3).bool()],
                    int(4),
                    v(5).bool(),
                );
                V::B(true)
            }
            F::CounterValue if elem == Elem::Bool => V::B(self.counted(int(0)) > 0),
            F::CounterValue => V::I(self.counted(int(0))),
            F::ReadModule | F::WriteModule => {
                let module = usize::try_from(int(0) - FIRST_MODULE)
                    .ok()
                    .and_then(|i| prog.modules.get(i));
                let read = f == F::ReadModule;
                let (Some(module), Some(record)) = (module, ptr(1)) else {
                    self.f.good = false;
                    return Ok(V::I(i64::from(0x8090u16 as i16)));
                };
                let (begin, bytes) = if read { module.inputs } else { module.outputs };
                let area = if read { INPUTS } else { OUTPUTS };
                let image = Ptr {
                    area,
                    bit: begin * 8,
                    ty: 0,
                };
                let bits = (bytes * 8).min(prog.types.info(record.ty).bits);
                if bits == 0 {
                    self.f.good = false;
                    return Ok(V::I(i64::from(0x80B1u16 as i16)));
                }
                if read {
                    self.copy(image, record, bits)
                } else {
                    self.copy(record, image, bits)
                };
                V::I(0)
            }
            F::ResetTimer => {
                if let Some(at) = ptr(0) {
                    self.reset_timer(at, prog);
                }
                V::B(true)
            }
            F::PresetTimer => {
                let pt =
                    ptr(0).and_then(|at| Some((at, prog.types.structure(at.ty)?.field("PT")?)));
                if let Some((at, f)) = pt {
                    if let Ty::El(e) = prog.types.info(f.ty).ty {
                        self.write(
                            Ptr {
                                bit: at.bit + f.off,
                                ..at
                            },
                            e,
                            &v(1),
                        );
                    }
                }
                V::B(true)
            }
            F::Combine => V::I((int(0) + 7305) * DAY_MS * 1_000_000 + int(1)),
            F::Valid => V::B(float(0).is_finite()),
        })
    }
}

/// `+1.234560E+002`, as STEP 7 writes a number with a point.
fn exponent(x: f64, long: bool) -> String {
    let digits = if long { 14 } else { 6 };
    let text = format!("{x:+.digits$E}");
    match text.split_once('E') {
        Some((mantissa, power)) => {
            let n: i32 = power.parse().unwrap_or(0);
            let sign = if n < 0 { '-' } else { '+' };
            format!("{mantissa}E{sign}{:03}", n.abs())
        }
        None => text,
    }
}
