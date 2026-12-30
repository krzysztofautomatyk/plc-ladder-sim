//! Parts and accesses of a network as they are written.

use super::*;

pub(super) fn is_16_bit(name: &str) -> bool {
    matches!(name, "Int" | "UInt" | "Word")
}

pub(super) fn access(node: &Node, project: &Importer) -> Read<Operand> {
    if let Some(constant) = node.child("Constant") {
        let text = constant
            .child("ConstantValue")
            .map_or("", |n| n.text.trim());
        if text.is_empty() {
            let name = constant.attr("Name").unwrap_or("without a value");
            return Err(format!("it uses the named constant {name}"));
        }
        return Ok(match milliseconds(text) {
            Some(ms) => Operand::Time(ms),
            None => Operand::Literal(text.to_string()),
        });
    }
    let symbol = node
        .child("Symbol")
        .ok_or("it has an operand without a name")?;
    let mut path = Vec::new();
    let mut slice = None;
    for component in symbol.all("Component") {
        path.push(component.attr("Name").unwrap_or_default());
        let access = component
            .attr("SliceAccessModifier")
            .filter(|s| *s != "undef");
        if let Some(access) = access {
            let bit = access.strip_prefix('x').and_then(|b| b.parse::<u8>().ok());
            slice = Some(
                bit.filter(|b| *b < 16)
                    .ok_or("it uses a byte of an operand")?,
            );
        }
        if !component
            .children
            .iter()
            .all(|c| c.name == "BooleanAttribute")
        {
            return Err(format!("it uses the array {}", path.join(".")));
        }
    }
    let name = path.join(".");
    if node.attr("Scope") != Some("GlobalVariable") {
        return Err(format!(
            "it uses {name}, a parameter or local variable of the block"
        ));
    }
    if let [block, member] = path.as_slice() {
        if let Some((timer, number)) = project.instances.get(&block.to_lowercase()) {
            let base = if *timer {
                TIMER_HR_BASE
            } else {
                COUNTER_HR_BASE
            };
            let bit = match member.to_uppercase().as_str() {
                "Q" | "QU" | "QD" => true,
                "ET" | "CV" => false,
                _ => return Err(format!("it uses {name}")),
            };
            let a = Address::holding(base + 2 * number + u16::from(bit));
            return Ok(Operand::Address(a, bit));
        }
    }
    let known = project.names.get(&name.to_lowercase());
    let mut a = known
        .cloned()
        .ok_or_else(|| format!("the editor does not know {name}"))?;
    if let Some(kind) = project.doubles.get(&name.to_lowercase()) {
        return match slice {
            None => Ok(Operand::Double(a, *kind)),
            Some(_) => Err(format!("it uses a bit of {name}, a number of 32 bits")),
        };
    }
    a.bit = slice;
    let bit = slice.is_some()
        || matches!(
            a.area,
            MemArea::Discrete | MemArea::Coil | MemArea::MemoryBit
        );
    Ok(Operand::Address(a, bit))
}

pub(super) fn part(node: &Node, project: &Importer) -> Read<Part> {
    let name = node.attr("Name").unwrap_or_default().to_string();
    let template = |wanted: &str| {
        let mut all = node.all("TemplateValue");
        let found = all.find(|t| {
            t.attr("Name")
                .is_some_and(|n| n.eq_ignore_ascii_case(wanted))
        });
        found.map(|t| t.text.trim().to_string())
    };
    let instance = match node.child("Instance") {
        None => None,
        Some(instance) => {
            let path: Vec<&str> = instance
                .all("Component")
                .filter_map(|c| c.attr("Name"))
                .collect();
            let known = match path.as_slice() {
                [only] => project.instances.get(&only.to_lowercase()),
                _ => None,
            };
            let known =
                known.ok_or_else(|| format!("{name} has its memory in {}", path.join(".")))?;
            Some(*known)
        }
    };
    let blocks = ["TON", "TOF", "TP", "TONR", "CTU", "CTD", "CTUD"];
    if instance.is_some() && !blocks.contains(&name.as_str()) {
        return Err(format!("the editor has no {name}"));
    }
    if template("value_type").is_some_and(|t| !is_16_bit(&t)) {
        return Err(format!(
            "{name} counts in a type that the editor does not have"
        ));
    }
    if let Some(equation) = node.child("Equation") {
        return Err(format!("it calculates {}", equation.text));
    }
    Ok(Part {
        negated: node.child("Negated").is_some(),
        count: template("Card").and_then(|c| c.parse().ok()).unwrap_or(1),
        data_type: template("SrcType").unwrap_or_default(),
        to: template("DestType").unwrap_or_default(),
        instance,
        name,
    })
}

