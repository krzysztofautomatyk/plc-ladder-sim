//! Names, addresses and constants.

use super::*;

impl<'b, 'a> Low<'b, 'a> {
    pub(super) fn constant(&mut self, ex: &Ex) -> Res<i64> {
        match self.ex(ex)?.e {
            E::Const(v) => Ok(v.int()),
            _ => Err("CASE needs constants".into()),
        }
    }

    pub fn bool(&mut self, ex: &Ex) -> Res<E> {
        let x = self.ex(ex)?;
        self.conv(x, Elem::Bool)
    }

    pub fn of(&mut self, ex: &Ex, elem: Elem) -> Res<E> {
        let x = self.ex(ex)?;
        self.conv(x, elem)
    }

    // -----------------------------------------------------------------------
    // Names
    // -----------------------------------------------------------------------

    pub fn literal(&mut self, text: &str) -> Res<X> {
        if text.to_ascii_uppercase().starts_with("P#") {
            return self.pointer(text);
        }
        let (v, kind) = value::literal(text).ok_or_else(|| format!("constant {text}"))?;
        let t = match kind {
            Kind::Int => T::Int,
            Kind::Real => T::Real,
            Kind::El(e) => T::El(e),
            Kind::Text => T::Text,
        };
        Ok(X { e: E::Const(v), t })
    }

    /// `P#DB10.DBX0.0 BYTE 20`
    fn pointer(&mut self, text: &str) -> Res<X> {
        let wrong = || format!("constant {text}");
        let mut words = text.get(2..).unwrap_or_default().split_whitespace();
        let start = words.next().ok_or_else(wrong)?;
        let (kind, count) = (words.next(), words.next());
        let (base, bit) = match address(start).ok_or_else(wrong)? {
            Address::Bits { area, bit, .. } => (area, bit),
            Address::Db {
                number: Some(n),
                bit,
                ..
            } => (*self.b.program.db_numbers.get(&n).ok_or_else(wrong)?, bit),
            _ => return Err(wrong()),
        };
        let place = Place {
            base: Base::Area(base),
            bit,
            idx: vec![],
        };
        let elem = kind
            .map_or(Some(Elem::Byte), Elem::by_name)
            .ok_or_else(wrong)?;
        let count: u32 = count.map_or(Ok(1), str::parse).map_err(|_| wrong())?;
        let ty = self
            .b
            .parse(&format!("Array[1..{count}] of {}", elem.name()), &[]);
        Ok(X {
            e: E::Addr(Box::new(place), ty),
            t: T::Agg(ty),
        })
    }

