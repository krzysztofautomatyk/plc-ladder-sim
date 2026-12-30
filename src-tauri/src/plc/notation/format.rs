//! Elements of a network to text.

use super::*;

/// Elements that do something even without an output on the right rail.
pub(super) fn acts(element: &LadderElement) -> bool {
    match element {
        LadderElement::ParallelGroup { branches, .. } => branches.iter().flatten().any(acts),
        LadderElement::ContactNo { .. }
        | LadderElement::ContactNc { .. }
        | LadderElement::ContactRising { .. }
        | LadderElement::ContactFalling { .. }
        | LadderElement::Compare { .. }
        | LadderElement::Edge { .. }
        | LadderElement::Wire { .. } => false,
        _ => true,
    }
}

// ---------------------------------------------------------------------------
// Writing
// ---------------------------------------------------------------------------

/// The network as text; `name` may put the name of a tag in place of an address.
pub fn format_rung(rung: &Rung, name: &dyn Fn(&Address) -> Option<String>) -> String {
    let show = |a: &Address| name(a).unwrap_or_else(|| format_address(a));
    let visible: Vec<&LadderElement> = rung
        .elements
        .iter()
        .filter(|e| !matches!(e, LadderElement::Wire { .. }))
        .collect();
    let outputs = visible.iter().rev().take_while(|e| is_output(e)).count();
    let (series, outputs) = visible.split_at(visible.len() - outputs);

    let mut left = Vec::new();
    if !rung.or_branches.is_empty() {
        left.push(group(&rung.or_branches, &show));
    }
    left.extend(series.iter().map(|e| element(e, &show)));
    let left = if left.is_empty() {
        "TRUE".to_string()
    } else {
        left.join(" & ")
    };
    if outputs.is_empty() {
        return left;
    }
    let outputs: Vec<String> = outputs
        .iter()
        .map(|e| match e {
            LadderElement::Coil { address, .. } => show(address),
            LadderElement::CoilNegated { address, .. } => format!("!{}", show(address)),
            other => element(other, &show),
        })
        .collect();
    format!("{left} -> {}", outputs.join(", "))
}

fn is_output(element: &LadderElement) -> bool {
    matches!(
        element,
        LadderElement::Coil { .. }
            | LadderElement::CoilNegated { .. }
            | LadderElement::CoilSet { .. }
            | LadderElement::CoilReset { .. }
            | LadderElement::Move { .. }
            | LadderElement::Math { .. }
            | LadderElement::Convert { .. }
            | LadderElement::Function { .. }
    )
}

fn group(branches: &[Vec<LadderElement>], show: &dyn Fn(&Address) -> String) -> String {
    let branches: Vec<String> = branches
        .iter()
        .map(|branch| {
            let items: Vec<String> = branch
                .iter()
                .filter(|e| !matches!(e, LadderElement::Wire { .. }))
                .map(|e| element(e, show))
                .collect();
            items.join(" & ")
        })
        .collect();
    format!("({})", branches.join(" | "))
}

/// The names of the comparisons where the sign would not say the type.
pub(super) const COMPARE_NAMES: [(&str, CmpOp); 6] = [
    ("EQ", CmpOp::Eq),
    ("NE", CmpOp::Ne),
    ("GT", CmpOp::Gt),
    ("GE", CmpOp::Ge),
    ("LT", CmpOp::Lt),
    ("LE", CmpOp::Le),
];

