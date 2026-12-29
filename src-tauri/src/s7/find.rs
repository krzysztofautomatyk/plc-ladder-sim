//! Variables by the names that the window knows them under, and the way back.

use super::build::{address, Address, Tag};
use super::exec::Cpu;
use super::ir::{Program, BLOCKS};
use super::scl::{Ex, Parser, Path, Root, Seg};
use super::types::{Elem, Ty, TyId};
use super::value::{self, Kind, Ptr, V};

/// Where a global variable lies: `"DB".member[3].%X1`, `"Tag"`, `%MW20`.
pub fn locate(prog: &Program, text: &str) -> Option<Ptr> {
    match Parser::operand(text) {
        Ok(Ex::Var(path)) => locate_path(prog, &path),
        _ => None,
    }
}

/// The name of a variable for a message.
pub fn spell(path: &Path) -> String {
    match &path.root {
        Root::Local(name) => format!("#{name}"),
        Root::Global(name) => {
            let fields = path.segs.iter().map(|s| match s {
                Seg::Field(f) if f.chars().all(|c| c.is_alphanumeric() || c == '_') => {
                    format!(".{f}")
                }
                Seg::Field(f) => format!(".\"{f}\""),
                // As it was written, so that the name can be looked for again.
                Seg::Index(all) => {
                    let one = |ex: &Ex| match ex {
                        Ex::Lit(text) => text.clone(),
                        Ex::Var(path) => spell(path),
                        _ => "?".into(),
                    };
                    format!("[{}]", all.iter().map(one).collect::<Vec<_>>().join(","))
                }
                Seg::Slice(kind, n) => format!(".%{kind}{n}"),
            });
            format!("\"{name}\"{}", fields.collect::<String>())
        }
        Root::Absolute(text) => format!("%{text}"),
    }
}

pub fn locate_path(prog: &Program, path: &Path) -> Option<Ptr> {
    let at = |area, bit, ty| Ptr { area, bit, ty };
    let mut p = match &path.root {
        Root::Local(_) => return None,
        Root::Global(name) => {
            let key = name.to_lowercase();
            match prog.db_names.get(&key) {
                Some(area) => at(*area, 0, prog.blocks.get((area - BLOCKS) as usize)?.ty),
                None => match prog.tags.get(&key)? {
                    Tag::Var { ty, area, bit } => at(*area, *bit, *ty),
                    _ => return None,
                },
            }
        }
        Root::Absolute(text) => match address(text)? {
            Address::Bits { area, bit, elem } => at(area, bit, prog.types.elem(elem)),
            Address::Db { number, bit, elem } => {
                at(*prog.db_numbers.get(&number?)?, bit, prog.types.elem(elem))
            }
            _ => return None,
        },
    };
    for seg in &path.segs {
        let (off, ty) = match (seg, &prog.types.info(p.ty).ty) {
            (Seg::Field(name), Ty::Struct(s)) => s.field(name).map(|f| (f.off, f.ty))?,
            (Seg::Index(all), Ty::Array { dims, of, stride }) => {
                let mut n = 0i64;
                for (i, (low, high)) in dims.iter().enumerate() {
                    let Some(Ex::Lit(text)) = all.get(i) else {
                        return None;
                    };
                    let k: i64 = text.parse().ok().filter(|k| (*low..=*high).contains(k))?;
                    n = n * (high - low + 1) + k - low;
                }
                (u32::try_from(n).ok()?.checked_mul(*stride)?, *of)
            }
            (Seg::Slice(kind, n), Ty::El(e)) => {
                let (off, elem) = super::lower::slice(*e, *kind, *n)?;
                (off, prog.types.elem(elem))
            }
            _ => return None,
        };
        p.bit += off;
        p.ty = ty;
    }
    Some(p)
}

