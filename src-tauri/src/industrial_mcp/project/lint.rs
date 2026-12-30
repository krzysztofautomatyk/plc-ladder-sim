//! Mistakes that compile: warnings.

use super::*;

// ---------------------------------------------------------------------------
// Warnings
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Use {
    Read,
    Write,
    /// A plain or inverted coil, which writes in every scan.
    Coil,
    Divisor,
}

/// Every address of a network and what is done with it.
pub(super) fn uses(rung: &Rung) -> Vec<(Address, Use)> {
    fn of(e: &LadderElement, found: &mut Vec<(Address, Use)>) {
        use LadderElement as E;
        let mut add = |a: &Address, how: Use| found.push((a.clone(), how));
        match e {
            E::ContactNo { address, .. }
            | E::ContactNc { address, .. }
            | E::ContactRising { address, .. }
            | E::ContactFalling { address, .. } => add(address, Use::Read),
            E::Coil { address, .. } | E::CoilNegated { address, .. } => add(address, Use::Coil),
            E::CoilSet { address, .. } | E::CoilReset { address, .. } => add(address, Use::Write),
            E::Ton { done_address, .. }
            | E::Tof { done_address, .. }
            | E::Tp { done_address, .. } => {
                done_address.iter().for_each(|a| add(a, Use::Write));
            }
            E::Rto {
                done_address,
                reset_address: input,
                ..
            }
            | E::Ctu {
                done_address,
                reset_address: input,
                ..
            }
            | E::Ctd {
                done_address,
                load_address: input,
                ..
            } => {
                input.iter().for_each(|a| add(a, Use::Read));
                done_address.iter().for_each(|a| add(a, Use::Write));
            }
            E::Ctud {
                down_address,
                reset_address,
                load_address,
                done_address,
                zero_address,
                ..
            } => {
                let inputs = [down_address, reset_address, load_address];
                inputs.into_iter().flatten().for_each(|a| add(a, Use::Read));
                let outputs = [done_address, zero_address];
                outputs
                    .into_iter()
                    .flatten()
                    .for_each(|a| add(a, Use::Write));
            }
            E::Math { op, a, b, dest, .. } => {
                add(a, Use::Read);
                let divides = op.divides();
                add(b, if divides { Use::Divisor } else { Use::Read });
                add(dest, Use::Write);
            }
            E::Move { source, dest, .. } | E::Convert { source, dest, .. } => {
                add(source, Use::Read);
                add(dest, Use::Write);
            }
            E::Compare { a, b, .. } => {
                add(a, Use::Read);
                add(b, Use::Read);
            }
            E::Bistable {
                address,
                other_address,
                ..
            } => {
                add(address, Use::Write);
                add(other_address, Use::Read);
            }
            E::Function {
                a, b, c, d, dest, ..
            } => {
                [a, b, c]
                    .into_iter()
                    .chain(d)
                    .for_each(|a| add(a, Use::Read));
                add(dest, Use::Write);
            }
            E::Wire { .. } | E::Edge { .. } => {}
            E::ParallelGroup { branches, .. } => {
                branches.iter().flatten().for_each(|e| of(e, found));
            }
        }
    }
    let mut found = Vec::new();
    rung.or_branches
        .iter()
        .flatten()
        .chain(&rung.elements)
        .for_each(|e| of(e, &mut found));
    found
}

/// Number of each timer and counter of a network, with how many are allocated.
pub(super) fn instances(rung: &Rung, config: &MemoryConfig) -> Vec<(u16, u16, char)> {
    fn of(e: &LadderElement, config: &MemoryConfig, found: &mut Vec<(u16, u16, char)>) {
        use LadderElement as E;
        match e {
            E::Ton { timer_index, .. }
            | E::Tof { timer_index, .. }
            | E::Tp { timer_index, .. }
            | E::Rto { timer_index, .. } => {
                found.push((*timer_index, config.timers, 'T'));
            }
            E::Ctu { counter_index, .. }
            | E::Ctd { counter_index, .. }
            | E::Ctud { counter_index, .. } => {
                found.push((*counter_index, config.counters, 'C'));
            }
            E::ParallelGroup { branches, .. } => {
                branches.iter().flatten().for_each(|e| of(e, config, found))
            }
            _ => {}
        }
    }
    let mut found = Vec::new();
    rung.or_branches
        .iter()
        .flatten()
        .chain(&rung.elements)
        .for_each(|e| of(e, config, &mut found));
    found
}

