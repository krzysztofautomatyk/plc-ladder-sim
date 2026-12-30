//! One program out of both sides.

use super::*;

// ---------------------------------------------------------------------------
// One program out of both
// ---------------------------------------------------------------------------

/// Everything of both sides. Where both have something else, `choices` names the side
/// by the key of the row. `stamp` makes the ids of what comes from TIA Portal new.
pub fn merge(
    here: &Project,
    tia: &Project,
    choices: &BTreeMap<String, Side>,
    stamp: &str,
) -> Result<Project, String> {
    let tia = on_addresses_of(here, tia);
    let mut from_tia = HashSet::new();
    for row in rows(here, &tia) {
        let side = match row.state {
            State::Same | State::OnlyHere => Side::Here,
            State::OnlyTia => Side::Tia,
            State::Changed => *choices
                .get(&row.key)
                .ok_or_else(|| format!("choose a version of {}", row.name))?,
        };
        if side == Side::Tia {
            from_tia.insert(row.key);
        }
    }

    // Tags first: a tag that moved in TIA Portal takes its uses along.
    let mut moves = Moves::default();
    let (mut tags, mut seeds) = (Vec::new(), here.seeds.clone());
    let seed = |seeds: &mut Vec<StartValue>, tag: &PlcSymbol, old: Option<Place>| {
        old.into_iter()
            .chain([place(tag)])
            .for_each(|p| drop_start(seeds, p));
        let value = start_of(&tia, tag);
        if value != 0 && (is_member(tag) || tag.area == MemArea::Holding) {
            seeds.push(StartValue {
                area: tag.area,
                index: tag.index,
                value,
            });
        }
    };
    let (ours, theirs) = (vars_of(here), vars_of(&tia));
    let their_vars: HashSet<String> = theirs.keys().map(|n| var_key(&tia, n)).collect();
    let our_vars: HashSet<String> = ours.keys().map(|n| var_key(here, n)).collect();
    for tag in &here.tags {
        let other = tia.tags.iter().find(|t| tag_key(t) == tag_key(tag));
        let key = tag_key(tag);
        if other.is_none() && from_tia.contains(&key) && their_vars.contains(&key) {
            // It has a type now that the simulator does not calculate.
            drop_start(&mut seeds, place(tag));
            continue;
        }
        let mut kept = tag.clone();
        if let Some(other) = other {
            if from_tia.contains(&tag_key(tag)) {
                kept = PlcSymbol {
                    id: tag.id.clone(),
                    ..other.clone()
                };
                seed(&mut seeds, &kept, Some(place(tag)));
                if place(tag) != place(&kept) {
                    moves.places.insert(place(tag), place(&kept));
                }
            }
            let comment = if kept.comment.trim().is_empty() {
                [&tag.comment, &other.comment]
                    .into_iter()
                    .find(|c| !c.trim().is_empty())
            } else {
                None
            };
            if let Some(comment) = comment {
                kept.comment = comment.clone();
            }
        }
        tags.push(kept);
    }
    for (i, tag) in tia.tags.iter().enumerate() {
        if here.tags.iter().any(|t| tag_key(t) == tag_key(tag)) {
            continue;
        }
        let key = tag_key(tag);
        if our_vars.contains(&key) && !from_tia.contains(&key) {
            continue;
        }
        seed(&mut seeds, tag, None);
        tags.push(PlcSymbol {
            id: format!("tia_{stamp}_{i}"),
            ..tag.clone()
        });
    }
    for tag in &mut tags {
        if is_member(tag) {
            tag.address_display = tag.name.clone();
            continue;
        }
        tag.address_display = format_siemens(&Address {
            area: tag.area,
            index: tag.index,
            bit: None,
            high: None,
        });
    }

    let mut vars: BTreeMap<String, Var> = BTreeMap::new();
    let mut listed = HashSet::new();
    for (name, var) in ours {
        let key = var_key(here, &name);
        let other = theirs
            .iter()
            .find(|(n, _)| var_key(&tia, n) == key)
            .map(|(_, v)| v);
        let kept = match (from_tia.contains(&key), other) {
            (true, other) => other.map(|o| (o, &var)),
            (false, other) => Some((&var, other.unwrap_or(&var))),
        };
        if let Some((kept, other)) = kept {
            let mut kept = kept.clone();
            if kept.comment.trim().is_empty() {
                kept.comment = other.comment.clone();
            }
            vars.insert(name, kept);
        }
        listed.insert(key);
    }
    let here_tags: HashSet<String> = here.tags.iter().map(tag_key).collect();
    for (name, var) in theirs {
        let key = var_key(&tia, &name);
        let ours = listed.contains(&key) || here_tags.contains(&key) && !from_tia.contains(&key);
        if !ours {
            vars.insert(name, var);
        }
    }

    // Blocks: the ids of this side stay, so that open editors find their program.
    let mut ids: HashMap<String, String> = here
        .programs
        .iter()
        .map(|u| (unit_key(u), u.id.clone()))
        .collect();
    for (i, unit) in tia.programs.iter().enumerate() {
        let fresh = || format!("tia_{stamp}_fc{i}");
        ids.entry(unit_key(unit)).or_insert_with(fresh);
    }
    let mut programs = Vec::new();
    for unit in &here.programs {
        let key = unit_key(unit);
        let other = tia.programs.iter().find(|u| unit_key(u) == key);
        match other.filter(|_| from_tia.contains(&key)) {
            Some(other) => {
                let mut taken = with_new_ids(other, &tia, &ids, stamp);
                taken.name = unit.name.clone();
                programs.push(taken);
            }
            None => programs.push(unit.clone()),
        }
    }
    for unit in &tia.programs {
        if !here.programs.iter().any(|u| unit_key(u) == unit_key(unit)) {
            programs.push(with_new_ids(unit, &tia, &ids, stamp));
        }
    }

    part_instances(&mut programs, &from_tia);

    // What belongs to the whole project stands in the main program.
    let shared = |project: &Project| -> BTreeMap<String, String> {
        SHARED
            .into_iter()
            .flat_map(|prefix| {
                let all = metadata_of(project, prefix).into_iter();
                all.map(move |(key, value)| (format!("{prefix}{key}"), value))
            })
            .collect()
    };
    let mut common = shared(here);
    let folders = [common.get(keys::GROUPS), shared(&tia).get(keys::GROUPS)]
        .into_iter()
        .flatten()
        .flat_map(|g| g.lines().map(String::from))
        .collect::<BTreeSet<String>>();
    common.extend(shared(&tia));
    common.retain(|key, _| !key.starts_with(keys::VAR));
    for (name, var) in &vars {
        let text = serde_json::to_string(var).map_err(|e| e.to_string())?;
        common.insert(format!("{}{name}", keys::VAR), text);
    }
    if !folders.is_empty() {
        let folders: Vec<String> = folders.into_iter().collect();
        common.insert(keys::GROUPS.into(), folders.join("\n"));
    }
    for unit in &mut programs {
        moves.unit(unit);
        let metadata = &mut unit.program.metadata;
        metadata.retain(|key, _| !SHARED.iter().any(|prefix| key.starts_with(prefix)));
        if unit.kind == UnitKind::Main {
            metadata.append(&mut common);
        }
    }
    Ok(Project {
        id: String::new(),
        name: here.name.clone(),
        programs,
        tags,
        seeds,
    })
}