    pub fn path(&mut self, path: &Path) -> Res<Target> {
        let none = |base| Place {
            base,
            bit: 0,
            idx: vec![],
        };
        let (mut place, mut ty) = match &path.root {
            Root::Local(name) => match self.vars.get(&name.to_lowercase()).cloned() {
                Some(Var::At(Slot::Local(off), ty)) => (
                    Place {
                        bit: off,
                        ..none(Base::Local)
                    },
                    ty,
                ),
                Some(Var::At(Slot::Inst(off), ty)) => (
                    Place {
                        bit: off,
                        ..none(Base::Inst)
                    },
                    ty,
                ),
                Some(Var::Ref(n, ty)) => (none(Base::Ref(n)), ty),
                Some(Var::Const(text, kind)) => {
                    let mut x = self.literal(&text)?;
                    if let Some(elem) = Elem::by_name(&kind) {
                        x = X::el(self.conv(x, elem)?, elem);
                    }
                    return Ok(Target::Value(x));
                }
                None => return Err(format!("#{name}")),
            },
            Root::Global(name) => {
                let key = name.to_lowercase();
                if let Some(area) = self.b.program.db_names.get(&key).copied() {
                    let block = self.b.program.blocks.get((area - BLOCKS) as usize);
                    let ty = block.map_or(0, |b| b.ty);
                    if path.segs.is_empty() && !matches!(self.ty(ty), Ty::Struct(_)) {
                        return Err(format!("\"{name}\""));
                    }
                    (none(Base::Area(area)), ty)
                } else {
                    match self.b.program.tags.get(&key).cloned() {
                        Some(Tag::Var { ty, area, bit }) => (
                            Place {
                                bit,
                                ..none(Base::Area(area))
                            },
                            ty,
                        ),
                        Some(Tag::Const(text)) => return self.literal(&text).map(Target::Value),
                        Some(Tag::Timer(n)) => {
                            return Ok(Target::Value(X {
                                e: E::Const(V::I(i64::from(n))),
                                t: T::Timer(n),
                            }))
                        }
                        Some(Tag::Counter(n)) => {
                            return Ok(Target::Value(X {
                                e: E::Const(V::I(i64::from(n))),
                                t: T::Counter(n),
                            }))
                        }
                        // Numbers of the hardware: TIA Portal gives them out itself.
                        None if path.segs.is_empty() => {
                            if let Some(n) = self.b.module(name) {
                                return Ok(Target::Value(X::int(n)));
                            }
                            self.note("constant", name);
                            return Ok(Target::Value(X::int(0)));
                        }
                        None => return Err(format!("\"{name}\"")),
                    }
                }
            }
            Root::Absolute(text) => {
                let (base, bit, elem) = match address(text).ok_or_else(|| format!("%{text}"))? {
                    Address::Bits { area, bit, elem } => (Base::Area(area), bit, elem),
                    Address::Db {
                        number: Some(n),
                        bit,
                        elem,
                    } => {
                        let area = self.b.program.db_numbers.get(&n);
                        (
                            Base::Area(*area.ok_or_else(|| format!("%DB{n}"))?),
                            bit,
                            elem,
                        )
                    }
                    Address::Db { bit, elem, .. } => (Base::Opened(false), bit, elem),
                    Address::Local { bit, elem } => (Base::Local, bit + self.temps, elem),
                    Address::Timer(n) => {
                        return Ok(Target::Value(X {
                            e: E::Const(V::I(i64::from(n))),
                            t: T::Timer(n),
                        }))
                    }
                    Address::Counter(n) => {
                        return Ok(Target::Value(X {
                            e: E::Const(V::I(i64::from(n))),
                            t: T::Counter(n),
                        }))
                    }
                };
                (
                    Place {
                        base,
                        bit,
                        idx: vec![],
                    },
                    self.elem_id(elem),
                )
            }
        };
        let mut around = None;
        for seg in &path.segs {
            let (from, outer) = (place.bit, ty);
            (place, ty) = self.step(place, ty, seg)?;
            let field = matches!((seg, self.ty(outer)), (Seg::Field(_), Ty::Struct(_)));
            around = field.then(|| (place.bit - from, outer));
        }
        self.around = around;
        Ok(Target::At(place, ty))
    }