/// The value as a watch table shows it. Structures have none.
pub fn read(cpu: &Cpu, at: Ptr) -> Option<String> {
    match &cpu.program.types.info(at.ty).ty {
        Ty::El(e) => Some(value::show(&cpu.read(at, *e)?, Some(*e))),
        Ty::Text { max, wide } => {
            let text = value::load_text(cpu.mem.get(at.area as usize)?, at.bit, *max, *wide)?;
            Some(value::show(&V::S(text), None))
        }
        Ty::Struct(s) if cpu.program.types.info(at.ty).name == "DTL" => {
            let part = |name: &str| {
                let f = s.field(name)?;
                let Ty::El(e) = cpu.program.types.info(f.ty).ty else {
                    return None;
                };
                Some(
                    cpu.read(
                        Ptr {
                            bit: at.bit + f.off,
                            ..at
                        },
                        e,
                    )?
                    .int(),
                )
            };
            Some(format!(
                "DTL#{:04}-{:02}-{:02}-{:02}:{:02}:{:02}",
                part("YEAR")?,
                part("MONTH")?,
                part("DAY")?,
                part("HOUR")?,
                part("MINUTE")?,
                part("SECOND")?
            ))
        }
        _ => None,
    }
}

/// What somebody has typed, as a value for a variable of this type.
pub fn typed(text: &str, elem: Elem) -> Option<V> {
    let text = text.trim();
    if elem == Elem::Bool {
        return match text.to_ascii_lowercase().as_str() {
            "1" | "true" | "on" => Some(V::B(true)),
            "0" | "false" | "off" => Some(V::B(false)),
            _ => None,
        };
    }
    // `5s` for a time, `1,5` for a number.
    let timed = match elem {
        Elem::Time => value::literal(&format!("T#{text}")),
        Elem::LTime => value::literal(&format!("LT#{text}")),
        Elem::S5Time => value::literal(&format!("S5T#{text}")),
        _ => None,
    };
    let comma = text.replace(',', ".");
    let (v, kind) = timed.or_else(|| value::literal(if elem.float() { &comma } else { text }))?;
    let from = match kind {
        Kind::El(e) => e,
        Kind::Int if elem.float() => return Some(V::F(v.int() as f64)),
        Kind::Int => {
            // Too big a number is refused and not cut off; a pattern may use all its bits.
            let kept = value::wrap(v.int(), elem);
            let pattern = text.contains('#')
                && value::wrap(v.int(), elem) as u64 & mask(elem) == v.int() as u64;
            return (kept == v.int() || pattern).then_some(V::I(kept));
        }
        Kind::Real if elem.float() => return Some(v),
        Kind::Real => return None,
        Kind::Text if matches!(elem, Elem::Char | Elem::WChar) => {
            return Some(V::I(v.text().chars().next()? as i64));
        }
        Kind::Text => return None,
    };
    Some(super::exec::cast(&v, from, elem))
}

fn mask(elem: Elem) -> u64 {
    match elem.bits() {
        64 => u64::MAX,
        n => (1 << n) - 1,
    }
}

/// Whether `write` would take this text for the variable.
pub fn takes(prog: &Program, at: Ptr, text: &str) -> bool {
    match prog.types.info(at.ty).ty {
        Ty::El(elem) => typed(text, elem).is_some(),
        Ty::Text { .. } => true,
        _ => false,
    }
}

pub fn write(cpu: &mut Cpu, at: Ptr, text: &str) -> bool {
    let prog = std::sync::Arc::clone(&cpu.program);
    match &prog.types.info(at.ty).ty {
        Ty::El(e) => typed(text, *e)
            .and_then(|v| cpu.write(at, *e, &v))
            .is_some(),
        Ty::Text { max, wide } => {
            let text = text.trim();
            let bare = text
                .strip_prefix('\'')
                .and_then(|t| t.strip_suffix('\''))
                .unwrap_or(text);
            let area = cpu.mem.get_mut(at.area as usize);
            area.and_then(|m| value::store_text(m, at.bit, *max, *wide, bare))
                .is_some()
        }
        _ => false,
    }
}

