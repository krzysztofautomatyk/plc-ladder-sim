//! Timers and counters of STEP 5.

use super::*;

impl Low<'_, '_> {
    /// `S_ODT` and the coils `SD`, `SE` and so on: number, start, time, reset.
    pub(super) fn old_timer<'n>(
        &mut self,
        kind: i64,
        args: &Args<'n>,
        taken: &mut Vec<&'n str>,
    ) -> Res<X> {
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
    pub(super) fn old_counter<'n>(&mut self, args: &Args<'n>, taken: &mut Vec<&'n str>) -> Res<X> {
        let found = args
            .get(&["C_NO", "counter", "C"], 0)
            .ok_or("without a counter")?;
        let crate::s7::lower::A::Ex(Ex::Var(path)) = &found.a else {
            return Err("without a counter".into());
        };
        let crate::s7::lower::Target::Value(X {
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
        let crate::s7::lower::A::Ex(Ex::Var(path)) = &a.a else {
            return Err("without a timer".into());
        };
        match self.path(path)? {
            crate::s7::lower::Target::Value(X { t: T::Timer(n), .. }) => Ok(n),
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
