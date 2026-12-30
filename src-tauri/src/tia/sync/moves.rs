//! Addresses and instances that change their place.

use super::*;

// ---------------------------------------------------------------------------
// Moving a program to other addresses
// ---------------------------------------------------------------------------

#[derive(Default)]
pub(super) struct Moves {
    pub(super) places: HashMap<Place, Place>,
    pub(super) instances: HashMap<Instance, u16>,
}
impl Moves {
    fn address(&self, a: &mut Address) {
        if let Some((timer, number, done)) = instance_of(a) {
            if let Some(to) = self.instances.get(&(timer, number)) {
                let base = if timer {
                    TIMER_HR_BASE
                } else {
                    COUNTER_HR_BASE
                };
                a.index = base + 2 * to + u16::from(done);
            }
        } else if let Some((area, index)) = self.places.get(&(a.area, a.index)) {
            (a.area, a.index) = (*area, *index);
        }
    }

    fn element(&self, e: &mut LadderElement) {
        use LadderElement as E;
        let number = |timer: bool, n: &mut u16| {
            *n = self.instances.get(&(timer, *n)).copied().unwrap_or(*n);
        };
        match e {
            E::ContactNo { address, .. }
            | E::ContactNc { address, .. }
            | E::ContactRising { address, .. }
            | E::ContactFalling { address, .. }
            | E::Coil { address, .. }
            | E::CoilNegated { address, .. }
            | E::CoilSet { address, .. }
            | E::CoilReset { address, .. } => self.address(address),
            E::Ton {
                timer_index,
                done_address,
                ..
            }
            | E::Tof {
                timer_index,
                done_address,
                ..
            }
            | E::Tp {
                timer_index,
                done_address,
                ..
            } => {
                number(true, timer_index);
                done_address.iter_mut().for_each(|a| self.address(a));
            }
            E::Rto {
                timer_index,
                done_address,
                reset_address,
                ..
            } => {
                number(true, timer_index);
                let all = done_address.iter_mut().chain(reset_address);
                all.for_each(|a| self.address(a));
            }
            E::Ctu {
                counter_index,
                done_address,
                reset_address: input,
                ..
            }
            | E::Ctd {
                counter_index,
                done_address,
                load_address: input,
                ..
            } => {
                number(false, counter_index);
                let all = done_address.iter_mut().chain(input);
                all.for_each(|a| self.address(a));
            }
            E::Ctud {
                counter_index,
                down_address,
                reset_address,
                load_address,
                done_address,
                zero_address,
                ..
            } => {
                number(false, counter_index);
                let all = down_address.iter_mut().chain(reset_address);
                let all = all.chain(load_address).chain(done_address);
                all.chain(zero_address).for_each(|a| self.address(a));
            }
            E::Math { a, b, dest, .. } => [a, b, dest].into_iter().for_each(|a| self.address(a)),
            E::Move { source, dest, .. } | E::Convert { source, dest, .. } => {
                self.address(source);
                self.address(dest);
            }
            E::Compare { a, b, .. } => {
                self.address(a);
                self.address(b);
            }
            E::Bistable {
                address,
                other_address,
                ..
            } => [address, other_address]
                .into_iter()
                .for_each(|a| self.address(a)),
            E::Function {
                a, b, c, d, dest, ..
            } => [a, b, c, dest]
                .into_iter()
                .chain(d)
                .for_each(|a| self.address(a)),
            E::Wire { .. } | E::Edge { .. } => {}
            E::ParallelGroup { branches, .. } => {
                branches.iter_mut().flatten().for_each(|e| self.element(e));
            }
        }
    }

    pub(super) fn unit(&self, unit: &mut Unit) {
        for rung in &mut unit.program.rungs {
            let all = rung.or_branches.iter_mut().flatten();
            all.chain(&mut rung.elements).for_each(|e| self.element(e));
        }
    }
}

fn used_places(project: &Project) -> HashSet<Place> {
    let mut used: HashSet<Place> = project.tags.iter().map(place).collect();
    // The addresses that no tag names, for example of a marker.
    let mut look = Look(&mut used);
    let rungs = project.programs.iter().flat_map(|u| &u.program.rungs);
    for rung in rungs {
        for e in crate::tia::export::elements(rung) {
            look.element(e);
        }
    }
    used
}

struct Look<'a>(pub(super) &'a mut HashSet<Place>);
impl Look<'_> {
    fn element(&mut self, e: &LadderElement) {
        // The text names every operand; reading it here again would be a second list.
        let text = serde_json::to_value(e).unwrap_or_default();
        self.value(&text);
    }

    pub(super) fn value(&mut self, value: &serde_json::Value) {
        if let Ok(a) = serde_json::from_value::<Address>(value.clone()) {
            self.0.insert((a.area, a.index));
            return;
        }
        if let Some(fields) = value.as_object() {
            fields.values().for_each(|v| self.value(v));
        }
    }
}