/// Everything with a value of its own at a place, by name: the members of a structure and
/// the elements of an array, `limit` at most.
pub fn leaves(prog: &Program, name: &str, at: Ptr, limit: usize, out: &mut Vec<String>) {
    if out.len() >= limit {
        return;
    }
    let info = prog.types.info(at.ty);
    match &info.ty {
        Ty::Struct(s) if info.name != "DTL" => {
            for f in &s.fields {
                // Behind such a member is only a pointer to somewhere else.
                let pointer = f.section == super::types::Section::InOut
                    && !matches!(prog.types.info(f.ty).ty, Ty::El(_));
                if !pointer {
                    let place = Ptr {
                        bit: at.bit + f.off,
                        ty: f.ty,
                        ..at
                    };
                    leaves(
                        prog,
                        &format!("{name}{}", dotted(&f.name)),
                        place,
                        limit,
                        out,
                    );
                }
            }
        }
        Ty::Array { dims, of, stride } if !dims.is_empty() => {
            let mut index: Vec<i64> = dims.iter().map(|d| d.0).collect();
            let mut bit = at.bit;
            while out.len() < limit && dims.iter().zip(&index).all(|(d, i)| *i <= d.1) {
                let texts: Vec<String> = index.iter().map(i64::to_string).collect();
                let place = Ptr { bit, ty: *of, ..at };
                let own = format!("{name}[{}]", texts.join(", "));
                leaves(prog, &own, place, limit, out);
                bit = bit.saturating_add(*stride);
                // The last index runs fastest.
                for (k, (low, high)) in dims.iter().enumerate().rev() {
                    let Some(i) = index.get_mut(k) else { break };
                    *i += 1;
                    if *i <= *high || k == 0 {
                        break;
                    }
                    *i = *low;
                }
            }
        }
        _ => out.push(name.to_string()),
    }
}

/// Whether a variable has the value that somebody has typed; none if it cannot have it.
pub fn agrees(cpu: &Cpu, at: Ptr, wanted: &str) -> Option<bool> {
    let wanted = wanted.trim();
    let shown = read(cpu, at)?;
    Some(match &cpu.program.types.info(at.ty).ty {
        Ty::El(e) => match (typed(wanted, *e)?, cpu.read(at, *e)?) {
            // Nobody types all the digits of a fraction.
            (V::F(a), V::F(b)) => (a - b).abs() <= 1e-4 * a.abs().max(1.0),
            (a, _) => value::show(&a, Some(*e)) == shown,
        },
        Ty::Text { .. } => shown == wanted || shown == format!("'{wanted}'"),
        _ => shown == wanted,
    })
}

fn dotted(name: &str) -> String {
    let plain = name.chars().all(|c| c.is_alphanumeric() || c == '_')
        && !name.starts_with(|c: char| c.is_ascii_digit());
    match plain {
        true => format!(".{name}"),
        false => format!(".\"{name}\""),
    }
}

/// `"DB".unit[2].timer` for the place of an instance.
pub fn name_of(prog: &Program, at: Ptr) -> String {
    let Some(block) = at
        .area
        .checked_sub(BLOCKS)
        .and_then(|i| prog.blocks.get(i as usize))
    else {
        return String::new();
    };
    let mut out = format!("\"{}\"", block.name);
    inside(prog, block.ty, 0, at, &mut out);
    out
}

fn inside(prog: &Program, ty: TyId, begin: u32, goal: Ptr, out: &mut String) {
    if begin == goal.bit && ty == goal.ty {
        return;
    }
    let holds =
        |from: u32, ty: TyId| goal.bit >= from && goal.bit < from + prog.types.info(ty).bits.max(1);
    match &prog.types.info(ty).ty {
        Ty::Struct(s) => {
            let last = s
                .fields
                .iter()
                .rev()
                .find(|f| f.off + begin <= goal.bit && holds(begin + f.off, f.ty));
            if let Some(f) = last {
                out.push_str(&dotted(&f.name));
                inside(prog, f.ty, begin + f.off, goal, out);
            }
        }
        Ty::Array { dims, of, stride } if *stride > 0 => {
            let mut n = i64::from((goal.bit - begin) / stride);
            let at = begin + n as u32 * stride;
            let mut index = Vec::new();
            for (low, high) in dims.iter().rev() {
                let size = high - low + 1;
                index.push((n % size + low).to_string());
                n /= size;
            }
            index.reverse();
            out.push_str(&format!("[{}]", index.join(", ")));
            inside(prog, *of, at, goal, out);
        }
        _ => {}
    }
}
