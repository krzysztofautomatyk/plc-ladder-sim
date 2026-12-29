//! Conditions in the description.

use super::*;

// ---------------------------------------------------------------------------
// Conditions
// ---------------------------------------------------------------------------

/// A condition whose variables have been found.
#[derive(Debug, Clone)]
pub enum When {
    Value(V, Elem),
    /// With its name as it is written, for `why`.
    Var(Ptr, Elem, std::sync::Arc<str>),
    Not(Box<When>),
    Bin(Op, Box<When>, Box<When>),
}
impl When {
    pub fn read(prog: &Program, text: &str) -> Result<Self, String> {
        if text.len() > crate::s7::scene::MAX_CONDITION {
            return Err("a condition that is too long".into());
        }
        Self::of(prog, &Parser::operand(text)?)
    }

    pub(super) fn of(prog: &Program, ex: &Ex) -> Result<Self, String> {
        Ok(match ex {
            Ex::Lit(text) => {
                let (v, kind) = value::literal(text).ok_or_else(|| text.clone())?;
                let elem = match kind {
                    Kind::El(e) => e,
                    Kind::Int => Elem::LInt,
                    Kind::Real => Elem::LReal,
                    Kind::Text => return Err(text.clone()),
                };
                Self::Value(v, elem)
            }
            Ex::Var(path) => {
                let at = find::locate_path(prog, path).ok_or_else(|| find::spell(path))?;
                match prog.types.info(at.ty).ty {
                    Ty::El(e) => Self::Var(at, e, find::spell(path).into()),
                    _ => return Err(find::spell(path)),
                }
            }
            Ex::Not(x) => Self::Not(Box::new(Self::of(prog, x)?)),
            Ex::Neg(x) => {
                let zero = Self::Value(V::I(0), Elem::LInt);
                Self::Bin(Op::Sub, Box::new(zero), Box::new(Self::of(prog, x)?))
            }
            Ex::Bin(op, a, b) => Self::Bin(
                *op,
                Box::new(Self::of(prog, a)?),
                Box::new(Self::of(prog, b)?),
            ),
            Ex::Call(..) => return Err("a call".into()),
        })
    }

    pub fn work(&self, cpu: &Cpu) -> (V, Elem) {
        match self {
            Self::Value(v, e) => (v.clone(), *e),
            Self::Var(at, e, _) => (cpu.read(*at, *e).unwrap_or_default(), *e),
            Self::Not(x) => (V::B(!x.holds(cpu)), Elem::Bool),
            Self::Bin(op, a, b) => {
                let ((x, p), (y, q)) = (a.work(cpu), b.work(cpu));
                bin(
                    *op,
                    &cast(&x, p, wide(p)),
                    &cast(&y, q, wide(q)),
                    p.float() || q.float(),
                )
            }
        }
    }

    pub fn holds(&self, cpu: &Cpu) -> bool {
        self.work(cpu).0.bool()
    }

    /// Its value as a watch table shows it.
    pub fn shown(&self, cpu: &Cpu) -> String {
        let (v, e) = self.work(cpu);
        value::show(&v, Some(e))
    }

    fn spelt(&self) -> String {
        match self {
            Self::Value(v, e) => value::show(v, Some(*e)),
            Self::Var(_, _, name) => name.to_string(),
            Self::Not(_) | Self::Bin(..) => "(…)".into(),
        }
    }

    /// The signals that keep this from being `wanted`.
    pub fn why(&self, cpu: &Cpu, wanted: bool, out: &mut Vec<Missing>) {
        if self.holds(cpu) == wanted {
            return;
        }
        match self {
            Self::Value(..) => {}
            Self::Var(_, _, name) => {
                let text = |on: bool| if on { "TRUE" } else { "FALSE" }.to_string();
                let one = Missing {
                    name: name.to_string(),
                    value: self.shown(cpu),
                    wanted: text(wanted),
                    choice: false,
                };
                if !out
                    .iter()
                    .any(|m| m.name == one.name && m.wanted == one.wanted)
                {
                    out.push(one);
                }
            }
            Self::Not(x) => x.why(cpu, !wanted, out),
            Self::Bin(op @ (Op::And | Op::Or), a, b) => {
                let begin = out.len();
                a.why(cpu, wanted, out);
                b.why(cpu, wanted, out);
                // One side of an OR is enough, and so is one side to end an AND.
                if (*op == Op::Or) == wanted {
                    for one in out.iter_mut().skip(begin) {
                        one.choice = true;
                    }
                }
            }
            Self::Bin(op, a, b) => {
                let sign = match op {
                    Op::Eq => "=",
                    Op::Ne | Op::Xor => "<>",
                    Op::Lt => "<",
                    Op::Le => "<=",
                    Op::Gt => ">",
                    Op::Ge => ">=",
                    _ => "…",
                };
                let not = if wanted { "" } else { "NOT " };
                out.push(Missing {
                    name: a.spelt(),
                    value: a.shown(cpu),
                    wanted: format!("{not}{sign} {} ({})", b.spelt(), b.shown(cpu)),
                    choice: false,
                });
            }
        }
    }
}

fn wide(e: Elem) -> Elem {
    match e {
        Elem::Bool => Elem::Bool,
        e if e.float() => Elem::LReal,
        _ => e,
    }
}

fn bin(op: Op, a: &V, b: &V, float: bool) -> (V, Elem) {
    let yes = |b| (V::B(b), Elem::Bool);
    let order = a.float().partial_cmp(&b.float());
    match op {
        Op::And => return yes(a.bool() && b.bool()),
        Op::Or => return yes(a.bool() || b.bool()),
        Op::Xor => return yes(a.bool() != b.bool()),
        Op::Eq => return yes(order.is_some_and(|o| o.is_eq())),
        Op::Ne => return yes(!order.is_some_and(|o| o.is_eq())),
        Op::Lt => return yes(order.is_some_and(|o| o.is_lt())),
        Op::Le => return yes(order.is_some_and(|o| o.is_le())),
        Op::Gt => return yes(order.is_some_and(|o| o.is_gt())),
        Op::Ge => return yes(order.is_some_and(|o| o.is_ge())),
        _ => {}
    }
    if float {
        let (x, y) = (a.float(), b.float());
        let v = match op {
            Op::Add => x + y,
            Op::Sub => x - y,
            Op::Mul => x * y,
            Op::Div => x / y,
            Op::Mod => x % y,
            _ => x.powf(y),
        };
        return (V::F(v), Elem::LReal);
    }
    let (x, y) = (a.int(), b.int());
    let v = match op {
        Op::Add => x.checked_add(y),
        Op::Sub => x.checked_sub(y),
        Op::Mul => x.checked_mul(y),
        Op::Div => x.checked_div(y),
        Op::Mod => x.checked_rem(y),
        _ => None,
    };
    (V::I(v.unwrap_or(0)), Elem::LInt)
}
