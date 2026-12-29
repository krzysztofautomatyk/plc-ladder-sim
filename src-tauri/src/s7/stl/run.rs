//! The accumulators at work.

use super::*;

impl Stl {
    /// Says whether the block ends here.
    pub fn run(&self, cpu: &mut Cpu, prog: &Program) -> Result<bool, Halt> {
        cpu.set_line(self.net, 0);
        cpu.stl.open = true;
        let mut at = 0;
        let mut inner: Vec<&Step> = Vec::new();
        loop {
            // Steps that belong together run before the next line.
            let step = match inner.pop() {
                Some(step) => step,
                None => {
                    let Some(step) = self.steps.get(at) else {
                        break;
                    };
                    at += 1;
                    step
                }
            };
            match step {
                Step::Many(all) => inner.extend(all.iter().rev()),
                Step::Push2 => cpu.stl.aside = (cpu.stl.a1, cpu.stl.a2),
                Step::Pop2 => (cpu.stl.a1, cpu.stl.a2) = cpu.stl.aside,
                Step::Line(line) => cpu.set_line(self.net, *line),
                Step::Bit(op, not, e) => {
                    let bit = cpu.eval(e, prog)?.bool() != *not;
                    cpu.stl.join(*op, bit);
                }
                Step::Open(op, not) => {
                    let s = &mut cpu.stl;
                    s.nest.push((s.rlo, s.open, s.before, *op, *not));
                    (s.rlo, s.open, s.before) = (true, true, false);
                }
                Step::Close => {
                    let s = &mut cpu.stl;
                    let inner = s.take();
                    if let Some((rlo, open, before, op, not)) = s.nest.pop() {
                        (s.rlo, s.open, s.before) = (rlo, open, before);
                        s.join(op, inner != not);
                    }
                }
                Step::Or => {
                    let s = &mut cpu.stl;
                    s.before |= s.rlo;
                    s.rlo = false;
                    s.open = true;
                }
                Step::Rlo(reg, then) => {
                    let rlo = cpu.stl.take();
                    cpu.set_reg(*reg, V::B(rlo));
                    cpu.list(then, prog)?;
                    cpu.stl.open = true;
                }
                Step::Edge(rising, bit) => {
                    let rlo = cpu.stl.take();
                    let f = if *rising { F::Rise } else { F::Fall };
                    let e = E::Fun(f, Elem::Bool, vec![bit.clone(), E::Const(V::B(rlo))]);
                    cpu.stl.rlo = cpu.eval(&e, prog)?.bool();
                }
                Step::Block(second, e) => {
                    let n = cpu.eval(e, prog)?.int() as u32;
                    let area = prog.db_numbers.get(&n).map(|area| (*area, n));
                    if let Some(b) = cpu.stl.blocks.get_mut(usize::from(*second)) {
                        *b = area;
                    }
                }
                Step::BlockFacts(second, length) => {
                    let block = cpu.stl.blocks.get(usize::from(*second)).copied().flatten();
                    let v = match (block, length) {
                        (Some((area, _)), true) => {
                            cpu.mem.get(area as usize).map_or(0, |m| m.len() as u32)
                        }
                        (Some((_, n)), false) => n,
                        _ => 0,
                    };
                    (cpu.stl.a2, cpu.stl.a1) = (cpu.stl.a1, v);
                }
                Step::Address(e, base) => {
                    let at = cpu.eval(e, prog)?.ptr().unwrap_or_default();
                    let code = match at.area {
                        crate::s7::ir::INPUTS => 0x81,
                        crate::s7::ir::OUTPUTS => 0x82,
                        crate::s7::ir::MARKERS => 0x83,
                        crate::s7::ir::LOCALS => 0x86,
                        _ => 0x84,
                    };
                    let own = if code == 0x86 {
                        cpu.frame_begin() + base
                    } else {
                        0
                    };
                    let raw = code << 24 | at.bit.wrapping_sub(own) & 0x00FF_FFFF;
                    (cpu.stl.a2, cpu.stl.a1) = (cpu.stl.a1, raw);
                }
                Step::ToAr(second) => {
                    let v = cpu.stl.a1;
                    if let Some(ar) = cpu.stl.ar.get_mut(usize::from(*second)) {
                        *ar = v;
                    }
                }
                Step::FromAr(second) => {
                    let v = cpu.stl.address(*second);
                    (cpu.stl.a2, cpu.stl.a1) = (cpu.stl.a1, v);
                }
                Step::SwapAr => cpu.stl.ar.swap(0, 1),
                Step::AddAr(second, n) => {
                    let n = n.unwrap_or(cpu.stl.a1 as u16 as i16 as i32 as u32);
                    if let Some(ar) = cpu.stl.ar.get_mut(usize::from(*second)) {
                        *ar = *ar & 0xFF00_0000 | ar.wrapping_add(n) & 0x00FF_FFFF;
                    }
                }
                Step::List(count) => {
                    let n = (cpu.stl.a1 & 0xFF) as usize;
                    // Behind every jump stands the line of the next one.
                    at += 2 * n.min(*count);
                }
                Step::Not => {
                    let rlo = cpu.stl.take();
                    cpu.stl.rlo = !rlo;
                }
                Step::Set(on) => {
                    cpu.stl.before = false;
                    (cpu.stl.rlo, cpu.stl.open) = (*on, true);
                }
                Step::Save => {
                    cpu.stl.saved = cpu.stl.take();
                    // BR is ENO for the one who calls.
                    cpu.set_eno(cpu.stl.saved);
                }
                Step::Load(e, elem) => {
                    let v = cpu.eval(e, prog)?;
                    let raw = match v {
                        V::S(text) => text.chars().fold(0u32, |n, c| n << 8 | u32::from(c as u8)),
                        v => crate::s7::exec::cast(&v, *elem, Elem::DWord).int() as u32,
                    };
                    let bits = elem.bits();
                    let raw = if bits < 32 {
                        raw & ((1 << bits) - 1)
                    } else {
                        raw
                    };
                    (cpu.stl.a2, cpu.stl.a1) = (cpu.stl.a1, raw);
                }
                Step::Transfer(reg, then) => {
                    cpu.set_reg(*reg, V::I(i64::from(cpu.stl.a1)));
                    cpu.list(then, prog)?;
                }
                Step::Math(op, num) => {
                    let s = &mut cpu.stl;
                    let (v, over) = number(*op, *num, &s.value(s.a2, *num), &s.value(s.a1, *num));
                    s.judge(&v, over);
                    if *num != Num::R && matches!(op, Op::Div | Op::Mod) && over && v.int() == 0 {
                        // Divided by zero: neither more nor less nor equal.
                        s.order = 2;
                    }
                    s.stored |= over;
                    s.a1 = match &v {
                        V::F(f) => (*f as f32).to_bits(),
                        v if *num == Num::I && matches!(op, Op::Add | Op::Sub) => {
                            s.a1 & 0xFFFF_0000 | u32::from(v.int() as u16)
                        }
                        v => v.int() as u32,
                    };
                }
                Step::Plus(n) => {
                    let s = &mut cpu.stl;
                    if i16::try_from(*n).is_ok() {
                        s.a1 =
                            s.a1 & 0xFFFF_0000 | u32::from((s.a1 as u16).wrapping_add(*n as u16));
                    } else {
                        s.a1 = s.a1.wrapping_add(*n as u32);
                    }
                }
                Step::Compare(op, num) => {
                    let s = &mut cpu.stl;
                    let (a, b) = (s.value(s.a2, *num), s.value(s.a1, *num));
                    let order = a.float().partial_cmp(&b.float());
                    s.order = order.map_or(2, |o| o as i8);
                    let yes = match op {
                        Op::Eq => s.order == 0,
                        Op::Ne => s.order != 0,
                        Op::Lt => s.order == -1,
                        Op::Le => matches!(s.order, 0 | -1),
                        Op::Gt => s.order == 1,
                        _ => matches!(s.order, 0 | 1),
                    };
                    (s.rlo, s.open, s.before) = (yes, false, false);
                }
                Step::Word(op, double, with) => {
                    let other = match with {
                        Some(e) => cpu.eval(e, prog)?.int() as u32,
                        None => cpu.stl.a2,
                    };
                    let s = &mut cpu.stl;
                    let out = match op {
                        Op::And => s.a1 & other,
                        Op::Or => s.a1 | other,
                        _ => s.a1 ^ other,
                    };
                    s.a1 = if *double {
                        out
                    } else {
                        s.a1 & 0xFFFF_0000 | out & 0xFFFF
                    };
                    let part = if *double { s.a1 } else { s.a1 & 0xFFFF };
                    s.order = i8::from(part != 0);
                }
                Step::Shift(f, elem, n) => {
                    let s = &cpu.stl;
                    let n = n.unwrap_or(s.a2 & 0xFF);
                    let x = if elem.signed() {
                        s.value(s.a1, if elem.bits() == 16 { Num::I } else { Num::D })
                    } else {
                        V::I(i64::from(s.a1))
                    };
                    let e = E::Fun(*f, *elem, vec![E::Const(x), E::Const(V::I(i64::from(n)))]);
                    let out = cpu.eval(&e, prog)?.int() as u32;
                    let s = &mut cpu.stl;
                    if n > 0 {
                        // CC 1 holds the bit that went last.
                        let size = elem.bits();
                        let from = if matches!(f, F::Shl | F::Rol) {
                            size.checked_sub(n)
                        } else {
                            Some(n - 1)
                        };
                        let bit = from.is_some_and(|i| i < 32 && s.a1 >> i & 1 == 1);
                        (s.order, s.over) = (i8::from(bit), false);
                    }
                    s.a1 = if elem.bits() == 16 {
                        s.a1 & 0xFFFF_0000 | out & 0xFFFF
                    } else {
                        out
                    };
                }
                Step::Convert(kind) => {
                    let s = &mut cpu.stl;
                    let real = |n: u32| f64::from(f32::from_bits(n));
                    let bits = |f: f64| (f as f32).to_bits();
                    let bcd = |n: u32, digits: u32| {
                        (0..digits)
                            .rev()
                            .fold(0i64, |all, i| all * 10 + i64::from(n >> (4 * i) & 15))
                    };
                    let digits = |n: u64, count: u32| {
                        (0..count).fold(0u32, |all, i| {
                            all | ((n / 10u64.pow(i) % 10) as u32 * 16u32.pow(i))
                        })
                    };
                    let low = |s: &State, n: u32| s.a1 & 0xFFFF_0000 | n & 0xFFFF;
                    s.a1 = match *kind {
                        "ITD" => s.a1 as u16 as i16 as i32 as u32,
                        "DTR" => bits(f64::from(s.a1 as i32)),
                        "RND" => real(s.a1).round_ties_even() as i32 as u32,
                        "TRUNC" => real(s.a1).trunc() as i32 as u32,
                        "RND+" => real(s.a1).ceil() as i32 as u32,
                        "RND-" => real(s.a1).floor() as i32 as u32,
                        "BTI" => {
                            let n = bcd(s.a1, 3);
                            low(s, if s.a1 >> 15 & 1 == 1 { -n } else { n } as u32)
                        }
                        "BTD" => {
                            let n = bcd(s.a1, 7);
                            if s.a1 >> 31 == 1 {
                                -n as u32
                            } else {
                                n as u32
                            }
                        }
                        "ITB" => {
                            let n = s.a1 as u16 as i16;
                            low(
                                s,
                                digits(u64::from(n.unsigned_abs()), 3)
                                    | if n < 0 { 0xF000 } else { 0 },
                            )
                        }
                        "DTB" => {
                            let n = s.a1 as i32;
                            digits(u64::from(n.unsigned_abs()), 7)
                                | if n < 0 { 0xF000_0000 } else { 0 }
                        }
                        "INVI" => low(s, !s.a1),
                        "INVD" => !s.a1,
                        "NEGI" => low(s, (s.a1 as u16 as i16).wrapping_neg() as u32),
                        "NEGD" => (s.a1 as i32).wrapping_neg() as u32,
                        "NEGR" => bits(-real(s.a1)),
                        "ABS" => bits(real(s.a1).abs()),
                        "SQR" => bits(real(s.a1).powi(2)),
                        "SQRT" => bits(real(s.a1).sqrt()),
                        "LN" => bits(real(s.a1).ln()),
                        "EXP" => bits(real(s.a1).exp()),
                        "SIN" => bits(real(s.a1).sin()),
                        "COS" => bits(real(s.a1).cos()),
                        "TAN" => bits(real(s.a1).tan()),
                        "CAW" => low(s, u32::from((s.a1 as u16).swap_bytes())),
                        _ => s.a1.swap_bytes(),
                    };
                }
                Step::Swap => std::mem::swap(&mut cpu.stl.a1, &mut cpu.stl.a2),
                Step::Push => cpu.stl.a2 = cpu.stl.a1,
                Step::Pop => cpu.stl.a1 = cpu.stl.a2,
                Step::Count(n) => {
                    let s = &mut cpu.stl;
                    s.a1 = s.a1 & 0xFFFF_FF00 | u32::from((s.a1 as u8).wrapping_add(*n as u8));
                }
                Step::Jump(when, to) => {
                    if cpu.stl.jumps(*when) {
                        cpu.burn()?;
                        cpu.stl.open = true;
                        at = *to;
                    }
                }
                Step::End(always) => {
                    if *always || cpu.stl.take() {
                        return Ok(true);
                    }
                    (cpu.stl.rlo, cpu.stl.open) = (true, true);
                }
                Step::Run(then) => {
                    cpu.list(then, prog)?;
                    cpu.stl.open = true;
                }
                Step::Counter(n, what) => {
                    let rlo = cpu.stl.take();
                    let word = i64::from(cpu.stl.a1 & 0xFFF);
                    let preset = (word >> 8) * 100 + (word >> 4 & 15) * 10 + (word & 15);
                    cpu.count_edge(i64::from(*n), *what, rlo, preset);
                    cpu.stl.open = true;
                }
                Step::Timer(n, kind) => {
                    let rlo = cpu.stl.take();
                    let ms = crate::s7::value::s5_ms(cpu.stl.a1 as u16);
                    let c = |n: i64| E::Const(V::I(n));
                    let reset = *kind < 0;
                    let args = vec![
                        c(i64::from(*n)),
                        c((*kind).max(0)),
                        E::Const(V::B(rlo && !reset)),
                        c(ms),
                        E::Const(V::B(rlo && reset)),
                    ];
                    if !reset || rlo {
                        cpu.eval(&E::Fun(F::S5, Elem::Bool, args), prog)?;
                    }
                    cpu.stl.open = true;
                }
            }
        }
        Ok(false)
    }
}