/// Mistakes that compile. Only for a project without errors.
pub(super) fn lint(out: &mut Checked) {
    let Some(program) = out.program.clone() else {
        return;
    };
    // By word or bit, whatever part of a word is used.
    let key = |a: &Address| (a.area as u8, a.index);
    let mut coils: BTreeMap<String, usize> = BTreeMap::new();
    let mut written = BTreeSet::new();
    let mut blocks = BTreeSet::new();
    // With a rank: what stops the PLC or cannot work comes first.
    let mut warnings: Vec<(u8, usize, String)> = Vec::new();
    let everything = MemoryConfig::limits();
    for (i, rung) in program.rungs.iter().enumerate().filter(|(_, r)| r.enabled) {
        blocks.extend(
            instances(rung, &everything)
                .into_iter()
                .map(|(n, _, c)| (c, n)),
        );
        for (a, how) in uses(rung) {
            if how == Use::Read || how == Use::Divisor {
                continue;
            }
            let name = format_address(&a);
            written.insert(key(&a));
            if how == Use::Coil {
                if let Some(first) = coils.insert(name.clone(), i) {
                    let text = format!(
                        "{name} already has a coil in networks[{first}]; the last one wins"
                    );
                    warnings.push((1, i, text));
                }
            }
        }
    }
    let seeded: BTreeSet<_> = out.seeds.iter().map(|s| (s.area as u8, s.index)).collect();
    let from_clients: BTreeSet<_> = out
        .map
        .iter()
        .flat_map(|m| &m.entries)
        .filter(|e| !e.is_write_protected)
        .flat_map(|e| {
            let span = match e.mapping_type {
                MappingType::BitToRegister => 16,
                _ => e.length,
            };
            (0..span).map(|i| (e.plc_area as u8, e.plc_start.saturating_add(i)))
        })
        .collect();
    let mut told = BTreeSet::new();
    for (i, rung) in program.rungs.iter().enumerate().filter(|(_, r)| r.enabled) {
        for (a, how) in uses(rung) {
            if how == Use::Write || how == Use::Coil {
                continue;
            }
            let name = format_address(&a);
            let of_block = name
                .trim_start_matches(['T', 'C', 'V'])
                .parse::<u16>()
                .ok()
                .filter(|_| name.starts_with(['T', 'C']));
            if let Some(number) = of_block {
                let kind = if name.starts_with('T') { 'T' } else { 'C' };
                if !blocks.contains(&(kind, number)) && told.insert(name.clone()) {
                    let text =
                        format!("{name} is read, but no block has the number {kind}{number}");
                    warnings.push((1, i, text));
                }
                continue;
            }
            let known = matches!(
                a.area,
                MemArea::Discrete | MemArea::InputReg | MemArea::Constant
            ) || written.contains(&key(&a))
                || from_clients.contains(&key(&a));
            if known || seeded.contains(&key(&a)) || !told.insert(name.clone()) {
                continue;
            }
            let end = match how {
                Use::Divisor => ", and dividing by it stops the PLC with a fault",
                _ => "",
            };
            let rank = if how == Use::Divisor { 0 } else { 2 };
            let text = format!(
                "{name} is read, but nothing writes it and it has no initial value: it stays 0{end}"
            );
            warnings.push((rank, i, text));
        }
    }
    warnings.sort();
    for (_, i, text) in warnings {
        out.warn(format!("networks[{i}]"), text);
    }
    let coils: BTreeSet<_> = coils
        .keys()
        .filter_map(|n| parse_address(n))
        .map(|a| key(&a))
        .collect();
    let areas = [
        MemArea::Coil,
        MemArea::MemoryBit,
        MemArea::Holding,
        MemArea::MemoryWord,
    ];
    let fought: Vec<String> = from_clients
        .iter()
        .filter(|k| coils.contains(k))
        .filter_map(|&(area, index)| {
            let area = areas.into_iter().find(|a| *a as u8 == area)?;
            Some(address_text(area, index))
        })
        .take(10)
        .collect();
    if !fought.is_empty() {
        // Before the others, which may be many.
        let message = format!(
            "clients may write {}, but a coil of the program overwrites it in every scan",
            fought.join(", ")
        );
        let at = "modbusMap".to_string();
        out.warnings.insert(0, Finding { at, message });
    }
}