/// Both sides may have made a new timer, and both took the first free name for it. The
/// one from here gets another number, because TIA Portal has a DB for its own already.
fn part_instances(programs: &mut [Unit], from_tia: &HashSet<String>) {
    let of_tia = |u: &Unit| from_tia.contains(&unit_key(u));
    let theirs: HashSet<Instance> = programs
        .iter()
        .filter(|u| of_tia(u))
        .flat_map(instances_of)
        .collect();
    let mut taken: HashSet<Instance> = programs.iter().flat_map(instances_of).collect();
    let mut moves = Moves::default();
    for unit in programs.iter().filter(|u| !of_tia(u)) {
        for (timer, number) in instances_of(unit) {
            let free = (0..256).find(|n| !taken.contains(&(timer, *n)));
            let known = moves.instances.contains_key(&(timer, number));
            if let Some(free) = free.filter(|_| theirs.contains(&(timer, number)) && !known) {
                taken.insert((timer, free));
                moves.instances.insert((timer, number), free);
            }
        }
    }
    let ours = programs
        .iter_mut()
        .filter(|u| !from_tia.contains(&unit_key(u)));
    ours.for_each(|unit| moves.unit(unit));
}

/// A block of TIA Portal with ids that nothing here has, and calls of the blocks here.
fn with_new_ids(unit: &Unit, tia: &Project, ids: &HashMap<String, String>, stamp: &str) -> Unit {
    let mut unit = unit.clone();
    let own = ids.get(&unit_key(&unit)).cloned().unwrap_or_default();
    let of_callee = |old: &str| {
        let callee = tia.programs.iter().find(|u| u.id == old);
        callee.and_then(|u| ids.get(&unit_key(u))).cloned()
    };
    let mut rungs = HashMap::new();
    let mut count = 0;
    for (i, rung) in unit.program.rungs.iter_mut().enumerate() {
        let id = format!("{own}_{stamp}_{}", i + 1);
        rungs.insert(std::mem::replace(&mut rung.id, id.clone()), id.clone());
        let all = rung.or_branches.iter_mut().flatten();
        all.chain(&mut rung.elements)
            .for_each(|e| new_id(e, &id, &mut count));
    }
    let metadata = std::mem::take(&mut unit.program.metadata);
    for (key, value) in metadata {
        let moved = if let Some(rung) = key.strip_prefix(keys::NETWORK) {
            let rung = rungs.get(rung);
            rung.map(|rung| (format!("{}{rung}", keys::NETWORK), value))
        } else if let Some(callee) = key.strip_prefix(keys::CALL_AT) {
            let callee = of_callee(callee).zip(rungs.get(&value));
            callee.map(|(callee, rung)| (format!("{}{callee}", keys::CALL_AT), rung.clone()))
        } else {
            Some((key, value))
        };
        unit.program.metadata.extend(moved);
    }
    unit.calls = unit.calls.iter().filter_map(|id| of_callee(id)).collect();
    unit.id = own;
    unit
}

