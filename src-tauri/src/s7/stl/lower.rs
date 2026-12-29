//! Text of STL to its steps.

use super::*;

impl Low<'_, '_> {
    pub(super) fn stl_address(&mut self, text: &str) -> Res<E> {
        let text = if text.starts_with(['#', '"', '%']) {
            text.to_string()
        } else {
            format!("%{text}")
        };
        match self.path(&path_of(&text)?)? {
            Target::At(place, ty) => Ok(E::Addr(Box::new(place), ty)),
            Target::Value(_) => Err(text),
        }
    }

    pub fn stl(&mut self, text: &str, _nth: u32) {
        self.code.stl = true;
        let mut labels: HashMap<String, usize> = HashMap::new();
        let mut steps: Vec<Step> = Vec::new();
        let mut jumps: Vec<(usize, String)> = Vec::new();
        let lines: Vec<&str> = text.lines().collect();
        let mut i = 0;
        while let Some(line) = lines.get(i) {
            let number = i as u32 + 1;
            i += 1;
            let (label, op, operand) = split(line);
            if let Some(label) = label {
                labels.insert(label.to_lowercase(), steps.len());
            }
            if op.is_empty() {
                continue;
            }
            let op = op.to_ascii_uppercase();
            let op = op.as_str();
            steps.push(Step::Line(number));
            // The parameters of a call stand in the lines below it.
            let mut args = Vec::new();
            if op == "CALL" {
                // Empty lines and comments may stand between them.
                while let Some((ahead, line)) = lines.get(i..).and_then(|l| {
                    l.iter()
                        .map(|l| code(l))
                        .enumerate()
                        .find(|(_, l)| !l.is_empty())
                }) {
                    let Some((name, value)) = line.split_once(":=") else {
                        break;
                    };
                    i += ahead;
                    args.push((
                        name.trim().trim_matches('"').to_string(),
                        value.trim().trim_end_matches(',').to_string(),
                    ));
                    i += 1;
                }
            }
            match self.stl_step(op, operand, args, number) {
                Ok(Some(step)) => {
                    if let Step::Jump(..) = step {
                        jumps.push((steps.len(), operand.to_lowercase()));
                    }
                    steps.push(step);
                }
                Ok(None) => {}
                Err(e) => self.note("instruction", format!("{number}: {op} {e}")),
            }
        }
        // How many jumps stand behind a list of them.
        for i in 0..steps.len() {
            if matches!(steps.get(i), Some(Step::List(_))) {
                let rest = steps.get(i + 1..).unwrap_or_default().chunks(2);
                let jump = |c: &&[Step]| matches!(c, [Step::Line(_), Step::Jump(When::Always, _)]);
                let count = rest.take_while(jump).count();
                if let Some(Step::List(n)) = steps.get_mut(i) {
                    *n = count;
                }
            }
        }
        for (at, label) in jumps {
            let to = labels.get(&label).copied();
            if to.is_none() {
                self.note("structure", format!("label {label}"));
            }
            if let Some(Step::Jump(_, target)) = steps.get_mut(at) {
                *target = to.unwrap_or(at + 1);
            }
        }
        self.out.push(S::Stl(Box::new(Stl {
            net: self.net,
            steps,
        })));
    }

    /// An operand that a pointer leads to, such as `DBW[#pointer]` or `LW[AR1, P#2.0]`.
    pub(super) fn stl_far(&mut self, text: &str) -> Res<Option<(Place, u32)>> {
        let Some((head, inner)) = text.strip_suffix(']').and_then(|t| t.split_once('[')) else {
            return Ok(None);
        };
        const KINDS: [(&str, char); 7] = [
            ("DB", 'D'),
            ("DI", 'N'),
            ("L", 'L'),
            ("M", 'M'),
            ("I", 'I'),
            ("Q", 'Q'),
            ("", ' '),
        ];
        let found = KINDS.iter().find_map(|(name, area)| {
            let elem = match head.strip_prefix(name)? {
                "" | "X" => Elem::Bool,
                "B" => Elem::Byte,
                "W" => Elem::Word,
                "D" => Elem::DWord,
                _ => return None,
            };
            Some((*area, elem))
        });
        let Some((area, elem)) = found else {
            return Ok(None);
        };
        let (from, bit) = match inner.split_once(',') {
            Some((register, off)) => {
                let off = pointer(off.trim()).ok_or(text)?;
                (Ok(register.trim().eq_ignore_ascii_case("AR2")), off)
            }
            None => {
                let x = self.stl_value(inner, 0)?;
                (Err(self.conv(x, Elem::DWord)?), 0)
            }
        };
        let far = Far {
            area,
            from,
            temps: self.temps(),
        };
        let ty = self.elem_id(elem);
        Ok(Some((
            Place {
                base: Base::Far(Box::new(far)),
                bit,
                idx: vec![],
            },
            ty,
        )))
    }

