//! Assignments and calls.

use super::*;

impl<'b, 'a> Low<'b, 'a> {
    // -----------------------------------------------------------------------
    // Writing
    // -----------------------------------------------------------------------

    pub fn assign(&mut self, path: &Path, x: X) -> Res<()> {
        let Target::At(place, ty) = self.path(path)? else {
            return Err("a constant cannot be written".into());
        };
        let x = match *self.ty(ty) {
            // Shown as it is written, and not read again: an index can have changed.
            Ty::El(e) => {
                let v = self.conv(x, e)?;
                self.seen(X::el(v, e), path)
            }
            _ => x,
        };
        self.put(place, ty, x)
    }

    pub fn put(&mut self, place: Place, ty: TyId, x: X) -> Res<()> {
        let s = match self.ty(ty).clone() {
            Ty::El(e) => {
                let v = self.conv(x, e)?;
                match Spot::of(&place) {
                    Some(spot) => S::Put(spot, e, v),
                    None => S::Set(Box::new(place), e, v),
                }
            }
            Ty::Text { max, wide } => S::SetText(Box::new(place), max, wide, self.text(x)?),
            Ty::Struct(_) | Ty::Array { .. } => match x.t {
                T::Agg(from) => {
                    let bits = |ty| self.b.program.types.info(ty).bits;
                    let n = bits(ty).min(bits(from));
                    if n == 0 {
                        return Err(format!("{} := {}", self.name(ty), self.name(from)));
                    }
                    S::Copy(Box::new(place), n, x.e)
                }
                T::Ptr => S::Copy(Box::new(place), self.b.program.types.info(ty).bits, x.e),
                T::El(_) if self.is_dtl(ty) => {
                    let ns = self.conv(x, Elem::Ldt)?;
                    let to = E::Addr(Box::new(place), ty);
                    S::Eval(E::Fun(F::WriteDtl, Elem::Bool, vec![to, ns]))
                }
                _ => return Err(format!("a value for {}", self.name(ty))),
            },
            Ty::Pointer => {
                let to = E::Addr(Box::new(place), 0);
                S::Eval(E::Fun(
                    F::BlockMove,
                    Elem::Int,
                    vec![self.pointer_of(x)?, to],
                ))
            }
            _ => return Err(format!("a value for {}", self.name(ty))),
        };
        self.out.push(s);
        Ok(())
    }

    /// The address of a value; one without a place of its own gets one in the frame.
    pub fn pointer_of(&mut self, x: X) -> Res<E> {
        match x.t {
            T::Agg(_) | T::Ptr => Ok(x.e),
            T::Text => {
                if let E::Text(place, max, wide) = x.e {
                    let ty = self.b.parse(
                        &format!("{}[{max}]", if wide { "WString" } else { "String" }),
                        &[],
                    );
                    return Ok(E::Addr(place, ty));
                }
                let ty = self.b.parse("String", &[]);
                self.placed(ty, x)
            }
            _ => match x.e {
                E::Load(place, e) => Ok(E::Addr(place, self.elem_id(e))),
                E::At(spot, e) => Ok(E::Addr(Box::new(spot.place()), self.elem_id(e))),
                // The place of the member, not of a copy of it.
                E::Fun(F::TimerPart, _, mut parts) if parts.len() == 2 => Ok(parts.swap_remove(1)),
                E::Keep(_, inner) => self.pointer_of(X { e: *inner, t: x.t }),
                _ => {
                    let e = x.elem().ok_or("a value without a type")?;
                    let ty = self.elem_id(e);
                    self.placed(ty, x)
                }
            },
        }
    }

    fn placed(&mut self, ty: TyId, x: X) -> Res<E> {
        let Slot::Local(bit) = self.local(ty) else {
            return Err("no room".into());
        };
        let place = Place {
            base: Base::Local,
            bit,
            idx: vec![],
        };
        self.put(place.clone(), ty, x)?;
        Ok(E::Addr(Box::new(place), ty))
    }

    pub fn value(&mut self, a: &A) -> Res<X> {
        match a {
            A::Ex(ex) => self.ex(ex),
            A::X(x) => Ok(x.clone()),
        }
    }

    /// Writes to where an output goes.
    pub fn give(&mut self, a: &A, x: X) -> Res<()> {
        match a {
            A::Ex(Ex::Var(path)) => self.assign(path, x),
            A::X(X { e: E::Reg(reg), .. }) => {
                self.out.push(S::Reg(*reg, x.e));
                Ok(())
            }
            _ => Err("an output needs a variable".into()),
        }
    }

    // -----------------------------------------------------------------------
    // Calls
    // -----------------------------------------------------------------------

