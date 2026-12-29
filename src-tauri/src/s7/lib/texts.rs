//! Instructions for texts.

use super::*;

impl Low<'_, '_> {
    pub(super) fn as_text(&mut self, x: X, sign: bool) -> Res<X> {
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

    pub(super) fn texts(&mut self, name: &str, args: &Args) -> Res<X> {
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
}
