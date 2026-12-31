//! Memory behind an address.

use super::*;

impl Cpu {
    // -----------------------------------------------------------------------
    // Places
    // -----------------------------------------------------------------------

    #[inline(never)]
    pub(super) fn ptr(&mut self, p: &Place, prog: &Program) -> Ran<Option<Ptr>> {
        let mut open = None;
        let base = match &p.base {
            Base::Area(area) => Ptr {
                area: *area,
                bit: 0,
                ty: 0,
            },
            Base::Local => Ptr {
                area: LOCALS,
                bit: self.f.local,
                ty: 0,
            },
            Base::Inst => self.f.inst,
            Base::Ref(n) => match self.refs.get(self.f.refs + *n as usize).copied().flatten() {
                Some(at) => {
                    open = Some(at.ty);
                    at
                }
                None => {
                    self.wrong("pointer", "")?;
                    return Ok(None);
                }
            },
            Base::Opened(second) => match self.stl.opened(*second) {
                Some(area) => Ptr {
                    area,
                    bit: 0,
                    ty: 0,
                },
                None => {
                    self.wrong("block", "DB0")?;
                    return Ok(None);
                }
            },
            Base::Far(far) => {
                let raw = match &far.from {
                    Ok(second) => self.stl.address(*second),
                    Err(e) => self.eval(e, prog)?.int() as u32,
                };
                // Sixteen bits of a word are a pointer too, in the double word.
                let bit = raw & 0x00FF_FFFF;
                let area = match (far.area, raw >> 24) {
                    ('L', _) | (' ', 0x86 | 0x87) => Some(LOCALS),
                    ('I', _) | (' ', 0x81) => Some(INPUTS),
                    ('Q', _) | (' ', 0x82) => Some(OUTPUTS),
                    ('M', _) | (' ', 0x83) => Some(MARKERS),
                    ('D', _) | (' ', 0x84) => self.stl.opened(false),
                    ('N', _) | (' ', 0x85) => self.stl.opened(true),
                    _ => None,
                };
                match area {
                    Some(LOCALS) => Ptr {
                        area: LOCALS,
                        bit: self.f.local + far.temps + bit,
                        ty: 0,
                    },
                    Some(area) => Ptr { area, bit, ty: 0 },
                    None => {
                        self.wrong("pointer", format!("16#{raw:08X}"))?;
                        return Ok(None);
                    }
                }
            }
            Base::Number(e) => {
                let n = self.eval(e, prog)?.int();
                let area = u32::try_from(n).ok().and_then(|n| prog.db_numbers.get(&n));
                match area {
                    Some(area) => Ptr {
                        area: *area,
                        bit: 0,
                        ty: 0,
                    },
                    None => {
                        self.wrong("block", format!("DB{n}"))?;
                        return Ok(None);
                    }
                }
            }
        };
        let mut bit = base.bit.wrapping_add(p.bit);
        for idx in &p.idx {
            let n = self.eval(&idx.e, prog)?.int();
            let (mut low, mut high) = (idx.low, idx.high);
            if idx.open {
                if let Some(Ty::Array { dims, .. }) = open.map(|ty| &prog.types.info(ty).ty) {
                    (low, high) = dims.first().copied().unwrap_or((0, 0));
                }
            }
            if n < low || n > high {
                self.wrong("index", format!("[{n}] {low}..{high}"))?;
                return Ok(None);
            }
            bit = bit.wrapping_add(((n - low) as u32).wrapping_mul(idx.stride));
        }
        Ok(Some(Ptr {
            area: base.area,
            bit,
            ty: open.unwrap_or(0),
        }))
    }

    pub fn read(&self, at: Ptr, elem: Elem) -> Option<V> {
        value::load(self.mem.get(at.area as usize)?, at.bit, elem)
    }

    pub fn write(&mut self, at: Ptr, elem: Elem, v: &V) -> Option<()> {
        value::store(self.mem.get_mut(at.area as usize)?, at.bit, elem, v)
    }

    pub(super) fn bit(&self, at: Ptr, off: u32) -> bool {
        self.read(
            Ptr {
                bit: at.bit + off,
                ..at
            },
            Elem::Bool,
        )
        .is_some_and(|v| v.bool())
    }

    pub(super) fn set_bit(&mut self, at: Ptr, off: u32, on: bool) {
        self.write(
            Ptr {
                bit: at.bit + off,
                ..at
            },
            Elem::Bool,
            &V::B(on),
        );
    }

    /// Room for characters behind a pointer; a parameter `String` takes that of its operand.
    pub(super) fn text_room(&self, p: &Place, at: Ptr, max: u32, prog: &Program) -> u32 {
        match (&p.base, &prog.types.info(at.ty).ty) {
            (Base::Ref(_), Ty::Text { max, .. }) if p.bit == 0 && p.idx.is_empty() => *max,
            _ => max,
        }
    }

    pub fn copy(&mut self, from: Ptr, to: Ptr, bits: u32) -> Option<()> {
        if from.bit.is_multiple_of(8) && to.bit.is_multiple_of(8) && bits.is_multiple_of(8) {
            let place = |p: Ptr| (p.area as usize, (p.bit / 8) as usize);
            return self.mem.copy(place(from), place(to), (bits / 8) as usize);
        }
        // Through a copy of the part, because the two can overlap.
        let first = (from.bit / 8) as usize;
        let last = first + (bits as usize).div_ceil(8) + 1;
        let area = self.mem.get(from.area as usize)?;
        let part = area.get(first..last.min(area.len()))?.to_vec();
        copy_bits(
            &part,
            from.bit % 8,
            self.mem.get_mut(to.area as usize)?,
            to.bit,
            bits,
        )
    }

    /// Where the temporary variables and parameters of the block that runs begin.
    pub fn frame_begin(&self) -> u32 {
        self.f.local
    }

    pub fn set_reg(&mut self, reg: u32, v: V) {
        if reg < SHOWN && reg & SLOT != 0 {
            let at = Ptr {
                area: LOCALS,
                bit: self.f.local + (reg & (WIDE - 1)),
                ty: 0,
            };
            let elem = if reg & WIDE != 0 {
                Elem::DWord
            } else {
                Elem::Bool
            };
            self.write(at, elem, &v);
            return;
        }
        let held = match reg.checked_sub(SHOWN) {
            Some(shown) => self.shown.get_mut(self.f.shown + shown as usize),
            None => self.regs.get_mut(self.f.regs + reg as usize),
        };
        if let Some(r) = held {
            *r = v;
        }
    }

    pub fn set_line(&mut self, net: u32, line: u32) {
        (self.f.net, self.f.line) = (net, line);
        // What the program has written over a forced variable is gone before anything reads it.
        if !self.forces.is_empty() {
            self.hold();
        }
    }
}