    pub fn call(&mut self, callee: &Callee, args: &[Arg]) -> Res<Option<X>> {
        let named: Vec<Named> = args
            .iter()
            .map(|a| Named {
                name: a.name.clone().unwrap_or_default(),
                out: a.out,
                a: A::Ex(a.ex.clone()),
            })
            .collect();
        match callee {
            Callee::Name(name) => self.instruction(name, &named, &[]),
            Callee::Path(path) => {
                if let (Root::Global(name), true) = (&path.root, path.segs.is_empty()) {
                    if self.b.program.code_names.contains_key(&name.to_lowercase()) {
                        return self.block_call(name, None, named);
                    }
                }
                // `#timer.TON(...)`
                let mut path = path.clone();
                let method = match path.segs.last() {
                    Some(Seg::Field(name))
                        if crate::s7::types::instance_type(name, "") != *name =>
                    {
                        let name = name.clone();
                        path.segs.pop();
                        Some(name)
                    }
                    _ => None,
                };
                self.instance_call(&path, method, named)?;
                Ok(None)
            }
        }
    }

    /// A block or an instruction with the instance that stands above its box.
    pub fn instance_call(
        &mut self,
        path: &Path,
        method: Option<String>,
        args: Vec<Named>,
    ) -> Res<()> {
        let Target::At(place, ty) = self.path(path)? else {
            return Err("an instance is needed".into());
        };
        let Some(s) = self.b.program.types.structure(ty) else {
            return Err(format!("{} is no instance", self.name(ty)));
        };
        if let Some(fb) = s.fb.clone() {
            return self.block_call(&fb, Some(place), args).map(|_| ());
        }
        let system = method.or_else(|| s.system.clone());
        let Some(system) = system else {
            return Err(format!("{} is no instance", self.name(ty)));
        };
        self.system_call(&system, place, ty, args)
    }

    fn system_call(&mut self, name: &str, place: Place, ty: TyId, args: Vec<Named>) -> Res<()> {
        let kind = crate::s7::exec::System::by_name(name);
        if kind.is_none() {
            self.note("stub", name);
        }
        let s = self
            .b
            .program
            .types
            .structure(ty)
            .cloned()
            .unwrap_or_default();
        let part = |f: &crate::s7::types::Field| Place {
            bit: place.bit + f.off,
            ..place.clone()
        };
        // STEP 7: "The value at the PT input is written to the PT parameter in the instance data
        // when the edge changes at the IN input", so not while it runs.
        let timer = kind.is_some_and(crate::s7::exec::System::is_timer);
        let mut inputs: Vec<&Named> = args.iter().filter(|a| !a.out).collect();
        inputs.sort_by_key(|a| timer && a.name.eq_ignore_ascii_case("PT"));
        for arg in inputs {
            // The buffers of a communication block have no place in its instance.
            let Some(f) = s.field(&arg.name) else {
                continue;
            };
            let x = self.value(&arg.a)?;
            let changes = s
                .field("IN")
                .zip(s.field("_IN"))
                .filter(|_| timer && f.name == "PT");
            if let Some((input, before)) = changes {
                let (now, before) = (
                    self.load(part(input), input.ty),
                    self.load(part(before), before.ty),
                );
                let mut when = E::Odd(vec![now.e, before.e]);
                // A pulse has the length that it began with, also when its input goes off.
                let pulse = kind == Some(crate::s7::exec::System::Tp);
                if let Some(q) = s.field("Q").filter(|_| pulse) {
                    let q = self.load(part(q), q.ty);
                    when = E::All(vec![when, E::Not(Box::new(q.e))]);
                }
                let (place, ty) = (part(f), f.ty);
                self.when(when, |s| s.put(place, ty, x))?;
                continue;
            }
            self.put(part(f), f.ty, x)?;
        }
        if let Some(kind) = kind {
            let at = E::Addr(Box::new(place.clone()), ty);
            let kind = E::Const(V::I(kind as i64));
            self.out
                .push(S::Eval(E::Fun(F::System, Elem::Bool, vec![at, kind])));
        }
        for arg in args.iter().filter(|a| a.out) {
            let Some(f) = s.field(&arg.name) else {
                // For example the `CV` of a block that does nothing.
                continue;
            };
            let x = self.load(part(f), f.ty);
            self.give(&arg.a, x)?;
        }
        Ok(())
    }