fn new_id(e: &mut LadderElement, prefix: &str, count: &mut usize) {
    use LadderElement as E;
    *count += 1;
    let fresh = format!("{prefix}_e{count}");
    match e {
        E::ContactNo { id, .. }
        | E::ContactNc { id, .. }
        | E::ContactRising { id, .. }
        | E::ContactFalling { id, .. }
        | E::Coil { id, .. }
        | E::CoilNegated { id, .. }
        | E::CoilSet { id, .. }
        | E::CoilReset { id, .. }
        | E::Ton { id, .. }
        | E::Tof { id, .. }
        | E::Rto { id, .. }
        | E::Tp { id, .. }
        | E::Ctud { id, .. }
        | E::Convert { id, .. }
        | E::Edge { id, .. }
        | E::Bistable { id, .. }
        | E::Function { id, .. }
        | E::Ctu { id, .. }
        | E::Ctd { id, .. }
        | E::Math { id, .. }
        | E::Move { id, .. }
        | E::Compare { id, .. }
        | E::Wire { id } => *id = fresh,
        E::ParallelGroup { id, branches } => {
            *id = fresh;
            let all = branches.iter_mut().flatten();
            all.for_each(|e| new_id(e, prefix, count));
        }
    }
}

// ---------------------------------------------------------------------------
// What a transfer can leave alone
// ---------------------------------------------------------------------------