/// The timers and counters of a block, once for each time that they stand there.
pub(super) fn instances_of(unit: &Unit) -> Vec<Instance> {
    use LadderElement as E;
    let all = unit
        .program
        .rungs
        .iter()
        .flat_map(crate::tia::export::elements);
    all.filter_map(|e| match e {
        E::Ton { timer_index, .. }
        | E::Tof { timer_index, .. }
        | E::Rto { timer_index, .. }
        | E::Tp { timer_index, .. } => Some((true, *timer_index)),
        E::Ctu { counter_index, .. }
        | E::Ctd { counter_index, .. }
        | E::Ctud { counter_index, .. } => Some((false, *counter_index)),
        _ => None,
    })
    .collect()
}

/// Names of the instance DBs that a project uses.
fn instance_names(project: &Project) -> BTreeMap<Instance, String> {
    let all = project.programs.iter().flat_map(instances_of);
    let mut names: BTreeMap<Instance, String> = all.map(|i| (i, instance_name(i.0, i.1))).collect();
    for (timer, prefix) in [(true, keys::TIMER), (false, keys::COUNTER)] {
        for (number, name) in metadata_of(project, prefix) {
            if let Ok(number) = number.parse() {
                names.insert((timer, number), name);
            }
        }
    }
    names
}

/// `other` with the addresses and instance numbers that its names have in `base`.
pub(super) fn on_addresses_of(base: &Project, other: &Project) -> Project {
    let mut out = other.clone();
    let mut moves = Moves::default();
    let known: HashMap<String, Place> = base.tags.iter().map(|t| (tag_key(t), place(t))).collect();
    let mut taken = used_places(base);
    for tag in &mut out.tags {
        let from = place(tag);
        let to = match known.get(&tag_key(tag)) {
            Some(to) => *to,
            None if is_member(tag) && taken.contains(&from) => {
                let free = match tag.area {
                    MemArea::MemoryBit => FIRST_BIT..=LAST_BIT,
                    _ => FIRST_WORD..=LAST_WORD,
                };
                let mut free = free.map(|i| (tag.area, i));
                free.find(|p| !taken.contains(p)).unwrap_or(from)
            }
            None => from,
        };
        taken.insert(to);
        if from != to {
            moves.places.insert(from, to);
        }
        // A PLC tag keeps its own address, so that a change of it can be seen.
        if is_member(tag) {
            (tag.area, tag.index) = to;
        }
    }
    let ours = instance_names(base);
    let numbers: HashMap<(bool, String), u16> = ours
        .iter()
        .map(|((timer, n), name)| ((*timer, name.to_lowercase()), *n))
        .collect();
    let mut busy: BTreeSet<Instance> = ours.keys().copied().collect();
    let mut names = BTreeMap::new();
    for ((timer, number), name) in instance_names(other) {
        let to = match numbers.get(&(timer, name.to_lowercase())) {
            Some(to) => *to,
            None if busy.contains(&(timer, number)) => (0..256)
                .find(|n| !busy.contains(&(timer, *n)))
                .unwrap_or(number),
            None => number,
        };
        busy.insert((timer, to));
        moves.instances.insert((timer, number), to);
        if name != instance_name(timer, to) {
            let prefix = if timer { keys::TIMER } else { keys::COUNTER };
            names.insert(format!("{prefix}{to}"), name);
        }
    }
    for unit in &mut out.programs {
        moves.unit(unit);
        let metadata = &mut unit.program.metadata;
        metadata.retain(|k, _| !k.starts_with(keys::TIMER) && !k.starts_with(keys::COUNTER));
        if unit.kind == UnitKind::Main {
            metadata.append(&mut names);
        }
    }
    let member_places: HashMap<Place, Place> = other
        .tags
        .iter()
        .zip(&out.tags)
        .filter(|(before, _)| is_member(before))
        .map(|(before, after)| (place(before), place(after)))
        .collect();
    for seed in &mut out.seeds {
        if let Some(to) = member_places.get(&(seed.area, seed.index)) {
            (seed.area, seed.index) = *to;
        }
    }
    out
}

// ---------------------------------------------------------------------------
// What is different
// ---------------------------------------------------------------------------

/// XML of a network with its numbers in the order in which they come: TIA Portal
/// numbers the parts anew with every import.
pub(super) fn numbered_anew(text: &str) -> String {
    let mut seen: HashMap<&str, usize> = HashMap::new();
    let mut out = String::with_capacity(text.len());
    let mut parts = text.split("UId=\"");
    out.push_str(parts.next().unwrap_or_default());
    for part in parts {
        let (number, rest) = part.split_once('"').unwrap_or((part, ""));
        let next = seen.len();
        let number = *seen.entry(number).or_insert(next);
        out.push_str(&format!("UId=\"{number}\"{rest}"));
    }
    out
}