/// The registers of an operand of a box.
fn registers(a: &Address, data_type: NumType) -> impl Iterator<Item = (MemArea, u16)> {
    let lower = a.index.checked_add(1).filter(|_| data_type.is_double());
    let area = a.area;
    std::iter::once(a.index)
        .chain(lower)
        .map(move |i| (area, i))
}

/// Whether an output and the elements after it see a difference when they change
/// places.
pub(super) fn depends(output: &LadderElement, rest: &[LadderElement]) -> bool {
    let (reads, writes) = touched(std::slice::from_ref(output));
    let (rest_reads, rest_writes) = touched(rest);
    let word = |a: &(MemArea, u16)| *a;
    writes
        .iter()
        .map(word)
        .any(|a| rest_reads.contains(&a) || rest_writes.contains(&a))
        || reads.iter().any(|a| rest_writes.contains(a))
}

type Words = BTreeSet<(MemArea, u16)>;

fn touched(list: &[LadderElement]) -> (Words, Words) {
    use LadderElement as E;
    let (mut reads, mut writes) = (Words::new(), Words::new());
    for e in list {
        let (r, w): (Vec<&Address>, Vec<&Address>) = match e {
            E::ContactNo { address, .. }
            | E::ContactNc { address, .. }
            | E::ContactRising { address, .. }
            | E::ContactFalling { address, .. } => (vec![address], vec![]),
            E::Coil { address, .. }
            | E::CoilNegated { address, .. }
            | E::CoilSet { address, .. }
            | E::CoilReset { address, .. } => (vec![], vec![address]),
            E::Math {
                a,
                b,
                dest,
                data_type,
                ..
            } => {
                reads.extend(registers(a, *data_type).chain(registers(b, *data_type)));
                writes.extend(registers(dest, *data_type));
                continue;
            }
            E::Move {
                source,
                dest,
                data_type,
                ..
            } => {
                reads.extend(registers(source, *data_type));
                writes.extend(registers(dest, *data_type));
                continue;
            }
            E::Convert {
                source,
                dest,
                from,
                to,
                ..
            } => {
                reads.extend(registers(source, *from));
                writes.extend(registers(dest, *to));
                continue;
            }
            E::Compare {
                a, b, data_type, ..
            } => {
                reads.extend(registers(a, *data_type).chain(registers(b, *data_type)));
                continue;
            }
            E::Ton { timer_index: n, .. }
            | E::Tof { timer_index: n, .. }
            | E::Tp { timer_index: n, .. }
            | E::Rto { timer_index: n, .. } => {
                writes.insert((MemArea::Holding, TIMER_HR_BASE + 2 * n));
                writes.insert((MemArea::Holding, TIMER_HR_BASE + 2 * n + 1));
                if let E::Rto {
                    reset_address: Some(a),
                    ..
                } = e
                {
                    reads.insert((a.area, a.index));
                }
                continue;
            }
            E::Ctu {
                counter_index: n,
                reset_address: input,
                ..
            }
            | E::Ctd {
                counter_index: n,
                load_address: input,
                ..
            } => {
                writes.insert((MemArea::Holding, COUNTER_HR_BASE + 2 * n));
                writes.insert((MemArea::Holding, COUNTER_HR_BASE + 2 * n + 1));
                reads.extend(input.iter().map(|a| (a.area, a.index)));
                continue;
            }
            E::Ctud {
                counter_index: n,
                down_address,
                reset_address,
                load_address,
                zero_address,
                ..
            } => {
                writes.insert((MemArea::Holding, COUNTER_HR_BASE + 2 * n));
                writes.insert((MemArea::Holding, COUNTER_HR_BASE + 2 * n + 1));
                writes.extend(zero_address.iter().map(|a| (a.area, a.index)));
                let inputs = [down_address, reset_address, load_address];
                reads.extend(inputs.into_iter().flatten().map(|a| (a.area, a.index)));
                continue;
            }
            // These do not come from TIA Portal yet.
            E::Bistable {
                address,
                other_address,
                ..
            } => (vec![other_address], vec![address]),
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
                let [of_a, of_b, of_c, of_dest] = op.types(*data_type);
                let inputs = [(a, of_a), (b, of_b), (c, of_c)].into_iter();
                let inputs = inputs.chain(d.iter().map(|d| (d, *data_type)));
                reads.extend(inputs.flat_map(|(a, t)| registers(a, t)));
                writes.extend(registers(dest, of_dest));
                continue;
            }
            E::Wire { .. } | E::Edge { .. } => continue,
            E::ParallelGroup { branches, .. } => {
                for branch in branches {
                    let (r, w) = touched(branch);
                    reads.extend(r);
                    writes.extend(w);
                }
                continue;
            }
        };
        reads.extend(r.into_iter().map(|a| (a.area, a.index)));
        writes.extend(w.into_iter().map(|a| (a.area, a.index)));
    }
    (reads, writes)
}
