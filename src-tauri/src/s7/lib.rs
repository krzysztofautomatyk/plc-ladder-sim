//! The instructions of STEP 7, the same for boxes and for SCL.

mod old;
mod texts;
mod worked;

use super::ir::{E, F, S};
use super::lower::{Low, Named, Res, T, X};
use super::scl::{Ex, Op};
use super::types::{Elem, Ty};
use super::value::V;

/// Instructions that talk to hardware or to other devices. They end at once, without
/// an error and without data.
const SILENT: &[&str] = &[
    "LED",
    "GEO2LOG",
    "LOG2GEO",
    "DEVICESTATES",
    "MODULESTATES",
    "GETINSTANCEPATH",
    "GETINSTANCENAME",
    "GETSYMBOLPATH",
    "GETSYMBOLNAME",
    "D_ACT_DP",
    "SET_TIMEZONE",
    "SNC_RTCB",
    "GEN_DIAG",
    "GET_DIAG",
    "GETBLOCKNAME",
    "GETCHECKSUM",
    "RE_TRIGR",
    "PRODIAG",
    "GEN_USRMSG",
    "EN_AIRT",
    "DIS_AIRT",
    "EN_IRT",
    "DIS_IRT",
    "IO2MOD",
    "RD_ADDR",
    "T_CONFIG",
    "QRY_CINT",
    "SET_CINT",
    "ATTACH",
    "DETACH",
    "SRT_DINT",
    "CAN_DINT",
    "QRY_DINT",
    "WAIT",
    "SYNC_PI",
    "SYNC_PO",
    "UPDAT_PI",
    "UPDAT_PO",
    "READ_DBL",
    "WRIT_DBL",
    "CREATE_DB",
    "DELETE_DB",
    "ATTR_DB",
    "GET_ERROR",
    "GET_ERR_ID",
    "RECIPEEXPORT",
    "RECIPEIMPORT",
    "CTRL_PWM",
    "PORT_CFG",
    "GET_IM_DATA",
    "ASI_CTRL",
    "DPNRM_DG",
    "DPSYC_FR",
];

/// Names of the first parameters, for a call that leaves them out.
struct Args<'x> {
    all: &'x [Named],
}
impl<'x> Args<'x> {
    /// By one of its names, else by its place among those without a name.
    fn get(&self, names: &[&str], place: usize) -> Option<&'x Named> {
        let named = |a: &&Named| names.iter().any(|n| a.name.eq_ignore_ascii_case(n));
        self.all.iter().find(named).or_else(|| {
            let mut bare = self.all.iter().filter(|a| a.name.is_empty());
            bare.nth(place)
        })
    }

    /// `IN1`, `IN2` and so on.
    fn numbered(&self, stem: &str) -> Vec<&'x Named> {
        let number = |a: &Named| -> Option<u32> {
            let name = a.name.to_ascii_uppercase();
            if name.is_empty() {
                return Some(0);
            }
            name.strip_prefix(stem)?.parse().ok()
        };
        let mut out: Vec<(u32, &Named)> = self
            .all
            .iter()
            .filter(|a| !a.out)
            .filter_map(|a| Some((number(a)?, a)))
            .collect();
        out.sort_by_key(|(n, _)| *n);
        out.into_iter().map(|(_, a)| a).collect()
    }
}

fn is_ret(name: &str) -> bool {
    name.eq_ignore_ascii_case("RET_VAL")
}

fn c(n: i64) -> E {
    E::Const(V::I(n))
}

/// The number that three digits in BCD stand for.
pub fn bcd(e: E) -> E {
    let digit = |shift: i64, weight: i64| {
        let at = E::Fun(F::Shr, Elem::Word, vec![e.clone(), c(shift)]);
        let one = E::Bin(Op::And, Elem::Word, Box::new(at), Box::new(c(15)));
        E::Bin(Op::Mul, Elem::Int, Box::new(one), Box::new(c(weight)))
    };
    let sum = |a, b| E::Bin(Op::Add, Elem::Int, Box::new(a), Box::new(b));
    sum(sum(digit(8, 100), digit(4, 10)), digit(0, 1))
}
impl Low<'_, '_> {
    fn arg(&mut self, args: &Args, names: &[&str], place: usize) -> Res<X> {
        let found = args.get(names, place);
        let found = found.ok_or_else(|| format!("without {}", names.first().unwrap_or(&"")))?;
        self.value(&found.a)
    }

    fn arg_as(&mut self, args: &Args, names: &[&str], place: usize, elem: Elem) -> Res<E> {
        let x = self.arg(args, names, place)?;
        self.conv(x, elem)
    }

    fn arg_ptr(&mut self, args: &Args, names: &[&str], place: usize) -> Res<E> {
        let x = self.arg(args, names, place)?;
        self.pointer_of(x)
    }

    fn arg_text(&mut self, args: &Args, names: &[&str], place: usize) -> Res<E> {
        let x = self.arg(args, names, place)?;
        self.text(x)
    }

    /// The first type that all values fit in.
    fn joined(&self, xs: &[X], chosen: Option<Elem>) -> Res<Elem> {
        if let Some(e) = chosen {
            return Ok(e);
        }
        let mut all = xs.iter();
        let mut best = all.next().ok_or("without an input")?.clone();
        for x in all {
            let e = self.common(Op::Add, &best, x)?;
            best = X::el(E::Good, e);
        }
        best.elem().ok_or_else(|| "without a type".into())
    }

    /// Lowers an instruction. What it works out goes to the output that is no pointer, and
    /// to the one who calls.
    pub fn instruction(
        &mut self,
        name: &str,
        args: &[Named],
        choices: &[(String, String)],
    ) -> Res<Option<X>> {
        let upper = name.to_ascii_uppercase();
        // A constant of the block without `#`, and a jump label, are no instructions.
        let mut taken: Vec<&str> = Vec::new();
        let x = self.worked(&upper, &Args { all: args }, choices, &mut taken)?;
        let Some(x) = x else { return Ok(None) };
        let outs: Vec<&Named> = args
            .iter()
            .filter(|a| a.out && !taken.iter().any(|t| a.name.eq_ignore_ascii_case(t)))
            .collect();
        if outs.is_empty() {
            return Ok(Some(x));
        }
        let (first, rest) = outs.split_first().ok_or("")?;
        self.give(&first.a, x.clone())?;
        for a in rest {
            // The value is there already; working it out again could do something twice.
            if let super::lower::A::Ex(Ex::Var(path)) = &first.a {
                let again = self.ex(&Ex::Var(path.clone()))?;
                self.give(&a.a, again)?;
            }
        }
        Ok(None)
    }
}

pub fn relation(text: &str) -> Option<Op> {
    Some(match text.to_ascii_uppercase().as_str() {
        "EQ" | "=" | "==" => Op::Eq,
        "NE" | "<>" => Op::Ne,
        "LT" | "<" => Op::Lt,
        "LE" | "<=" => Op::Le,
        "GT" | ">" => Op::Gt,
        "GE" | ">=" => Op::Ge,
        _ => return None,
    })
}