    fn step(&mut self, mut place: Place, ty: TyId, seg: &Seg) -> Res<(Place, TyId)> {
        match (seg, self.ty(ty).clone()) {
            (Seg::Field(name), Ty::Struct(s)) => {
                let f = s
                    .field(name)
                    .ok_or_else(|| format!("{}.{name}", self.name(ty)))?;
                if f.section == Section::InOut && !matches!(self.ty(f.ty), Ty::El(_)) {
                    return Err(format!(
                        "{}.{name}: InOut of another instance",
                        self.name(ty)
                    ));
                }
                place.bit += f.off;
                Ok((place, f.ty))
            }
            // `#db.%DBW0`
            (Seg::Field(name), Ty::El(elem)) if name.starts_with("%DB") => {
                let Some(Address::Db { bit, elem: of, .. }) = address(name) else {
                    return Err(name.clone());
                };
                let number = E::Load(Box::new(place), elem);
                let base = Base::Number(Box::new(number));
                Ok((
                    Place {
                        base,
                        bit,
                        idx: vec![],
                    },
                    self.elem_id(of),
                ))
            }
            (Seg::Index(all), Ty::Array { dims, of, stride }) => {
                if dims.is_empty() {
                    let [one] = all.as_slice() else {
                        return Err("Array[*] with several indices".into());
                    };
                    let e = self.of(one, Elem::DInt)?;
                    place.idx.push(Idx {
                        e,
                        low: 0,
                        high: 0,
                        stride,
                        open: true,
                    });
                    return Ok((place, of));
                }
                if all.len() != dims.len() {
                    return Err(format!("{} with {} indices", self.name(ty), all.len()));
                }
                let mut step = stride;
                for (ex, (low, high)) in all.iter().zip(&dims).rev() {
                    match self.of(ex, Elem::DInt)? {
                        E::Const(v) => {
                            let n = v.int();
                            if n < *low || n > *high {
                                return Err(format!("{}: no element {n}", self.name(ty)));
                            }
                            place.bit += (n - low) as u32 * step;
                        }
                        e => place.idx.push(Idx {
                            e,
                            low: *low,
                            high: *high,
                            stride: step,
                            open: false,
                        }),
                    }
                    step = step.saturating_mul((high - low + 1) as u32);
                }
                Ok((place, of))
            }
            (Seg::Index(all), Ty::Text { max, wide }) => {
                let [one] = all.as_slice() else {
                    return Err("one index for a character".into());
                };
                let e = self.of(one, Elem::DInt)?;
                let (head, size, elem) = if wide {
                    (32, 16, Elem::WChar)
                } else {
                    (16, 8, Elem::Char)
                };
                place.bit += head;
                place.idx.push(Idx {
                    e,
                    low: 1,
                    high: i64::from(max),
                    stride: size,
                    open: false,
                });
                Ok((place, self.elem_id(elem)))
            }
            (Seg::Slice(kind, n), Ty::El(elem)) => {
                let found =
                    slice(elem, *kind, *n).ok_or_else(|| format!("{}.%{kind}{n}", elem.name()))?;
                place.bit += found.0;
                Ok((place, self.elem_id(found.1)))
            }
            (Seg::Field(name), _) => Err(format!("{}.{name}", self.name(ty))),
            (Seg::Index(_), _) => Err(format!("{}[]", self.name(ty))),
            (Seg::Slice(kind, n), _) => Err(format!("{}.%{kind}{n}", self.name(ty))),
        }
    }

    pub fn name(&self, ty: TyId) -> String {
        self.b.program.types.info(ty).name.clone()
    }

    /// A variable that the program reads. `Q` and `ET` of a timer follow the clock.
    pub(super) fn fetch(&self, place: Place, ty: TyId) -> X {
        let timer = self.around.filter(|(off, outer)| {
            self.b.program.types.structure(*outer).is_some_and(|s| {
                let output = |f: &crate::s7::types::Field| {
                    f.off == *off && matches!(f.name.as_str(), "Q" | "ET")
                };
                s.field("_K1").is_some() && s.fields.iter().any(output)
            })
        });
        let (Some((off, outer)), Ty::El(e)) = (timer, self.ty(ty)) else {
            return self.load(place, ty);
        };
        let whole = Place {
            bit: place.bit - off,
            ..place.clone()
        };
        let parts = vec![
            E::Addr(Box::new(whole), outer),
            E::Addr(Box::new(place), ty),
        ];
        X::el(E::Fun(F::TimerPart, *e, parts), *e)
    }

    pub fn load(&self, place: Place, ty: TyId) -> X {
        if let (Ty::El(e), Some(spot)) = (self.ty(ty), Spot::of(&place)) {
            return X::el(E::At(spot, *e), *e);
        }
        let place = Box::new(place);
        match self.ty(ty) {
            Ty::El(e) => X::el(E::Load(place, *e), *e),
            Ty::Text { max, wide } => X {
                e: E::Text(place, *max, *wide),
                t: T::Text,
            },
            Ty::Pointer => X {
                e: E::Addr(place, 0),
                t: T::Ptr,
            },
            _ => X {
                e: E::Addr(place, ty),
                t: T::Agg(ty),
            },
        }
    }
}
