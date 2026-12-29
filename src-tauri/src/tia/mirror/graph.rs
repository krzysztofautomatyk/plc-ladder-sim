//! Networks of LAD and FBD as parts and wires.

use super::*;

pub fn graph(source: &Node) -> Graph {
    let mut out = Graph::default();
    let mut operands: HashMap<u32, String> = HashMap::new();
    let mut at: HashMap<u32, usize> = HashMap::new();
    for node in source.all("Parts").flat_map(|p| &p.children) {
        let id = uid(node);
        if node.name == "Access" {
            operands.insert(id, operand(node));
            continue;
        }
        let info = node.child("CallInfo");
        let named = info.unwrap_or(node);
        let mut part = Part {
            id,
            name: named.attr("Name").unwrap_or_default().into(),
            call: info
                .and_then(|i| i.attr("BlockType"))
                .unwrap_or_default()
                .into(),
            instance: instance(named),
            ..Part::default()
        };
        for choice in named.all("TemplateValue") {
            let name = choice.attr("Name").unwrap_or_default();
            let value = choice.text.trim();
            match choice.attr("Type") {
                Some("Cardinality") => part.card = value.parse().ok(),
                _ => part.choices.push((name.into(), value.into())),
            }
        }
        let own = |n: &Node, key: &str| n.attr(key).unwrap_or_default().to_string();
        part.pins = named
            .all("Parameter")
            .map(|p| (own(p, "Name"), own(p, "Section"), own(p, "Type")))
            .collect();
        part.negated = node.all("Negated").map(|n| own(n, "Name")).collect();
        at.insert(id, out.parts.len());
        out.parts.push(part);
    }
    let pin = |n: &Node| (uid(n), n.attr("Name").unwrap_or_default().to_string());
    for wire in source.all("Wires").flat_map(|w| &w.children) {
        let mut ends = wire.children.iter();
        let Some(first) = ends.next() else { continue };
        let ends: Vec<&Node> = ends.collect();
        match first.name.as_str() {
            "IdentCon" => {
                let text = operands.get(&uid(first)).cloned().unwrap_or_default();
                for end in ends.iter().filter(|e| e.name == "NameCon") {
                    let (id, name) = pin(end);
                    let part = at.get(&id).and_then(|i| out.parts.get_mut(*i));
                    if let Some(part) = part {
                        part.reads.insert(name, text.clone());
                    }
                }
            }
            "NameCon" | "Powerrail" => {
                let (from, name) = match first.name.as_str() {
                    "NameCon" => pin(first),
                    _ => (0, String::new()),
                };
                for end in ends {
                    match end.name.as_str() {
                        "NameCon" => {
                            let (to, into) = pin(end);
                            out.wires.push((from, name.clone(), to, into));
                        }
                        "IdentCon" => {
                            let text = operands.get(&uid(end)).cloned().unwrap_or_default();
                            let part = at.get(&from).and_then(|i| out.parts.get_mut(*i));
                            if let Some(part) = part {
                                part.writes.entry(name.clone()).or_default().push(text);
                            }
                        }
                        _ => {
                            let part = at.get(&from).and_then(|i| out.parts.get_mut(*i));
                            if let Some(part) = part {
                                part.open.push(name.clone());
                            }
                        }
                    }
                }
            }
            // An input without anything.
            _ => {
                for end in ends.iter().filter(|e| e.name == "NameCon") {
                    let (id, name) = pin(end);
                    if let Some(part) = at.get(&id).and_then(|i| out.parts.get_mut(*i)) {
                        part.open.push(name);
                    }
                }
            }
        }
    }
    let labels = source.all("Labels").flat_map(|l| &l.children);
    out.labels = labels
        .filter_map(|l| Some(l.child("Label")?.attr("Name")?.to_string()))
        .collect();
    out
}