    /// Hands the parameters over, runs the block and fetches what it gives back.
    pub fn block_call(
        &mut self,
        name: &str,
        inst: Option<Place>,
        args: Vec<Named>,
    ) -> Res<Option<X>> {
        let code = self.b.program.code_names.get(&name.to_lowercase()).copied();
        let code = code.ok_or_else(|| format!("\"{name}\""))?;
        let Some(target) = self.b.program.codes.get(code as usize) else {
            return Err(format!("\"{name}\""));
        };
        let params = target.params.clone();
        let (class, empty, named) = (target.class.clone(), target.empty, target.name.clone());
        if class == "FB" && inst.is_none() {
            return Err(format!("\"{name}\" without an instance"));
        }
        if empty {
            self.note("code", named);
        }
        let standard = self.b.standard.get(code as usize).copied().unwrap_or(false);
        let mut call = Call {
            code,
            site: self.code.calls,
            net: self.net,
            inst: inst.clone(),
            ins: vec![],
            outs: vec![],
            ret: None,
        };
        self.code.calls += 1;
        let given = |p: &Param, i: usize| {
            let by_name = args.iter().find(|a| a.name.eq_ignore_ascii_case(&p.name));
            // One without a name belongs to the first parameter.
            by_name.or_else(|| args.get(i).filter(|a| a.name.is_empty()))
        };
        for a in args.iter().filter(|a| !a.name.is_empty()) {
            if !params.iter().any(|p| p.name.eq_ignore_ascii_case(&a.name)) && !empty {
                self.note("name", format!("{name}.{}", a.name));
            }
        }
        let mut after: Vec<(A, X)> = Vec::new();
        let mut result = None;
        for (i, p) in params.iter().enumerate() {
            let arg = given(p, i).cloned();
            let writes = p.section != "Input";
            let ty = self.ty(p.ty).clone();
            if p.section == "Return" && arg.is_none() {
                match (p.how, &ty) {
                    (How::Slot(Slot::Local(off)), Ty::El(e)) => call.ret = Some((off, *e)),
                    (How::Ref(n), Ty::Text { .. } | Ty::Struct(_) | Ty::Array { .. }) => {
                        let Slot::Local(bit) = self.local(p.ty) else {
                            continue;
                        };
                        let place = Place {
                            base: Base::Local,
                            bit,
                            idx: vec![],
                        };
                        call.ins
                            .push(In::Ref(n, E::Addr(Box::new(place.clone()), p.ty)));
                        result = Some(self.load(place, p.ty));
                    }
                    _ => {}
                }
                continue;
            }
            let Some(arg) = arg else { continue };
            match (p.how, ty) {
                (How::Ref(n), ty) => {
                    let x = self.value(&arg.a)?;
                    if matches!(ty, Ty::Timer | Ty::Counter) {
                        continue;
                    }
                    let wrong = matches!(
                        (&ty, x.t),
                        (
                            Ty::Struct(_) | Ty::Array { .. },
                            T::El(_) | T::Int | T::Real
                        )
                    );
                    if wrong {
                        return Err(format!(
                            "{name}.{}: a value for {}",
                            p.name,
                            self.name(p.ty)
                        ));
                    }
                    let at = self.pointer_of(x)?;
                    call.ins.push(In::Ref(n, at));
                }
                (How::Slot(slot), Ty::El(e)) => {
                    let kept = standard && class == "FC" && matches!(arg.a, A::Ex(_));
                    if (p.section != "Output" && p.section != "Return") || kept {
                        let x = self.value(&arg.a)?;
                        // A box in the way of the current has nothing to hand in.
                        if !(writes && matches!(x.e, E::Reg(_))) {
                            let v = self.conv(x, e)?;
                            call.ins.push(In::El(slot, e, v));
                        }
                    }
                    // A constant at an input that is an output too takes nothing back.
                    let takes = matches!(&arg.a, A::Ex(Ex::Var(p)) if matches!(self.path(p), Ok(Target::At(..))))
                        || matches!(&arg.a, A::X(X { e: E::Reg(_), .. }) if p.section != "InOut");
                    if writes && takes {
                        let reg = self.reg(Some(e));
                        let mut worked = Ok(());
                        let then = self.inside(|s| worked = s.give(&arg.a, X::el(E::Reg(reg), e)));
                        worked?;
                        call.outs.push(Out {
                            from: slot,
                            elem: e,
                            reg,
                            then,
                        });
                    }
                }
                (How::Slot(slot), ty) => {
                    let Slot::Inst(off) = slot else { continue };
                    let bits = self.b.program.types.info(p.ty).bits;
                    if p.section == "Input" {
                        let x = self.value(&arg.a)?;
                        call.ins.push(match ty {
                            Ty::Text { max, wide } => In::Text(slot, max, wide, self.text(x)?),
                            _ => match x.t {
                                T::Agg(from) => In::Bits(
                                    slot,
                                    bits.min(self.b.program.types.info(from).bits),
                                    x.e,
                                ),
                                T::Ptr => In::Bits(slot, bits, x.e),
                                _ => {
                                    return Err(format!(
                                        "{name}.{}: a value for {}",
                                        p.name,
                                        self.name(p.ty)
                                    ))
                                }
                            },
                        });
                    } else if let Some(inst) = &inst {
                        let place = Place {
                            bit: inst.bit + off,
                            ..inst.clone()
                        };
                        after.push((arg.a.clone(), self.load(place, p.ty)));
                    }
                }
            }
        }
        let ret = call.ret;
        let call = E::Call(Box::new(call));
        if after.is_empty() && result.is_none() {
            if let Some((_, e)) = ret {
                return Ok(Some(X::el(call, e)));
            }
        }
        self.out.push(S::Eval(call));
        for (to, x) in after {
            self.give(&to, x)?;
        }
        Ok(result)
    }
}