pub(super) fn element(e: &LadderElement, show: &dyn Fn(&Address) -> String) -> String {
    use LadderElement as E;
    let block = |head: String, named: &[(&str, &Option<Address>)]| {
        let named: String = named
            .iter()
            .filter_map(|(key, a)| a.as_ref().map(|a| format!(", {key}={}", show(a))))
            .collect();
        format!("{head}{named})")
    };
    let suffix = |t: NumType| match t {
        NumType::Word => String::new(),
        t => format!(".{}", t.name()),
    };
    let value = |t: NumType, a: &Address| match a.area {
        MemArea::Constant => t.constant_text(a),
        _ => show(a),
    };
    match e {
        E::ContactNo { address, .. } => show(address),
        E::ContactNc { address, .. } => format!("!{}", show(address)),
        E::ContactRising { address, .. } => format!("P({})", show(address)),
        E::ContactFalling { address, .. } => format!("N({})", show(address)),
        // A coil before the end cannot be written in this notation; it is still
        // shown, so that nothing of a program is hidden.
        E::Coil { address, .. } => format!("OUT({})", show(address)),
        E::CoilNegated { address, .. } => format!("OUT(!{})", show(address)),
        E::CoilSet { address, .. } => format!("SET({})", show(address)),
        E::CoilReset { address, .. } => format!("RESET({})", show(address)),
        E::Ton {
            preset_ms,
            timer_index,
            done_address,
            ..
        } => block(
            format!("TON(T{timer_index}, {preset_ms}ms"),
            &[("done", done_address)],
        ),
        E::Tof {
            preset_ms,
            timer_index,
            done_address,
            ..
        } => block(
            format!("TOF(T{timer_index}, {preset_ms}ms"),
            &[("done", done_address)],
        ),
        E::Tp {
            preset_ms,
            timer_index,
            done_address,
            ..
        } => block(
            format!("TP(T{timer_index}, {preset_ms}ms"),
            &[("done", done_address)],
        ),
        E::Rto {
            preset_ms,
            timer_index,
            done_address,
            reset_address,
            ..
        } => block(
            format!("RTO(T{timer_index}, {preset_ms}ms"),
            &[("reset", reset_address), ("done", done_address)],
        ),
        E::Ctu {
            preset,
            counter_index,
            done_address,
            reset_address,
            ..
        } => block(
            format!("CTU(C{counter_index}, {preset}"),
            &[("reset", reset_address), ("done", done_address)],
        ),
        E::Ctd {
            preset,
            counter_index,
            done_address,
            load_address,
            ..
        } => block(
            format!("CTD(C{counter_index}, {preset}"),
            &[("load", load_address), ("done", done_address)],
        ),
        E::Ctud {
            preset,
            counter_index,
            down_address,
            reset_address,
            load_address,
            done_address,
            zero_address,
            ..
        } => block(
            format!("CTUD(C{counter_index}, {preset}"),
            &[
                ("down", down_address),
                ("reset", reset_address),
                ("load", load_address),
                ("done", done_address),
                ("zero", zero_address),
            ],
        ),
        E::Math {
            op,
            a,
            b,
            dest,
            data_type,
            ..
        } => {
            let name = op.name();
            format!(
                "{name}{}({}, {}, {})",
                suffix(*data_type),
                value(*data_type, a),
                value(*data_type, b),
                show(dest)
            )
        }
        E::Move {
            source,
            dest,
            data_type,
            ..
        } => format!(
            "MOVE{}({}, {})",
            suffix(*data_type),
            value(*data_type, source),
            show(dest)
        ),
        E::Convert {
            from,
            to,
            source,
            dest,
            ..
        } => format!(
            "CONV.{}.{}({}, {})",
            from.name(),
            to.name(),
            value(*from, source),
            show(dest)
        ),
        E::Compare {
            op,
            a,
            b,
            data_type,
            ..
        } if !data_type.is_word() => {
            let name = COMPARE_NAMES
                .iter()
                .find(|(_, known)| known == op)
                .map_or("", |(name, _)| *name);
            let (a, b) = (value(*data_type, a), value(*data_type, b));
            format!("{name}{}({a}, {b})", suffix(*data_type))
        }
        E::Compare { op, a, b, .. } => {
            let op = match op {
                CmpOp::Eq => "==",
                CmpOp::Ne => "!=",
                CmpOp::Gt => ">",
                CmpOp::Ge => ">=",
                CmpOp::Lt => "<",
                CmpOp::Le => "<=",
            };
            format!("{} {op} {}", show(a), show(b))
        }
        E::Edge { op, .. } => format!("{}()", op.name()),
        E::Bistable {
            op,
            address,
            other_address,
            ..
        } => match op {
            BistableOp::Sr => format!("SR({}, reset={})", show(address), show(other_address)),
            BistableOp::Rs => format!("RS({}, set={})", show(address), show(other_address)),
        },
        E::Function {
            op,
            a,
            b,
            c,
            d,
            dest,
            data_type,
            ..
        } => {
            let [of_a, of_b, of_c, _] = op.types(*data_type);
            let first = match op {
                FnOp::Sel => show(a),
                _ => value(of_a, a),
            };
            let other = d.as_ref().filter(|_| *op == FnOp::Mux);
            let other = other.map(|d| format!(", else={}", value(*data_type, d)));
            format!(
                "{}{}({first}, {}, {}, {}{})",
                op.name(),
                suffix(*data_type),
                value(of_b, b),
                value(of_c, c),
                show(dest),
                other.unwrap_or_default()
            )
        }
        E::Wire { .. } => String::new(),
        E::ParallelGroup { branches, .. } => group(branches, show),
    }
}