/// Names of the blocks of a package, in small letters, that TIA Portal already has
/// just so. Replacing them would only make other blocks inconsistent for a moment.
pub fn already_there(project: &Project, package: &Package, tia: &Imported) -> HashSet<String> {
    let mut same: HashSet<String> = differences(project, &tia.project)
        .into_iter()
        .filter(|row| row.kind != "tag" && row.state == State::Same)
        .map(|row| row.name.to_lowercase())
        .collect();
    for block in &package.blocks {
        let name = block.name.to_lowercase();
        let Some(there) = tia.data_blocks.get(&name) else {
            continue;
        };
        let (new, old) = (members(&block.xml), members(there));
        // More members at the end harm nothing: TIA Portal has them from before.
        if old.starts_with(&new) && (!new.is_empty() || old.is_empty()) {
            same.insert(name);
        }
    }
    same
}

/// Whether the parts of a member of this type have start values that only TIA Portal shows.
fn has_parts(kind: &str) -> bool {
    let kind = kind.to_lowercase();
    ["array", "\"", "iec_", "t", "ct"]
        .iter()
        .any(|start| kind.starts_with(start))
        && kind != "time"
        && kind != "time_of_day"
}

/// The start values of array elements are typed in TIA Portal, so a block that replaces
/// the one there takes them over.
pub fn keep_values(package: &mut Package, tia: &Imported) {
    fn values(node: &Node) -> impl Iterator<Item = &Node> {
        let own = ["AttributeList", "Comment", "StartValue"];
        let all = node.children.iter();
        all.filter(move |c| !own.contains(&c.name.as_str()))
    }
    fn take(new: &mut Node, old: &Node) -> bool {
        let mut any = false;
        for member in &mut new.children {
            if member.name != "Member" {
                // Down to the section with the members.
                if let Some(there) = old.child(&member.name) {
                    any |= take(member, there);
                }
                continue;
            }
            let name = member.attr("Name").unwrap_or_default().to_lowercase();
            let kind = member.attr("Datatype").unwrap_or_default().to_lowercase();
            let same = |m: &&Node| {
                m.attr("Name").unwrap_or_default().to_lowercase() == name
                    && m.attr("Datatype").unwrap_or_default().to_lowercase() == kind
            };
            let Some(there) = old.all("Member").find(same) else {
                continue;
            };
            if kind == "struct" {
                any |= take(member, there);
            } else if has_parts(&kind)
                && values(there).next().is_some()
                && !values(member).eq(values(there))
            {
                let theirs: Vec<Node> = values(there).cloned().collect();
                let ours: Vec<Node> = values(member).cloned().collect();
                member.children.retain(|c| !ours.contains(c));
                member.children.extend(theirs);
                any = true;
            }
        }
        any
    }
    for block in &mut package.blocks {
        let there = tia.data_blocks.get(&block.name.to_lowercase());
        let (Some(there), Ok(mut new)) = (there, xml::parse(&block.xml)) else {
            continue;
        };
        let Ok(there) = xml::parse(there) else {
            continue;
        };
        let changed = new
            .children
            .iter_mut()
            .find(|n| n.name == there.name)
            .is_some_and(|node| take(node, &there));
        if changed {
            block.xml = format!(
                "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n{}",
                new.write()
            );
        }
    }
}

/// Path, type, start value and what else is unusual of the members of a data block.
fn members(block: &str) -> Vec<[String; 4]> {
    fn add(node: &Node, path: &str, out: &mut Vec<[String; 4]>) {
        for child in &node.children {
            if child.name != "Member" {
                add(child, path, out);
                continue;
            }
            let path = format!("{path}.{}", child.attr("Name").unwrap_or_default());
            let kind = child.attr("Datatype").unwrap_or_default().to_lowercase();
            let start = child.child("StartValue").map_or("", |v| v.text.trim());
            // TIA Portal writes the default value or leaves it out.
            let start = plain_start(start);
            out.push([
                path.to_lowercase(),
                kind,
                start,
                format!("{:?}", crate::tia::import::access_of(child)),
            ]);
            // The parts of a timer or an array come with its type.
            if child.attr("Datatype") == Some("Struct") {
                add(child, &path, out);
            }
        }
    }
    let mut out = Vec::new();
    if let Ok(root) = xml::parse(block) {
        add(&root, "", &mut out);
    }
    out
}