    pub(super) fn stl_value(&mut self, text: &str, line: u32) -> Res<X> {
        if let Some((place, ty)) = self.stl_far(text)? {
            return Ok(self.load(place, ty));
        }
        let mut ex = Parser::operand(text)?;
        if let Ex::Var(path) = &mut ex {
            path.at.0 = line;
        }
        self.ex(&ex)
    }

    /// Statements that work with the value of a register.
    pub(super) fn stl_then(
        &mut self,
        text: &str,
        elem: Elem,
        line: u32,
        make: impl Fn(u32) -> E,
    ) -> Res<(u32, Vec<S>)> {
        if let Some((place, ty)) = self.stl_far(text)? {
            let reg = self.reg(Some(elem));
            let mut worked = Ok(());
            let then = self.inside(|s| worked = s.put(place, ty, X::el(make(reg), elem)));
            return worked.map(|()| (reg, then));
        }
        let mut path = path_of(text)?;
        path.at.0 = line;
        let reg = self.reg(Some(elem));
        let mut worked = Ok(());
        let then = self.inside(|s| worked = s.assign(&path, X::el(make(reg), elem)));
        worked?;
        Ok((reg, then))
    }

    /// `CALL  Name , "instance"` with its parameters.
    pub(super) fn stl_call(&mut self, operand: &str, args: Vec<(String, String)>) -> Res<Vec<S>> {
        let (name, inst) = match operand.rsplit_once(',') {
            Some((name, inst)) => (name.trim(), Some(inst.trim())),
            None => (operand.trim(), None),
        };
        let bare = name.trim_matches('"');
        let params = self.b.program.code_names.get(&bare.to_lowercase()).copied();
        let params = params
            .and_then(|i| self.b.program.codes.get(i as usize))
            .map(|c| c.params.clone());
        let mut named = Vec::new();
        for (key, value) in args.into_iter().filter(|(_, v)| !v.is_empty()) {
            let section = params
                .iter()
                .flatten()
                .find(|p| p.name.eq_ignore_ascii_case(&key))
                .map(|p| p.section.as_str());
            let mut ex = Parser::operand(&value)?;
            if let Ex::Var(path) = &mut ex {
                path.at = (0, 0);
            }
            let out =
                matches!(section, Some("Output" | "Return")) || key.eq_ignore_ascii_case("RET_VAL");
            named.push(Named {
                name: key,
                out,
                a: A::Ex(ex),
            });
        }
        let mut worked = Ok(());
        let known = params.is_some();
        let body = self.inside(|s| {
            worked = (|| {
                if !known {
                    return match inst {
                        Some(inst) => s.instance_call(&path_of(inst)?, Some(bare.into()), named),
                        None if name.starts_with('#') => {
                            s.instance_call(&path_of(name)?, None, named)
                        }
                        None => s.instruction(bare, &named, &[]).map(|_| ()),
                    };
                }
                let place = match inst {
                    Some(inst) => match s.path(&path_of(inst)?)? {
                        Target::At(place, _) => Some(place),
                        Target::Value(_) => None,
                    },
                    None => None,
                };
                let x = s.block_call(bare, place, named)?;
                if let Some(x) = x {
                    s.out.push(S::Eval(x.e));
                }
                Ok(())
            })();
        });
        worked.map(|()| body)
    }
}
