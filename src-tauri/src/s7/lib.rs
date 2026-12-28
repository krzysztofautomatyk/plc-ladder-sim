//! The instructions of STEP 7, the same for boxes and for SCL.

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

    fn worked<'n>(
        &mut self,
        name: &str,
        args: &Args<'n>,
        choices: &[(String, String)],
        taken: &mut Vec<&'n str>,
    ) -> Res<Option<X>> {
        use Elem::*;
        let choice = |keys: &[&str]| {
            let found = choices
                .iter()
                .find(|(k, _)| keys.iter().any(|w| k.eq_ignore_ascii_case(w)));
            found.map(|(_, v)| v.as_str())
        };
        let source = choice(&["SrcType", "src_type"]).and_then(Elem::by_name);
        let goal = choice(&["DestType", "dest_type"]).and_then(Elem::by_name);
        let fun = |f: F, e: Elem, all: Vec<E>| Ok(Some(X::el(E::Fun(f, e, all), e)));
        let input: &[&str] = &["IN", "in"];

        // -- Numbers ---------------------------------------------------------
        let math = match name {
            "ADD" => Some(Op::Add),
            "SUB" => Some(Op::Sub),
            "MUL" => Some(Op::Mul),
            "DIV" => Some(Op::Div),
            "MOD" => Some(Op::Mod),
            "AND" => Some(Op::And),
            "OR" => Some(Op::Or),
            "XOR" => Some(Op::Xor),
            _ => None,
        };
        if let Some(op) = math {
            let mut all = args.numbered("IN").into_iter();
            let mut sum = match all.next() {
                Some(a) => self.value(&a.a)?,
                None => return Err("without an input".into()),
            };
            if let Some(e) = source {
                sum = X::el(self.conv(sum, e)?, e);
            }
            for a in all {
                let mut x = self.value(&a.a)?;
                if let Some(e) = source.filter(|e| !matches!(e, Time | LTime | Tod | Dt)) {
                    x = X::el(self.conv(x, e)?, e);
                }
                sum = self.binary(op, sum, x)?;
            }
            return Ok(Some(sum));
        }
        let one = match name {
            "SQR" => Some(F::Sqr),
            "SQRT" => Some(F::Sqrt),
            "LN" => Some(F::Ln),
            "EXP" => Some(F::Exp),
            "SIN" => Some(F::Sin),
            "COS" => Some(F::Cos),
            "TAN" => Some(F::Tan),
            "ASIN" => Some(F::Asin),
            "ACOS" => Some(F::Acos),
            "ATAN" => Some(F::Atan),
            "FRAC" => Some(F::Frac),
            _ => None,
        };
        if let Some(f) = one {
            let x = self.arg(args, input, 0)?;
            let own = x.elem().filter(|e| e.float());
            let e = source.or(own).unwrap_or(Real);
            let e = if e.float() { e } else { Real };
            let x = self.conv(x, e)?;
            return fun(f, e, vec![x]);
        }
        let rounded = match name {
            "ROUND" => Some(F::Round),
            "TRUNC" => Some(F::Trunc),
            "CEIL" => Some(F::Ceil),
            "FLOOR" => Some(F::Floor),
            _ => None,
        };
        // `ROUND_INT`, `TRUNC_DINT`
        let typed = ["ROUND_", "TRUNC_", "CEIL_", "FLOOR_"]
            .iter()
            .find_map(|p| name.strip_prefix(p));
        let rounded = rounded.or(match name.split('_').next() {
            Some("ROUND") => Some(F::Round),
            Some("TRUNC") => Some(F::Trunc),
            Some("CEIL") => Some(F::Ceil),
            Some("FLOOR") => Some(F::Floor),
            _ => None,
        });
        if let Some(f) = rounded {
            let e = typed.and_then(Elem::by_name).or(goal).unwrap_or(DInt);
            let x = self.arg_as(args, input, 0, LReal)?;
            return fun(f, e, vec![x]);
        }
        match name {
            "ABS" | "NEG" => {
                let x = self.arg(args, input, 0)?;
                let e = source.or(x.elem()).unwrap_or(DInt);
                let x = self.conv(x, e)?;
                if name == "ABS" {
                    return fun(F::Abs, e, vec![x]);
                }
                let zero = if e.float() {
                    E::Const(V::F(-0.0))
                } else {
                    c(0)
                };
                return Ok(Some(X::el(
                    E::Bin(Op::Sub, e, Box::new(zero), Box::new(x)),
                    e,
                )));
            }
            "INC" | "DEC" => {
                let a = args
                    .get(&["IN/OUT", "INOUT", "operand", "IN"], 0)
                    .ok_or("without an operand")?;
                let x = self.value(&a.a)?;
                let op = if name == "INC" { Op::Add } else { Op::Sub };
                let sum = self.binary(op, x, X::int(1))?;
                self.give(&a.a, sum)?;
                return Ok(None);
            }
            "INV" | "INVERT" => {
                let x = self.arg(args, input, 0)?;
                let e = source.or(x.elem()).unwrap_or(Word);
                let x = self.conv(x, e)?;
                return Ok(Some(X::el(E::Inv(e, Box::new(x)), e)));
            }
            "MIN" | "MAX" => {
                let found = args.numbered("IN");
                let xs: Vec<X> = found.iter().map(|a| self.value(&a.a)).collect::<Res<_>>()?;
                let e = self.joined(
                    &xs,
                    source.or(choice(&["value_type"]).and_then(Elem::by_name)),
                )?;
                let all = xs
                    .into_iter()
                    .map(|x| self.conv(x, e))
                    .collect::<Res<Vec<E>>>()?;
                return fun(if name == "MIN" { F::Min } else { F::Max }, e, all);
            }
            "LIMIT" => {
                let xs = vec![
                    self.arg(args, &["MN", "MIN"], 0)?,
                    self.arg(args, input, 1)?,
                    self.arg(args, &["MX", "MAX"], 2)?,
                ];
                let e = self.joined(&xs, source)?;
                let all = xs
                    .into_iter()
                    .map(|x| self.conv(x, e))
                    .collect::<Res<Vec<E>>>()?;
                return fun(F::Limit, e, all);
            }
            "EXPT" => {
                let (x, y) = (self.arg(args, &["IN1"], 0)?, self.arg(args, &["IN2"], 1)?);
                return self.binary(Op::Pow, x, y).map(Some);
            }
            "NORM_X" | "SCALE_X" => {
                let low = self.arg(args, &["MIN"], 0)?;
                let x = self.arg(args, &["VALUE"], 1)?;
                let high = self.arg(args, &["MAX"], 2)?;
                let to = goal.unwrap_or(if name == "NORM_X" {
                    Real
                } else {
                    self.joined(&[low.clone(), high.clone()], None)?
                });
                let all = [low, x, high].map(|x| self.conv(x, LReal));
                let all = all.into_iter().collect::<Res<Vec<E>>>()?;
                return fun(if name == "NORM_X" { F::Norm } else { F::Scale }, to, all);
            }
            // -- Bits --------------------------------------------------------
            "SHL" | "SHR" | "ROL" | "ROR" | "RL" | "RR" => {
                let x = self.arg(args, input, 0)?;
                let e = source.or(x.elem()).unwrap_or(Word);
                let x = self.conv(x, e)?;
                let n = self.arg_as(args, &["N"], 1, DInt)?;
                let f = match name {
                    "SHL" => F::Shl,
                    "SHR" => F::Shr,
                    "ROL" | "RL" => F::Rol,
                    _ => F::Ror,
                };
                return fun(f, e, vec![x, n]);
            }
            "SWAP" => {
                let x = self.arg(args, input, 0)?;
                let e = source.or(x.elem()).unwrap_or(Word);
                let x = self.conv(x, e)?;
                return fun(F::Swap, e, vec![x]);
            }
            "ENCO" => {
                let x = self.arg_as(args, input, 0, LWord)?;
                return fun(F::Encode, Int, vec![x]);
            }
            "DECO" => {
                let n = self.arg_as(args, input, 0, UInt)?;
                return fun(F::Decode, goal.unwrap_or(DWord), vec![n]);
            }
            "BITSUM" => {
                let x = self.arg_as(args, input, 0, DWord)?;
                return fun(F::BitCount, Int, vec![x]);
            }
            // -- Choosing ----------------------------------------------------
            "SEL" => {
                let g = self.arg_as(args, &["G"], 0, Bool)?;
                let (a, b) = (self.arg(args, &["IN0"], 1)?, self.arg(args, &["IN1"], 2)?);
                if a.t == T::Text && b.t == T::Text {
                    return Ok(Some(X {
                        e: E::Fun(F::Sel, Byte, vec![g, a.e, b.e]),
                        t: T::Text,
                    }));
                }
                let e = self.joined(&[a.clone(), b.clone()], source)?;
                let all = vec![g, self.conv(a, e)?, self.conv(b, e)?];
                return fun(F::Sel, e, all);
            }
            "MUX" => {
                let k = self.arg_as(args, &["K"], 0, DInt)?;
                let mut found = args.numbered("IN");
                found.retain(|a| !a.name.is_empty());
                let or = args.get(&["INELSE"], usize::MAX);
                let xs: Vec<X> = found
                    .iter()
                    .copied()
                    .chain(or)
                    .map(|a| self.value(&a.a))
                    .collect::<Res<_>>()?;
                let e = self.joined(&xs, source)?;
                let mut all = vec![k, c(i64::from(or.is_some()))];
                for x in xs {
                    all.push(self.conv(x, e)?);
                }
                return fun(F::Mux, e, all);
            }
            // -- Texts -------------------------------------------------------
            "LEN" => {
                let x = self.arg_text(args, input, 0)?;
                return fun(F::Len, Int, vec![x]);
            }
            "MAX_LEN" => {
                let x = self.arg(args, input, 0)?;
                let n = if let E::Text(_, max, _) = x.e {
                    i64::from(max)
                } else {
                    254
                };
                return Ok(Some(X::el(c(n), Int)));
            }
            "CONCAT" | "LEFT" | "RIGHT" | "MID" | "DELETE" | "INSERT" | "REPLACE" | "FIND" => {
                return self.texts(name, args).map(Some);
            }
            "CHARS_TO_STRG" => {
                let all = vec![
                    self.arg_ptr(args, &["Chars"], 0)?,
                    self.arg_as(args, &["pChars"], 1, DInt)?,
                    self.arg_as(args, &["Cnt"], 2, UInt)?,
                    self.arg_ptr(args, &["Strg"], 3)?,
                ];
                taken.push("Strg");
                return fun(F::CharsToText, Bool, all);
            }
            "STRG_TO_CHARS" => {
                let all = vec![
                    self.arg_ptr(args, &["Strg"], 0)?,
                    self.arg_as(args, &["pChars"], 1, DInt)?,
                    self.arg_ptr(args, &["Chars"], 3)?,
                ];
                taken.push("Chars");
                return fun(F::TextToChars, UInt, all);
            }
            "S_CONV" | "CONVERT" | "CONV" | "T_CONV" => {
                let x = self.arg(args, input, 0)?;
                if choice(&["dest_type"]).is_some_and(|t| t.to_lowercase().contains("string")) {
                    return self.as_text(x, false).map(Some);
                }
                let to = goal.or_else(|| {
                    // Where nothing is chosen the output says what it wants.
                    let out = args.all.iter().find(|a| a.out)?;
                    self.value(&out.a).ok()?.elem()
                });
                if x.t == T::Text {
                    let e = to.unwrap_or(DInt);
                    return fun(F::FromText, e, vec![x.e]);
                }
                let Some(to) = to else { return Ok(Some(x)) };
                let from = source.or(x.elem()).unwrap_or(to);
                // `T_CONV` counts a duration in the unit of the time.
                let x = self.conv(x, from)?;
                return Ok(Some(X::el(E::Cast(from, to, Box::new(x)), to)));
            }
            // -- Moving ------------------------------------------------------
            "BLKMOV" | "UBLKMOV" => {
                let all = vec![
                    self.arg_ptr(args, &["SRCBLK"], 0)?,
                    self.arg_ptr(args, &["DSTBLK"], 1)?,
                ];
                taken.push("DSTBLK");
                return fun(F::BlockMove, Int, all);
            }
            "FILL" => {
                let all = vec![
                    self.arg_ptr(args, &["BVAL"], 0)?,
                    self.arg_ptr(args, &["BLK"], 1)?,
                ];
                taken.push("BLK");
                return fun(F::BlockFill, Int, all);
            }
            "MOVEBLOCKI" | "MOVE_BLK" | "MOVEBLOCKU" | "UMOVE_BLK" => {
                let from = self.arg_ptr(args, input, 0)?;
                let count = self.arg_as(args, &["COUNT"], 1, UDInt)?;
                let to = self.arg_ptr(args, &["OUT"], 2)?;
                taken.push("OUT");
                return fun(F::CellsMove, Bool, vec![from, count, to]);
            }
            "FILLBLOCKI" | "FILL_BLK" | "FILLBLOCKU" | "UFILL_BLK" => {
                let count = self.arg_as(args, &["COUNT"], 1, UDInt)?;
                let mut x = self.arg(args, input, 0)?;
                let to = self.arg(args, &["OUT"], 2)?;
                // A number has the size of the cells that it goes to.
                if let (T::Int | T::Real, Some(e)) = (x.t, to.elem()) {
                    x = X::el(self.conv(x, e)?, e);
                }
                let (from, to) = (self.pointer_of(x)?, self.pointer_of(to)?);
                taken.push("OUT");
                return fun(F::CellsFill, Bool, vec![from, count, to]);
            }
            "MOVE_BLK_VARIANT" => {
                let all = vec![
                    self.arg_ptr(args, &["SRC"], 0)?,
                    self.arg_as(args, &["COUNT"], 1, UDInt)?,
                    self.arg_as(args, &["SRC_INDEX"], 2, DInt)?,
                    self.arg_as(args, &["DEST_INDEX"], 3, DInt)?,
                    self.arg_ptr(args, &["DEST"], 4)?,
                ];
                taken.push("DEST");
                return fun(F::VariantMove, Int, all);
            }
            "SERIALIZE" | "DESERIALIZE" => {
                let to = name == "SERIALIZE";
                let (a, b) = if to {
                    ("SRC_VARIABLE", "DEST_ARRAY")
                } else {
                    ("SRC_ARRAY", "DEST_VARIABLE")
                };
                let from = self.arg_ptr(args, &[a], 0)?;
                let dest = self.arg_ptr(args, &[b], 1)?;
                let pos = self.arg_ptr(args, &["POS"], 2)?;
                taken.extend(
                    args.all
                        .iter()
                        .map(|a| a.name.as_str())
                        .filter(|n| n.eq_ignore_ascii_case(b)),
                );
                return fun(
                    if to { F::Serialize } else { F::Deserialize },
                    Int,
                    vec![from, dest, pos],
                );
            }
            "VARIANTGET" | "VARIANTPUT" => {
                let get = name == "VARIANTGET";
                let from = self.arg_ptr(args, &["SRC"], 0)?;
                let to = self.arg_ptr(args, &["DST"], 1)?;
                if get {
                    taken.push("DST");
                }
                return fun(F::BlockMove, Bool, vec![from, to]);
            }
            "COUNTOFELEMENTS" => {
                let x = self.arg_ptr(args, input, 0)?;
                return fun(F::CountOf, UDInt, vec![x]);
            }
            "LOWER_BOUND" | "UPPER_BOUND" => {
                let x = self.arg(args, &["ARR"], 0)?;
                let n = self.arg(args, &["DIM"], 1)?;
                let E::Const(n) = n.e else {
                    return Err("DIM needs a constant".into());
                };
                let dims = match x.t {
                    T::Agg(ty) => match self.ty(ty) {
                        Ty::Array { dims, .. } => dims.clone(),
                        _ => vec![],
                    },
                    _ => vec![],
                };
                let upper = name == "UPPER_BOUND";
                return match dims.get((n.int() - 1).max(0) as usize) {
                    Some((low, high)) => Ok(Some(X::el(c(if upper { *high } else { *low }), DInt))),
                    None => {
                        let e = self.pointer_of(x)?;
                        fun(F::CountOf, DInt, vec![e, c(1 + i64::from(upper))])
                    }
                };
            }
            // -- Time of day -------------------------------------------------
            "RD_SYS_T" | "RD_LOC_T" => {
                let f = if name == "RD_SYS_T" {
                    F::Clock
                } else {
                    F::LocalClock
                };
                let to = args.get(&["OUT"], 0).ok_or("without OUT")?;
                self.give(&to.a, X::el(E::Fun(f, Ldt, vec![]), Ldt))?;
                taken.push("OUT");
                return Ok(Some(X::el(c(0), Int)));
            }
            "WR_SYS_T" | "WR_LOC_T" => {
                let x = self.arg_as(args, input, 0, Ldt)?;
                return fun(F::SetClock, Int, vec![x, c(i64::from(name == "WR_LOC_T"))]);
            }
            "TIME_TCK" => return fun(F::Ticks, Time, vec![]),
            "RUNTIME" => {
                let at = self.arg_ptr(args, &["MEM"], 0)?;
                return fun(F::Runtime, LReal, vec![at]);
            }
            "RT_INFO" => {
                let mode = self.arg_as(args, &["MODE"], 0, UInt)?;
                let to = self.arg_ptr(args, &["INFO"], 2)?;
                return fun(F::RuntimeInfo, Int, vec![mode, to]);
            }
            "T_ADD" | "T_SUB" | "T_DIFF" => {
                let (a, b) = (self.arg(args, &["IN1"], 0)?, self.arg(args, &["IN2"], 1)?);
                let op = if name == "T_ADD" { Op::Add } else { Op::Sub };
                return self.binary(op, a, b).map(Some);
            }
            "T_COMBINE" => {
                let a = self.arg_as(args, &["IN1"], 0, Date)?;
                let b = self.arg_as(args, &["IN2"], 1, LTod)?;
                return fun(F::Combine, Ldt, vec![a, b]);
            }
            _ if name.starts_with("CONCAT_DATE_") => {
                let a = self.arg_as(args, &["IN1"], 0, Date)?;
                let b = self.arg_as(args, &["IN2"], 1, LTod)?;
                let to = if name.ends_with("DT") && !name.ends_with("LDT") {
                    Dt
                } else {
                    Ldt
                };
                let e = E::Fun(F::Combine, Ldt, vec![a, b]);
                return Ok(Some(X::el(E::Cast(Ldt, to, Box::new(e)), to)));
            }
            "T_COMP" | "S_COMP" => {
                let (a, b) = (self.arg(args, &["IN1"], 0)?, self.arg(args, &["IN2"], 1)?);
                let op = relation(choice(&["relation"]).unwrap_or("EQ")).ok_or("relation")?;
                return self.binary(op, a, b).map(Some);
            }
            // -- Memory by number --------------------------------------------
            _ if name == "PEEK" || name.starts_with("PEEK_") || name == "POKE" => {
                let area = self.arg_as(args, &["area"], 0, Byte)?;
                let db = self.arg_as(args, &["dbNumber"], 1, UInt)?;
                let byte = self.arg_as(args, &["byteOffset"], 2, DInt)?;
                if name == "POKE" {
                    let x = self.arg(args, &["value"], 3)?;
                    let e = x.elem().ok_or("without a value")?;
                    let x = self.conv(x, e)?;
                    self.out
                        .push(S::Eval(E::Fun(F::Poke, e, vec![area, db, byte, c(0), x])));
                    return Ok(None);
                }
                let kind = name
                    .split_once('_')
                    .map_or(Some(Byte), |(_, k)| Elem::by_name(k))
                    .ok_or("PEEK")?;
                let bit = if kind == Bool {
                    self.arg_as(args, &["bitOffset"], 3, Int)?
                } else {
                    c(0)
                };
                return fun(F::Peek, kind, vec![area, db, byte, bit]);
            }
            "POKE_BOOL" => {
                let all = vec![
                    self.arg_as(args, &["area"], 0, Byte)?,
                    self.arg_as(args, &["dbNumber"], 1, UInt)?,
                    self.arg_as(args, &["byteOffset"], 2, DInt)?,
                    self.arg_as(args, &["bitOffset"], 3, Int)?,
                    self.arg_as(args, &["value"], 4, Bool)?,
                ];
                self.out.push(S::Eval(E::Fun(F::Poke, Bool, all)));
                return Ok(None);
            }
            // -- Timers of STEP 7 --------------------------------------------
            "S_ODT" | "S_ODTS" | "S_PULSE" | "S_PEXT" | "S_OFFDT" => {
                let kind = match name {
                    "S_PULSE" => 0,
                    "S_PEXT" => 1,
                    "S_ODT" => 2,
                    "S_ODTS" => 3,
                    _ => 4,
                };
                return self.old_timer(kind, args, taken).map(Some);
            }
            _ => {}
        }
        if name == "DPRD_DAT" || name == "DPWR_DAT" {
            let n = self.arg_as(args, &["LADDR"], 0, UInt)?;
            let record = self.arg_ptr(args, &["RECORD"], 1)?;
            taken.extend(
                args.all
                    .iter()
                    .filter(|a| a.name.eq_ignore_ascii_case("RECORD"))
                    .map(|a| a.name.as_str()),
            );
            let f = if name == "DPRD_DAT" {
                F::ReadModule
            } else {
                F::WriteModule
            };
            return fun(f, Int, vec![n, record]);
        }
        if name == "RESET_TIMER" || name == "PRESET_TIMER" {
            let at = self.arg_ptr(args, &["TIMER"], usize::from(name == "PRESET_TIMER"))?;
            let what = if name == "RESET_TIMER" {
                E::Fun(F::ResetTimer, Bool, vec![at])
            } else {
                E::Fun(
                    F::PresetTimer,
                    Bool,
                    vec![at, self.arg_as(args, &["PT"], 0, Time)?],
                )
            };
            self.out.push(S::Eval(what));
            return Ok(None);
        }
        if ["S_CU", "S_CD", "S_CUD"].contains(&name) {
            return self.old_counter(args, taken).map(Some);
        }
        // `INT_TO_REAL`, `REAL_TO_STRING`
        if let Some((from, to)) = name.split_once("_TO_") {
            let x = self.arg(args, input, 0)?;
            if to == "STRING" || to == "WSTRING" {
                return self.as_text(x, true).map(Some);
            }
            if let Some(to) = if to == "DTL" {
                Some(Ldt)
            } else {
                Elem::by_name(to)
            } {
                if x.t == T::Text {
                    let e = if matches!(to, Char | WChar) {
                        E::Fun(F::CharOfText, to, vec![x.e])
                    } else {
                        E::Fun(F::FromText, to, vec![x.e])
                    };
                    return Ok(Some(X::el(e, to)));
                }
                let from = match from {
                    "DTL" => Ldt,
                    // From BCD digits.
                    "BCD16" | "BCD32" => return Err(name.into()),
                    from => Elem::by_name(from).ok_or(name)?,
                };
                let x = self.conv(x, from)?;
                return Ok(Some(X::el(E::Cast(from, to, Box::new(x)), to)));
            }
        }
        if SILENT.contains(&name) {
            self.note("stub", name);
            taken.extend(
                args.all
                    .iter()
                    .filter(|a| a.out && !is_ret(&a.name))
                    .map(|a| a.name.as_str()),
            );
            return Ok(Some(X::el(c(0), Int)));
        }
        // An instruction with an instance that the text did not name: it stands alone.
        Err(name.to_string())
    }

    fn as_text(&mut self, x: X, sign: bool) -> Res<X> {
        if x.t == T::Text {
            return Ok(x);
        }
        let x = self.moment(x);
        let e = x.elem().ok_or("a value as a text")?;
        let v = self.conv(x, e)?;
        if matches!(e, Elem::Char | Elem::WChar) {
            return Ok(X {
                e: E::Fun(F::TextOfChar, e, vec![v]),
                t: T::Text,
            });
        }
        let f = if sign { F::ToText } else { F::ToTextPlain };
        Ok(X {
            e: E::Fun(f, e, vec![v]),
            t: T::Text,
        })
    }

    fn texts(&mut self, name: &str, args: &Args) -> Res<X> {
        let text = |f: F, all: Vec<E>| {
            Ok(X {
                e: E::Fun(f, Elem::Byte, all),
                t: T::Text,
            })
        };
        match name {
            "CONCAT" => {
                let mut all = Vec::new();
                for a in args.numbered("IN") {
                    let x = self.value(&a.a)?;
                    all.push(self.text(x)?);
                }
                text(F::Concat, all)
            }
            "LEFT" | "RIGHT" => {
                let all = vec![
                    self.arg_text(args, &["IN"], 0)?,
                    self.arg_as(args, &["L"], 1, Elem::DInt)?,
                ];
                text(if name == "LEFT" { F::Left } else { F::Right }, all)
            }
            "MID" | "DELETE" => {
                let all = vec![
                    self.arg_text(args, &["IN"], 0)?,
                    self.arg_as(args, &["L"], 1, Elem::DInt)?,
                    self.arg_as(args, &["P"], 2, Elem::DInt)?,
                ];
                text(if name == "MID" { F::Mid } else { F::Delete }, all)
            }
            "INSERT" => {
                let all = vec![
                    self.arg_text(args, &["IN1"], 0)?,
                    self.arg_text(args, &["IN2"], 1)?,
                    self.arg_as(args, &["P"], 2, Elem::DInt)?,
                ];
                text(F::Insert, all)
            }
            "REPLACE" => {
                let all = vec![
                    self.arg_text(args, &["IN1"], 0)?,
                    self.arg_text(args, &["IN2"], 1)?,
                    self.arg_as(args, &["L"], 2, Elem::DInt)?,
                    self.arg_as(args, &["P"], 3, Elem::DInt)?,
                ];
                text(F::Replace, all)
            }
            _ => {
                let all = vec![
                    self.arg_text(args, &["IN1"], 0)?,
                    self.arg_text(args, &["IN2"], 1)?,
                ];
                Ok(X::el(E::Fun(F::Find, Elem::Int, all), Elem::Int))
            }
        }
    }

    /// `S_ODT` and the coils `SD`, `SE` and so on: number, start, time, reset.
    fn old_timer<'n>(&mut self, kind: i64, args: &Args<'n>, taken: &mut Vec<&'n str>) -> Res<X> {
        let timer = self.old_number(args)?;
        let no = E::Const(V::B(false));
        let start = match args.get(&["S"], 1) {
            Some(a) => {
                let x = self.value(&a.a)?;
                self.conv(x, Elem::Bool)?
            }
            None => no.clone(),
        };
        let time = match args.get(&["TV"], 2) {
            Some(a) => {
                let x = self.value(&a.a)?;
                self.conv(x, Elem::S5Time)?
            }
            None => c(0),
        };
        let reset = match args.get(&["R"], 3) {
            Some(a) => {
                let x = self.value(&a.a)?;
                self.conv(x, Elem::Bool)?
            }
            None => no,
        };
        let n = i64::from(timer);
        self.out.push(S::Eval(E::Fun(
            F::S5,
            Elem::Bool,
            vec![c(n), c(kind), start, time, reset],
        )));
        for name in ["BI", "RT", "BCD", "RTBCD"] {
            if let Some(a) = args.get(&[name], usize::MAX) {
                let ms = E::Fun(F::S5Rest, Elem::S5Time, vec![c(n)]);
                taken.push(a.name.as_str());
                // With its base and in BCD, or as the bare count in this base.
                let rest = if name.ends_with("BCD") {
                    X::el(ms, Elem::S5Time)
                } else {
                    X::el(
                        bcd(E::Cast(Elem::S5Time, Elem::Word, Box::new(ms))),
                        Elem::Int,
                    )
                };
                self.give(&a.a, rest)?;
            }
        }
        Ok(X::bool(E::Fun(F::S5Done, Elem::Bool, vec![c(n)])))
    }

    /// `S_CU`, `S_CD` and `S_CUD`.
    fn old_counter<'n>(&mut self, args: &Args<'n>, taken: &mut Vec<&'n str>) -> Res<X> {
        let found = args
            .get(&["C_NO", "counter", "C"], 0)
            .ok_or("without a counter")?;
        let super::lower::A::Ex(Ex::Var(path)) = &found.a else {
            return Err("without a counter".into());
        };
        let super::lower::Target::Value(X {
            t: T::Counter(n), ..
        }) = self.path(path)?
        else {
            return Err("a counter as a parameter".into());
        };
        let n = c(i64::from(n));
        let mut all = vec![n.clone()];
        for (name, elem) in [
            ("CU", Elem::Bool),
            ("CD", Elem::Bool),
            ("S", Elem::Bool),
            ("PV", Elem::Word),
            ("R", Elem::Bool),
        ] {
            all.push(match args.get(&[name], usize::MAX) {
                Some(a) => {
                    let x = self.value(&a.a)?;
                    let e = self.conv(x, elem)?;
                    // `C#100` is written in BCD.
                    if name == "PV" {
                        bcd(e)
                    } else {
                        e
                    }
                }
                None => c(0),
            });
        }
        self.out.push(S::Eval(E::Fun(F::Counter, Elem::Bool, all)));
        for name in ["CV", "CV_BCD"] {
            if let Some(a) = args.get(&[name], usize::MAX) {
                taken.push(a.name.as_str());
                self.give(
                    &a.a,
                    X::el(
                        E::Fun(F::CounterValue, Elem::Word, vec![n.clone()]),
                        Elem::Word,
                    ),
                )?;
            }
        }
        Ok(X::bool(E::Fun(F::CounterValue, Elem::Bool, vec![n])))
    }

    fn old_number(&mut self, args: &Args) -> Res<u32> {
        let a = args
            .get(&["T_NO", "timer", "T"], 0)
            .ok_or("without a timer")?;
        let super::lower::A::Ex(Ex::Var(path)) = &a.a else {
            return Err("without a timer".into());
        };
        match self.path(path)? {
            super::lower::Target::Value(X { t: T::Timer(n), .. }) => Ok(n),
            _ => Err("a timer as a parameter".into()),
        }
    }

    /// The timers as boxes and coils of LAD and FBD: `Sd`, `S_ODT`.
    pub fn coil_timer(&mut self, name: &str, args: &[Named]) -> Option<Res<X>> {
        let kind = match name.to_ascii_uppercase().trim_end_matches("COIL") {
            "SP" | "S_PULSE" => 0,
            "SE" | "S_PEXT" => 1,
            "SD" | "S_ODT" => 2,
            "SS" | "S_ODTS" => 3,
            "SF" | "S_OFFDT" => 4,
            _ => return None,
        };
        let outs: Vec<Named> = args.to_vec();
        Some(self.old_timer(kind, &Args { all: &outs }, &mut Vec::new()))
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
