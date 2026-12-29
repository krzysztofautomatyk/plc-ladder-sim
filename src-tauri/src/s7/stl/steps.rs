//! One statement of STL.

use super::*;

impl Low<'_, '_> {
    pub(super) fn stl_step(
        &mut self,
        op: &str,
        operand: &str,
        args: Vec<(String, String)>,
        line: u32,
    ) -> Res<Option<Step>> {
        let upper = op.to_ascii_uppercase();
        let logic = |text: &str| -> Option<(Op, bool)> {
            Some(match text {
                "A" => (Op::And, false),
                "AN" => (Op::And, true),
                "O" => (Op::Or, false),
                "ON" => (Op::Or, true),
                "X" => (Op::Xor, false),
                "XN" => (Op::Xor, true),
                _ => return None,
            })
        };
        if let Some((op, not)) = upper.strip_suffix('(').and_then(logic) {
            return Ok(Some(Step::Open(op, not)));
        }
        if let Some((op, not)) = logic(&upper) {
            if operand.is_empty() {
                return Ok(Some(Step::Or));
            }
            let x = self.stl_value(operand, line)?;
            let e = self.conv(x, Elem::Bool)?;
            return Ok(Some(Step::Bit(op, not, e)));
        }
        let num = |c: Option<char>| match c {
            Some('I') => Some(Num::I),
            Some('D') => Some(Num::D),
            Some('R') => Some(Num::R),
            _ => None,
        };
        if let Some(kind) = num(upper.chars().last()) {
            let sign = upper.get(..upper.len() - 1).unwrap_or_default();
            if let Some(op) = crate::s7::lib::relation(sign) {
                return Ok(Some(Step::Compare(op, kind)));
            }
            let op = match sign {
                "+" => Some(Op::Add),
                "-" => Some(Op::Sub),
                "*" => Some(Op::Mul),
                "/" => Some(Op::Div),
                _ => None,
            };
            if let Some(op) = op {
                return Ok(Some(Step::Math(op, kind)));
            }
        }
        let count = || operand.parse::<u32>().ok();
        let shift = |f, e| Ok(Some(Step::Shift(f, e, count())));
        let bool_reg = |reg: u32| E::Reg(reg);
        Ok(Some(match upper.as_str() {
            ")" => Step::Close,
            "=" => {
                let (reg, then) = self.stl_then(operand, Elem::Bool, line, bool_reg)?;
                Step::Rlo(reg, then)
            }
            "CU" | "CD" | "S" | "R"
                if matches!(
                    path_of(operand).and_then(|p| self.path(&p)),
                    Ok(Target::Value(X {
                        t: T::Counter(_),
                        ..
                    }))
                ) =>
            {
                let Ok(Target::Value(X {
                    t: T::Counter(n), ..
                })) = path_of(operand).and_then(|p| self.path(&p))
                else {
                    return Err(operand.into());
                };
                let what = match upper.as_str() {
                    "CU" => Count::Up,
                    "CD" => Count::Down,
                    "S" => Count::Set,
                    _ => Count::Reset,
                };
                Step::Counter(n, what)
            }
            "S" | "R" => {
                let on = upper == "S";
                if let Ok(Target::Value(X { t: T::Timer(n), .. })) =
                    path_of(operand).and_then(|p| self.path(&p))
                {
                    return if on {
                        Err("a counter".into())
                    } else {
                        Ok(Some(Step::Timer(n, -1)))
                    };
                }
                let (reg, then) =
                    self.stl_then(operand, Elem::Bool, line, |_| E::Const(V::B(on)))?;
                Step::Rlo(reg, vec![S::If(vec![(E::Reg(reg), then)], vec![])])
            }
            "FP" | "FN" => {
                let (place, ty) = match self.stl_far(operand)? {
                    Some(found) => found,
                    None => match self.path(&path_of(operand)?)? {
                        Target::At(place, ty) => (place, ty),
                        Target::Value(_) => return Err(operand.into()),
                    },
                };
                Step::Edge(upper == "FP", E::Addr(Box::new(place), ty))
            }
            "NOT" => Step::Not,
            "SET" => Step::Set(true),
            "CLR" => Step::Set(false),
            "SAVE" => Step::Save,
            "OPN" | "OPNDI" | "AUF" => {
                let x = match address(operand) {
                    _ if operand.is_empty() => return Err("".into()),
                    None if !operand.contains('.')
                        && operand.to_ascii_uppercase().starts_with("%DB") =>
                    {
                        X::int(
                            operand
                                .get(3..)
                                .and_then(|n| n.parse().ok())
                                .ok_or(operand)?,
                        )
                    }
                    _ => self.stl_value(operand, line)?,
                };
                Step::Block(upper == "OPNDI", self.conv(x, Elem::UInt)?)
            }
            "L" if ["DBLG", "DBNO", "DILG", "DINO"].contains(&operand) => {
                Step::BlockFacts(operand.starts_with("DI"), operand.ends_with("LG"))
            }
            "L" | "LAR1" | "LAR2"
                if operand.starts_with("P##")
                    || operand.starts_with("P#") && !pointer_free(operand) =>
            {
                let e = self.stl_address(operand.trim_start_matches("P#"))?;
                let load = Step::Address(e, self.temps());
                match upper.as_str() {
                    "L" => load,
                    ar => Step::Many(vec![
                        Step::Push2,
                        load,
                        Step::ToAr(ar == "LAR2"),
                        Step::Pop2,
                    ]),
                }
            }
            "L" if operand.starts_with("P#") => Step::Load(
                E::Const(V::I(i64::from(pointer(operand).ok_or(operand)?))),
                Elem::DWord,
            ),
            "LAR1" | "LAR2" => {
                let second = upper == "LAR2";
                match operand {
                    "" => Step::ToAr(second),
                    "AR2" | "AR1" => Step::Many(vec![
                        Step::Push2,
                        Step::FromAr(operand == "AR2"),
                        Step::ToAr(second),
                        Step::Pop2,
                    ]),
                    text => {
                        let load = match pointer(text).filter(|_| text.starts_with("P#")) {
                            Some(n) => Step::Load(E::Const(V::I(i64::from(n))), Elem::DWord),
                            None => {
                                let x = self.stl_value(text, line)?;
                                let e = x.elem().filter(|e| e.bits() <= 32).ok_or(operand)?;
                                Step::Load(x.e, e)
                            }
                        };
                        Step::Many(vec![Step::Push2, load, Step::ToAr(second), Step::Pop2])
                    }
                }
            }
            "TAR1" | "TAR2" => {
                let second = upper == "TAR2";
                match operand {
                    "" => Step::FromAr(second),
                    "AR2" => Step::Many(vec![
                        Step::Push2,
                        Step::FromAr(false),
                        Step::ToAr(true),
                        Step::Pop2,
                    ]),
                    text => {
                        let (reg, then) = self.stl_then(text, Elem::DWord, line, bool_reg)?;
                        Step::Many(vec![
                            Step::Push2,
                            Step::FromAr(second),
                            Step::Transfer(reg, then),
                            Step::Pop2,
                        ])
                    }
                }
            }
            "CAR" => Step::SwapAr,
            "+AR1" | "+AR2" => {
                let n = if operand.is_empty() {
                    None
                } else {
                    Some(pointer(operand).ok_or(operand)?)
                };
                Step::AddAr(upper == "+AR2", n)
            }
            "JL" => Step::List(0),
            "L" | "LC"
                if matches!(
                    path_of(operand).and_then(|p| self.path(&p)),
                    Ok(Target::Value(X {
                        t: T::Timer(_) | T::Counter(_),
                        ..
                    }))
                ) =>
            {
                let bcd = upper == "LC";
                let e = match path_of(operand).and_then(|p| self.path(&p))? {
                    Target::Value(X { t: T::Timer(n), .. }) => {
                        let ms =
                            E::Fun(F::S5Rest, Elem::S5Time, vec![E::Const(V::I(i64::from(n)))]);
                        let word = E::Cast(Elem::S5Time, Elem::Word, Box::new(ms));
                        if bcd {
                            word
                        } else {
                            crate::s7::lib::bcd(word)
                        }
                    }
                    Target::Value(X {
                        t: T::Counter(n), ..
                    }) => E::Fun(
                        F::CounterValue,
                        Elem::Word,
                        vec![E::Const(V::I(i64::from(n)))],
                    ),
                    _ => return Err(operand.into()),
                };
                Step::Load(e, Elem::Word)
            }
            "L" => {
                let x = self.stl_value(operand, line)?;
                match x.t {
                    T::Text => Step::Load(x.e, Elem::DWord),
                    _ => {
                        let e = x.elem().ok_or(operand)?;
                        if e.bits() > 32 {
                            return Err(operand.into());
                        }
                        Step::Load(x.e, e)
                    }
                }
            }
            "T" => {
                let (reg, then) = self.stl_then(operand, Elem::DWord, line, bool_reg)?;
                Step::Transfer(reg, then)
            }
            "+" => {
                let (value, kind) = literal(operand).ok_or(operand)?;
                let n = value.int();
                // `L#1` is 32 bits wide, however small it is.
                let wide = matches!(kind, Kind::El(e) if e.bits() > 16);
                Step::Plus(n, wide || i16::try_from(n).is_err())
            }
            "MOD" => Step::Math(Op::Mod, Num::D),
            "AW" | "OW" | "XOW" | "AD" | "OD" | "XOD" => {
                let double = upper.ends_with('D');
                let op = match upper.as_str() {
                    "AW" | "AD" => Op::And,
                    "OW" | "OD" => Op::Or,
                    _ => Op::Xor,
                };
                let with = match operand {
                    "" => None,
                    text => {
                        let x = self.stl_value(text, line)?;
                        Some(self.conv(x, Elem::DWord)?)
                    }
                };
                Step::Word(op, double, with)
            }
            "SLW" => return shift(F::Shl, Elem::Word),
            "SRW" => return shift(F::Shr, Elem::Word),
            "SLD" => return shift(F::Shl, Elem::DWord),
            "SRD" => return shift(F::Shr, Elem::DWord),
            "SSI" => return shift(F::Shr, Elem::Int),
            "SSD" => return shift(F::Shr, Elem::DInt),
            "RLD" => return shift(F::Rol, Elem::DWord),
            "RRD" => return shift(F::Ror, Elem::DWord),
            "TAK" => Step::Swap,
            "PUSH" => Step::Push,
            "POP" => Step::Pop,
            "INC" => Step::Count(operand.parse().map_err(|_| operand)?),
            "DEC" => Step::Count(-operand.parse::<i64>().map_err(|_| operand)?),
            "BE" | "BEU" => Step::End(true),
            "BEC" => Step::End(false),
            "NOP" | "BLD" => return Ok(None),
            "SP" | "SE" | "SD" | "SS" | "SF" => {
                let kind = ["SP", "SE", "SD", "SS", "SF"]
                    .iter()
                    .position(|k| *k == upper)
                    .unwrap_or(0);
                match self.path(&path_of(operand)?)? {
                    Target::Value(X { t: T::Timer(n), .. }) => Step::Timer(n, kind as i64),
                    _ => return Err(operand.into()),
                }
            }
            "CALL" | "UC" | "CC" => {
                let when = upper == "CC";
                let body = self.stl_call(operand, args)?;
                if when {
                    let reg = self.reg(Some(Elem::Bool));
                    Step::Rlo(reg, vec![S::If(vec![(E::Reg(reg), body)], vec![])])
                } else {
                    Step::Run(body)
                }
            }
            other => {
                const JUMPS: [(&str, When); 17] = [
                    ("JU", When::Always),
                    ("JC", When::On),
                    ("JCN", When::Off),
                    ("JCB", When::OnSaved),
                    ("JNB", When::OffSaved),
                    ("JBI", When::Saved),
                    ("JNBI", When::NotSaved),
                    ("JZ", When::Zero),
                    ("JN", When::NotZero),
                    ("JP", When::Plus),
                    ("JM", When::Minus),
                    ("JPZ", When::PlusZero),
                    ("JMZ", When::MinusZero),
                    ("JO", When::Over),
                    ("JOS", When::Stored),
                    ("JUO", When::Unordered),
                    ("LOOP", When::Loop),
                ];
                if let Some((_, when)) = JUMPS.iter().find(|(n, _)| *n == other) {
                    return Ok(Some(Step::Jump(*when, 0)));
                }
                const CONVERTS: [&str; 22] = [
                    "ITD", "DTR", "RND", "TRUNC", "RND+", "RND-", "BTI", "BTD", "ITB", "DTB",
                    "INVI", "INVD", "NEGI", "NEGD", "NEGR", "ABS", "SQR", "SQRT", "LN", "EXP",
                    "CAW", "CAD",
                ];
                match CONVERTS
                    .iter()
                    .chain(&["SIN", "COS", "TAN"])
                    .find(|k| **k == other)
                {
                    Some(kind) => Step::Convert(kind),
                    None => return Err(operand.into()),
                }
            }
        }))
    }
}
